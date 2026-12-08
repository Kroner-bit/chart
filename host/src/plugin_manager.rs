use crate::bus::{BusEvent, MessageBus};
use crate::process_monitor::ProcessRegistry;
use crossbeam_channel::{unbounded, Receiver, Sender};
use plugin_api::{decode_payload, encode_payload, PythonIpcMessage, RunnerMessage, UiNode};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

/// A plugin discovered in the fixed plugin folder.
#[derive(Debug, Clone)]
pub struct PluginEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_python: bool,
}

/// The one and only plugin folder the host uses: `plugins` next to the
/// running executable. Created on startup if missing.
pub fn plugin_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("plugins")
}

/// Lists every loadable plugin in the plugin folder (.dll/.so/.py).
pub fn available_plugins() -> Vec<PluginEntry> {
    let dir = plugin_dir();
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Some(entry) = entry_for(path) {
                out.push(entry);
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Describes a plugin file, or `None` if it is not a plugin.
pub fn entry_for(path: PathBuf) -> Option<PluginEntry> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    let is_python = match ext.as_deref() {
        Some("dll") | Some("so") => false,
        Some("py") => true,
        _ => return None,
    };
    Some(PluginEntry {
        name: plugin_name(&path),
        path,
        is_python,
    })
}

/// Display name / owner id of a plugin: its file stem.
fn plugin_name(path: &Path) -> String {
    path.file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Lowercased path, the key for case-insensitive duplicate detection.
fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

#[derive(Debug, Clone)]
pub enum UiCommand {
    OpenWebview {
        owner: String,
        panel_id: String,
        title: String,
        url_or_html: String,
        is_html: bool,
    },
    /// Create or update a native panel rendered with the shared UI kit.
    RenderPanel {
        owner: String,
        panel_id: String,
        title: String,
        root: UiNode,
    },
    /// Close one panel (native or WebView) of `owner`.
    ClosePanel { owner: String, panel_id: String },
    /// Close every panel opened by `owner` (plugin unloaded or exited).
    ClosePluginPanels { owner: String },
    /// A plugin process exited on its own: forget it and close its panels.
    PluginExited { owner: String, pid: u32 },
    /// A plugin added an entry to the Window menu.
    MenuItem {
        owner: String,
        item_id: String,
        label: String,
        panel_id: Option<String>,
    },
}

/// Services shared by every plugin.
#[derive(Clone)]
pub struct HostContext {
    pub bus: MessageBus,
    pub processes: ProcessRegistry,
    pub ui_tx: Sender<UiCommand>,
}

/// A plugin currently running in the host.
#[derive(Debug, Clone)]
pub struct LoadedPlugin {
    /// Lowercased path, unique key for duplicate-load prevention.
    pub key: String,
    pub name: String,
    pub path: PathBuf,
    pub is_python: bool,
    /// Process id. Every plugin, Python or Rust, runs in its own process.
    pub pid: Option<u32>,
    /// Bus topics this Rust plugin subscribed to (shown in the plugin list).
    pub topics: Arc<Mutex<Vec<String>>>,
    /// Control channel to a Rust plugin's runner (used for shutdown).
    pub control: Option<Arc<Mutex<TcpStream>>>,
}

/// Result of a Rust plugin start, delivered back to the UI thread.
struct LoadDone {
    key: String,
    name: String,
    result: Result<LoadedPlugin, String>,
}

pub struct PluginManager {
    host: HostContext,
    pub loaded: Vec<LoadedPlugin>,
    /// Keys of plugins that are starting in the background.
    pending: Vec<String>,
    /// Paths loaded this session. Saved by the host and reloaded at startup.
    autostart: Vec<PathBuf>,
    done_tx: Sender<LoadDone>,
    done_rx: Receiver<LoadDone>,
}

impl PluginManager {
    pub fn new(bus: MessageBus, processes: ProcessRegistry, ui_tx: Sender<UiCommand>) -> Self {
        let (done_tx, done_rx) = unbounded();
        Self {
            host: HostContext {
                bus,
                processes,
                ui_tx,
            },
            loaded: Vec::new(),
            pending: Vec::new(),
            autostart: Vec::new(),
            done_tx,
            done_rx,
        }
    }

    /// True if a plugin with this path is loaded.
    pub fn is_loaded(&self, path: &Path) -> bool {
        let key = path_key(path);
        self.loaded.iter().any(|p| p.key == key)
    }

    /// True while a plugin with this path is starting.
    pub fn is_pending(&self, path: &Path) -> bool {
        self.pending.contains(&path_key(path))
    }

    /// Paths to load again at the next start (the saved session).
    pub fn autostart_paths(&self) -> Vec<PathBuf> {
        self.autostart.clone()
    }

    /// Restores the saved session: these paths are offered to `autostart`.
    pub fn set_autostart(&mut self, paths: Vec<PathBuf>) {
        self.autostart = paths;
    }

    /// Loads every saved plugin that is not running yet. Called once at
    /// startup. Returns the number of plugins that were started.
    pub fn autostart(&mut self) -> usize {
        let mut started = 0;
        for path in self.autostart.clone() {
            let Some(entry) = entry_for(path) else { continue };
            match self.load(&entry) {
                Ok(()) => started += 1,
                Err(e) => tracing::warn!(path = %entry.path.display(), error = %e, "Autostart skipped"),
            }
        }
        started
    }

    fn remember(&mut self, path: &Path) {
        if !self.autostart.iter().any(|p| path_key(p) == path_key(path)) {
            self.autostart.push(path.to_path_buf());
        }
    }

    /// Starts a plugin. Python plugins start immediately; Rust plugins start
    /// in the background and appear in `loaded` once `poll` reports them.
    pub fn load(&mut self, entry: &PluginEntry) -> Result<(), String> {
        let path = entry.path.to_string_lossy().into_owned();
        if entry.is_python {
            self.load_python_plugin(&path)
        } else {
            self.start_rust_plugin(&path)
        }
    }

    /// Applies finished background starts. Returns status messages for the UI.
    pub fn poll(&mut self) -> Vec<String> {
        let mut messages = Vec::new();
        while let Ok(done) = self.done_rx.try_recv() {
            self.pending.retain(|k| k != &done.key);
            match done.result {
                Ok(plugin) => {
                    self.remember(&plugin.path);
                    self.loaded.push(plugin);
                    messages.push(format!("Plugin '{}' loaded", done.name));
                }
                Err(e) => messages.push(format!("Error: {}: {e}", done.name)),
            }
        }
        messages
    }

    fn start_rust_plugin(&mut self, path: &str) -> Result<(), String> {
        let path_buf = PathBuf::from(path);
        let key = path_key(&path_buf);
        if self.loaded.iter().any(|p| p.key == key) || self.pending.contains(&key) {
            tracing::warn!(path = %path, "Rust plugin: refused - already loaded or starting");
            return Err(format!("Plugin is already loaded: {path}"));
        }
        let name = plugin_name(&path_buf);
        tracing::info!(path = %path, "Rust plugin: starting in its own process");
        self.pending.push(key.clone());

        let host = self.host.clone();
        let done_tx = self.done_tx.clone();
        thread::spawn(move || {
            let result = start_runner(host, name.clone(), path_buf);
            let _ = done_tx.send(LoadDone { key, name, result });
        });
        Ok(())
    }

    /// Unloads a plugin by path. Rust plugins get a shutdown message and are
    /// force-killed if they do not exit; Python plugins are killed directly.
    /// Every panel the plugin opened is closed, and the plugin is removed
    /// from the saved session.
    pub fn unload_plugin(&mut self, path: &Path) -> Result<(), String> {
        let key = path_key(path);
        let pos = self
            .loaded
            .iter()
            .position(|p| p.key == key)
            .ok_or_else(|| format!("Plugin is not loaded: {}", path.display()))?;
        let plugin = self.loaded.remove(pos);
        self.autostart.retain(|p| path_key(p) != key);

        self.host.bus.unsubscribe_owner(&plugin.name);
        self.stop_process(&plugin);
        let _ = self.host.ui_tx.send(UiCommand::ClosePluginPanels {
            owner: plugin.name.clone(),
        });
        Ok(())
    }

    /// Stops one plugin process: asks a runner to shut down, then kills it
    /// if it is still alive shortly after.
    fn stop_process(&self, plugin: &LoadedPlugin) {
        if let Some(control) = &plugin.control {
            let _ = send_to(control, &RunnerMessage::Shutdown);
        }
        if let Some(pid) = plugin.pid {
            tracing::info!(plugin = %plugin.name, pid = pid, "Plugin: stopping process");
            let processes = self.host.processes.clone();
            let grace = if plugin.is_python { 0 } else { 1500 };
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(grace));
                if processes.list().iter().any(|p| p.pid == pid) {
                    processes.kill_process(pid);
                }
            });
        }
    }

    /// Stops every plugin because the host is exiting. The saved session is
    /// kept, so the plugins start again with the host.
    pub fn shutdown_all(&mut self) {
        let plugins = self.loaded.clone();
        for plugin in &plugins {
            self.host.bus.unsubscribe_owner(&plugin.name);
            if let Some(control) = &plugin.control {
                let _ = send_to(control, &RunnerMessage::Shutdown);
            }
        }
        // Give the runners a moment to run plugin_shutdown, then make sure
        // nothing outlives the host (the job object covers a hard crash).
        thread::sleep(Duration::from_millis(400));
        for plugin in &plugins {
            if let Some(pid) = plugin.pid {
                self.host.processes.kill_process(pid);
            }
        }
        self.loaded.clear();
    }

    /// Removes a plugin whose process exited on its own. Matching on the PID
    /// keeps a late exit notice from an unloaded instance from removing a
    /// freshly reloaded one. Returns true if something was removed.
    /// The plugin stays in the saved session.
    pub fn forget(&mut self, owner: &str, pid: u32) -> bool {
        let before = self.loaded.len();
        self.loaded
            .retain(|p| !(p.name == owner && p.pid == Some(pid)));
        let removed = self.loaded.len() != before;
        if removed {
            self.host.bus.unsubscribe_owner(owner);
            tracing::info!(plugin = %owner, pid = pid, "Plugin removed from loaded list (process exited)");
        }
        removed
    }

    /// Searches for a working Python interpreter. Plain `python` is often the
    /// Microsoft Store stub on Windows, which exits with 9009 immediately, so
    /// each candidate is probed by actually running it.
    fn find_python() -> Option<(String, Vec<String>)> {
        let candidates: Vec<(String, Vec<String>)> = vec![
            ("python".to_string(), vec![]),
            ("py".to_string(), vec!["-3".to_string()]),
            ("python3".to_string(), vec![]),
        ];
        for (program, prefix) in candidates {
            let mut probe = Command::new(&program);
            probe.args(&prefix).arg("-c").arg("print('probe_ok')");
            no_window(&mut probe);
            if let Ok(output) = probe.output() {
                if output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains("probe_ok")
                {
                    tracing::info!(interpreter = %program, args = ?prefix, "Python plugin: interpreter found");
                    return Some((program, prefix));
                }
            }
        }
        tracing::error!(
            "Python plugin: no working Python interpreter found (tried python, py -3, python3). \
             Install Python or fix the Microsoft Store app execution alias for 'python'."
        );
        None
    }

    pub fn load_python_plugin(&mut self, script_path: &str) -> Result<(), String> {
        let path_buf = PathBuf::from(script_path);
        let key = path_key(&path_buf);
        if self.loaded.iter().any(|p| p.key == key) {
            tracing::warn!(path = %script_path, "Python plugin: refused - already loaded");
            return Err(format!("Plugin is already loaded: {script_path}"));
        }

        static PYTHON: OnceLock<Option<(String, Vec<String>)>> = OnceLock::new();
        let (program, prefix_args) = PYTHON.get_or_init(Self::find_python).clone().ok_or_else(|| {
            "No working Python interpreter found (python / py -3 / python3). \
             Install Python, or disable the Microsoft Store app execution alias for 'python'."
                .to_string()
        })?;

        tracing::info!(path = %script_path, interpreter = %program, args = ?prefix_args, "Python plugin: spawning process");
        let mut command = Command::new(&program);
        command
            .args(&prefix_args)
            .arg("-u")
            .arg(script_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        no_window(&mut command);
        let mut child = command.spawn().map_err(|e| {
            tracing::error!(path = %script_path, error = %e, "Python plugin: failed to spawn python");
            format!("Failed to spawn python plugin: {e}")
        })?;
        kill_with_host(&child);

        let pid = child.id();
        let name = plugin_name(&path_buf);
        tracing::info!(path = %script_path, pid = pid, "Python plugin: process started");
        self.host
            .processes
            .register(pid, format!("Py: {name}"), "Host".to_string());
        self.loaded.push(LoadedPlugin {
            key,
            name: name.clone(),
            path: path_buf.clone(),
            is_python: true,
            pid: Some(pid),
            topics: Arc::new(Mutex::new(Vec::new())),
            control: None,
        });
        self.remember(&path_buf);

        let stdout = child.stdout.take().ok_or("Missing stdout")?;
        let mut stdin = child.stdin.take().ok_or("Missing stdin")?;

        let (py_tx, py_rx) = unbounded::<BusEvent>();
        let host = self.host.clone();

        // Writer thread: forwards subscribed bus events to Python stdin.
        thread::spawn(move || {
            for event in py_rx {
                let payload: serde_json::Value = serde_json::from_slice(&event.payload)
                    .unwrap_or_else(|_| {
                        serde_json::Value::String(String::from_utf8_lossy(&event.payload).into_owned())
                    });
                let msg = PythonIpcMessage::BusEvent {
                    sender: event.sender,
                    topic: event.topic,
                    payload,
                };
                if let Ok(line) = serde_json::to_string(&msg) {
                    if writeln!(stdin, "{line}").is_err() {
                        tracing::warn!(pid = pid, "Python plugin: stdin write failed (process probably exited), stopping event forwarding");
                        break;
                    }
                    let _ = stdin.flush();
                }
            }
        });

        // Reader thread: reads JSON commands from Python stdout.
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let Ok(msg) = serde_json::from_str::<PythonIpcMessage>(&line) else {
                    tracing::warn!(pid = pid, line = %line, "Python plugin: undecodable stdout line (expected one JSON object per line)");
                    continue;
                };
                let command = match msg {
                    PythonIpcMessage::BusPublish { topic, payload } => {
                        let bytes = serde_json::to_vec(&payload).unwrap_or_default();
                        host.bus.publish(name.clone(), topic, bytes);
                        None
                    }
                    PythonIpcMessage::BusSubscribe { topic } => {
                        host.bus.subscribe(name.clone(), topic, py_tx.clone());
                        None
                    }
                    PythonIpcMessage::RegisterProcess { pid: sub_pid, name: proc_name } => {
                        host.processes.register(sub_pid, proc_name, name.clone());
                        None
                    }
                    PythonIpcMessage::UnregisterProcess { pid: sub_pid } => {
                        host.processes.unregister(sub_pid);
                        None
                    }
                    PythonIpcMessage::OpenWebview {
                        panel_id,
                        title,
                        url_or_html,
                        is_html,
                    } => Some(UiCommand::OpenWebview {
                        owner: name.clone(),
                        panel_id,
                        title,
                        url_or_html,
                        is_html,
                    }),
                    PythonIpcMessage::UiRender {
                        panel_id,
                        title,
                        root,
                    } => Some(UiCommand::RenderPanel {
                        owner: name.clone(),
                        panel_id,
                        title,
                        root,
                    }),
                    PythonIpcMessage::ClosePanel { panel_id } => Some(UiCommand::ClosePanel {
                        owner: name.clone(),
                        panel_id,
                    }),
                    PythonIpcMessage::MenuItem {
                        item_id,
                        label,
                        panel_id,
                    } => Some(UiCommand::MenuItem {
                        owner: name.clone(),
                        item_id,
                        label,
                        panel_id: (!panel_id.is_empty()).then_some(panel_id),
                    }),
                    PythonIpcMessage::UiText { panel_id, text } => Some(UiCommand::RenderPanel {
                        owner: name.clone(),
                        title: panel_id.clone(),
                        panel_id,
                        root: UiNode::code(text),
                    }),
                    PythonIpcMessage::BusEvent { .. } => None,
                };
                if let Some(command) = command {
                    let _ = host.ui_tx.send(command);
                }
            }
            let exit_status = child.wait();
            tracing::info!(pid = pid, status = ?exit_status, "Python plugin: process exited");
            host.processes.unregister(pid);
            let _ = host.ui_tx.send(UiCommand::PluginExited {
                owner: name,
                pid,
            });
        });

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Process lifetime
// ---------------------------------------------------------------------------

