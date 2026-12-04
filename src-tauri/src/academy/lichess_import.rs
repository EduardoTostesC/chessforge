use cozy_chess::{util::parse_uci_move, Color};
use rusqlite::{params, TransactionBehavior};
use ruzstd::decoding::StreamingDecoder;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};

#[derive(Clone, Default)]
pub struct TacticalImportCancelState {
    cancelled: Arc<AtomicBool>,
}

impl TacticalImportCancelState {
    pub fn reset(&self) -> Arc<AtomicBool> {
        self.cancelled.store(false, Ordering::SeqCst);
        self.cancelled.clone()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

use crate::{
    analysis::pgn_parser::{move_to_san, move_to_standard_uci},
    engine::validate_fen,
    openings::book::{opening_book, repertoire_pos_key},
    persistence::{connect, db_error},
    AppResult,
};

use super::{
    classify_endgame_type, infer_phase, now_ms, LICHESS_PUZZLES_DOWNLOAD_URL,
    LICHESS_PUZZLES_LICENSE, LICHESS_PUZZLES_SOURCE_URL,
};

const MAX_REMOTE_STREAM_BYTES: u64 = 32 * 1024 * 1024; // Limite de segurança de 32 MiB por subconjunto remoto
const MAX_LINE_BYTES: usize = 8192;
const BATCH_COMMIT_SIZE: usize = 200;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LichessImportFilter {
    pub min_rating: Option<i32>,
    pub max_rating: Option<i32>,
    #[serde(default)]
    pub themes: Vec<String>,
    pub min_popularity: Option<i32>,
    pub phase: Option<String>,
    pub opening_filter: Option<String>,
    #[serde(default = "default_max_puzzles")]
    pub max_puzzles: usize,
    #[serde(default = "default_max_scan_rows")]
    pub max_scan_rows: usize,
}

fn default_max_puzzles() -> usize {
    250
}

fn default_max_scan_rows() -> usize {
    60_000
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LichessImportReport {
    pub run_id: i64,
    pub source_mode: String,
    pub source_ref: String,
    pub dataset_version: String,
    pub scanned_rows: usize,
    pub imported_rows: usize,
    pub skipped_rows: usize,
    pub invalid_rows: usize,
    pub status: String,
    pub license: String,
    pub attribution: String,
}

struct ParsedLichessPuzzle {
    puzzle_id: String,
    title: String,
    prompt_fen: String,
    setup_fen: String,
    setup_move_uci: String,
    setup_move_san: String,
    pos_key: String,
    player_color: &'static str,
    solution_uci: Vec<String>,
    solution_san: Vec<String>,
    category: &'static str,
    phase: &'static str,
    themes: Vec<String>,
    error_pattern: &'static str,
    endgame_type: String,
    opening_eco: String,
    opening_tags: String,
    difficulty_rating: i32,
    popularity: i32,
    objective: String,
    explanation: String,
    hint_text: String,
    source_url: String,
}

/// Faz streaming incremental linha-a-linha de um arquivo local `.csv` ou `.csv.zst` da base
/// oficial Lichess CC0 (`https://database.lichess.org/#puzzles`) sem carregar o dataset em RAM.
pub fn import_lichess_puzzles_file(
    db_path: &Path,
    file_path: &Path,
    filter: &LichessImportFilter,
) -> AppResult<LichessImportReport> {
    import_lichess_puzzles_file_cancelable(db_path, file_path, filter, None)
}

pub fn import_lichess_puzzles_file_cancelable(
    db_path: &Path,
    file_path: &Path,
    filter: &LichessImportFilter,
    cancel_flag: Option<Arc<AtomicBool>>,
) -> AppResult<LichessImportReport> {
    if !file_path.exists() {
        return Err("Arquivo local de puzzles não encontrado.".into());
    }
    let file = File::open(file_path)
        .map_err(|e| format!("Não foi possível abrir o arquivo de puzzles: {e}"))?;
    let is_zst = file_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("zst"))
        .unwrap_or(false);
    let source_ref = file_path.to_string_lossy().into_owned();

    if is_zst {
        let decoder = StreamingDecoder::new(BufReader::with_capacity(64 * 1024, file))
            .map_err(|e| format!("Falha ao iniciar decodificador Zstandard (.zst): {e}"))?;
        import_from_reader_cancelable(
            db_path,
            BufReader::with_capacity(64 * 1024, decoder),
            "local_file",
            &source_ref,
            "lichess-db-local-zst",
            filter,
            cancel_flag.as_deref(),
        )
    } else {
        import_from_reader_cancelable(
            db_path,
            BufReader::with_capacity(64 * 1024, file),
            "local_file",
            &source_ref,
            "lichess-db-local-csv",
            filter,
            cancel_flag.as_deref(),
        )
    }
}

/// Baixa por streaming apenas um **subconjunto limitado** diretamente de
/// `https://database.lichess.org/lichess_db_puzzle.csv.zst`, interrompendo o download assim que
/// a cota solicitada (`max_puzzles`), o teto de segurança (32 MiB) ou cancelamento for acionado.
/// Ideal para desktop e Android sem exigir um arquivo completo de centenas de MB.
pub async fn import_lichess_puzzles_subset(
    db_path: &Path,
    filter: LichessImportFilter,
) -> AppResult<LichessImportReport> {
    import_lichess_puzzles_subset_cancelable(db_path, filter, None).await
}

pub async fn import_lichess_puzzles_subset_cancelable(
    db_path: &Path,
    filter: LichessImportFilter,
    cancel_flag: Option<Arc<AtomicBool>>,
) -> AppResult<LichessImportReport> {
    let client = reqwest::Client::builder()
        .user_agent("ChessForge/1.0.0-rc.1 (https://github.com/EduardoTostesC/chessforge)")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| format!("Falha ao inicializar cliente HTTPS: {e}"))?;

    let mut resp = client
        .get(LICHESS_PUZZLES_DOWNLOAD_URL)
        .send()
        .await
        .map_err(|e| format!("Falha ao conectar à base aberta Lichess: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Servidor da base Lichess retornou HTTP {}.",
            resp.status().as_u16()
        ));
    }

