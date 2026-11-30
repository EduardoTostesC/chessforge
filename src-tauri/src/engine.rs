use cozy_chess::{util::parse_uci_move, Board};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
        Arc, Condvar, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};

use crate::AppResult;

const MAX_UCI_LINE_BYTES: usize = 16 * 1024;
const MAX_HISTORY_MOVES: usize = 2048;
const MAX_UCI_OPTIONS: usize = 128;
const MAX_TRACKED_DEPTHS: usize = 128;

#[cfg(windows)]
mod win_job {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    type Handle = *mut c_void;
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: u32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    struct JobObjectBasicLimitInformation {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct JobObjectExtendedLimitInformation {
        basic_limit_information: JobObjectBasicLimitInformation,
        io_info: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(attributes: *mut c_void, name: *const u16) -> Handle;
        fn SetInformationJobObject(
            job: Handle,
            info_class: u32,
            info: *const c_void,
            info_len: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }

    pub(super) struct JobGuard(Handle);

    // O handle do Job Object do Windows é seguro para transferência entre threads.
    unsafe impl Send for JobGuard {}

    impl JobGuard {
        /// Associa o processo filho a um Job Object com `KILL_ON_JOB_CLOSE` para impedir
        /// processos órfãos do Stockfish caso o aplicativo encerre abruptamente.
        pub(super) fn attach(child: &Child) -> Option<Self> {
            unsafe {
                let job = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
                if job.is_null() {
                    return None;
                }
                let mut info = JobObjectExtendedLimitInformation::default();
                info.basic_limit_information.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let configured = SetInformationJobObject(
                    job,
                    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
                    (&raw const info).cast::<c_void>(),
                    std::mem::size_of::<JobObjectExtendedLimitInformation>() as u32,
                );
                if configured == 0 {
                    CloseHandle(job);
                    return None;
                }
                let assigned = AssignProcessToJobObject(job, child.as_raw_handle().cast());
                if assigned == 0 {
                    CloseHandle(job);
                    return None;
                }
                Some(Self(job))
            }
        }
    }

    impl Drop for JobGuard {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

#[derive(Default, Clone)]
pub struct EngineSlot(Arc<(Mutex<Option<Arc<AtomicBool>>>, Condvar)>);

pub struct Lease {
    slot: EngineSlot,
    cancelled: Arc<AtomicBool>,
}

impl EngineSlot {
    pub fn reserve(&self) -> AppResult<Lease> {
        let mut running = lock_or_recover(&self.0 .0);
        if running.is_some() {
            return Err("Já existe uma análise em andamento.".into());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        *running = Some(cancelled.clone());
        Ok(Lease {
            slot: self.clone(),
            cancelled,
        })
    }

    pub fn cancel(&self) {
        if let Some(flag) = lock_or_recover(&self.0 .0).as_ref() {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn shutdown(&self) {
        self.cancel();
        let (running, finished) = &*self.0;
        let guard = lock_or_recover(running);
        let _ = finished.wait_timeout_while(guard, Duration::from_secs(2), |lease| lease.is_some());
    }
}

impl Lease {
    pub fn cancel_flag(&self) -> &AtomicBool {
        &self.cancelled
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let (running, finished) = &*self.slot.0;
        *lock_or_recover(running) = None;
        finished.notify_all();
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    depth: u8,
    time_ms: u32,
    multi_pv: u8,
    threads: u8,
    hash_mb: u16,
}

impl Options {
    fn validate(self) -> AppResult<()> {
        if !(1..=30).contains(&self.depth)
            || !(100..=30_000).contains(&self.time_ms)
            || !(1..=5).contains(&self.multi_pv)
            || !(1..=8).contains(&self.threads)
            || !(16..=256).contains(&self.hash_mb)
        {
            return Err("Parâmetros da engine fora dos limites da versão inicial.".into());
        }
        Ok(())
    }

    fn effective_threads(self) -> u8 {
        let available = thread::available_parallelism()
            .map(|count| count.get().min(8) as u8)
            .unwrap_or(1);
        self.threads.min(available).max(1)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionHistory {
    pub root_fen: String,
    pub moves: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    engine: String,
    best_move: Option<String>,
    lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    rank: u8,
    depth: u32,
    score: Score,
    bound: Option<Bound>,
    pv: Vec<String>,
    nodes: Option<u64>,
    nps: Option<u64>,
    wdl: Option<[u16; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
enum Score {
    Cp(i32),
    Mate(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Bound {
    Upper,
    Lower,
}

#[derive(Default)]
struct MultiPvTracker {
    by_depth: BTreeMap<u32, BTreeMap<u8, Line>>,
}

impl MultiPvTracker {
    fn record(&mut self, info: Line) {
        if !self.by_depth.contains_key(&info.depth) && self.by_depth.len() >= MAX_TRACKED_DEPTHS {
            if let Some(oldest) = self.by_depth.keys().next().copied() {
                if info.depth <= oldest {
                    return;
                }
                self.by_depth.remove(&oldest);
            }
        }
        let depth_lines = self.by_depth.entry(info.depth).or_default();
        if let Some(existing) = depth_lines.get(&info.rank) {
            // Não substitui uma avaliação exata por uma janela parcial (lower/upperbound) na mesma profundidade.
            if existing.bound.is_none() && info.bound.is_some() {
                return;
            }
        }
        depth_lines.insert(info.rank, info);
    }

    fn finalize(self, best_move: Option<&str>) -> Vec<Line> {
        let max_ranks = self.by_depth.values().map(BTreeMap::len).max().unwrap_or(0);
        if max_ranks == 0 {
            return Vec::new();
        }

        let top_depth = self.by_depth.iter().next_back().map(|(depth, _)| *depth);
        let best_complete = self
            .by_depth
            .iter()
            .rev()
            .find(|(_, lines)| lines.len() == max_ranks)
            .map(|(depth, _)| *depth);

        let chosen_depth = match (top_depth, best_complete) {
            (Some(top), Some(complete)) if top != complete => {
                let complete_matches_best = best_move.is_none_or(|best| {
                    self.by_depth
                        .get(&complete)
                        .and_then(|lines| lines.get(&1))
                        .and_then(|line| line.pv.first())
                        .is_some_and(|first| first == best)
                });
                let top_matches_best = best_move.is_some_and(|best| {
                    self.by_depth
                        .get(&top)
                        .and_then(|lines| lines.get(&1))
                        .and_then(|line| line.pv.first())
                        .is_some_and(|first| first == best)
                });
                // Prefere a profundidade mais alta com todas as variantes quando o melhor lance coincide.
                if complete_matches_best || !top_matches_best {
                    complete
                } else {
                    top
                }
            }
            (Some(top), _) => top,
            (None, _) => return Vec::new(),
        };

        self.by_depth
            .into_iter()
            .find(|(depth, _)| *depth == chosen_depth)
            .map(|(_, lines)| lines.into_values().collect())
            .unwrap_or_default()
    }
}

pub fn check_executable(executable: &str) -> AppResult<()> {
    let path = Path::new(executable);
    let is_exe = path
        .extension()
        .and_then(|suffix| suffix.to_str())
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case("exe"));
    if !path.is_absolute() || !is_exe || !path.is_file() {
        return Err("Selecione um arquivo .exe local existente para a engine.".into());
    }
    Ok(())
}

pub(crate) fn validate_fen(fen: &str) -> AppResult<Board> {
    let fields: Vec<_> = fen.split(' ').collect();
    let valid_counter = |value: &str| {
        !value.is_empty()
            && value.bytes().all(|byte| byte.is_ascii_digit())
            && value.parse::<u32>().is_ok_and(|count| count <= 100_000)
    };

    if fen.len() > 128
        || !fen
            .bytes()
            .all(|byte| byte.is_ascii_graphic() || byte == b' ')
        || fields.len() != 6
        || !fields[2].bytes().all(|byte| b"KQkq-".contains(&byte))
        || !valid_counter(fields[4])
        || !valid_counter(fields[5])
        || fields[5].parse::<u32>().ok() == Some(0)
    {
        return Err("A posição FEN é inválida.".into());
    }
    // Valida a posição com um tabuleiro independente. Os contadores originais
    // são enviados ao Stockfish para preservar a regra dos cinquenta lances.
    let board_fen = format!("{} 0 1", fields[..4].join(" "));
    Board::from_fen(&board_fen, false)
        .map_err(|_| "A posição FEN não é válida no xadrez clássico.".into())
}

fn same_position(left: &Board, right: &Board) -> bool {
    let left_fen = left.to_string();
    let right_fen = right.to_string();
    left_fen.split(' ').take(4).eq(right_fen.split(' ').take(4))
}

fn build_position_command(fen: &str, history: Option<&PositionHistory>) -> AppResult<String> {
    let target_board = validate_fen(fen)?;
    let Some(history) = history.filter(|history| !history.moves.is_empty()) else {
        return Ok(format!("position fen {fen}"));
    };
    if history.moves.len() > MAX_HISTORY_MOVES {
        return Err("O histórico de lances excede o limite de análise.".into());
    }
    let mut board = validate_fen(&history.root_fen)?;
    for uci in &history.moves {
        if !matches!(uci.len(), 4 | 5) || !uci.is_ascii() {
            return Err("Lance inválido no histórico enviado à engine.".into());
        }
        let next =
            parse_uci_move(&board, uci).map_err(|_| "Lance inválido no histórico da engine.")?;
        board
            .try_play(next)
            .map_err(|_| "Lance ilegal no histórico enviado à engine.")?;
    }
    if !same_position(&board, &target_board) {
        return Err("O histórico informado não corresponde à posição atual.".into());
    }
    Ok(format!(
        "position fen {} moves {}",
        history.root_fen,
        history.moves.join(" ")
    ))
}

struct Process {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    #[cfg(windows)]
    _job: Option<win_job::JobGuard>,
}

impl Process {
    fn start(executable: &str) -> AppResult<Self> {
        let mut command = Command::new(executable);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("Não foi possível abrir a engine: {error}"))?;
        #[cfg(windows)]
        let job = win_job::JobGuard::attach(&child);
        let input = child.stdin.take().expect("stdin configurado como pipe");
        let stdout = child.stdout.take().expect("stdout configurado como pipe");
        let (sender, lines) = mpsc::sync_channel(64);
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut buffer = Vec::new();
            loop {
                buffer.clear();
                let mut oversized = false;
                loop {
                    let available = match reader.fill_buf() {
                        Ok([]) => return,
                        Ok(slice) => slice,
                        Err(_) => return,
                    };
                    let newline = available.iter().position(|byte| *byte == b'\n');
                    let take = newline.map_or(available.len(), |index| index + 1);
                    if !oversized {
                        if buffer.len() + take <= MAX_UCI_LINE_BYTES {
                            buffer.extend_from_slice(&available[..take]);
                        } else {
                            oversized = true;
                            buffer.clear();
                        }
                    }
                    reader.consume(take);
                    if newline.is_some() {
                        break;
                    }
                }
                if !oversized
                    && sender
                        .send(String::from_utf8_lossy(&buffer).trim().to_owned())
                        .is_err()
                {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            lines,
            #[cfg(windows)]
            _job: job,
        })
    }

    fn send(&mut self, command: &str) -> AppResult<()> {
        writeln!(self.input, "{command}")
            .and_then(|()| self.input.flush())
            .map_err(|error| format!("Não foi possível enviar um comando à engine: {error}"))
    }

    fn quit_gracefully(&mut self) {
        let _ = self.send("quit");
        let deadline = Instant::now() + Duration::from_millis(150);
        while Instant::now() < deadline {
            // Drena linhas pendentes no canal para evitar bloqueio de stdout da engine durante o encerramento.
            while self.lines.try_recv().is_ok() {}
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn read(&self, deadline: Instant, cancelled: &AtomicBool) -> AppResult<String> {
        loop {
            if cancelled.load(Ordering::Relaxed) {
                return Err("Análise cancelada.".into());
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("A engine ultrapassou o tempo limite.".into());
            }
            match self
                .lines
                .recv_timeout(remaining.min(Duration::from_millis(30)))
            {
                Ok(line) => return Ok(line),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("A engine encerrou antes de responder.".into())
                }
            }
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            // Também encerra engines que ignoram stop/quit.
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub fn analyze(
    executable: &str,
    fen: &str,
    options: Options,
    history: Option<&PositionHistory>,
    cancelled: &AtomicBool,
) -> AppResult<Analysis> {
    check_executable(executable)?;
    let position_cmd = build_position_command(fen, history)?;
    options.validate()?;
    if cancelled.load(Ordering::Relaxed) {
        return Err("Análise cancelada.".into());
    }

    let mut process = Process::start(executable)?;
    let outcome = run_uci_session(&mut process, &position_cmd, options, cancelled);
    if outcome.is_err() {
        let _ = process.send("stop");
    }
    process.quit_gracefully();
    outcome
}

fn run_uci_session(
    process: &mut Process,
    position_cmd: &str,
    options: Options,
    cancelled: &AtomicBool,
) -> AppResult<Analysis> {
    process.send("uci")?;
    let startup_deadline = Instant::now() + Duration::from_secs(10);
    let mut engine = "Engine UCI".to_owned();
    let mut supported = Vec::new();

    loop {
        let line = process.read(startup_deadline, cancelled)?;
        if line == "uciok" {
            break;
        }
        if let Some(name) = line.strip_prefix("id name ") {
            engine = name.to_owned();
        }
        if supported.len() < MAX_UCI_OPTIONS {
            if let Some(option) = line
                .strip_prefix("option name ")
                .and_then(|value| value.split_once(" type "))
            {
                supported.push(option.0.to_owned());
            }
        }
    }

    for (name, value) in [
        ("Threads", options.effective_threads().to_string()),
        ("Hash", options.hash_mb.to_string()),
        ("MultiPV", options.multi_pv.to_string()),
        ("UCI_ShowWDL", "true".to_owned()),
    ] {
        if supported.iter().any(|option| option == name) {
            process.send(&format!("setoption name {name} value {value}"))?;
        }
    }

    process.send("isready")?;
    let ready_deadline = Instant::now() + Duration::from_secs(10);
    while process.read(ready_deadline, cancelled)? != "readyok" {}

    process.send(position_cmd)?;
    process.send(&format!(
        "go depth {} movetime {}",
        options.depth, options.time_ms
    ))?;
    let deadline = Instant::now() + Duration::from_millis(u64::from(options.time_ms) + 2_000);
    let mut tracker = MultiPvTracker::default();
    loop {
        let line = process.read(deadline, cancelled)?;
        if let Some(best_move) = line.strip_prefix("bestmove ") {
            let best_move = best_move
                .split_whitespace()
                .next()
                .filter(|value| is_valid_uci_move(value))
                .map(str::to_owned);
            let lines = tracker.finalize(best_move.as_deref());
            return Ok(Analysis {
                engine,
                best_move,
                lines,
            });
        }
        if let Some(info) = parse_info(&line).filter(|info| info.rank <= options.multi_pv) {
            tracker.record(info);
        }
    }
}

fn is_valid_uci_move(word: &str) -> bool {
    let bytes = word.as_bytes();
    matches!(bytes.len(), 4 | 5)
        && (b'a'..=b'h').contains(&bytes[0])
        && (b'1'..=b'8').contains(&bytes[1])
        && (b'a'..=b'h').contains(&bytes[2])
        && (b'1'..=b'8').contains(&bytes[3])
        && (bytes.len() == 4 || matches!(bytes[4], b'q' | b'r' | b'b' | b'n'))
}

fn parse_info(line: &str) -> Option<Line> {
    let words: Vec<_> = line.split_whitespace().collect();
    if words.first() != Some(&"info") || words.get(1) == Some(&"string") {
        return None;
    }
    let position = |key| words.iter().position(|word| *word == key);
    let token = |key| words.get(position(key)? + 1).copied();
    let depth: u32 = token("depth")?.parse().ok()?;
    let start = position("score")?;
    let value = words.get(start + 2)?.parse().ok()?;
    let score = match *words.get(start + 1)? {
        "cp" => Score::Cp(value),
        "mate" => Score::Mate(value),
        _ => return None,
    };
    let bound = match words.get(start + 3).copied() {
        Some("lowerbound") => Some(Bound::Lower),
        Some("upperbound") => Some(Bound::Upper),
        _ => None,
    };
    let pv = match position("pv") {
        Some(index) => {
            let moves: Vec<String> = words
                .get(index + 1..)?
                .iter()
                .take_while(|word| is_valid_uci_move(word))
                .map(|word| (*word).to_owned())
                .collect();
            if moves.is_empty() {
                return None;
            }
            moves
        }
        None if matches!(score, Score::Mate(0))
            || (depth == 0 && matches!(score, Score::Cp(0))) =>
        {
            Vec::new()
        }
        None => return None,
    };
    let wdl = position("wdl").and_then(|index| {
        Some([
            words.get(index + 1)?.parse().ok()?,
            words.get(index + 2)?.parse().ok()?,
            words.get(index + 3)?.parse().ok()?,
        ])
    });
    let rank = token("multipv").map_or(Some(1), |rank| {
        rank.parse::<u8>().ok().filter(|rank| *rank > 0)
    })?;
    Some(Line {
        rank,
        depth,
        score,
        bound,
        pv,
        nodes: token("nodes").and_then(|value| value.parse().ok()),
        nps: token("nps").and_then(|value| value.parse().ok()),
        wdl,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    #[test]
    fn validates_standard_fen_and_rejects_extra_input() {
        assert!(validate_fen(START).is_ok());
        assert!(validate_fen(&format!("{START}\nquit")).is_err());
        assert!(validate_fen("8/8/8/8/8/8/8/8 w - - 0 1").is_err());
        assert!(validate_fen("8/8/8/8/8/3k4/8/3K4 w - - 120 351").is_ok());
    }

    #[test]
    fn validates_position_history_and_builds_moves_command() {
        let after_e4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
        let history = PositionHistory {
            root_fen: START.into(),
            moves: vec!["e2e4".into()],
        };
        assert_eq!(
            build_position_command(after_e4, Some(&history)).unwrap(),
            format!("position fen {START} moves e2e4")
        );
        // Primeiro lance de peça (incrementa halfmove_clock para 1).
        let after_nf3 = "rnbqkbnr/pppppppp/8/8/8/5N2/PPPPPPPP/RNBQKB1R b KQkq - 1 1";
        assert_eq!(
            build_position_command(
                after_nf3,
                Some(&PositionHistory {
                    root_fen: START.into(),
                    moves: vec!["g1f3".into()],
                })
            )
            .unwrap(),
            format!("position fen {START} moves g1f3")
        );
        // Vários meios-lances (incrementa fullmove_number e halfmove_clock).
        let ruy = "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3";
        let multi = PositionHistory {
            root_fen: START.into(),
            moves: vec!["e2e4".into(), "e7e5".into(), "g1f3".into(), "b8c6".into()],
        };
        assert_eq!(
            build_position_command(ruy, Some(&multi)).unwrap(),
            format!("position fen {START} moves e2e4 e7e5 g1f3 b8c6")
        );
        assert!(build_position_command(START, Some(&history)).is_err());
        let illegal = PositionHistory {
            root_fen: START.into(),
            moves: vec!["e2e5".into()],
        };
        assert!(build_position_command(after_e4, Some(&illegal)).is_err());
    }

    #[test]
    fn parses_mate_centipawn_and_terminal_positions_without_pv() {
        assert_eq!(
            parse_info("info depth 12 multipv 2 score cp -42 upperbound wdl 100 500 400 nodes 1234 nps 5678 pv d7d5 e2e4").unwrap(),
            Line { depth: 12, rank: 2, score: Score::Cp(-42), bound: Some(Bound::Upper), pv: vec!["d7d5".into(), "e2e4".into()], nodes: Some(1234), nps: Some(5678), wdl: Some([100, 500, 400]) },
        );
        assert_eq!(
            parse_info("info depth 9 score mate -3 pv h2h4")
                .unwrap()
                .score,
            Score::Mate(-3)
        );
        assert_eq!(
            parse_info("info depth 0 score mate 0").unwrap(),
            Line {
                rank: 1,
                depth: 0,
                score: Score::Mate(0),
                bound: None,
                pv: Vec::new(),
                nodes: None,
                nps: None,
                wdl: None,
            }
        );
        assert_eq!(
            parse_info("info depth 0 score cp 0").unwrap().score,
            Score::Cp(0)
        );
        assert!(parse_info("info depth 10 score cp 20").is_none());
        assert!(parse_info("info string depth 2 score cp 22 pv h2h4").is_none());
    }

    #[test]
    fn preserves_complete_multipv_snapshot_and_exact_scores() {
        let mut tracker = MultiPvTracker::default();
        tracker.record(parse_info("info depth 17 multipv 1 score cp 30 pv e2e4").unwrap());
        tracker.record(parse_info("info depth 17 multipv 2 score cp 25 pv d2d4").unwrap());
        tracker.record(parse_info("info depth 17 multipv 3 score cp 15 pv g1f3").unwrap());
        // Bound na mesma profundidade não sobrescreve avaliação exata.
        tracker
            .record(parse_info("info depth 17 multipv 1 score cp 90 lowerbound pv e2e4").unwrap());
        // Profundidade 18 interrompida após apenas a primeira variante (mesmo bestmove).
        tracker.record(parse_info("info depth 18 multipv 1 score cp 34 pv e2e4").unwrap());

        let finalized = tracker.finalize(Some("e2e4"));
        assert_eq!(finalized.len(), 3);
        assert_eq!(finalized[0].depth, 17);
        assert_eq!(finalized[0].score, Score::Cp(30));
        assert_eq!(finalized[0].bound, None);
        assert_eq!(finalized[2].pv, vec!["g1f3"]);

        // Quando a profundidade mais alta muda o bestmove, respeita a nova linha principal.
        let mut changed = MultiPvTracker::default();
        changed.record(parse_info("info depth 17 multipv 1 score cp 30 pv e2e4").unwrap());
        changed.record(parse_info("info depth 17 multipv 2 score cp 25 pv d2d4").unwrap());
        changed.record(parse_info("info depth 18 multipv 1 score cp 150 pv c2c4").unwrap());
        let finalized_changed = changed.finalize(Some("c2c4"));
        assert_eq!(finalized_changed.len(), 1);
        assert_eq!(finalized_changed[0].depth, 18);
        assert_eq!(finalized_changed[0].pv, vec!["c2c4"]);
    }

    #[test]
    fn reserves_single_job_and_releases_after_cancellation() {
        let slot = EngineSlot::default();
        let lease = slot.reserve().unwrap();
        assert!(slot.reserve().is_err());
        slot.cancel();
        assert!(lease.cancel_flag().load(Ordering::Relaxed));
        drop(lease);
        assert!(!slot
            .reserve()
            .unwrap()
            .cancel_flag()
            .load(Ordering::Relaxed));
    }

    #[test]
    #[ignore = "requer CHESSFORGE_TEST_STOCKFISH apontando para o executável oficial instalado"]
    fn stockfish_smoke() {
        let executable = std::env::var("CHESSFORGE_TEST_STOCKFISH").unwrap();
        let options = Options {
            depth: 8,
            time_ms: 1000,
            multi_pv: 2,
            threads: 1,
            hash_mb: 16,
        };
        let result = analyze(&executable, START, options, None, &AtomicBool::new(false)).unwrap();
        assert!(result.engine.starts_with("Stockfish"));
        assert_eq!(result.lines.len(), 2);
        assert_eq!(result.best_move.as_ref(), result.lines[0].pv.first());
        assert!(result.lines[0].wdl.is_some());

        let ruy = "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3";
        let history = PositionHistory {
            root_fen: START.into(),
            moves: vec!["e2e4".into(), "e7e5".into(), "g1f3".into(), "b8c6".into()],
        };
        let with_history = analyze(
            &executable,
            ruy,
            options,
            Some(&history),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(with_history.lines.len(), 2);

        let cancelled = AtomicBool::new(true);
        assert!(
            matches!(analyze(&executable, START, options, None, &cancelled), Err(message) if message == "Análise cancelada.")
        );
    }
}