/// On Windows, puts a child process into the host's job object so it cannot
/// outlive the host, even if the host crashes.
#[cfg(windows)]
fn kill_with_host(child: &Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, SetInformationJobObject,
        JobObjectExtendedLimitInformation, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    };

    static JOB: OnceLock<usize> = OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() {
            tracing::warn!("Could not create the plugin job object; plugins may outlive a crashing host");
            return 0;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const _,
            std::mem::size_of_val(&info) as u32,
        ) == 0
        {
            tracing::warn!("Could not configure the plugin job object");
        }
        handle as usize
    });

    if job != 0 {
        let ok = unsafe { AssignProcessToJobObject(job as _, child.as_raw_handle() as _) };
        if ok == 0 {
            tracing::warn!(pid = child.id(), "Could not add plugin process to the job object");
        }
    }
}

#[cfg(not(windows))]
fn kill_with_host(_child: &Child) {}

// ---------------------------------------------------------------------------
// Rust plugins: one runner process per DLL
// ---------------------------------------------------------------------------

/// Locates `plugin_runner` next to the host executable.
fn find_runner() -> Result<PathBuf, String> {
    let exe = if cfg!(windows) { "plugin_runner.exe" } else { "plugin_runner" };
    let path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(exe)))
        .ok_or("cannot locate the host directory")?;
    if path.exists() {
        Ok(path)
    } else {
        Err(format!(
            "{} not found - build the whole workspace (cargo build --workspace)",
            path.display()
        ))
    }
}

