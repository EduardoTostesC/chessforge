use cozy_chess::util::parse_uci_move;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::{
    engine::{build_position_command, parse_info, validate_fen, Line, PositionHistory, Score},
    persistence::{connect, db_error},
    AppResult,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfiguredEngineInput {
    pub id: Option<i64>,
    pub name: String,
    pub executable_path: String,
    #[serde(default = "default_resource_profile")]
    pub resource_profile: String,
    #[serde(default = "default_threads")]
    pub threads: u8,
    #[serde(default = "default_hash")]
    pub hash_mb: u16,
    #[serde(default)]
    pub limit_strength: bool,
    pub uci_elo: Option<u32>,
    pub skill_level: Option<u8>,
    #[serde(default)]
    pub is_primary: bool,
    #[serde(default)]
    pub notes: String,
}

fn default_resource_profile() -> String {
    "equilibrado".into()
}
fn default_threads() -> u8 {
    2
}
fn default_hash() -> u16 {
    64
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfiguredEngine {
    pub id: i64,
    pub name: String,
    pub executable_path: String,
    pub resource_profile: String,
    pub threads: u8,
    pub hash_mb: u16,
    pub limit_strength: bool,
    pub uci_elo: Option<u32>,
    pub skill_level: Option<u8>,
    pub is_primary: bool,
    pub notes: String,
    pub executable_exists: bool,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareEnginesRequest {
    pub fen: String,
    pub history: Option<PositionHistory>,
    pub engine_ids: Vec<i64>,
    #[serde(default = "default_cmp_depth")]
    pub depth: u8,
    #[serde(default = "default_cmp_time")]
    pub time_ms: u32,
    #[serde(default = "default_cmp_multipv")]
    pub multi_pv: u8,
}

fn default_cmp_depth() -> u8 {
    14
}
fn default_cmp_time() -> u32 {
    1500
}
fn default_cmp_multipv() -> u8 {
    2
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineComparisonEntry {
    pub engine_id: i64,
    pub engine_label: String,
    pub engine_uci_name: String,
    pub resource_profile: String,
    pub best_move: Option<String>,
    pub depth: u32,
    pub nodes: Option<u64>,
    pub nps: Option<u64>,
    pub tb_hits: Option<u64>,
    pub elapsed_ms: u64,
    pub score: Option<Score>,
    pub wdl: Option<[u16; 3]>,
    pub lines: Vec<Line>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineComparisonReport {
    pub fen: String,
    pub entries: Vec<EngineComparisonEntry>,
    pub consensus_best_move: Option<String>,
    pub max_cp_spread: Option<i32>,
    pub summary: String,
    pub study_only_notice: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SparringMoveRequest {
    pub engine_id: Option<i64>,
    pub fen: String,
    pub history: Option<PositionHistory>,
    #[serde(default = "default_true")]
    pub limit_strength: bool,
    pub uci_elo: Option<u32>,
    pub skill_level: Option<u8>,
    #[serde(default = "default_sparring_time")]
    pub time_ms: u32,
}

fn default_true() -> bool {
    true
}
fn default_sparring_time() -> u32 {
    800
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SparringMoveResponse {
    pub engine_name: String,
    pub move_uci: String,
    pub next_fen: String,
    pub applied_elo: Option<u32>,
    pub applied_skill_level: Option<u8>,
    pub elapsed_ms: u64,
    pub eval_score: Option<Score>,
    pub study_only_notice: String,
}

pub(crate) struct UciProbeOutput {
    pub engine_name: String,
    pub best_move: Option<String>,
    pub depth: u32,
    pub nodes: Option<u64>,
    pub nps: Option<u64>,
    pub tb_hits: Option<u64>,
    pub elapsed_ms: u64,
    pub lines: Vec<Line>,
}

pub fn list_configured_engines(db_path: &Path) -> AppResult<Vec<ConfiguredEngine>> {
    let conn = connect(db_path)?;
    let mut st = conn
        .prepare(
            "SELECT id, name, executable_path, resource_profile, threads, hash_mb,
                    limit_strength, uci_elo, skill_level, is_primary, notes, updated_at_ms
             FROM configured_engines
             ORDER BY is_primary DESC, id ASC",
        )
        .map_err(db_error)?;
    let iter = st
        .query_map([], |r| {
            let exec_path: String = r.get(2)?;
            let exists = Path::new(&exec_path).is_file();
            Ok(ConfiguredEngine {
                id: r.get(0)?,
                name: r.get(1)?,
                executable_path: exec_path,
                resource_profile: r.get(3)?,
                threads: (r.get::<_, i64>(4)?).clamp(1, 32) as u8,
                hash_mb: (r.get::<_, i64>(5)?).clamp(16, 4096) as u16,
                limit_strength: r.get::<_, i64>(6)? != 0,
                uci_elo: r.get::<_, Option<i64>>(7)?.map(|v| v as u32),
                skill_level: r.get::<_, Option<i64>>(8)?.map(|v| v as u8),
                is_primary: r.get::<_, i64>(9)? != 0,
                notes: r.get(10)?,
                executable_exists: exists,
                updated_at_ms: r.get(11)?,
            })
        })
        .map_err(db_error)?;
    iter.collect::<Result<Vec<_>, _>>().map_err(db_error)
}

pub fn save_configured_engine(
    db_path: &Path,
    input: ConfiguredEngineInput,
) -> AppResult<ConfiguredEngine> {
    let name = input.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err("Informe um nome válido para a engine UCI (1 a 80 caracteres).".into());
    }
    let exec = input.executable_path.trim();
    if exec.is_empty() {
        return Err("Informe o caminho do executável da engine UCI.".into());
    }
    if cfg!(target_os = "android") && !exec.ends_with(".so") {
        return Err(
            "No Android, por política W^X/SELinux, múltiplas engines externas .exe não são permitidas; apenas bibliotecas nativas embarcadas (.so)."
                .into(),
        );
    }

    let profile = match input.resource_profile.trim().to_lowercase().as_str() {
        "leve" => "leve",
        "profundo" => "profundo",
        _ => "equilibrado",
    };
    let max_threads = if cfg!(target_os = "android") { 4 } else { 16 };
    let max_hash = if cfg!(target_os = "android") {
        64
    } else {
        2048
    };
    let threads = input.threads.clamp(1, max_threads);
    let hash_mb = input.hash_mb.clamp(16, max_hash);
    let uci_elo = input.uci_elo.map(|e| e.clamp(1000, 3200));
    let skill_level = input.skill_level.map(|s| s.min(20));

    let ts = now_ms();
    let conn = connect(db_path)?;

    if input.is_primary {
        conn.execute("UPDATE configured_engines SET is_primary = 0", [])
            .map_err(db_error)?;
    }

    let id = if let Some(existing_id) = input.id {
        conn.execute(
            "UPDATE configured_engines
             SET name = ?1, executable_path = ?2, resource_profile = ?3, threads = ?4,
                 hash_mb = ?5, limit_strength = ?6, uci_elo = ?7, skill_level = ?8,
                 is_primary = ?9, notes = ?10, updated_at_ms = ?11
             WHERE id = ?12",
            params![
                name,
                exec,
                profile,
                i64::from(threads),
                i64::from(hash_mb),
                i64::from(input.limit_strength),
                uci_elo.map(i64::from),
                skill_level.map(i64::from),
                i64::from(input.is_primary),
                input.notes.trim(),
                ts,
                existing_id,
            ],
        )
        .map_err(db_error)?;
        existing_id
    } else {
        conn.execute(
            "INSERT INTO configured_engines
                (name, executable_path, resource_profile, threads, hash_mb, limit_strength,
                 uci_elo, skill_level, is_primary, notes, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
            params![
                name,
                exec,
                profile,
                i64::from(threads),
                i64::from(hash_mb),
                i64::from(input.limit_strength),
                uci_elo.map(i64::from),
                skill_level.map(i64::from),
                i64::from(input.is_primary),
                input.notes.trim(),
                ts,
            ],
        )
        .map_err(db_error)?;
        conn.last_insert_rowid()
    };

    list_configured_engines(db_path)?
        .into_iter()
        .find(|e| e.id == id)
        .ok_or_else(|| "Falha ao recarregar engine configurada.".into())
}

pub fn delete_configured_engine(db_path: &Path, id: i64) -> AppResult<()> {
    let conn = connect(db_path)?;
    conn.execute("DELETE FROM configured_engines WHERE id = ?1", [id])
        .map_err(db_error)?;
    Ok(())
}

pub(crate) fn resolve_primary_engine_path(db_path: &Path) -> AppResult<Option<String>> {
    let conn = connect(db_path)?;
    let configured: Option<String> = conn
        .query_row(
            "SELECT executable_path FROM configured_engines ORDER BY is_primary DESC, id ASC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    if configured.is_some() {
        return Ok(configured);
    }
    let fallback: Option<String> = conn
        .query_row(
            "SELECT engine_path FROM application_settings WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?
        .flatten()
        .filter(|s: &String| !s.trim().is_empty())
        .or_else(crate::engine::detect_bundled_stockfish);
    Ok(fallback)
}

/// Executa uma sessão UCI isolada e delimitada por tempo (sem shell, com `CREATE_NO_WINDOW` no Windows)
/// suportando opções arbitrárias (`UCI_LimitStrength`, `UCI_Elo`, `Skill Level`, `SyzygyPath`, etc.).
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_uci_probe(
    executable_path: &str,
    fen: &str,
    history: Option<&PositionHistory>,
    depth: u8,
    time_ms: u32,
    multi_pv: u8,
    threads: u8,
    hash_mb: u16,
    extra_options: &[(String, String)],
) -> AppResult<UciProbeOutput> {
    let position_cmd = build_position_command(fen.trim(), history)?;

    if !Path::new(executable_path).is_file() {
        return Err(format!(
            "Executável da engine não encontrado: {executable_path}"
        ));
    }

    let started = Instant::now();
    let mut cmd = Command::new(executable_path);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Falha ao iniciar engine UCI '{executable_path}': {e}"))?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Canal stdin da engine indisponível.".to_owned())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Canal stdout da engine indisponível.".to_owned())?;

    let mut reader = BufReader::new(stdout);
    let mut engine_name = Path::new(executable_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Engine UCI")
        .to_owned();

    let send = |w: &mut std::process::ChildStdin, line: &str| -> AppResult<()> {
        writeln!(w, "{line}").map_err(|e| format!("Erro ao enviar comando UCI: {e}"))?;
        w.flush()
            .map_err(|e| format!("Erro ao descarregar stdin UCI: {e}"))
    };

    send(&mut stdin, "uci")?;
    let mut buf = String::new();
    let handshake_deadline = Instant::now() + Duration::from_secs(6);
    let mut uci_ok = false;
    while Instant::now() < handshake_deadline {
        buf.clear();
        let n = reader
            .read_line(&mut buf)
            .map_err(|e| format!("Erro ao ler handshake UCI: {e}"))?;
        if n == 0 {
            break;
        }
        let line = buf.trim();
        if let Some(name) = line.strip_prefix("id name ") {
            engine_name = name.trim().to_owned();
        } else if line == "uciok" {
            uci_ok = true;
            break;
        }
    }
    if !uci_ok {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Engine não respondeu 'uciok' dentro do tempo limite.".into());
    }

    let _ = send(
        &mut stdin,
        &format!("setoption name Threads value {}", threads.clamp(1, 16)),
    );
    let _ = send(
        &mut stdin,
        &format!("setoption name Hash value {}", hash_mb.clamp(16, 2048)),
    );
    let _ = send(
        &mut stdin,
        &format!("setoption name MultiPV value {}", multi_pv.clamp(1, 5)),
    );
    let _ = send(&mut stdin, "setoption name UCI_ShowWDL value true");
    for (opt_name, opt_val) in extra_options {
        if !opt_name.chars().any(char::is_control) && !opt_val.chars().any(char::is_control) {
            let _ = send(
                &mut stdin,
                &format!("setoption name {opt_name} value {opt_val}"),
            );
        }
    }

    send(&mut stdin, "isready")?;
    while Instant::now() < handshake_deadline {
        buf.clear();
        if reader.read_line(&mut buf).unwrap_or(0) == 0 {
            break;
        }
        if buf.trim() == "readyok" {
            break;
        }
    }

    send(&mut stdin, "ucinewgame")?;
    send(&mut stdin, &position_cmd)?;
    let safe_time = time_ms.clamp(100, 30_000);
    let safe_depth = depth.clamp(1, 40);
    send(
        &mut stdin,
        &format!("go depth {safe_depth} movetime {safe_time}"),
    )?;

    let mut lines_by_rank: std::collections::BTreeMap<u8, Line> = std::collections::BTreeMap::new();
    let mut best_move: Option<String> = None;
    let mut max_depth = 0u32;
    let mut last_nodes: Option<u64> = None;
    let mut last_nps: Option<u64> = None;
    let mut last_tbhits: Option<u64> = None;

    let search_deadline = Instant::now() + Duration::from_millis(safe_time as u64 + 6000);
    while Instant::now() < search_deadline {
        buf.clear();
        let n = reader.read_line(&mut buf).unwrap_or(0);
        if n == 0 {
            break;
        }
        let trimmed = buf.trim();
        if trimmed.starts_with("info ") {
            if let Some(tbh) = extract_tbhits(trimmed) {
                last_tbhits = Some(tbh);
            }
            if let Some(parsed) = parse_info(trimmed) {
                max_depth = max_depth.max(parsed.depth);
                if parsed.nodes.is_some() {
                    last_nodes = parsed.nodes;
                }
                if parsed.nps.is_some() {
                    last_nps = parsed.nps;
                }
                lines_by_rank.insert(parsed.rank, parsed);
            }
        } else if let Some(rest) = trimmed.strip_prefix("bestmove ") {
            let mv = rest.split_whitespace().next().unwrap_or("");
            if !mv.is_empty() && mv != "(none)" && mv != "0000" {
                best_move = Some(mv.to_owned());
            }
            break;
        }
    }

    let _ = send(&mut stdin, "quit");
    drop(stdin);
    let _ = child.wait();

    Ok(UciProbeOutput {
        engine_name,
        best_move,
        depth: max_depth,
        nodes: last_nodes,
        nps: last_nps,
        tb_hits: last_tbhits,
        elapsed_ms: started.elapsed().as_millis() as u64,
        lines: lines_by_rank.into_values().collect(),
    })
}

fn extract_tbhits(info_line: &str) -> Option<u64> {
    let mut tokens = info_line.split_whitespace();
    while let Some(tok) = tokens.next() {
        if tok == "tbhits" {
            return tokens.next().and_then(|v| v.parse::<u64>().ok());
        }
    }
    None
}

/// Compara a avaliação de 2 ou mais engines UCI configuradas (ou 1 engine com perfis configurados)
/// sobre a mesma posição de estudo, reportando consenso ou divergência.
pub fn compare_engines_on_position(
    db_path: &Path,
    req: CompareEnginesRequest,
) -> AppResult<EngineComparisonReport> {
    let _ = validate_fen(&req.fen)?;
    let configured = list_configured_engines(db_path)?;
    let selected: Vec<ConfiguredEngine> = if req.engine_ids.is_empty() {
        configured
    } else {
        configured
            .into_iter()
            .filter(|e| req.engine_ids.contains(&e.id))
            .collect()
    };

    if selected.is_empty() {
        return Err(
            "Configure ao menos uma engine UCI em Preparação / Engines antes de comparar posições."
                .into(),
        );
    }

    let syz = crate::syzygy::get_syzygy_settings(db_path).unwrap_or_default();
    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut base_extra = Vec::new();
    if !syz.paths.is_empty() {
        base_extra.push(("SyzygyPath".to_owned(), syz.paths.join(sep)));
        base_extra.push(("SyzygyProbeLimit".to_owned(), syz.probe_limit.to_string()));
        base_extra.push((
            "Syzygy50MoveRule".to_owned(),
            if syz.fifty_move_rule { "true" } else { "false" }.to_owned(),
        ));
    }

    let mut entries = Vec::with_capacity(selected.len());
    for eng in selected {
        let mut extra = base_extra.clone();
        if eng.limit_strength {
            extra.push(("UCI_LimitStrength".to_owned(), "true".to_owned()));
            if let Some(elo) = eng.uci_elo {
                extra.push(("UCI_Elo".to_owned(), elo.to_string()));
            }
        }
        if let Some(skill) = eng.skill_level {
            extra.push(("Skill Level".to_owned(), skill.to_string()));
        }

        match run_uci_probe(
            &eng.executable_path,
            &req.fen,
            req.history.as_ref(),
            req.depth,
            req.time_ms,
            req.multi_pv,
            eng.threads,
            eng.hash_mb,
            &extra,
        ) {
            Ok(out) => {
                let top_score = out.lines.first().map(|l| l.score);
                let top_wdl = out.lines.first().and_then(|l| l.wdl);
                entries.push(EngineComparisonEntry {
                    engine_id: eng.id,
                    engine_label: eng.name,
                    engine_uci_name: out.engine_name,
                    resource_profile: eng.resource_profile,
                    best_move: out.best_move,
                    depth: out.depth,
                    nodes: out.nodes,
                    nps: out.nps,
                    tb_hits: out.tb_hits,
                    elapsed_ms: out.elapsed_ms,
                    score: top_score,
                    wdl: top_wdl,
                    lines: out.lines,
                    error: None,
                });
            }
            Err(err) => {
                entries.push(EngineComparisonEntry {
                    engine_id: eng.id,
                    engine_label: eng.name,
                    engine_uci_name: String::new(),
                    resource_profile: eng.resource_profile,
                    best_move: None,
                    depth: 0,
                    nodes: None,
                    nps: None,
                    tb_hits: None,
                    elapsed_ms: 0,
                    score: None,
                    wdl: None,
                    lines: Vec::new(),
                    error: Some(err),
                });
            }
        }
    }

    let best_moves: Vec<&str> = entries
        .iter()
        .filter_map(|e| e.best_move.as_deref())
        .collect();
    let consensus_best_move =
        if !best_moves.is_empty() && best_moves.iter().all(|&m| m == best_moves[0]) {
            Some(best_moves[0].to_owned())
        } else {
            None
        };

    let cp_scores: Vec<i32> = entries
        .iter()
        .filter_map(|e| match e.score {
            Some(Score::Cp(cp)) => Some(cp),
            _ => None,
        })
        .collect();
    let max_cp_spread = if cp_scores.len() >= 2 {
        let min = cp_scores.iter().copied().min().unwrap_or(0);
        let max = cp_scores.iter().copied().max().unwrap_or(0);
        Some(max - min)
    } else {
        None
    };

    let summary = if entries.iter().all(|e| e.error.is_some()) {
        "Nenhuma engine conseguiu completar a comparação desta posição.".to_owned()
    } else if let Some(ref mv) = consensus_best_move {
        format!(
            "Consenso entre as engines para o lance {mv} (diferença máxima de avaliação: {} cp).",
            max_cp_spread
                .map(|s| s.to_string())
                .unwrap_or_else(|| "—".into())
        )
    } else {
        format!(
            "As engines divergiram na escolha principal (dispersão de avaliação: {} cp) — posição crítica recomendada para estudo manual.",
            max_cp_spread
                .map(|s| s.to_string())
                .unwrap_or_else(|| "—".into())
        )
    };

    Ok(EngineComparisonReport {
        fen: req.fen,
        entries,
        consensus_best_move,
        max_cp_spread,
        summary,
        study_only_notice:
            "Comparação multi-engine destinada exclusivamente ao estudo offline e preparação prévia."
                .into(),
    })
}

/// Joga um lance de prática (sparring) a partir de uma posição de estudo usando força ajustável
/// (`UCI_LimitStrength`, `UCI_Elo` e/ou `Skill Level`).
pub fn play_sparring_move(
    db_path: &Path,
    req: SparringMoveRequest,
) -> AppResult<SparringMoveResponse> {
    let mut board = validate_fen(&req.fen)?;
    let (exec_path, threads, hash_mb, default_elo, default_skill) = if let Some(id) = req.engine_id
    {
        let eng = list_configured_engines(db_path)?
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| "Engine selecionada não encontrada.".to_owned())?;
        (
            eng.executable_path,
            eng.threads,
            eng.hash_mb,
            eng.uci_elo,
            eng.skill_level,
        )
    } else {
        let path = resolve_primary_engine_path(db_path)?
            .ok_or_else(|| "Nenhuma engine UCI configurada para prática.".to_owned())?;
        (path, 1, 32, Some(1600), Some(8))
    };

    let applied_elo = if req.limit_strength {
        Some(
            req.uci_elo
                .or(default_elo)
                .unwrap_or(1600)
                .clamp(1000, 3200),
        )
    } else {
        None
    };
    let applied_skill = req.skill_level.or(default_skill).map(|s| s.min(20));

    let mut extra = Vec::new();
    if req.limit_strength {
        extra.push(("UCI_LimitStrength".to_owned(), "true".to_owned()));
        if let Some(elo) = applied_elo {
            extra.push(("UCI_Elo".to_owned(), elo.to_string()));
        }
    } else {
        extra.push(("UCI_LimitStrength".to_owned(), "false".to_owned()));
    }
    if let Some(skill) = applied_skill {
        extra.push(("Skill Level".to_owned(), skill.to_string()));
    }

    let out = run_uci_probe(
        &exec_path,
        &req.fen,
        req.history.as_ref(),
        14,
        req.time_ms.clamp(200, 10_000),
        1,
        threads,
        hash_mb,
        &extra,
    )?;

    let move_uci = out
        .best_move
        .ok_or_else(|| "A engine não retornou nenhum lance legal nesta posição.".to_owned())?;
    let mv = parse_uci_move(&board, &move_uci)
        .map_err(|_| format!("Lance UCI inválido retornado pela engine: {move_uci}"))?;
    if !board.is_legal(mv) {
        return Err(format!("Lance ilegal retornado pela engine: {move_uci}"));
    }
    board.play_unchecked(mv);

    Ok(SparringMoveResponse {
        engine_name: out.engine_name,
        move_uci,
        next_fen: board.to_string(),
        applied_elo,
        applied_skill_level: applied_skill,
        elapsed_ms: out.elapsed_ms,
        eval_score: out.lines.first().map(|l| l.score),
        study_only_notice:
            "Prática posicional offline com força ajustável — uso exclusivo para treino e estudo."
                .into(),
    })
}