    let dataset_version = resp
        .headers()
        .get(reqwest::header::ETAG)
        .or_else(|| resp.headers().get(reqwest::header::LAST_MODIFIED))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("lichess-db-puzzle-cc0")
        .trim_matches('"')
        .to_owned();

    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(8);
    let db_owned = db_path.to_path_buf();
    let version_clone = dataset_version.clone();
    let worker_cancel = cancel_flag.clone();

    let worker = thread::spawn(move || -> AppResult<LichessImportReport> {
        let reader = ChannelReader {
            rx,
            buf: Vec::new(),
            pos: 0,
        };
        let decoder = StreamingDecoder::new(BufReader::with_capacity(64 * 1024, reader))
            .map_err(|e| format!("Falha ao decodificar fluxo Zstandard do Lichess: {e}"))?;
        import_from_reader_cancelable(
            &db_owned,
            BufReader::with_capacity(64 * 1024, decoder),
            "remote_subset",
            LICHESS_PUZZLES_DOWNLOAD_URL,
            &version_clone,
            &filter,
            worker_cancel.as_deref(),
        )
    });

    let mut total_bytes = 0u64;
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Erro durante streaming da base Lichess: {e}"))?
    {
        if cancel_flag
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::SeqCst))
        {
            break;
        }
        total_bytes = total_bytes.saturating_add(chunk.len() as u64);
        if tx.send(chunk.to_vec()).is_err() {
            // O leitor já atingiu a cota de subconjunto solicitada e fechou o canal!
            break;
        }
        if total_bytes >= MAX_REMOTE_STREAM_BYTES {
            break;
        }
    }
    drop(tx);

    worker
        .join()
        .map_err(|_| "Thread de importação streaming interrompida inesperadamente.".to_owned())?
}

