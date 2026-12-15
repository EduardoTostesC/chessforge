use std::{
    collections::VecDeque,
    env,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use chessforge::{
    analysis::{
        analyze_game_with_engine, cache, metrics, pgn_export, pgn_parser, AnalysisQueueState,
        EnqueueAnalysisRequest, GameAnalysisJob,
    },
    catalog::{self, GameInput},
    engine::{
        AnalysisStreamEvent, BackendLaunchConfig, EngineBackend, EngineSession, EngineSlot,
        Options, PositionHistory, Score, SearchPriority, SearchRequest, SessionReadError,
    },
    persistence::{self, Settings, Theme},
    AppResult,
};

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

// ============================================================================
// Backend determinístico configurável para cenários de stress, crash e timeout
// ============================================================================

struct FaultMode {
    crash_times: AtomicU64,
    hang_once: AtomicBool,
    search_delay_ms: AtomicU64,
}

struct ConfigurableBackend {
    starts: Arc<AtomicU64>,
    fault: Arc<FaultMode>,
    commands: Arc<Mutex<Vec<String>>>,
}

impl ConfigurableBackend {
    fn new(crash_times: u64, hang_once: bool, search_delay_ms: u64) -> Self {
        Self {
            starts: Arc::new(AtomicU64::new(0)),
            fault: Arc::new(FaultMode {
                crash_times: AtomicU64::new(crash_times),
                hang_once: AtomicBool::new(hang_once),
                search_delay_ms: AtomicU64::new(search_delay_ms),
            }),
            commands: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

struct ConfigurableSession {
    out: VecDeque<String>,
    alive: bool,
    fault: Arc<FaultMode>,
    commands: Arc<Mutex<Vec<String>>>,
    searching: bool,
    ready_at: Option<Instant>,
    hanging: bool,
    last_position_cmd: String,
    multi_pv: u8,
}

impl EngineBackend for ConfigurableBackend {
    fn name(&self) -> &'static str {
        "test-configurable-uci"
    }

    fn validate_target(&self, _executable: &str) -> AppResult<()> {
        Ok(())
    }

    fn start(&self, _config: &BackendLaunchConfig) -> AppResult<Box<dyn EngineSession>> {
        self.starts.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(ConfigurableSession {
            out: VecDeque::new(),
            alive: true,
            fault: Arc::clone(&self.fault),
            commands: Arc::clone(&self.commands),
            searching: false,
            ready_at: None,
            hanging: false,
            last_position_cmd: String::new(),
            multi_pv: 1,
        }))
    }
}

impl EngineSession for ConfigurableSession {
    fn send_line(&mut self, command: &str) -> AppResult<()> {
        self.commands.lock().unwrap().push(command.to_owned());
        if !self.alive {
            return Err("sessão encerrada".into());
        }
        if command == "uci" {
            self.out.push_back("id name MockStockfish 19".into());
            self.out
                .push_back("option name Threads type spin default 1 min 1 max 16".into());
            self.out
                .push_back("option name Hash type spin default 16 min 1 max 1024".into());
            self.out
                .push_back("option name MultiPV type spin default 1 min 1 max 5".into());
            self.out
                .push_back("option name UCI_ShowWDL type check default false".into());
            self.out
                .push_back("option name EvalFile type string default nn-mock19.nnue".into());
            self.out.push_back("uciok".into());
        } else if let Some(val) = command.strip_prefix("setoption name MultiPV value ") {
            self.multi_pv = val.trim().parse().unwrap_or(1);
        } else if command == "isready" {
            self.out.push_back("readyok".into());
        } else if command.starts_with("position ") {
            self.last_position_cmd = command.to_owned();
        } else if command.starts_with("go ") {
            let crashes_left = self.fault.crash_times.load(Ordering::SeqCst);
            if crashes_left > 0
                && self
                    .fault
                    .crash_times
                    .compare_exchange(
                        crashes_left,
                        crashes_left - 1,
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    )
                    .is_ok()
            {
                self.alive = false;
                return Ok(());
            }
            if self.fault.hang_once.swap(false, Ordering::SeqCst) {
                self.hanging = true;
                self.searching = true;
                return Ok(());
            }
            self.searching = true;
            let delay = self.fault.search_delay_ms.load(Ordering::SeqCst);
            self.ready_at = Some(Instant::now() + Duration::from_millis(delay));
            let score = synthetic_score_for(&self.last_position_cmd);
            self.out.push_back(format!(
                "info depth 8 seldepth 12 multipv 1 score cp {score} wdl 300 500 200 nodes 2000 nps 400000 pv e2e4 e7e5"
            ));
        } else if command == "stop" {
            if self.searching && !self.hanging {
                self.searching = false;
                self.ready_at = None;
                self.out.push_back("bestmove e2e4".into());
            }
        } else if command == "quit" {
            self.alive = false;
        }
        Ok(())
    }

    fn recv_line(&mut self, timeout: Duration) -> Result<String, SessionReadError> {
        if let Some(line) = self.out.pop_front() {
            return Ok(line);
        }
        if !self.alive {
            return Err(SessionReadError::Disconnected);
        }
        if self.searching && !self.hanging {
            if let Some(ready_at) = self.ready_at {
                if Instant::now() >= ready_at {
                    self.searching = false;
                    self.ready_at = None;
                    let score = synthetic_score_for(&self.last_position_cmd);
                    for rank in 1..=self.multi_pv {
                        let rank_score = score - i32::from(rank - 1) * 18;
                        let first_move = match rank {
                            1 => "e2e4",
                            2 => "d2d4",
                            _ => "g1f3",
                        };
                        self.out.push_back(format!(
                            "info depth 14 seldepth 20 multipv {rank} score cp {rank_score} wdl 310 490 200 nodes 12500 nps 625000 pv {first_move} e7e5"
                        ));
                    }
                    self.out.push_back("bestmove e2e4".into());
                    return Ok(self.out.pop_front().unwrap());
                }
            }
        }
        thread::sleep(timeout.min(Duration::from_millis(5)));
        Err(SessionReadError::Timeout)
    }

    fn try_drain(&mut self) {
        self.out.clear();
    }

    fn is_alive(&mut self) -> bool {
        self.alive
    }

    fn pid(&self) -> Option<u32> {
        Some(4242)
    }

    fn terminate(&mut self) {
        self.alive = false;
    }
}

fn synthetic_score_for(position_cmd: &str) -> i32 {
    if position_cmd.contains("f7f6") {
        // Simula erro grave das pretas (brancas ficam com +360 cp).
        360
    } else if position_cmd.contains("e2e4 e7e5") {
        25
    } else if position_cmd.contains("e2e4") {
        -22
    } else {
        30
    }
}

fn make_game_input(white: &str, black: &str, played_on: &str, pgn: &str) -> GameInput {
    let parsed = pgn_parser::parse_pgn_mainline(pgn).unwrap();
    serde_json::from_value(serde_json::json!({
        "pgn": pgn,
        "initialFen": parsed.root_fen,
        "moves": parsed.uci_moves,
        "white": white,
        "black": black,
        "event": "Torneio Teste",
        "site": "Local",
        "playedOn": played_on,
        "round": "1",
        "result": "*",
        "eco": "C20",
        "whiteElo": 1950,
        "blackElo": 1920,
        "timeControl": "600+5"
    }))
    .unwrap()
}

// ============================================================================
// TESTE 1: Troca rápida de posições, cancelamento e ausência de respostas obsoletas
// ============================================================================

#[test]
fn rapid_position_switching_and_cancellation_never_leaks_stale_results() {
    let backend = Arc::new(ConfigurableBackend::new(0, false, 180));
    let slot = EngineSlot::with_backend(backend.clone());
    let opts = Options {
        depth: 14,
        time_ms: 1500,
        nodes: None,
        multi_pv: 2,
        threads: 1,
        hash_mb: 32,
    };

    let positions = [
        (START_FEN, None),
        (
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            Some(PositionHistory {
                root_fen: START_FEN.into(),
                moves: vec!["e2e4".into()],
            }),
        ),
        (
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2",
            Some(PositionHistory {
                root_fen: START_FEN.into(),
                moves: vec!["e2e4".into(), "e7e5".into()],
            }),
        ),
    ];

    let mut handles = Vec::new();
    for (idx, (fen, history)) in positions.into_iter().enumerate() {
        let req_id = (idx as u64) + 1;
        let slot_clone = slot.clone();
        let fen_owned = fen.to_owned();
        let stream_ids = Arc::new(Mutex::new(Vec::<u64>::new()));
        let stream_ids_capture = Arc::clone(&stream_ids);
        handles.push((
            req_id,
            stream_ids,
            thread::spawn(move || {
                slot_clone.search(SearchRequest {
                    request_id: Some(req_id),
                    executable: "mock.exe".into(),
                    fen: fen_owned,
                    history,
                    options: opts,
                    priority: SearchPriority::Interactive,
                    new_game: false,
                    external_cancel: None,
                    on_event: Some(Box::new(move |ev| {
                        let id = match ev {
                            AnalysisStreamEvent::Started { request_id, .. }
                            | AnalysisStreamEvent::Progress { request_id, .. }
                            | AnalysisStreamEvent::Completed { request_id, .. }
                            | AnalysisStreamEvent::Cancelled { request_id }
                            | AnalysisStreamEvent::Error { request_id, .. } => request_id,
                        };
                        stream_ids_capture.lock().unwrap().push(id);
                    })),
                })
            }),
        ));
        thread::sleep(Duration::from_millis(25));
    }

    let mut final_result = None;
    for (req_id, stream_ids, handle) in handles {
        let res = handle.join().unwrap();
        // Cada canal só recebeu eventos do seu próprio request_id — zero vazamento obsoleto.
        let ids = stream_ids.lock().unwrap();
        assert!(ids.iter().all(|id| *id == req_id));
        if req_id == 3 {
            final_result = Some(res.expect("última posição deve concluir"));
        }
    }

    let analysis = final_result.unwrap();
    assert_eq!(analysis.request_id, 3);
    assert_eq!(analysis.lines[0].score, Score::Cp(25));
    assert_eq!(backend.starts.load(Ordering::SeqCst), 1);
    slot.shutdown();
}

// ============================================================================
// TESTE 2: Recuperação após crash e timeout sem deadlock ou processo órfão
// ============================================================================

#[test]
fn recovers_from_engine_crash_and_timeout_without_deadlock() {
    let backend = Arc::new(ConfigurableBackend::new(1, true, 15));
    let slot = EngineSlot::with_backend(backend.clone());
    let opts = Options {
        depth: 12,
        time_ms: 80, // prazo curto para testar timeout rápido
        nodes: None,
        multi_pv: 1,
        threads: 1,
        hash_mb: 32,
    };

    // 1ª tentativa dá crash no `go`, reinicia automaticamente, e na 2ª cai no `hang_once` -> timeout.
    let err = slot
        .search(SearchRequest {
            request_id: Some(1),
            executable: "mock.exe".into(),
            fen: START_FEN.into(),
            history: None,
            options: opts,
            priority: SearchPriority::Interactive,
            new_game: false,
            external_cancel: None,
            on_event: None,
        })
        .unwrap_err();
    assert!(err.contains("tempo limite"), "erro inesperado: {err}");

    // Próxima busca deve recuperar automaticamente iniciando nova sessão limpa.
    let ok = slot
        .search(SearchRequest {
            request_id: Some(2),
            executable: "mock.exe".into(),
            fen: START_FEN.into(),
            history: None,
            options: Options {
                time_ms: 1000,
                ..opts
            },
            priority: SearchPriority::Interactive,
            new_game: false,
            external_cancel: None,
            on_event: None,
        })
        .unwrap();
    assert_eq!(ok.request_id, 2);
    assert!(backend.starts.load(Ordering::SeqCst) >= 3);
    assert!(slot.status().restarts >= 2);
    slot.shutdown();
}

// ============================================================================
// TESTE 3: Isolamento de cache para repetição e regra dos 50 lances
// ============================================================================

#[test]
fn cache_isolates_repetition_and_fifty_move_rule_even_with_same_four_field_fen() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("cache.sqlite3");
    let backend = Arc::new(ConfigurableBackend::new(0, false, 5));
    let slot = EngineSlot::with_backend(backend);

    let pgn_normal = "1. Nf3 Nf6 *";
    let pgn_rep = "1. Nf3 Nf6 2. Ng1 Ng8 *";

    catalog::import(
        &db,
        vec![
            make_game_input("A", "B", "2026.11.01", pgn_normal),
            make_game_input("A", "B", "2026.11.02", pgn_rep),
        ],
    )
    .unwrap();

    let opts = Options {
        depth: 14,
        time_ms: 1000,
        nodes: None,
        multi_pv: 2,
        threads: 1,
        hash_mb: 32,
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let d1 = analyze_game_with_engine(
        &db,
        &slot,
        &GameAnalysisJob {
            executable: "mock.exe",
            game_id: 1,
            profile_name: "Rápido",
            options: opts,
            force_reprocess: false,
            priority: SearchPriority::Background,
        },
        &cancel,
        |_, _| {},
    )
    .unwrap();
    assert_eq!(d1.status, "completed");

    // Na partida 2, plies 0, 1 e 2 batem no cache; já a posição após `2... Ng8` volta ao
    // 4-field FEN inicial, mas com halfmove=4 e repetição no histórico -> NÃO pode reutilizar
    // a entrada de cache da posição inicial (halfmove=0).
    let d2 = analyze_game_with_engine(
        &db,
        &slot,
        &GameAnalysisJob {
            executable: "mock.exe",
            game_id: 2,
            profile_name: "Rápido",
            options: opts,
            force_reprocess: false,
            priority: SearchPriority::Background,
        },
        &cancel,
        |_, _| {},
    )
    .unwrap();
    assert_eq!(d2.status, "completed");
    assert_eq!(
        d2.cache_hits, 3,
        "exatamente plies 0, 1 e 2 devem vir do cache"
    );

    let stats = cache::cache_stats(&db).unwrap();
    assert_eq!(
        stats.entries, 5,
        "3 posições da partida 1 + 2 posições novas (após Ng1 e Ng8 com repetição/halfmove 4)"
    );
    slot.shutdown();
}

// ============================================================================
// TESTE 4: Fila persistente, priorização de recentes, pausa/retomada, reinício,
// salto de já concluídas, reprocessamento e exportação de PGN anotado
// ============================================================================

#[test]
fn persistent_queue_prioritizes_recent_survives_restart_skips_completed_and_exports_annotated_pgn()
{
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("queue.sqlite3");

    let pgn_old = r#"[Event "Antiga"]
[Date "2024.01.10"]
[TimeControl "600+5"]
[Result "*"]

1. e4 {[%clk 0:09:58]} e5 {[%clk 0:09:56]} 2. Nf3 {[%clk 0:09:48]} f6 {[%clk 0:09:30]} *"#;

    let pgn_recent = r#"[Event "Recente"]
[Date "2026.11.29"]
[TimeControl "600+5"]
[Result "*"]

1. e4 {[%clk 0:09:59]} e5 {[%clk 0:09:54]} 2. Nf3 {[%clk 0:09:50]} Nc6 {[%clk 0:09:42]} *"#;

    catalog::import(
        &db,
        vec![
            make_game_input("OldW", "OldB", "2024.01.10", pgn_old),
            make_game_input("NewW", "NewB", "2026.11.29", pgn_recent),
        ],
    )
    .unwrap();

    persistence::save_settings(
        &db,
        &Settings {
            engine_path: Some("mock.exe".into()),
            theme: Theme::Dark,
            sync_on_startup: false,
            analysis_threads: 2,
            analysis_hash_mb: 64,
            background_analysis_threads: 1,
            ..Settings::default()
        },
    )
    .unwrap();

    let opts = Options {
        depth: 14,
        time_ms: 1000,
        nodes: None,
        multi_pv: 2,
        threads: 1,
        hash_mb: 32,
    };

    // Enfileira todas as não avaliadas e pausa imediatamente para verificar ordem de prioridade.
    let backend = Arc::new(ConfigurableBackend::new(0, false, 10));
    let slot = EngineSlot::with_backend(backend.clone());
    let queue = AnalysisQueueState::new(slot.clone());
    queue.pause(&db).unwrap();
    let added = queue.enqueue_unanalyzed(&db, "Rápido", opts, 50).unwrap();
    assert_eq!(added, 2);

    let snap_paused = queue.snapshot(&db).unwrap();
    assert!(snap_paused.paused);
    assert_eq!(snap_paused.jobs.len(), 2);
    // Partida mais recente (2026.11.29 -> game_id 2) deve ter maior priority_score.
    assert_eq!(snap_paused.jobs[0].game_id, 2);
    assert_eq!(snap_paused.jobs[1].game_id, 1);

    // Simula reinício do app (shutdown + nova instância AnalysisQueueState apontando para o mesmo SQLite).
    queue.shutdown();
    slot.shutdown();

    let backend2 = Arc::new(ConfigurableBackend::new(0, false, 10));
    let slot2 = EngineSlot::with_backend(backend2);
    let queue2 = AnalysisQueueState::new(slot2.clone());
    queue2.resume(&db).unwrap();

    // Aguarda conclusão da fila persistida.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let snap = queue2.snapshot(&db).unwrap();
        if snap.jobs.iter().all(|j| j.status == "completed") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "fila não concluiu a tempo: {:?}",
            snap.jobs
        );
        thread::sleep(Duration::from_millis(30));
    }

    // Não deve repetir análises já concluídas ao chamar enqueue_unanalyzed novamente.
    let added_again = queue2.enqueue_unanalyzed(&db, "Rápido", opts, 50).unwrap();
    assert_eq!(added_again, 0);

    // Verifica que a partida 1 (com erro f6) foi salva com precisão, ACPL, relógios e blunder.
    let detail = cache::load_game_analysis(&db, 1).unwrap().unwrap();
    assert_eq!(detail.status, "completed");
    assert_eq!(detail.summary.coverage_pct, 100.0);
    assert_eq!(detail.algo_version, metrics::ANALYSIS_ALGO_VERSION);
    assert_eq!(detail.moves.len(), 4);
    assert_eq!(
        detail.moves[3].classification,
        metrics::MoveClassification::Blunder
    );
    assert_eq!(detail.moves[0].clock_sec, Some(598.0));
    assert!(detail.moves[2].time_spent_sec.is_some());

    // Exporta PGN anotado e confirma que o PGN original no catálogo permanece intacto!
    let annotated = pgn_export::export_annotated_pgn(&detail);
    assert!(annotated.contains("[Annotator \"ChessForge"));
    assert!(annotated.contains("[%eval "));
    assert!(annotated.contains("[%clk "));
    assert!(annotated.contains("$4")); // Blunder NAG em f6

    let stored_original = catalog::game_pgn(&db, 1).unwrap();
    assert_eq!(stored_original, pgn_old);

    // Reprocessamento forçado com outro perfil deve enfileirar mesmo já concluída.
    let re_added = queue2
        .enqueue(
            &db,
            EnqueueAnalysisRequest {
                game_ids: vec![1],
                profile_name: "Padrão".into(),
                options: opts,
                force_reprocess: true,
                prioritize: true,
            },
        )
        .unwrap();
    assert_eq!(re_added, 1);

    queue2.shutdown();
    slot2.shutdown();
}