/// Keeps console windows from popping up when a helper process starts.
#[cfg(windows)]
fn no_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn no_window(_command: &mut Command) {}

/// Writes one protocol message to a runner. The lock is held only for the write.
fn send_to(control: &Arc<Mutex<TcpStream>>, msg: &RunnerMessage) -> std::io::Result<()> {
    let line = serde_json::to_string(msg).map_err(|e| std::io::Error::new(ErrorKind::Other, e))?;
    let mut stream = control.lock().unwrap_or_else(|e| e.into_inner());
    writeln!(stream, "{line}")?;
    stream.flush()
}

/// Forwards a plugin's console output to the log, line by line. Runs on its
/// own thread so a chatty plugin can never block the host.
fn forward_output<R: std::io::Read + Send + 'static>(name: String, pid: u32, pipe: R, stream: &'static str) {
    thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            tracing::info!(plugin = %name, pid = pid, stream = stream, "plugin output: {line}");
        }
    });
}

/// Starts a runner process, loads the DLL inside it and waits for `plugin_init`.
/// Runs on a background thread; never touches UI state.
fn start_runner(host: HostContext, name: String, path: PathBuf) -> Result<LoadedPlugin, String> {
    let runner = find_runner()?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("cannot open local port: {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("listener setup failed: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("listener address unavailable: {e}"))?
        .port();

    let mut command = Command::new(&runner);
    command
        .arg(port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    no_window(&mut command);
    let mut child = command
        .spawn()
        .map_err(|e| format!("failed to start plugin runner: {e}"))?;
    kill_with_host(&child);
    let pid = child.id();
    if let Some(out) = child.stdout.take() {
        forward_output(name.clone(), pid, out, "stdout");
    }
    if let Some(err) = child.stderr.take() {
        forward_output(name.clone(), pid, err, "stderr");
    }

    // The runner connects back to us; give it a few seconds.
    let deadline = Instant::now() + Duration::from_secs(10);
    let stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                if Instant::now() > deadline {
                    let _ = child.kill();
                    return Err("plugin runner did not connect in time".to_string());
                }
                thread::sleep(Duration::from_millis(5));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(format!("connection to plugin runner failed: {e}"));
            }
        }
    };
    stream
        .set_nonblocking(false)
        .map_err(|e| format!("socket setup failed: {e}"))?;
    stream.set_nodelay(true).ok();
    let read_half = stream
        .try_clone()
        .map_err(|e| format!("socket clone failed: {e}"))?;
    let control = Arc::new(Mutex::new(stream));

    let topics = Arc::new(Mutex::new(Vec::new()));
    let (py_tx, py_rx) = unbounded::<BusEvent>();
    let (loaded_tx, loaded_rx) = unbounded::<i32>();

    // Bus events for this plugin are written to its runner by this thread.
    {
        let control = control.clone();
        let name = name.clone();
        thread::spawn(move || {
            for event in py_rx {
                let msg = RunnerMessage::BusEvent {
                    sender: event.sender,
                    topic: event.topic,
                    payload: encode_payload(&event.payload),
                };
                if send_to(&control, &msg).is_err() {
                    tracing::debug!(plugin = %name, "bus writer stopped (runner gone)");
                    break;
                }
            }
        });
    }

    {
        let host = host.clone();
        let name = name.clone();
        let topics = topics.clone();
        thread::spawn(move || runner_reader(host, name, pid, child, read_half, py_tx, loaded_tx, topics));
    }

    send_to(&control, &RunnerMessage::Load { path: path.to_string_lossy().into_owned() })
        .map_err(|e| format!("could not send load request: {e}"))?;

    let code = match loaded_rx.recv_timeout(Duration::from_secs(10)) {
        Ok(code) => code,
        Err(_) => {
            host.processes.kill_process(pid);
            return Err("plugin did not finish loading (timeout)".to_string());
        }
    };
    if code != 0 {
        host.processes.kill_process(pid);
        return Err(format!("plugin_init returned error code {code}"));
    }

    host.processes
        .register(pid, format!("Rust: {name}"), "Host".to_string());
    tracing::info!(plugin = %name, pid = pid, "Rust plugin: loaded in its own process");

    Ok(LoadedPlugin {
        key: path_key(&path),
        name,
        path,
        is_python: false,
        pid: Some(pid),
        topics,
        control: Some(control),
    })
}

