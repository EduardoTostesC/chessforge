use cozy_chess::{util::parse_uci_move, Board};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError},
        Arc, Condvar, Mutex, MutexGuard, OnceLock,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::AppResult;

const MAX_UCI_LINE_BYTES: usize = 16 * 1024;
const MAX_HISTORY_MOVES: usize = 2048;
const MAX_UCI_OPTIONS: usize = 128;
const MAX_TRACKED_DEPTHS: usize = 128;
const STDOUT_CHANNEL_CAPACITY: usize = 128;
const STREAM_THROTTLE_MS: u64 = 75;
const STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
const READY_TIMEOUT: Duration = Duration::from_secs(10);
const STOP_DRAIN_TIMEOUT: Duration = Duration::from_millis(1500);
const POLL_SLICE: Duration = Duration::from_millis(20);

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

// ============================================================================
// Abstração de backend independente de plataforma (Windows desktop / Mobile FFI)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackendLaunchConfig {
    pub executable: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionReadError {
    Timeout,
    Disconnected,
}

/// Sessão ativa de comunicação orientada a linhas UCI.
/// Implementada via pipes de processo no desktop e preparada para JNI/FFI no mobile.
pub trait EngineSession: Send {
    fn send_line(&mut self, command: &str) -> AppResult<()>;
    fn recv_line(&mut self, timeout: Duration) -> Result<String, SessionReadError>;
    fn try_drain(&mut self);
    fn is_alive(&mut self) -> bool;
    fn pid(&self) -> Option<u32>;
    fn terminate(&mut self);
}

/// Fábrica independente de plataforma capaz de iniciar sessões UCI persistentes.
pub trait EngineBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn validate_target(&self, executable: &str) -> AppResult<()>;
    fn start(&self, config: &BackendLaunchConfig) -> AppResult<Box<dyn EngineSession>>;
}

/// Backend desktop (Windows / POSIX) que mantém um processo nativo Stockfish persistente.
#[derive(Default)]
pub struct DesktopProcessBackend;

impl EngineBackend for DesktopProcessBackend {
    fn name(&self) -> &'static str {
        #[cfg(windows)]
        {
            "windows-process-uci"
        }
        #[cfg(not(windows))]
        {
            "posix-process-uci"
        }
    }

    fn validate_target(&self, executable: &str) -> AppResult<()> {
        check_executable(executable)
    }

    fn start(&self, config: &BackendLaunchConfig) -> AppResult<Box<dyn EngineSession>> {
        let session = ProcessSession::start(&config.executable)?;
        Ok(Box::new(session))
    }
}

static BUNDLED_RESOURCE_DIR: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

/// Registra o diretório de recursos da instalação Tauri para autodetecção zero-config do Stockfish embutido.
pub fn register_bundled_resource_dir(dir: Option<PathBuf>) {
    let slot = BUNDLED_RESOURCE_DIR.get_or_init(|| Mutex::new(None));
    *lock_or_recover(slot) = dir;
}

fn find_stockfish_in_dir(dir: &Path) -> Option<String> {
    if !dir.is_dir() {
        return None;
    }
    let exact_names: &[&str] = if cfg!(windows) {
        &[
            "stockfish-windows-x86-64.exe",
            "stockfish-windows-x86-64-universal.exe",
            "stockfish.exe",
        ]
    } else {
        &["stockfish", "libstockfish.so"]
    };
    for name in exact_names {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let lower = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            let valid_ext = if cfg!(windows) {
                lower.ends_with(".exe")
            } else {
                !lower.ends_with(".txt") && !lower.ends_with(".md")
            };
            if lower.starts_with("stockfish") && valid_ext {
                return Some(path.to_string_lossy().into_owned());
            }
        }
    }
    None
}