struct ChannelReader {
    rx: mpsc::Receiver<Vec<u8>>,
    buf: Vec<u8>,
    pos: usize,
}

impl Read for ChannelReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.buf.len() {
            match self.rx.recv() {
                Ok(chunk) => {
                    self.buf = chunk;
                    self.pos = 0;
                }
                Err(_) => return Ok(0),
            }
        }
        let avail = &self.buf[self.pos..];
        let n = avail.len().min(out.len());
        out[..n].copy_from_slice(&avail[..n]);
        self.pos += n;
        Ok(n)
    }
}

/// Motor central de importação streaming em memória constante (`BufRead`), utilizado tanto para
/// arquivos `.csv`/`.csv.zst` locais quanto para downloads remotos de subconjuntos e testes.
pub fn import_from_reader<R: BufRead>(
    db_path: &Path,
    reader: R,
    source_mode: &str,
    source_ref: &str,
    dataset_version: &str,
    filter: &LichessImportFilter,
) -> AppResult<LichessImportReport> {
    import_from_reader_cancelable(
        db_path,
        reader,
        source_mode,
        source_ref,
        dataset_version,
        filter,
        None,
    )
}

pub fn import_from_reader_cancelable<R: BufRead>(
    db_path: &Path,
    mut reader: R,
    source_mode: &str,
    source_ref: &str,
    dataset_version: &str,
    filter: &LichessImportFilter,
    cancel_flag: Option<&AtomicBool>,
) -> AppResult<LichessImportReport> {
    let max_puzzles = filter.max_puzzles.clamp(1, 25_000);
    let max_scan = filter.max_scan_rows.clamp(max_puzzles, 500_000);
    let started = now_ms();

    let mut conn = connect(db_path)?;
    let mut line_buf = String::with_capacity(512);
    let mut scanned = 0usize;
    let mut imported = 0usize;
    let mut skipped = 0usize;
    let mut invalid = 0usize;
    let mut was_cancelled = false;
    let mut batch: Vec<ParsedLichessPuzzle> = Vec::with_capacity(BATCH_COMMIT_SIZE);

    let normalized_themes: Vec<String> = filter
        .themes
        .iter()
        .map(|t| t.trim().to_ascii_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    let opening_needle = filter
        .opening_filter
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let mut is_first_line = true;
    loop {
        if cancel_flag.is_some_and(|flag| flag.load(Ordering::SeqCst)) {
            was_cancelled = true;
            break;
        }
        line_buf.clear();
        let read_res = reader.read_line(&mut line_buf);
        let bytes = match read_res {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) if imported > 0 => break, // Encerramento precoce do fluxo Zstd ao atingir limite
            Err(e) => {
                if imported == 0 {
                    return Err(format!("Erro de leitura no fluxo CSV de puzzles: {e}"));
                }
                break;
            }
        };
        if bytes > MAX_LINE_BYTES {
            invalid += 1;
            continue;
        }
        let trimmed = line_buf.trim();
        if trimmed.is_empty() {
            continue;
        }
        if is_first_line {
            is_first_line = false;
            if trimmed.starts_with("PuzzleId,") {
                continue;
            }
        }

        scanned += 1;
        match parse_lichess_csv_row(
            trimmed,
            filter,
            &normalized_themes,
            opening_needle.as_deref(),
        ) {
            RowOutcome::Matched(puzzle) => {
                batch.push(*puzzle);
                if batch.len() >= BATCH_COMMIT_SIZE || imported + batch.len() >= max_puzzles {
                    imported += flush_batch(&mut conn, &mut batch)?;
                }
            }
            RowOutcome::Skipped => skipped += 1,
            RowOutcome::Invalid => invalid += 1,
        }

        if imported >= max_puzzles || scanned >= max_scan {
            break;
        }
    }

    if !batch.is_empty() {
        imported += flush_batch(&mut conn, &mut batch)?;
    }

    let finished = now_ms();
    let filter_json = serde_json::to_string(filter).unwrap_or_else(|_| "{}".into());
    let run_status = if was_cancelled {
        "partial"
    } else {
        "completed"
    };
    let cancel_msg = if was_cancelled {
        "Importação cancelada pelo usuário — lotes já confirmados foram preservados."
    } else {
        ""
    };
    conn.execute(
        "INSERT INTO academy_import_runs (
            source_mode, source_ref, dataset_version, scanned_rows, imported_rows,
            skipped_rows, invalid_rows, filter_json, status, error_message, started_at_ms, finished_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            source_mode,
            source_ref,
            dataset_version,
            scanned as i64,
            imported as i64,
            skipped as i64,
            invalid as i64,
            filter_json,
            run_status,
            cancel_msg,
            started,
            finished,
        ],
    )
    .map_err(db_error)?;
    let run_id = conn.last_insert_rowid();

    Ok(LichessImportReport {
        run_id,
        source_mode: source_mode.to_owned(),
        source_ref: source_ref.to_owned(),
        dataset_version: dataset_version.to_owned(),
        scanned_rows: scanned,
        imported_rows: imported,
        skipped_rows: skipped,
        invalid_rows: invalid,
        status: run_status.to_owned(),
        license: LICHESS_PUZZLES_LICENSE.to_owned(),
        attribution: format!(
            "Lichess Puzzle Database ({LICHESS_PUZZLES_LICENSE} — {LICHESS_PUZZLES_SOURCE_URL})"
        ),
    })
}

