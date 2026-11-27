use cozy_chess::Board;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
        Arc, Condvar, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use crate::AppResult;

#[derive(Default, Clone)]
pub struct EngineSlot(Arc<(Mutex<Option<Arc<AtomicBool>>>, Condvar)>);

pub struct Lease {
    slot: EngineSlot,
    cancelled: Arc<AtomicBool>,
}

impl EngineSlot {
    pub fn reserve(&self) -> AppResult<Lease> {
        let mut running = self.0 .0.lock().unwrap();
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
        if let Some(flag) = self.0 .0.lock().unwrap().as_ref() {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn shutdown(&self) {
        self.cancel();
        let (running, finished) = &*self.0;
        drop(
            finished
                .wait_timeout_while(running.lock().unwrap(), Duration::from_secs(2), |lease| {
                    lease.is_some()
                })
                .unwrap(),
        );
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
        *running.lock().unwrap() = None;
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
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    engine: String,
    best_move: Option<String>,
    lines: Vec<Line>,
}

#[derive(Debug, PartialEq, Serialize)]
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

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
enum Score {
    Cp(i32),
    Mate(i32),
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Bound {
    Upper,
    Lower,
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

fn validate_fen(fen: &str) -> AppResult<()> {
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
        .map(|_| ())
        .map_err(|_| "A posição FEN não é válida no xadrez clássico.".into())
}

struct Process {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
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
        let input = child.stdin.take().expect("stdin configurado como pipe");
        let stdout = child.stdout.take().expect("stdout configurado como pipe");
        let (sender, lines) = mpsc::sync_channel(64);
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = Vec::new();
                match (&mut reader).take(16 * 1024).read_until(b'\n', &mut line) {
                    Ok(size) if size > 0 && line.last() == Some(&b'\n') => {
                        if sender
                            .send(String::from_utf8_lossy(&line).trim().to_owned())
                            .is_err()
                        {
                            break;
                        }
                    }
                    _ => break,
                }
            }
        });
        Ok(Self {
            child,
            input,
            lines,
        })
    }

    fn send(&mut self, command: &str) -> AppResult<()> {
        writeln!(self.input, "{command}")
            .map_err(|error| format!("Não foi possível enviar um comando à engine: {error}"))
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
        // Também encerra engines que ignoram stop/quit.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn analyze(
    executable: &str,
    fen: &str,
    options: Options,
    cancelled: &AtomicBool,
) -> AppResult<Analysis> {
    check_executable(executable)?;
    validate_fen(fen)?;
    options.validate()?;
    if cancelled.load(Ordering::Relaxed) {
        return Err("Análise cancelada.".into());
    }

    let mut process = Process::start(executable)?;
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
        if let Some(option) = line
            .strip_prefix("option name ")
            .and_then(|value| value.split_once(" type "))
        {
            supported.push(option.0.to_owned());
        }
    }

    for (name, value) in [
        ("Threads", options.threads.to_string()),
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

    process.send(&format!("position fen {fen}"))?;
    process.send(&format!(
        "go depth {} movetime {}",
        options.depth, options.time_ms
    ))?;
    let deadline = Instant::now() + Duration::from_millis(u64::from(options.time_ms) + 2_000);
    let mut lines = BTreeMap::new();
    loop {
        let line = match process.read(deadline, cancelled) {
            Ok(line) => line,
            Err(error) => {
                let _ = process.send("stop");
                return Err(error);
            }
        };
        if let Some(best_move) = line.strip_prefix("bestmove ") {
            let best_move = best_move
                .split_whitespace()
                .next()
                .filter(|value| !matches!(*value, "(none)" | "0000"))
                .map(str::to_owned);
            let depth = lines.get(&1).map(|line: &Line| line.depth);
            // Evita comparar variantes de iterações diferentes se o tempo acabar no meio.
            let same_depth = lines
                .into_values()
                .filter(|line| Some(line.depth) == depth)
                .collect();
            let _ = process.send("quit");
            return Ok(Analysis {
                engine,
                best_move,
                lines: same_depth,
            });
        }
        if let Some(info) = parse_info(&line).filter(|info| info.rank <= options.multi_pv) {
            if lines
                .get(&info.rank)
                .is_none_or(|previous| info.depth >= previous.depth)
            {
                lines.insert(info.rank, info);
            }
        }
    }
}

fn parse_info(line: &str) -> Option<Line> {
    let words: Vec<_> = line.split_whitespace().collect();
    if words.first() != Some(&"info") || words.get(1) == Some(&"string") {
        return None;
    }
    let position = |key| words.iter().position(|word| *word == key);
    let token = |key| words.get(position(key)? + 1).copied();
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
    let pv = words.get(position("pv")? + 1..)?;
    if pv.is_empty() {
        return None;
    }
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
        depth: token("depth")?.parse().ok()?,
        score,
        bound,
        pv: pv.iter().map(|word| (*word).to_owned()).collect(),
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
    fn parses_mate_and_centipawn_scores_with_optional_fields() {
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
        assert!(parse_info("info string depth 2 score cp 22 pv h2h4").is_none());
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
        let result = analyze(&executable, START, options, &AtomicBool::new(false)).unwrap();
        assert!(result.engine.starts_with("Stockfish"));
        assert_eq!(result.lines.len(), 2);
        assert_eq!(result.best_move.as_ref(), result.lines[0].pv.first());
        assert!(result.lines[0].wdl.is_some());
        let cancelled = AtomicBool::new(true);
        assert!(
            matches!(analyze(&executable, START, options, &cancelled), Err(message) if message == "Análise cancelada.")
        );
    }
}