// ============================================================================
// TESTE 5 (REAL STOCKFISH + BENCHMARK): executa com `CHESSFORGE_TEST_STOCKFISH`
// ============================================================================

#[test]
#[ignore = "requer CHESSFORGE_TEST_STOCKFISH apontando para o executável oficial do Stockfish"]
fn real_stockfish_persistent_session_full_game_and_batch_benchmark() {
    let executable = env::var("CHESSFORGE_TEST_STOCKFISH")
        .expect("defina CHESSFORGE_TEST_STOCKFISH com o caminho do stockfish.exe");
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("bench.sqlite3");

    let game_a = r#"[Event "Benchmark Individual"]
[Site "Local"]
[Date "2026.11.29"]
[White "JogadorA"]
[Black "JogadorB"]
[Result "1-0"]
[TimeControl "600+0"]

1. e4 {[%clk 0:09:58]} e5 {[%clk 0:09:57]} 2. Nf3 {[%clk 0:09:52]} Nc6 {[%clk 0:09:50]} 3. Bb5 {[%clk 0:09:44]} a6 {[%clk 0:09:41]} 4. Ba4 {[%clk 0:09:38]} Nf6 {[%clk 0:09:35]} 5. O-O {[%clk 0:09:30]} Be7 {[%clk 0:09:26]} 6. Re1 {[%clk 0:09:20]} b5 {[%clk 0:09:15]} 7. Bb3 {[%clk 0:09:10]} d6 {[%clk 0:09:04]} 8. c3 {[%clk 0:08:58]} O-O {[%clk 0:08:52]} 1-0"#;

    let game_b = r#"[Event "Benchmark Lote 2"]
[Date "2026.11.28"]
[White "JogadorA"]
[Black "JogadorC"]
[Result "1-0"]
[TimeControl "300+3"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Nxe4 6. d4 b5 7. Bb3 d5 8. dxe5 Be6 1-0"#;

    let game_c = r#"[Event "Benchmark Lote 3"]
[Date "2026.11.27"]
[White "JogadorD"]
[Black "JogadorA"]
[Result "0-1"]
[TimeControl "600+5"]

1. d4 Nf6 2. c4 e6 3. Nc3 Bb4 4. e3 O-O 5. Bd3 d5 6. Nf3 c5 7. O-O Nc6 8. a3 Bxc3 0-1"#;

    catalog::import(
        &db,
        vec![
            make_game_input("JogadorA", "JogadorB", "2026.11.29", game_a),
            make_game_input("JogadorA", "JogadorC", "2026.11.28", game_b),
            make_game_input("JogadorD", "JogadorA", "2026.11.27", game_c),
        ],
    )
    .unwrap();

    let slot = EngineSlot::default();
    let opts = Options {
        depth: 12,
        time_ms: 2000,
        nodes: None,
        multi_pv: 2,
        threads: 2,
        hash_mb: 64,
    };
    let cancel = Arc::new(AtomicBool::new(false));

    // Benchmark 1: Análise individual (cold cache)
    let t_single = Instant::now();
    let single = analyze_game_with_engine(
        &db,
        &slot,
        &GameAnalysisJob {
            executable: &executable,
            game_id: 1,
            profile_name: "Rápido",
            options: opts,
            force_reprocess: false,
            priority: SearchPriority::Interactive,
        },
        &cancel,
        |_, _| {},
    )
    .unwrap();
    let single_ms = t_single.elapsed().as_millis();
    let pid_after_first = slot.status().pid;

    assert_eq!(single.status, "completed");
    assert_eq!(single.summary.coverage_pct, 100.0);
    assert!(single.summary.white_accuracy.is_some());
    assert!(single.summary.black_accuracy.is_some());
    assert!(single.nnue_network.is_some());

    // Benchmark 2: Lote de 3 partidas (reaproveitando processo persistente + cache de abertura compartilhada!)
    let t_batch = Instant::now();
    let b2 = analyze_game_with_engine(
        &db,
        &slot,
        &GameAnalysisJob {
            executable: &executable,
            game_id: 2,
            profile_name: "Rápido",
            options: opts,
            force_reprocess: false,
            priority: SearchPriority::Background,
        },
        &cancel,
        |_, _| {},
    )
    .unwrap();
    let b3 = analyze_game_with_engine(
        &db,
        &slot,
        &GameAnalysisJob {
            executable: &executable,
            game_id: 3,
            profile_name: "Rápido",
            options: opts,
            force_reprocess: false,
            priority: SearchPriority::Background,
        },
        &cancel,
        |_, _| {},
    )
    .unwrap();
    let batch_extra_ms = t_batch.elapsed().as_millis();
    let status_end = slot.status();
    let stats = cache::cache_stats(&db).unwrap();

    // Confirma reutilização do mesmo processo Stockfish sem reinícios.
    assert_eq!(status_end.pid, pid_after_first);
    assert_eq!(status_end.restarts, 0);
    assert!(
        b2.cache_hits >= 10,
        "game_b compartilha 10 posições iniciais da Ruy Lopez com game_a"
    );

    println!("=== CHESSFORGE REAL STOCKFISH BENCHMARK ===");
    println!("engine: {}", single.engine_name);
    println!("nnue: {}", single.nnue_network.as_deref().unwrap_or("n/a"));
    println!(
        "options: depth={}, time_ms={}, multi_pv={}, threads={}, hash_mb={}",
        opts.depth, opts.time_ms, opts.multi_pv, opts.threads, opts.hash_mb
    );
    println!(
        "single_game_cold: plies={}, elapsed_ms={}, nodes={}, white_acc={:?}, black_acc={:?}, white_acpl={:?}, black_acpl={:?}",
        single.summary.total_plies,
        single_ms,
        single.total_nodes,
        single.summary.white_accuracy,
        single.summary.black_accuracy,
        single.summary.white_acpl,
        single.summary.black_acpl
    );
    println!(
        "batch_2_more_games: total_plies={}, elapsed_ms={}, b2_cache_hits={}, b3_cache_hits={}, b2_nodes={}, b3_nodes={}",
        b2.summary.total_plies + b3.summary.total_plies,
        batch_extra_ms,
        b2.cache_hits,
        b3.cache_hits,
        b2.total_nodes,
        b3.total_nodes
    );
    println!(
        "session_persistence: pid={:?}, searches_completed={}, restarts={}, cache_entries={}, cache_hits={}",
        status_end.pid, status_end.searches_completed, status_end.restarts, stats.entries, stats.total_hits
    );

    slot.shutdown();
}

/// Regressão obrigatória da Etapa 18.1 com Stockfish 19 REAL:
/// prova que posições alternativas (variantes) geram avaliações reais distintas,
/// com sinal coerente para Brancas e Pretas, detecção exata de mate forçado e
/// sensibilidade real ao histórico de lances (`PositionHistory`).
#[test]
#[ignore = "Requer Stockfish 19 oficial local (CHESSFORGE_TEST_STOCKFISH ou bundled-stockfish)"]
fn real_stockfish_variant_exploration_sign_coherence_and_history_regression() {
    let executable = std::env::var("CHESSFORGE_TEST_STOCKFISH")
        .ok()
        .filter(|p| std::path::Path::new(p).exists())
        .or_else(|| {
            let bundled = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("bundled-stockfish")
                .join("stockfish-windows-x86-64.exe");
            bundled
                .exists()
                .then(|| bundled.to_string_lossy().into_owned())
        })
        .expect("Defina CHESSFORGE_TEST_STOCKFISH ou prepare src-tauri/bundled-stockfish/stockfish-windows-x86-64.exe");

    let slot = EngineSlot::default();
    let opts = Options {
        depth: 12,
        time_ms: 1500,
        nodes: None,
        multi_pv: 2,
        threads: 2,
        hash_mb: 32,
    };
    let root_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    // Helper: converte Score UCI (perspectiva do lado a jogar) para centipeões na perspectiva das Brancas.
    let to_white_score = |line: &chessforge::engine::Line, white_to_move: bool| -> Score {
        if white_to_move {
            line.score
        } else {
            match line.score {
                Score::Cp(v) => Score::Cp(-v),
                Score::Mate(m) => Score::Mate(-m),
            }
        }
    };

    // 1) Variante equilibrada: 1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 (Brancas jogam)
    let balanced = slot
        .search(chessforge::engine::SearchRequest {
            request_id: Some(901),
            executable: executable.clone(),
            fen: "r1bqkbnr/1ppp1ppp/p1n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 0 4".into(),
            history: Some(chessforge::engine::PositionHistory {
                root_fen: root_fen.into(),
                moves: vec!["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
            }),
            options: opts,
            priority: SearchPriority::Interactive,
            new_game: false,
            external_cancel: None,
            on_event: None,
        })
        .unwrap();
    let balanced_white = to_white_score(&balanced.lines[0], true);
    match balanced_white {
        Score::Cp(cp) => assert!(
            cp.abs() < 150,
            "Posição Ruy Lopez equilibrada deve ficar próxima de 0 cp, obtido {cp}"
        ),
        other => panic!("Esperado Cp equilibrado, obtido {other:?}"),
    }

    // 2) Variante com erro grave das Pretas: 1. e4 e5 2. Nf3 f6 3. Nxe5 fxe5 4. Qh5+ (Pretas jogam, Brancas ganhas!)
    let white_winning = slot
        .search(chessforge::engine::SearchRequest {
            request_id: Some(902),
            executable: executable.clone(),
            fen: "rnbqkbnr/pppp2pp/8/4p2Q/4P3/8/PPPP1PPP/RNB1KB1R b KQkq - 1 4".into(),
            history: Some(chessforge::engine::PositionHistory {
                root_fen: root_fen.into(),
                moves: vec!["e2e4", "e7e5", "g1f3", "f7f6", "f3e5", "f6e5", "d1h5"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
            }),
            options: opts,
            priority: SearchPriority::Interactive,
            new_game: false,
            external_cancel: None,
            on_event: None,
        })
        .unwrap();
    let white_winning_score = to_white_score(&white_winning.lines[0], false);
    match white_winning_score {
        Score::Cp(cp) => assert!(
            cp > 250,
            "Após 4. Qh5+ na Defesa Damiano, Brancas devem ter vantagem decisiva (> +250 cp), obtido {cp}"
        ),
        Score::Mate(m) => assert!(m > 0, "Mate deve favorecer as Brancas, obtido {m}"),
    }

    // 3) Variante com erro grave das Brancas levando mate em 1: 1. f3 e5 2. g4 (Pretas jogam Qh4#!)
    let black_mate = slot
        .search(chessforge::engine::SearchRequest {
            request_id: Some(903),
            executable: executable.clone(),
            fen: "rnbqkbnr/pppp1ppp/8/4p3/6P1/5P2/PPPPP2P/RNBQKBNR b KQkq g3 0 2".into(),
            history: Some(chessforge::engine::PositionHistory {
                root_fen: root_fen.into(),
                moves: vec!["f2f3", "e7e5", "g2g4"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
            }),
            options: opts,
            priority: SearchPriority::Interactive,
            new_game: false,
            external_cancel: None,
            on_event: None,
        })
        .unwrap();
    let black_mate_white = to_white_score(&black_mate.lines[0], false);
    assert_eq!(
        black_mate_white,
        Score::Mate(-1),
        "Após 1. f3 e5 2. g4, Stockfish 19 deve encontrar mate em 1 das Pretas (Score::Mate(-1) na perspectiva das Brancas)"
    );
    assert_eq!(black_mate.best_move.as_deref(), Some("d8h4"));

    // 4) Posição terminal (xeque-mate já aplicado): 1. f3 e5 2. g4 Qh4#
    let terminal_mate = slot
        .search(chessforge::engine::SearchRequest {
            request_id: Some(904),
            executable: executable.clone(),
            fen: "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3".into(),
            history: None,
            options: opts,
            priority: SearchPriority::Interactive,
            new_game: false,
            external_cancel: None,
            on_event: None,
        })
        .unwrap();
    assert_eq!(terminal_mate.lines[0].score, Score::Mate(0));
    assert!(terminal_mate.best_move.is_none());

    println!("=== REAL STOCKFISH 19 VARIANT REGRESSION PASSED ===");
    println!("balanced_ruy_lopez_white={balanced_white:?}");
    println!("damiano_white_winning_white={white_winning_score:?}");
    println!(
        "fools_mate_in_1_white={black_mate_white:?} best={:?}",
        black_mate.best_move
    );

    slot.shutdown();
}