enum RowOutcome {
    Matched(Box<ParsedLichessPuzzle>),
    Skipped,
    Invalid,
}

fn parse_lichess_csv_row(
    line: &str,
    filter: &LichessImportFilter,
    normalized_themes: &[String],
    opening_needle: Option<&str>,
) -> RowOutcome {
    // Formato oficial: PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags[,DailyDate]
    let cols: Vec<&str> = line.split(',').collect();
    if cols.len() < 9 {
        return RowOutcome::Invalid;
    }
    let puzzle_id = cols[0].trim();
    let setup_fen = cols[1].trim();
    let moves_raw = cols[2].trim();
    let Ok(rating) = cols[3].trim().parse::<i32>() else {
        return RowOutcome::Invalid;
    };
    let popularity = cols[5].trim().parse::<i32>().unwrap_or(0);
    let themes_raw = cols[7].trim();
    let game_url = cols[8].trim();
    let opening_tags = cols.get(9).map(|s| s.trim()).unwrap_or("");

    if puzzle_id.is_empty() || setup_fen.is_empty() || moves_raw.is_empty() {
        return RowOutcome::Invalid;
    }

    // Filtros baratos ANTES de validar tabuleiro/lances para manter streaming ultrarrápido!
    if let Some(min_r) = filter.min_rating {
        if rating < min_r {
            return RowOutcome::Skipped;
        }
    }
    if let Some(max_r) = filter.max_rating {
        if rating > max_r {
            return RowOutcome::Skipped;
        }
    }
    if let Some(min_pop) = filter.min_popularity {
        if popularity < min_pop {
            return RowOutcome::Skipped;
        }
    }
    let themes: Vec<String> = themes_raw
        .split_whitespace()
        .map(str::to_owned)
        .filter(|s| !s.is_empty())
        .collect();
    if !normalized_themes.is_empty() {
        let matches_theme = themes.iter().any(|t| {
            let low = t.to_ascii_lowercase();
            normalized_themes.iter().any(|wanted| low.contains(wanted))
        });
        if !matches_theme {
            return RowOutcome::Skipped;
        }
    }
    if let Some(needle) = opening_needle {
        if !opening_tags.to_ascii_lowercase().contains(needle) {
            return RowOutcome::Skipped;
        }
    }

    // Aplica OBRIGATORIAMENTE o primeiro lance do registro (`Moves[0]`) ao FEN antes de
    // apresentar a posição ao usuário, validando legalidade de toda a sequência com `cozy-chess`.
    let moves_vec: Vec<&str> = moves_raw.split_whitespace().collect();
    if moves_vec.len() < 2 {
        return RowOutcome::Invalid;
    }
    let Ok(mut board) = validate_fen(setup_fen) else {
        return RowOutcome::Invalid;
    };
    let Ok(setup_mv) = parse_uci_move(&board, moves_vec[0]) else {
        return RowOutcome::Invalid;
    };
    if !board.is_legal(setup_mv) {
        return RowOutcome::Invalid;
    }
    let setup_move_uci = move_to_standard_uci(&board, setup_mv);
    let setup_move_san = move_to_san(&board, setup_mv);
    board.play_unchecked(setup_mv);

    let prompt_fen = board.to_string();
    let pos_key = repertoire_pos_key(&board);
    let player_color = match board.side_to_move() {
        Color::White => "white",
        Color::Black => "black",
    };

    let fullmove_hint = prompt_fen
        .split_whitespace()
        .nth(5)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(15);
    let phase = infer_phase(&board, &themes, fullmove_hint);
    if let Some(wanted_phase) = filter
        .phase
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !phase.eq_ignore_ascii_case(wanted_phase) {
            return RowOutcome::Skipped;
        }
    }

    let endgame_type = classify_endgame_type(&board);
    let mut replay = board.clone();
    let mut solution_uci = Vec::with_capacity(moves_vec.len() - 1);
    let mut solution_san = Vec::with_capacity(moves_vec.len() - 1);
    for raw_uci in &moves_vec[1..] {
        let Ok(mv) = parse_uci_move(&replay, raw_uci) else {
            return RowOutcome::Invalid;
        };
        if !replay.is_legal(mv) {
            return RowOutcome::Invalid;
        }
        solution_uci.push(move_to_standard_uci(&replay, mv));
        solution_san.push(move_to_san(&replay, mv));
        replay.play_unchecked(mv);
    }

    let (category, error_pattern, objective) =
        classify_lichess_puzzle(&themes, phase, solution_uci.len());
    let opening_eco = opening_book()
        .lookup_by_pos_key(&pos_key)
        .map(|e| e.eco.clone())
        .unwrap_or_default();

    let first_san = solution_san.first().cloned().unwrap_or_default();
    let hint_text = format!(
        "Observe o impacto do lance {setup_move_san} do adversário e busque o recurso mais forçado ({}).",
        theme_summary_pt(&themes)
    );
    let explanation = format!(
        "Exercício da base aberta Lichess (CC0-1.0, ID {puzzle_id}, dificuldade {rating}). Após {setup_move_san}, a linha precisa começa com {first_san} (sequência: {}).",
        solution_san.join(" ")
    );
    let title = format!(
        "Puzzle Lichess #{puzzle_id} · {}",
        theme_summary_pt(&themes)
    );

    RowOutcome::Matched(Box::new(ParsedLichessPuzzle {
        puzzle_id: puzzle_id.to_owned(),
        title,
        prompt_fen,
        setup_fen: setup_fen.to_owned(),
        setup_move_uci,
        setup_move_san,
        pos_key,
        player_color,
        solution_uci,
        solution_san,
        category,
        phase,
        themes,
        error_pattern,
        endgame_type,
        opening_eco,
        opening_tags: opening_tags.replace('_', " "),
        difficulty_rating: rating,
        popularity,
        objective,
        explanation,
        hint_text,
        source_url: if game_url.starts_with("https://") {
            game_url.to_owned()
        } else {
            format!("https://lichess.org/training/{puzzle_id}")
        },
    }))
}