/// Localiza automaticamente o binário oficial do Stockfish embutido na instalação
/// (Windows `resources/stockfish/` ou Android `nativeLibraryDir/libstockfish.so`),
/// permitindo uso imediato no primeiro clique sem downloads externos.
pub fn detect_bundled_stockfish() -> Option<String> {
    if cfg!(target_os = "android") {
        return AndroidNativeLibraryBackend::detect_embedded_library();
    }
    if let Some(android_override) = AndroidNativeLibraryBackend::detect_embedded_library() {
        return Some(android_override);
    }
    if let Ok(env_path) = std::env::var("CHESSFORGE_BUNDLED_STOCKFISH") {
        let p = Path::new(env_path.trim());
        if p.is_file() {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    if let Some(slot) = BUNDLED_RESOURCE_DIR.get() {
        if let Some(res_dir) = lock_or_recover(slot).clone() {
            for sub in [res_dir.join("stockfish"), res_dir.clone()] {
                if let Some(found) = find_stockfish_in_dir(&sub) {
                    return Some(found);
                }
            }
        }
    }
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            for sub in [
                exe_dir.join("stockfish"),
                exe_dir.join("resources").join("stockfish"),
                exe_dir.join("bundled-stockfish"),
            ] {
                if let Some(found) = find_stockfish_in_dir(&sub) {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// Backend Android compatível com W^X e SELinux: executa exclusivamente a biblioteca nativa
/// `libstockfish*.so` empacotada pelo APK em `applicationInfo.nativeLibraryDir` (jamais `.exe`
/// nem arquivos graváveis pelo usuário), mantendo limites rígidos de CPU/RAM mobile.
#[derive(Default)]
pub struct AndroidNativeLibraryBackend;

impl AndroidNativeLibraryBackend {
    /// Localiza automaticamente `libstockfish.so` no diretório `nativeLibraryDir` do APK Android.
    pub fn detect_embedded_library() -> Option<String> {
        if let Ok(dir) = std::env::var("CHESSFORGE_ANDROID_NATIVE_LIB_DIR") {
            let candidate = Path::new(dir.trim()).join("libstockfish.so");
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
        #[cfg(target_os = "android")]
        {
            if let Ok(maps) = std::fs::read_to_string("/proc/self/maps") {
                for line in maps.lines() {
                    if let Some(idx) = line.find("libchessforge.so") {
                        let prefix = line[..idx].trim();
                        if let Some(path_start) = prefix.rfind(' ') {
                            let dir = Path::new(prefix[path_start + 1..].trim());
                            let candidate = dir.join("libstockfish.so");
                            if candidate.is_file() {
                                return Some(candidate.to_string_lossy().into_owned());
                            }
                        }
                    }
                }
            }
        }
        None
    }

    pub fn validate_android_library_path(target: &str) -> AppResult<()> {
        let path = Path::new(target.trim());
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if !path.is_absolute()
            || !file_name.starts_with("libstockfish")
            || !file_name.ends_with(".so")
            || !path.is_file()
        {
            return Err(
                "No Android, a engine nativa deve ser a biblioteca libstockfish.so empacotada no APK (sandbox W^X)."
                    .into(),
            );
        }
        Ok(())
    }
}

impl EngineBackend for AndroidNativeLibraryBackend {
    fn name(&self) -> &'static str {
        "android-native-lib-uci"
    }

    fn validate_target(&self, executable: &str) -> AppResult<()> {
        Self::validate_android_library_path(executable)
    }

    fn start(&self, config: &BackendLaunchConfig) -> AppResult<Box<dyn EngineSession>> {
        Self::validate_android_library_path(&config.executable)?;
        let session = ProcessSession::start(&config.executable)?;
        Ok(Box::new(session))
    }
}

struct ProcessSession {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
    pid: u32,
    #[cfg(windows)]
    _job: Option<win_job::JobGuard>,
}

impl ProcessSession {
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
        let pid = child.id();
        #[cfg(windows)]
        let job = win_job::JobGuard::attach(&child);
        let input = child
            .stdin
            .take()
            .ok_or_else(|| "Falha ao abrir o canal de entrada da engine.".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Falha ao abrir o canal de saída da engine.".to_string())?;
        let (sender, lines) = mpsc::sync_channel(STDOUT_CHANNEL_CAPACITY);
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut buffer = Vec::with_capacity(256);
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
                if !oversized {
                    let text = String::from_utf8_lossy(&buffer).trim().to_owned();
                    if !text.is_empty() && sender.send(text).is_err() {
                        break;
                    }
                }
            }
        });
        Ok(Self {
            child,
            input,
            lines,
            pid,
            #[cfg(windows)]
            _job: job,
        })
    }
}

impl EngineSession for ProcessSession {
    fn send_line(&mut self, command: &str) -> AppResult<()> {
        writeln!(self.input, "{command}")
            .and_then(|()| self.input.flush())
            .map_err(|error| format!("Não foi possível enviar um comando à engine: {error}"))
    }

    fn recv_line(&mut self, timeout: Duration) -> Result<String, SessionReadError> {
        match self.lines.recv_timeout(timeout) {
            Ok(line) => Ok(line),
            Err(RecvTimeoutError::Timeout) => Err(SessionReadError::Timeout),
            Err(RecvTimeoutError::Disconnected) => Err(SessionReadError::Disconnected),
        }
    }

    fn try_drain(&mut self) {
        while self.lines.try_recv().is_ok() {}
    }

    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn pid(&self) -> Option<u32> {
        Some(self.pid)
    }

    fn terminate(&mut self) {
        let _ = self.send_line("quit");
        let deadline = Instant::now() + Duration::from_millis(200);
        while Instant::now() < deadline {
            self.try_drain();
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

impl Drop for ProcessSession {
    fn drop(&mut self) {
        self.terminate();
    }
}

// ============================================================================
// Contratos públicos UCI, opções, resultados e streaming
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub depth: u8,
    pub time_ms: u32,
    #[serde(default)]
    pub nodes: Option<u64>,
    pub multi_pv: u8,
    pub threads: u8,
    pub hash_mb: u16,
}

impl Options {
    pub fn validate(self) -> AppResult<()> {
        let valid_nodes = self
            .nodes
            .is_none_or(|nodes| (1_000..=50_000_000).contains(&nodes));
        if !(1..=30).contains(&self.depth)
            || !(50..=60_000).contains(&self.time_ms)
            || !valid_nodes
            || !(1..=5).contains(&self.multi_pv)
            || !(1..=16).contains(&self.threads)
            || !(16..=1024).contains(&self.hash_mb)
        {
            return Err("Parâmetros da engine fora dos limites seguros.".into());
        }
        Ok(())
    }

    pub fn effective_threads(self) -> u8 {
        let available = thread::available_parallelism()
            .map(|count| count.get().min(16) as u8)
            .unwrap_or(1);
        self.threads.min(available).max(1)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionHistory {
    pub root_fen: String,
    pub moves: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchPriority {
    Interactive,
    Background,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub request_id: u64,
    pub engine: String,
    pub nnue_network: Option<String>,
    pub best_move: Option<String>,
    pub depth: u32,
    pub seldepth: Option<u32>,
    pub nodes: Option<u64>,
    pub nps: Option<u64>,
    pub elapsed_ms: u64,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub rank: u8,
    pub depth: u32,
    pub seldepth: Option<u32>,
    pub score: Score,
    pub bound: Option<Bound>,
    pub pv: Vec<String>,
    pub nodes: Option<u64>,
    pub nps: Option<u64>,
    pub time_ms: Option<u64>,
    pub wdl: Option<[u16; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum Score {
    Cp(i32),
    Mate(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bound {
    Upper,
    Lower,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum AnalysisStreamEvent {
    #[serde(rename_all = "camelCase")]
    Started {
        request_id: u64,
        engine: String,
        nnue_network: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Progress {
        request_id: u64,
        engine: String,
        nnue_network: Option<String>,
        depth: u32,
        seldepth: Option<u32>,
        nodes: Option<u64>,
        nps: Option<u64>,
        elapsed_ms: u64,
        best_move: Option<String>,
        lines: Vec<Line>,
    },
    #[serde(rename_all = "camelCase")]
    Completed { request_id: u64, analysis: Analysis },
    #[serde(rename_all = "camelCase")]
    Cancelled { request_id: u64 },
    #[serde(rename_all = "camelCase")]
    Error { request_id: u64, message: String },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatusSnapshot {
    pub backend: String,
    pub session_alive: bool,
    pub engine_name: Option<String>,
    pub nnue_network: Option<String>,
    pub executable: Option<String>,
    pub pid: Option<u32>,
    pub active_request_id: Option<u64>,
    pub active_priority: Option<String>,
    pub searches_completed: u64,
    pub restarts: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineIdentity {
    pub engine_name: String,
    pub nnue_network: Option<String>,
}

// ============================================================================
// MultiPV Tracker
// ============================================================================

#[derive(Default)]
struct MultiPvTracker {
    by_depth: BTreeMap<u32, BTreeMap<u8, Line>>,
    latest_nodes: Option<u64>,
    latest_nps: Option<u64>,
    latest_seldepth: Option<u32>,
}

impl MultiPvTracker {
    fn record(&mut self, info: Line) {
        if info.nodes.is_some() {
            self.latest_nodes = info.nodes;
        }
        if info.nps.is_some() {
            self.latest_nps = info.nps;
        }
        if info.seldepth.is_some() {
            self.latest_seldepth = info.seldepth;
        }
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

    fn snapshot(&self, best_move: Option<&str>) -> Vec<Line> {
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
            .get(&chosen_depth)
            .map(|lines| lines.values().cloned().collect())
            .unwrap_or_default()
    }

    fn finalize(self, best_move: Option<&str>) -> Vec<Line> {
        self.snapshot(best_move)
    }
}

// ============================================================================
// Validação independente de executável, FEN, histórico e parser UCI
// ============================================================================

pub fn check_executable(executable: &str) -> AppResult<()> {
    let path = Path::new(executable);
    #[cfg(windows)]
    let valid_ext = path
        .extension()
        .and_then(|suffix| suffix.to_str())
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case("exe"));
    #[cfg(not(windows))]
    let valid_ext = true;

    if !path.is_absolute() || !valid_ext || !path.is_file() {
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

pub(crate) fn build_position_command(
    fen: &str,
    history: Option<&PositionHistory>,
) -> AppResult<String> {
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

pub(crate) fn is_valid_uci_move(word: &str) -> bool {
    let bytes = word.as_bytes();
    matches!(bytes.len(), 4 | 5)
        && (b'a'..=b'h').contains(&bytes[0])
        && (b'1'..=b'8').contains(&bytes[1])
        && (b'a'..=b'h').contains(&bytes[2])
        && (b'1'..=b'8').contains(&bytes[3])
        && (bytes.len() == 4 || matches!(bytes[4], b'q' | b'r' | b'b' | b'n'))
}

pub(crate) fn parse_info(line: &str) -> Option<Line> {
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
        seldepth: token("seldepth").and_then(|value| value.parse().ok()),
        score,
        bound,
        pv,
        nodes: token("nodes").and_then(|value| value.parse().ok()),
        nps: token("nps").and_then(|value| value.parse().ok()),
        time_ms: token("time").and_then(|value| value.parse().ok()),
        wdl,
    })
}

fn parse_nnue_from_line(line: &str) -> Option<String> {
    if let Some(rest) = line.strip_prefix("option name EvalFile type string default ") {
        let trimmed = rest.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_owned());
        }
    }
    if let Some(rest) = line.strip_prefix("info string NNUE evaluation using ") {
        let candidate = rest.split_whitespace().next().unwrap_or("").trim();
        if !candidate.is_empty() {
            return Some(candidate.to_owned());
        }
    }
    None
}

// ============================================================================
// Sessão persistente gerenciada (EngineSlot / PersistentEngine)
// ============================================================================

type ProgressCallback = Box<dyn FnMut(AnalysisStreamEvent) + Send>;

pub struct SearchRequest {
    pub request_id: Option<u64>,
    pub executable: String,
    pub fen: String,
    pub history: Option<PositionHistory>,
    pub options: Options,
    pub priority: SearchPriority,
    pub new_game: bool,
    pub external_cancel: Option<Arc<AtomicBool>>,
    pub on_event: Option<ProgressCallback>,
}

struct QueuedJob {
    request_id: u64,
    executable: String,
    position_cmd: String,
    options: Options,
    priority: SearchPriority,
    new_game: bool,
    cancel: Arc<AtomicBool>,
    external_cancel: Option<Arc<AtomicBool>>,
    on_event: Option<ProgressCallback>,
    reply: mpsc::Sender<AppResult<Analysis>>,
}

struct ProbeJob {
    executable: String,
    reply: mpsc::Sender<AppResult<EngineIdentity>>,
}

struct MailboxState {
    interactive: Option<QueuedJob>,
    background: Option<QueuedJob>,
    probe: Option<ProbeJob>,
    active_id: Option<u64>,
    active_priority: Option<SearchPriority>,
    active_cancel: Option<Arc<AtomicBool>>,
    shutdown: bool,
    worker_started: bool,
    status: EngineStatusSnapshot,
}

impl MailboxState {
    fn new(backend_name: &'static str) -> Self {
        Self {
            interactive: None,
            background: None,
            probe: None,
            active_id: None,
            active_priority: None,
            active_cancel: None,
            shutdown: false,
            worker_started: false,
            status: EngineStatusSnapshot {
                backend: backend_name.to_owned(),
                session_alive: false,
                engine_name: None,
                nnue_network: None,
                executable: None,
                pid: None,
                active_request_id: None,
                active_priority: None,
                searches_completed: 0,
                restarts: 0,
            },
        }
    }
}

struct ActiveSession {
    executable: String,
    session: Box<dyn EngineSession>,
    engine_name: String,
    nnue_network: Option<String>,
    supported_options: Vec<String>,
    applied_threads: Option<u8>,
    applied_hash_mb: Option<u16>,
    applied_multi_pv: Option<u8>,
    applied_wdl: bool,
    dirty_needs_new_game: bool,
}

impl ActiveSession {
    fn start_and_handshake(
        backend: &dyn EngineBackend,
        executable: &str,
        cancel: Option<&AtomicBool>,
    ) -> AppResult<Self> {
        let mut session = backend.start(&BackendLaunchConfig {
            executable: executable.to_owned(),
        })?;
        session.send_line("uci")?;

        let deadline = Instant::now() + STARTUP_TIMEOUT;
        let mut engine_name = "Engine UCI".to_owned();
        let mut nnue_network: Option<String> = None;
        let mut supported_options = Vec::new();

        loop {
            let line = read_line_until(&mut *session, deadline, cancel, None)?;
            if line == "uciok" {
                break;
            }
            if let Some(name) = line.strip_prefix("id name ") {
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    engine_name = trimmed.to_owned();
                }
            }
            if let Some(nnue) = parse_nnue_from_line(&line) {
                nnue_network = Some(nnue);
            }
            if supported_options.len() < MAX_UCI_OPTIONS {
                if let Some((opt_name, _)) = line
                    .strip_prefix("option name ")
                    .and_then(|value| value.split_once(" type "))
                {
                    supported_options.push(opt_name.trim().to_owned());
                }
            }
        }

        let mut active = Self {
            executable: executable.to_owned(),
            session,
            engine_name,
            nnue_network,
            supported_options,
            applied_threads: None,
            applied_hash_mb: None,
            applied_multi_pv: None,
            applied_wdl: false,
            dirty_needs_new_game: false,
        };
        active.wait_ready(cancel, None)?;
        Ok(active)
    }

    fn supports(&self, option_name: &str) -> bool {
        self.supported_options
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(option_name))
    }

    fn wait_ready(
        &mut self,
        cancel: Option<&AtomicBool>,
        external_cancel: Option<&AtomicBool>,
    ) -> AppResult<()> {
        self.session.send_line("isready")?;
        let deadline = Instant::now() + READY_TIMEOUT;
        loop {
            let line = read_line_until(&mut *self.session, deadline, cancel, external_cancel)?;
            if let Some(nnue) = parse_nnue_from_line(&line) {
                self.nnue_network = Some(nnue);
            }
            if line == "readyok" {
                return Ok(());
            }
        }
    }

    fn configure(
        &mut self,
        options: Options,
        new_game: bool,
        cancel: Option<&AtomicBool>,
        external_cancel: Option<&AtomicBool>,
    ) -> AppResult<()> {
        let threads = options.effective_threads();
        let mut changed = false;

        if self.applied_threads != Some(threads) && self.supports("Threads") {
            self.session
                .send_line(&format!("setoption name Threads value {threads}"))?;
            self.applied_threads = Some(threads);
            changed = true;
        }
        if self.applied_hash_mb != Some(options.hash_mb) && self.supports("Hash") {
            self.session
                .send_line(&format!("setoption name Hash value {}", options.hash_mb))?;
            self.applied_hash_mb = Some(options.hash_mb);
            changed = true;
        }
        if self.applied_multi_pv != Some(options.multi_pv) && self.supports("MultiPV") {
            self.session.send_line(&format!(
                "setoption name MultiPV value {}",
                options.multi_pv
            ))?;
            self.applied_multi_pv = Some(options.multi_pv);
            changed = true;
        }
        if !self.applied_wdl && self.supports("UCI_ShowWDL") {
            self.session
                .send_line("setoption name UCI_ShowWDL value true")?;
            self.applied_wdl = true;
            changed = true;
        }
        if new_game || self.dirty_needs_new_game {
            self.session.send_line("ucinewgame")?;
            self.dirty_needs_new_game = false;
            changed = true;
        }
        if changed {
            self.wait_ready(cancel, external_cancel)?;
        }
        Ok(())
    }

    fn drain_until_bestmove(&mut self) -> bool {
        let _ = self.session.send_line("stop");
        let deadline = Instant::now() + STOP_DRAIN_TIMEOUT;
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.session.recv_line(remaining.min(POLL_SLICE)) {
                Ok(line) => {
                    if line.starts_with("bestmove ") {
                        return true;
                    }
                }
                Err(SessionReadError::Timeout) => {}
                Err(SessionReadError::Disconnected) => return false,
            }
        }
        false
    }
}

fn is_cancelled(cancel: Option<&AtomicBool>, external: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|flag| flag.load(Ordering::SeqCst))
        || external.is_some_and(|flag| flag.load(Ordering::SeqCst))
}

fn read_line_until(
    session: &mut dyn EngineSession,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
    external: Option<&AtomicBool>,
) -> AppResult<String> {
    loop {
        if is_cancelled(cancel, external) {
            return Err("Análise cancelada.".into());
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("A engine ultrapassou o tempo limite.".into());
        }
        match session.recv_line(remaining.min(POLL_SLICE)) {
            Ok(line) => return Ok(line),
            Err(SessionReadError::Timeout) => {}
            Err(SessionReadError::Disconnected) => {
                return Err("A engine encerrou antes de responder.".into());
            }
        }
    }
}

fn format_go_command(options: Options) -> String {
    match options.nodes {
        Some(nodes) => format!(
            "go depth {} nodes {} movetime {}",
            options.depth, nodes, options.time_ms
        ),
        None => format!("go depth {} movetime {}", options.depth, options.time_ms),
    }
}

struct EngineServiceInner {
    backend: Arc<dyn EngineBackend>,
    next_request_id: AtomicU64,
    mailbox: Mutex<MailboxState>,
    wake: Condvar,
    worker_handle: Mutex<Option<JoinHandle<()>>>,
}

#[derive(Clone)]
pub struct EngineSlot {
    inner: Arc<EngineServiceInner>,
}

impl Default for EngineSlot {
    fn default() -> Self {
        #[cfg(target_os = "android")]
        {
            Self::with_backend(Arc::new(AndroidNativeLibraryBackend))
        }
        #[cfg(not(target_os = "android"))]
        {
            Self::with_backend(Arc::new(DesktopProcessBackend))
        }
    }
}

impl EngineSlot {
    pub fn with_backend(backend: Arc<dyn EngineBackend>) -> Self {
        let backend_name = backend.name();
        Self {
            inner: Arc::new(EngineServiceInner {
                backend,
                next_request_id: AtomicU64::new(1),
                mailbox: Mutex::new(MailboxState::new(backend_name)),
                wake: Condvar::new(),
                worker_handle: Mutex::new(None),
            }),
        }
    }

    pub fn next_request_id(&self) -> u64 {
        self.inner.next_request_id.fetch_add(1, Ordering::SeqCst)
    }

    pub fn status(&self) -> EngineStatusSnapshot {
        lock_or_recover(&self.inner.mailbox).status.clone()
    }

    /// Indica se existe uma busca interativa pendente ou em andamento (usado pela fila em segundo plano).
    pub fn has_interactive_demand(&self) -> bool {
        let guard = lock_or_recover(&self.inner.mailbox);
        guard.interactive.is_some() || guard.active_priority == Some(SearchPriority::Interactive)
    }

    fn ensure_worker(&self) {
        let mut guard = lock_or_recover(&self.inner.mailbox);
        if guard.worker_started || guard.shutdown {
            return;
        }
        guard.worker_started = true;
        let inner = Arc::clone(&self.inner);
        let handle = thread::Builder::new()
            .name("chessforge-uci-session".into())
            .spawn(move || worker_loop(inner))
            .expect("falha ao iniciar thread persistente da engine UCI");
        *lock_or_recover(&self.inner.worker_handle) = Some(handle);
    }

    /// Identifica a engine e sua rede NNUE reaproveitando a sessão persistente.
    pub fn probe_identity(&self, executable: &str) -> AppResult<EngineIdentity> {
        self.inner.backend.validate_target(executable)?;
        self.ensure_worker();
        let (tx, rx) = mpsc::channel();
        {
            let mut guard = lock_or_recover(&self.inner.mailbox);
            if guard.shutdown {
                return Err("A engine está sendo encerrada.".into());
            }
            if guard.status.session_alive
                && guard.status.executable.as_deref() == Some(executable)
                && guard.status.engine_name.is_some()
            {
                return Ok(EngineIdentity {
                    engine_name: guard
                        .status
                        .engine_name
                        .clone()
                        .unwrap_or_else(|| "Engine UCI".into()),
                    nnue_network: guard.status.nnue_network.clone(),
                });
            }
            if let Some(prev) = guard.probe.replace(ProbeJob {
                executable: executable.to_owned(),
                reply: tx,
            }) {
                let _ = prev.reply.send(Err("Sondagem substituída.".into()));
            }
            self.inner.wake.notify_all();
        }
        rx.recv()
            .map_err(|_| "A sessão da engine foi encerrada antes de responder.".to_string())?
    }

    /// Submete uma busca UCI na sessão persistente, com streaming opcional e prioridade.
    pub fn search(&self, request: SearchRequest) -> AppResult<Analysis> {
        self.inner.backend.validate_target(&request.executable)?;
        let position_cmd = build_position_command(&request.fen, request.history.as_ref())?;
        request.options.validate()?;
        if request
            .external_cancel
            .as_deref()
            .is_some_and(|flag| flag.load(Ordering::SeqCst))
        {
            return Err("Análise cancelada.".into());
        }

        self.ensure_worker();
        let request_id = request.request_id.unwrap_or_else(|| self.next_request_id());
        let cancel = Arc::new(AtomicBool::new(false));
        let (reply_tx, reply_rx) = mpsc::channel();

        let job = QueuedJob {
            request_id,
            executable: request.executable,
            position_cmd,
            options: request.options,
            priority: request.priority,
            new_game: request.new_game,
            cancel,
            external_cancel: request.external_cancel,
            on_event: request.on_event,
            reply: reply_tx,
        };

        {
            let mut guard = lock_or_recover(&self.inner.mailbox);
            if guard.shutdown {
                return Err("A engine está sendo encerrada.".into());
            }
            match job.priority {
                SearchPriority::Interactive => {
                    if let Some(mut stale) = guard.interactive.replace(job) {
                        if let Some(cb) = stale.on_event.as_mut() {
                            cb(AnalysisStreamEvent::Cancelled {
                                request_id: stale.request_id,
                            });
                        }
                        let _ = stale.reply.send(Err("Análise cancelada.".into()));
                    }
                    // Preempta imediatamente qualquer busca anterior (interativa ou de fundo).
                    if let Some(active_cancel) = guard.active_cancel.as_ref() {
                        active_cancel.store(true, Ordering::SeqCst);
                    }
                }
                SearchPriority::Background => {
                    if let Some(mut stale) = guard.background.replace(job) {
                        if let Some(cb) = stale.on_event.as_mut() {
                            cb(AnalysisStreamEvent::Cancelled {
                                request_id: stale.request_id,
                            });
                        }
                        let _ = stale.reply.send(Err("Análise cancelada.".into()));
                    }
                }
            }
            self.inner.wake.notify_all();
        }

        reply_rx.recv().map_err(|_| {
            "A sessão da engine foi encerrada antes de concluir a análise.".to_string()
        })?
    }

    /// Cancela uma busca específica (se `request_id` informado) ou a busca interativa ativa.
    pub fn cancel_request(&self, request_id: Option<u64>) {
        let mut guard = lock_or_recover(&self.inner.mailbox);
        match request_id {
            Some(target) => {
                if guard.active_id == Some(target) {
                    if let Some(flag) = guard.active_cancel.as_ref() {
                        flag.store(true, Ordering::SeqCst);
                    }
                }
                if guard
                    .interactive
                    .as_ref()
                    .is_some_and(|job| job.request_id == target)
                {
                    if let Some(mut stale) = guard.interactive.take() {
                        if let Some(cb) = stale.on_event.as_mut() {
                            cb(AnalysisStreamEvent::Cancelled {
                                request_id: stale.request_id,
                            });
                        }
                        let _ = stale.reply.send(Err("Análise cancelada.".into()));
                    }
                }
                if guard
                    .background
                    .as_ref()
                    .is_some_and(|job| job.request_id == target)
                {
                    if let Some(mut stale) = guard.background.take() {
                        if let Some(cb) = stale.on_event.as_mut() {
                            cb(AnalysisStreamEvent::Cancelled {
                                request_id: stale.request_id,
                            });
                        }
                        let _ = stale.reply.send(Err("Análise cancelada.".into()));
                    }
                }
            }
            None => {
                if let Some(mut stale) = guard.interactive.take() {
                    if let Some(cb) = stale.on_event.as_mut() {
                        cb(AnalysisStreamEvent::Cancelled {
                            request_id: stale.request_id,
                        });
                    }
                    let _ = stale.reply.send(Err("Análise cancelada.".into()));
                }
                if guard.active_priority == Some(SearchPriority::Interactive) {
                    if let Some(flag) = guard.active_cancel.as_ref() {
                        flag.store(true, Ordering::SeqCst);
                    }
                }
            }
        }
        self.inner.wake.notify_all();
    }

    pub fn cancel(&self) {
        self.cancel_request(None);
    }

    /// Encerra de forma segura a sessão persistente e impede processos órfãos.
    pub fn shutdown(&self) {
        {
            let mut guard = lock_or_recover(&self.inner.mailbox);
            guard.shutdown = true;
            if let Some(flag) = guard.active_cancel.as_ref() {
                flag.store(true, Ordering::SeqCst);
            }
            if let Some(stale) = guard.interactive.take() {
                let _ = stale.reply.send(Err("Análise cancelada.".into()));
            }
            if let Some(stale) = guard.background.take() {
                let _ = stale.reply.send(Err("Análise cancelada.".into()));
            }
            if let Some(probe) = guard.probe.take() {
                let _ = probe
                    .reply
                    .send(Err("A engine está sendo encerrada.".into()));
            }
            self.inner.wake.notify_all();
        }
        let handle = lock_or_recover(&self.inner.worker_handle).take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

impl Drop for EngineServiceInner {
    fn drop(&mut self) {
        {
            let mut guard = lock_or_recover(&self.mailbox);
            guard.shutdown = true;
            if let Some(flag) = guard.active_cancel.as_ref() {
                flag.store(true, Ordering::SeqCst);
            }
            self.wake.notify_all();
        }
        if let Some(handle) = lock_or_recover(&self.worker_handle).take() {
            let _ = handle.join();
        }
    }
}

enum NextWork {
    Search(QueuedJob),
    Probe(ProbeJob),
    Shutdown,
}

fn worker_loop(inner: Arc<EngineServiceInner>) {
    let mut active_session: Option<ActiveSession> = None;

    loop {
        let next = {
            let mut guard = lock_or_recover(&inner.mailbox);
            loop {
                if guard.shutdown {
                    break NextWork::Shutdown;
                }
                if let Some(job) = guard.interactive.take() {
                    guard.active_id = Some(job.request_id);
                    guard.active_priority = Some(job.priority);
                    guard.active_cancel = Some(Arc::clone(&job.cancel));
                    guard.status.active_request_id = Some(job.request_id);
                    guard.status.active_priority = Some("interactive".into());
                    break NextWork::Search(job);
                }
                if let Some(probe) = guard.probe.take() {
                    break NextWork::Probe(probe);
                }
                if let Some(job) = guard.background.take() {
                    guard.active_id = Some(job.request_id);
                    guard.active_priority = Some(job.priority);
                    guard.active_cancel = Some(Arc::clone(&job.cancel));
                    guard.status.active_request_id = Some(job.request_id);
                    guard.status.active_priority = Some("background".into());
                    break NextWork::Search(job);
                }
                guard = inner
                    .wake
                    .wait(guard)
                    .unwrap_or_else(|poison| poison.into_inner());
            }
        };

        match next {
            NextWork::Shutdown => {
                if let Some(mut session) = active_session.take() {
                    session.session.terminate();
                }
                let mut guard = lock_or_recover(&inner.mailbox);
                guard.status.session_alive = false;
                guard.status.pid = None;
                guard.status.active_request_id = None;
                guard.status.active_priority = None;
                return;
            }
            NextWork::Probe(probe) => {
                let result = ensure_session(&inner, &mut active_session, &probe.executable, None)
                    .map(|session| EngineIdentity {
                        engine_name: session.engine_name.clone(),
                        nnue_network: session.nnue_network.clone(),
                    });
                sync_status(&inner, active_session.as_ref());
                let _ = probe.reply.send(result);
            }
            NextWork::Search(mut job) => {
                let outcome = execute_job(&inner, &mut active_session, &mut job);
                {
                    let mut guard = lock_or_recover(&inner.mailbox);
                    guard.active_id = None;
                    guard.active_priority = None;
                    guard.active_cancel = None;
                    guard.status.active_request_id = None;
                    guard.status.active_priority = None;
                    if outcome.is_ok() {
                        guard.status.searches_completed += 1;
                    }
                }
                sync_status(&inner, active_session.as_ref());
                if let Some(cb) = job.on_event.as_mut() {
                    match &outcome {
                        Ok(analysis) => cb(AnalysisStreamEvent::Completed {
                            request_id: job.request_id,
                            analysis: analysis.clone(),
                        }),
                        Err(message) if message == "Análise cancelada." => {
                            cb(AnalysisStreamEvent::Cancelled {
                                request_id: job.request_id,
                            })
                        }
                        Err(message) => cb(AnalysisStreamEvent::Error {
                            request_id: job.request_id,
                            message: message.clone(),
                        }),
                    }
                }
                let _ = job.reply.send(outcome);
            }
        }
    }
}

fn sync_status(inner: &EngineServiceInner, active: Option<&ActiveSession>) {
    let mut guard = lock_or_recover(&inner.mailbox);
    match active {
        Some(session) => {
            guard.status.session_alive = true;
            guard.status.engine_name = Some(session.engine_name.clone());
            guard.status.nnue_network = session.nnue_network.clone();
            guard.status.executable = Some(session.executable.clone());
            guard.status.pid = session.session.pid();
        }
        None => {
            guard.status.session_alive = false;
            guard.status.pid = None;
        }
    }
}

fn ensure_session<'a>(
    inner: &EngineServiceInner,
    slot: &'a mut Option<ActiveSession>,
    executable: &str,
    cancel: Option<&AtomicBool>,
) -> AppResult<&'a mut ActiveSession> {
    let needs_restart = match slot.as_mut() {
        Some(existing) => existing.executable != executable || !existing.session.is_alive(),
        None => true,
    };
    if needs_restart {
        let had_previous = slot.is_some();
        if let Some(mut old) = slot.take() {
            old.session.terminate();
        }
        let fresh = ActiveSession::start_and_handshake(&*inner.backend, executable, cancel)?;
        if had_previous {
            lock_or_recover(&inner.mailbox).status.restarts += 1;
        }
        *slot = Some(fresh);
    }
    Ok(slot.as_mut().expect("sessão ativa garantida"))
}

fn execute_job(
    inner: &EngineServiceInner,
    slot: &mut Option<ActiveSession>,
    job: &mut QueuedJob,
) -> AppResult<Analysis> {
    if is_cancelled(Some(&job.cancel), job.external_cancel.as_deref()) {
        return Err("Análise cancelada.".into());
    }

    // Tenta reutilizar sessão existente; se ela morreu inesperadamente antes do comando, tenta 1 reinício automático.
    let mut attempt = 0;
    loop {
        attempt += 1;
        let session = ensure_session(inner, slot, &job.executable, Some(&job.cancel))?;
        sync_status(inner, Some(session));

        match run_search_on_session(session, job) {
            Ok(analysis) => return Ok(analysis),
            Err(SearchFailure::Cancelled) => {
                // Drena `bestmove` após `stop` para manter a sessão persistente limpa sem respostas obsoletas.
                let healthy = slot
                    .as_mut()
                    .is_some_and(ActiveSession::drain_until_bestmove);
                if !healthy {
                    if let Some(mut broken) = slot.take() {
                        broken.session.terminate();
                    }
                    lock_or_recover(&inner.mailbox).status.restarts += 1;
                }
                return Err("Análise cancelada.".into());
            }
            Err(SearchFailure::SessionBroken(message)) => {
                if let Some(mut broken) = slot.take() {
                    broken.session.terminate();
                }
                lock_or_recover(&inner.mailbox).status.restarts += 1;
                if attempt == 1 && !is_cancelled(Some(&job.cancel), job.external_cancel.as_deref())
                {
                    continue;
                }
                return Err(message);
            }
            Err(SearchFailure::Timeout(message)) => {
                // Em timeout, tenta encerrar a busca com `stop`; se não drenar `bestmove`, descarta a sessão.
                let healthy = slot
                    .as_mut()
                    .is_some_and(ActiveSession::drain_until_bestmove);
                if !healthy {
                    if let Some(mut broken) = slot.take() {
                        broken.session.terminate();
                    }
                    lock_or_recover(&inner.mailbox).status.restarts += 1;
                }
                return Err(message);
            }
        }
    }
}

enum SearchFailure {
    Cancelled,
    Timeout(String),
    SessionBroken(String),
}

fn run_search_on_session(
    session: &mut ActiveSession,
    job: &mut QueuedJob,
) -> Result<Analysis, SearchFailure> {
    let cancel = Some(&*job.cancel);
    let external = job.external_cancel.as_deref();

    // Limpa qualquer linha residual antes de iniciar uma nova busca.
    session.session.try_drain();

    if let Err(err) = session.configure(job.options, job.new_game, cancel, external) {
        return Err(classify_error(err));
    }

    if let Some(cb) = job.on_event.as_mut() {
        cb(AnalysisStreamEvent::Started {
            request_id: job.request_id,
            engine: session.engine_name.clone(),
            nnue_network: session.nnue_network.clone(),
        });
    }

    if let Err(err) = session.session.send_line(&job.position_cmd) {
        return Err(SearchFailure::SessionBroken(err));
    }
    let go_cmd = format_go_command(job.options);
    if let Err(err) = session.session.send_line(&go_cmd) {
        return Err(SearchFailure::SessionBroken(err));
    }

    let started = Instant::now();
    let deadline = started + Duration::from_millis(u64::from(job.options.time_ms) + 2_500);
    let mut tracker = MultiPvTracker::default();
    let mut last_stream_at = Instant::now() - Duration::from_millis(STREAM_THROTTLE_MS);
    let mut last_stream_depth = 0u32;

    loop {
        let line = match read_line_until(&mut *session.session, deadline, cancel, external) {
            Ok(line) => line,
            Err(err) => return Err(classify_error(err)),
        };

        if let Some(nnue) = parse_nnue_from_line(&line) {
            session.nnue_network = Some(nnue);
        }

        if let Some(best_raw) = line.strip_prefix("bestmove ") {
            let best_move = best_raw
                .split_whitespace()
                .next()
                .filter(|value| is_valid_uci_move(value))
                .map(str::to_owned);
            let latest_nodes = tracker.latest_nodes;
            let latest_nps = tracker.latest_nps;
            let latest_seldepth = tracker.latest_seldepth;
            let lines = tracker.finalize(best_move.as_deref());
            let depth = lines.first().map_or(0, |line| line.depth);
            let nodes = lines.first().and_then(|line| line.nodes).or(latest_nodes);
            let nps = lines.first().and_then(|line| line.nps).or(latest_nps);
            let seldepth = lines
                .first()
                .and_then(|line| line.seldepth)
                .or(latest_seldepth);
            return Ok(Analysis {
                request_id: job.request_id,
                engine: session.engine_name.clone(),
                nnue_network: session.nnue_network.clone(),
                best_move,
                depth,
                seldepth,
                nodes,
                nps,
                elapsed_ms: started.elapsed().as_millis() as u64,
                lines,
            });
        }

        if let Some(info) = parse_info(&line).filter(|info| info.rank <= job.options.multi_pv) {
            let info_depth = info.depth;
            tracker.record(info);
            if let Some(cb) = job.on_event.as_mut() {
                let now = Instant::now();
                let should_emit = info_depth > last_stream_depth
                    || now.duration_since(last_stream_at)
                        >= Duration::from_millis(STREAM_THROTTLE_MS);
                if should_emit {
                    let snapshot = tracker.snapshot(None);
                    if let Some(main) = snapshot.first() {
                        last_stream_at = now;
                        last_stream_depth = main.depth;
                        cb(AnalysisStreamEvent::Progress {
                            request_id: job.request_id,
                            engine: session.engine_name.clone(),
                            nnue_network: session.nnue_network.clone(),
                            depth: main.depth,
                            seldepth: main.seldepth.or(tracker.latest_seldepth),
                            nodes: main.nodes.or(tracker.latest_nodes),
                            nps: main.nps.or(tracker.latest_nps),
                            elapsed_ms: started.elapsed().as_millis() as u64,
                            best_move: main.pv.first().cloned(),
                            lines: snapshot,
                        });
                    }
                }
            }
        }
    }
}

fn classify_error(message: String) -> SearchFailure {
    if message == "Análise cancelada." {
        SearchFailure::Cancelled
    } else if message.contains("tempo limite") {
        SearchFailure::Timeout(message)
    } else {
        SearchFailure::SessionBroken(message)
    }
}

/// Compatibilidade direta para chamadas síncronas/testes de integração.
pub fn analyze(
    executable: &str,
    fen: &str,
    options: Options,
    history: Option<&PositionHistory>,
    cancelled: &AtomicBool,
) -> AppResult<Analysis> {
    let slot = EngineSlot::default();
    let cancel_arc = Arc::new(AtomicBool::new(cancelled.load(Ordering::SeqCst)));
    let res = if cancel_arc.load(Ordering::SeqCst) {
        Err("Análise cancelada.".into())
    } else {
        slot.search(SearchRequest {
            request_id: None,
            executable: executable.to_owned(),
            fen: fen.to_owned(),
            history: history.cloned(),
            options,
            priority: SearchPriority::Interactive,
            new_game: false,
            external_cancel: Some(cancel_arc),
            on_event: None,
        })
    };
    slot.shutdown();
    res
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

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
    }

    #[test]
    fn parses_mate_centipawn_wdl_and_terminal_positions() {
        let line = parse_info(
            "info depth 12 seldepth 18 multipv 2 score cp -42 upperbound wdl 100 500 400 nodes 1234 nps 5678 time 25 pv d7d5 e2e4",
        )
        .unwrap();
        assert_eq!(line.depth, 12);
        assert_eq!(line.seldepth, Some(18));
        assert_eq!(line.rank, 2);
        assert_eq!(line.score, Score::Cp(-42));
        assert_eq!(line.bound, Some(Bound::Upper));
        assert_eq!(line.wdl, Some([100, 500, 400]));
        assert_eq!(line.time_ms, Some(25));
        assert_eq!(
            parse_info("info depth 0 score mate 0").unwrap().score,
            Score::Mate(0)
        );
        assert!(parse_info("info string NNUE evaluation using nn-abc.nnue").is_none());
        assert_eq!(
            parse_nnue_from_line("option name EvalFile type string default nn-1c0000000000.nnue"),
            Some("nn-1c0000000000.nnue".to_owned())
        );
    }

    #[test]
    fn preserves_complete_multipv_snapshot_and_exact_scores() {
        let mut tracker = MultiPvTracker::default();
        tracker.record(parse_info("info depth 17 multipv 1 score cp 30 pv e2e4").unwrap());
        tracker.record(parse_info("info depth 17 multipv 2 score cp 25 pv d2d4").unwrap());
        tracker.record(parse_info("info depth 17 multipv 3 score cp 15 pv g1f3").unwrap());
        tracker
            .record(parse_info("info depth 17 multipv 1 score cp 90 lowerbound pv e2e4").unwrap());
        tracker.record(parse_info("info depth 18 multipv 1 score cp 34 pv e2e4").unwrap());

        let finalized = tracker.finalize(Some("e2e4"));
        assert_eq!(finalized.len(), 3);
        assert_eq!(finalized[0].depth, 17);
        assert_eq!(finalized[0].score, Score::Cp(30));
        assert_eq!(finalized[0].bound, None);
    }

    // Backend determinístico em memória para testar sessão persistente, crash, timeout e opções.
    struct MockBackend {
        starts: Arc<AtomicU64>,
        crash_first_go: AtomicBool,
        delay_ms: u64,
        commands_log: Arc<Mutex<Vec<String>>>,
    }

    impl MockBackend {
        fn new(crash_first_go: bool, delay_ms: u64) -> Self {
            Self {
                starts: Arc::new(AtomicU64::new(0)),
                crash_first_go: AtomicBool::new(crash_first_go),
                delay_ms,
                commands_log: Arc::new(Mutex::new(Vec::new())),
            }
        }
    }

    struct MockSession {
        out: VecDeque<String>,
        alive: bool,
        crash_on_go: bool,
        delay_ms: u64,
        searching: bool,
        search_ready_at: Option<Instant>,
        last_move_score: i32,
        log: Arc<Mutex<Vec<String>>>,
    }

    impl EngineBackend for MockBackend {
        fn name(&self) -> &'static str {
            "mock-uci"
        }
        fn validate_target(&self, _executable: &str) -> AppResult<()> {
            Ok(())
        }
        fn start(&self, _config: &BackendLaunchConfig) -> AppResult<Box<dyn EngineSession>> {
            self.starts.fetch_add(1, Ordering::SeqCst);
            let crash = self.crash_first_go.swap(false, Ordering::SeqCst);
            Ok(Box::new(MockSession {
                out: VecDeque::new(),
                alive: true,
                crash_on_go: crash,
                delay_ms: self.delay_ms,
                searching: false,
                search_ready_at: None,
                last_move_score: 28,
                log: Arc::clone(&self.commands_log),
            }))
        }
    }

    impl EngineSession for MockSession {
        fn send_line(&mut self, command: &str) -> AppResult<()> {
            self.log.lock().unwrap().push(command.to_owned());
            if !self.alive {
                return Err("mock encerrado".into());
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
                    .push_back("option name EvalFile type string default nn-mock.nnue".into());
                self.out.push_back("uciok".into());
            } else if command == "isready" {
                self.out.push_back("readyok".into());
            } else if command.starts_with("position ") {
                self.last_move_score = if command.contains("e2e4") { -18 } else { 32 };
            } else if command.starts_with("go ") {
                if self.crash_on_go {
                    self.alive = false;
                    return Ok(());
                }
                self.searching = true;
                self.search_ready_at = Some(Instant::now() + Duration::from_millis(self.delay_ms));
                self.out.push_back(format!(
                    "info depth 10 seldepth 14 multipv 1 score cp {} wdl 300 500 200 nodes 4000 nps 400000 pv e2e4 e7e5",
                    self.last_move_score
                ));
            } else if command == "stop" {
                if self.searching {
                    self.searching = false;
                    self.search_ready_at = None;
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
            if self.searching {
                if let Some(ready) = self.search_ready_at {
                    if Instant::now() >= ready {
                        self.searching = false;
                        self.search_ready_at = None;
                        self.out.push_back(format!(
                            "info depth 14 seldepth 20 multipv 1 score cp {} wdl 310 490 200 nodes 12000 nps 600000 pv e2e4 e7e5",
                            self.last_move_score
                        ));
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
            Some(9999)
        }

        fn terminate(&mut self) {
            self.alive = false;
        }
    }

    #[test]
    fn reuses_persistent_session_and_applies_option_diffs_only() {
        let backend = Arc::new(MockBackend::new(false, 10));
        let slot = EngineSlot::with_backend(backend.clone());
        let opts = Options {
            depth: 14,
            time_ms: 1000,
            nodes: None,
            multi_pv: 2,
            threads: 1,
            hash_mb: 32,
        };
        let mut streamed_ids = Vec::new();
        let req1 = slot.next_request_id();
        let first = slot
            .search(SearchRequest {
                request_id: Some(req1),
                executable: "mock.exe".into(),
                fen: START.into(),
                history: None,
                options: opts,
                priority: SearchPriority::Interactive,
                new_game: false,
                external_cancel: None,
                on_event: Some(Box::new({
                    let mut ids = Vec::new();
                    move |event| {
                        let id = match event {
                            AnalysisStreamEvent::Started { request_id, .. }
                            | AnalysisStreamEvent::Progress { request_id, .. }
                            | AnalysisStreamEvent::Completed { request_id, .. }
                            | AnalysisStreamEvent::Cancelled { request_id }
                            | AnalysisStreamEvent::Error { request_id, .. } => request_id,
                        };
                        ids.push(id);
                    }
                })),
            })
            .unwrap();
        streamed_ids.push(first.request_id);
        assert_eq!(first.engine, "MockStockfish 19");
        assert_eq!(first.nnue_network.as_deref(), Some("nn-mock.nnue"));
        assert_eq!(backend.starts.load(Ordering::SeqCst), 1);

        // Segunda busca com mesmas opções reutiliza o mesmo processo sem reenviar setoption.
        let second = slot
            .search(SearchRequest {
                request_id: None,
                executable: "mock.exe".into(),
                fen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1".into(),
                history: Some(PositionHistory {
                    root_fen: START.into(),
                    moves: vec!["e2e4".into()],
                }),
                options: opts,
                priority: SearchPriority::Interactive,
                new_game: false,
                external_cancel: None,
                on_event: None,
            })
            .unwrap();
        assert_eq!(backend.starts.load(Ordering::SeqCst), 1);
        assert_eq!(second.lines[0].score, Score::Cp(-18));

        // Terceira busca mudando Hash e pedindo ucinewgame aplica somente Hash + ucinewgame.
        let mut opts2 = opts;
        opts2.hash_mb = 64;
        slot.search(SearchRequest {
            request_id: None,
            executable: "mock.exe".into(),
            fen: START.into(),
            history: None,
            options: opts2,
            priority: SearchPriority::Interactive,
            new_game: true,
            external_cancel: None,
            on_event: None,
        })
        .unwrap();
        assert_eq!(backend.starts.load(Ordering::SeqCst), 1);
        let log = backend.commands_log.lock().unwrap();
        assert_eq!(log.iter().filter(|cmd| *cmd == "uci").count(), 1);
        assert_eq!(
            log.iter()
                .filter(|cmd| cmd.starts_with("setoption name Hash value 64"))
                .count(),
            1
        );
        assert_eq!(log.iter().filter(|cmd| *cmd == "ucinewgame").count(), 1);
        drop(log);
        slot.shutdown();
    }

    #[test]
    fn recovers_automatically_after_engine_crash() {
        let backend = Arc::new(MockBackend::new(true, 10));
        let slot = EngineSlot::with_backend(backend.clone());
        let opts = Options {
            depth: 12,
            time_ms: 1000,
            nodes: None,
            multi_pv: 1,
            threads: 1,
            hash_mb: 32,
        };
        let result = slot
            .search(SearchRequest {
                request_id: None,
                executable: "mock.exe".into(),
                fen: START.into(),
                history: None,
                options: opts,
                priority: SearchPriority::Interactive,
                new_game: false,
                external_cancel: None,
                on_event: None,
            })
            .unwrap();
        assert_eq!(result.best_move.as_deref(), Some("e2e4"));
        assert_eq!(backend.starts.load(Ordering::SeqCst), 2);
        assert!(slot.status().restarts >= 1);
        slot.shutdown();
    }

    #[test]
    fn preempts_background_search_when_interactive_arrives_without_stale_leak() {
        let backend = Arc::new(MockBackend::new(false, 400));
        let slot = EngineSlot::with_backend(backend.clone());
        let opts = Options {
            depth: 14,
            time_ms: 2000,
            nodes: None,
            multi_pv: 1,
            threads: 1,
            hash_mb: 32,
        };
        let slot_bg = slot.clone();
        let bg_handle = thread::spawn(move || {
            slot_bg.search(SearchRequest {
                request_id: Some(100),
                executable: "mock.exe".into(),
                fen: START.into(),
                history: None,
                options: opts,
                priority: SearchPriority::Background,
                new_game: false,
                external_cancel: None,
                on_event: None,
            })
        });
        thread::sleep(Duration::from_millis(50));
        let interactive_res = slot
            .search(SearchRequest {
                request_id: Some(200),
                executable: "mock.exe".into(),
                fen: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1".into(),
                history: Some(PositionHistory {
                    root_fen: START.into(),
                    moves: vec!["e2e4".into()],
                }),
                options: opts,
                priority: SearchPriority::Interactive,
                new_game: false,
                external_cancel: None,
                on_event: None,
            })
            .unwrap();
        let bg_res = bg_handle.join().unwrap();
        assert_eq!(bg_res.unwrap_err(), "Análise cancelada.");
        assert_eq!(interactive_res.request_id, 200);
        assert_eq!(interactive_res.lines[0].score, Score::Cp(-18));
        // Processo persistente mantido sem precisar reiniciar após `stop` limpo.
        assert_eq!(backend.starts.load(Ordering::SeqCst), 1);
        slot.shutdown();
    }

    #[test]
    fn android_backend_rejects_exe_and_accepts_only_libstockfish_so() {
        let dir = tempfile::tempdir().unwrap();
        let fake_exe = dir.path().join("stockfish.exe");
        let fake_so = dir.path().join("libstockfish.so");
        std::fs::write(&fake_exe, b"not-android").unwrap();
        std::fs::write(&fake_so, b"elf-placeholder").unwrap();

        assert!(AndroidNativeLibraryBackend::validate_android_library_path(
            fake_exe.to_str().unwrap()
        )
        .is_err());
        assert!(
            AndroidNativeLibraryBackend::validate_android_library_path("libstockfish.so").is_err()
        );
        assert!(AndroidNativeLibraryBackend::validate_android_library_path(
            fake_so.to_str().unwrap()
        )
        .is_ok());
    }
}