/// Reads one runner's messages until the process exits, then reports the exit.
#[allow(clippy::too_many_arguments)]
fn runner_reader(
    host: HostContext,
    name: String,
    pid: u32,
    mut child: Child,
    stream: TcpStream,
    bus_tx: Sender<BusEvent>,
    loaded_tx: Sender<i32>,
    topics: Arc<Mutex<Vec<String>>>,
) {
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        let Ok(msg) = serde_json::from_str::<RunnerMessage>(&line) else {
            tracing::warn!(plugin = %name, line = %line, "Rust plugin: undecodable message from runner");
            continue;
        };
        let command = match msg {
            RunnerMessage::Loaded { code } => {
                let _ = loaded_tx.send(code);
                None
            }
            RunnerMessage::Publish { topic, payload } => {
                host.bus.publish(name.clone(), topic, decode_payload(&payload));
                None
            }
            RunnerMessage::Subscribe { topic } => {
                topics.lock().unwrap_or_else(|e| e.into_inner()).push(topic.clone());
                host.bus.subscribe(name.clone(), topic, bus_tx.clone());
                None
            }
            RunnerMessage::RegisterProcess {
                pid: sub_pid,
                name: proc_name,
            } => {
                host.processes.register(sub_pid, proc_name, name.clone());
                None
            }
            RunnerMessage::UnregisterProcess { pid: sub_pid } => {
                host.processes.unregister(sub_pid);
                None
            }
            RunnerMessage::OpenWebview {
                panel_id,
                title,
                url_or_html,
                is_html,
            } => Some(UiCommand::OpenWebview {
                owner: name.clone(),
                panel_id,
                title,
                url_or_html,
                is_html,
            }),
            RunnerMessage::RenderPanel {
                panel_id,
                title,
                root,
            } => Some(UiCommand::RenderPanel {
                owner: name.clone(),
                panel_id,
                title,
                root,
            }),
            RunnerMessage::ClosePanel { panel_id } => Some(UiCommand::ClosePanel {
                owner: name.clone(),
                panel_id,
            }),
            RunnerMessage::MenuItem {
                item_id,
                label,
                panel_id,
            } => Some(UiCommand::MenuItem {
                owner: name.clone(),
                item_id,
                label,
                panel_id: (!panel_id.is_empty()).then_some(panel_id),
            }),
            // Host-to-runner messages never arrive in this direction.
            RunnerMessage::Load { .. } | RunnerMessage::BusEvent { .. } | RunnerMessage::Shutdown => {
                None
            }
        };
        if let Some(command) = command {
            let _ = host.ui_tx.send(command);
        }
    }

    let exit_status = child.wait();
    tracing::info!(plugin = %name, pid = pid, status = ?exit_status, "Rust plugin: process exited");
    host.processes.unregister(pid);
    let _ = host.ui_tx.send(UiCommand::PluginExited {
        owner: name,
        pid,
    });
}