fn classify_lichess_puzzle(
    themes: &[String],
    phase: &str,
    solution_plies: usize,
) -> (&'static str, &'static str, String) {
    let has = |needle: &str| themes.iter().any(|t| t.eq_ignore_ascii_case(needle));

    let error_pattern = if has("fork") {
        "fork"
    } else if has("pin") {
        "pin"
    } else if has("skewer") {
        "skewer"
    } else if has("discoveredAttack") {
        "discovered_attack"
    } else if has("mate") || has("mateIn1") || has("mateIn2") || has("mateIn3") {
        "missed_mate"
    } else if has("hangingPiece") {
        "hanging_piece"
    } else if has("defensiveMove") || has("equality") {
        "inferior_defense"
    } else if has("endgame") || phase == "Endgame" {
        "endgame_error"
    } else if has("opening") || phase == "Opening" {
        "opening_error"
    } else if has("kingsideAttack") || has("exposedKing") {
        "king_safety"
    } else if has("advancedPawn") || has("promotion") {
        "passed_pawn"
    } else {
        "material_loss"
    };

    if has("defensiveMove") || has("equality") {
        return (
            "defense",
            error_pattern,
            "Encontrar o recurso defensivo preciso para neutralizar a ameaça adversária.".into(),
        );
    }
    if phase == "Endgame" {
        return (
            "endgame",
            error_pattern,
            "Conduzir o final com precisão técnica até a vitória ou empate teórico.".into(),
        );
    }
    if has("long") || has("veryLong") || solution_plies >= 5 {
        return (
            "calculation",
            error_pattern,
            "Calcular a sequência completa sem mover peças antes de executar a combinação.".into(),
        );
    }
    if has("opening") && phase == "Opening" {
        return (
            "opening",
            error_pattern,
            "Punir o imprecisão de abertura ou encontrar o recurso teórico exato.".into(),
        );
    }
    let objective = if error_pattern == "missed_mate" {
        "Executar a rede de xeque-mate forçada.".into()
    } else {
        "Encontrar a combinação tática vencedora.".into()
    };
    ("tactics", error_pattern, objective)
}

fn theme_summary_pt(themes: &[String]) -> String {
    for t in themes {
        match t.as_str() {
            "fork" => return "Garfo".into(),
            "pin" => return "Cravada".into(),
            "skewer" => return "Espeto".into(),
            "discoveredAttack" => return "Ataque descoberto".into(),
            "backRankMate" => return "Mate de corredor".into(),
            "mateIn1" => return "Mate em 1".into(),
            "mateIn2" => return "Mate em 2".into(),
            "mateIn3" => return "Mate em 3".into(),
            "hangingPiece" => return "Peça pendurada".into(),
            "defensiveMove" => return "Recurso defensivo".into(),
            "pawnEndgame" => return "Final de peões".into(),
            "rookEndgame" => return "Final de torres".into(),
            "endgame" => return "Final".into(),
            "opening" => return "Abertura".into(),
            "sacrifice" => return "Sacrifício".into(),
            _ => {}
        }
    }
    "Tática".into()
}

fn flush_batch(
    conn: &mut rusqlite::Connection,
    batch: &mut Vec<ParsedLichessPuzzle>,
) -> AppResult<usize> {
    if batch.is_empty() {
        return Ok(0);
    }
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(db_error)?;
    let now = now_ms();
    let mut inserted = 0usize;

    for p in batch.drain(..) {
        let external_key = format!("lichess:{}", p.puzzle_id);
        let sol_uci_json = serde_json::to_string(&p.solution_uci).unwrap_or_else(|_| "[]".into());
        let sol_san_json = serde_json::to_string(&p.solution_san).unwrap_or_else(|_| "[]".into());
        let themes_json = serde_json::to_string(&p.themes).unwrap_or_else(|_| "[]".into());
        let ped_score = (65.0 + (p.popularity.clamp(-50, 100) as f64) * 0.25).clamp(40.0, 95.0);

        let changed = tx
            .execute(
                "INSERT OR IGNORE INTO academy_exercises (
                    external_key, source_kind, source_attribution, source_license, source_url,
                    title, prompt_fen, setup_fen, setup_move_uci, setup_move_san, pos_key,
                    player_color, solution_uci_json, solution_san_json, equivalent_first_moves_json,
                    category, phase, themes_json, error_pattern, endgame_type,
                    opening_eco, opening_tags, difficulty_rating, popularity,
                    pedagogical_score, priority_score, objective, explanation, hint_text,
                    created_at_ms, srs_due_at_ms
                 ) VALUES (
                    ?1, 'lichess_cc0', 'Lichess Puzzle Database (CC0-1.0)', ?2, ?3,
                    ?4, ?5, ?6, ?7, ?8, ?9,
                    ?10, ?11, ?12, '[]',
                    ?13, ?14, ?15, ?16, ?17,
                    ?18, ?19, ?20, ?21,
                    ?22, 50.0, ?23, ?24, ?25,
                    ?26, ?26
                 )",
                params![
                    external_key,
                    LICHESS_PUZZLES_LICENSE,
                    p.source_url,
                    p.title,
                    p.prompt_fen,
                    p.setup_fen,
                    p.setup_move_uci,
                    p.setup_move_san,
                    p.pos_key,
                    p.player_color,
                    sol_uci_json,
                    sol_san_json,
                    p.category,
                    p.phase,
                    themes_json,
                    p.error_pattern,
                    p.endgame_type,
                    p.opening_eco,
                    p.opening_tags,
                    p.difficulty_rating,
                    p.popularity,
                    ped_score,
                    p.objective,
                    p.explanation,
                    p.hint_text,
                    now,
                ],
            )
            .map_err(db_error)?;
        if changed > 0 {
            inserted += 1;
        }
    }

    tx.commit().map_err(db_error)?;
    Ok(inserted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn streaming_importer_applies_first_move_to_fen_before_presenting_and_filters_incrementally() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("lichess_import.sqlite3");

        // Linha 1: posição antes de 1...Qe7-d8; após aplicar `e7d8`, vez das BRANCAS jogarem `c5e6 f8e7 e6d8`!
        // Linha 2: rating fora do filtro (2400 > max 1800) -> ignorada sem erro.
        // Linha 3: FEN inválida -> contabilizada como inválida sem abortar o stream.
        let csv = "\
PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags
P0001,5k2/4q3/8/2N5/8/8/5PPP/6K1 b - - 0 1,e7d8 c5e6 f8e7 e6d8,1320,75,92,500,fork middlegame short,https://lichess.org/test1,Sicilian_Defense
P0002,5k2/4q3/8/2N5/8/8/5PPP/6K1 b - - 0 1,e7d8 c5e6 f8e7 e6d8,2450,75,90,300,fork middlegame short,https://lichess.org/test2,
P0003,not-a-valid-fen,e2e4 e7e5,1400,75,80,100,fork,https://lichess.org/bad,
";
        let filter = LichessImportFilter {
            min_rating: Some(1000),
            max_rating: Some(1800),
            themes: vec!["fork".into()],
            min_popularity: Some(50),
            max_puzzles: 10,
            ..Default::default()
        };

        let report = import_from_reader(
            &db,
            Cursor::new(csv.as_bytes()),
            "local_file",
            "fixture.csv",
            "test-v1",
            &filter,
        )
        .unwrap();

        assert_eq!(report.scanned_rows, 3);
        assert_eq!(report.imported_rows, 1);
        assert_eq!(report.skipped_rows, 1);
        assert_eq!(report.invalid_rows, 1);
        assert_eq!(report.license, "CC0-1.0");

        let conn = connect(&db).unwrap();
        let (prompt_fen, setup_move, color, sol_uci): (String, String, String, String) = conn
            .query_row(
                "SELECT prompt_fen, setup_move_uci, player_color, solution_uci_json
                 FROM academy_exercises WHERE external_key = 'lichess:P0001'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        // Confirma que `e7d8` FOI aplicado ao FEN antes de salvar `prompt_fen`!
        assert!(prompt_fen.starts_with("3q1k2/8/8/2N5/8/8/5PPP/6K1 w "));
        assert_eq!(setup_move, "e7d8");
        assert_eq!(color, "white");
        assert_eq!(sol_uci, r#"["c5e6","f8e7","e6d8"]"#);
    }
}
