//! The Studio's launcher and agent as a child of this app: started when the app starts, stopped when it ends.
//!
//! The launcher is `bin/cozyclay.mjs`, started through its host contract (bin/host-contract.mjs): `--no-open`,
//! `--no-star`, `--no-update-check`, `--port <n>`, `COZYCLAY_DESKTOP=1` for the ready line and
//! `COZYCLAY_HOST_SECRET_FILE` so that its server answers only this app (bin/host-secret.mjs). The window talks to
//! it over a loopback socket inside this machine.
//!
//! A guard stands between the app and the launcher: this same binary run as `--sidecar-guard`. It starts the
//! launcher in a process group on Unix or a job on Windows. When the pipe from the app closes, even on a
//! crash, the guard stops the launcher and its descendants, including the scene kernel.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The first argument that makes this binary the guard instead of the app.
pub const GUARD_FLAG: &str = "--sidecar-guard";
/// How long the launcher may take to print its ready line.
const READY_WAIT: Duration = Duration::from_secs(90);
/// How long the launcher's group may take to end after it was asked to.
const STOP_WAIT: Duration = Duration::from_secs(5);

/// The running launcher of this app.
pub struct Sidecar {
    guard: Option<Child>,
    // Hold the project origin lock until the launcher is gone.
    origin: StudioOrigin,
    /// The write end of the guard's watch pipe: dropping it stops the launcher.
    watch: Option<ChildStdin>,
    url: String,
    secret: String,
    /// The launcher's own version, from its ready line.
    pub studio_version: String,
    /// What the launcher says it can do, from its ready line.
    pub capabilities: Vec<String>,
}

impl Sidecar {
    /// Starts the launcher from `resources` (the folder that holds what the package ships: bin, dist, src).
    pub fn start(resources: &Path) -> Result<Sidecar, String> {
        let script = resources.join("bin").join("cozyclay.mjs");
        if !script.is_file() {
            return Err(format!("no launcher at {}", script.display()));
        }
        let node = node_program(resources)?;
        let origin = StudioOrigin::reserve(&app_dir())?;
        let port = origin.port;
        let secret = new_secret()?;
        let me = std::env::current_exe().map_err(|e| format!("this program's own path: {e}"))?;

        let secret_file = write_secret_file(&secret)?;
        let mut command = Command::new(&me);
        command
            .arg(GUARD_FLAG)
            .arg(&node)
            .arg(&script)
            .args(["--no-open", "--no-star", "--no-update-check", "--port", &port.to_string()])
            .current_dir(resources)
            .env("COZYCLAY_DESKTOP", "1")
            .env("COZYCLAY_HOST_SECRET_FILE", &secret_file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        // Only what this launch needs and the caller did not set: the rest of the environment passes as it is.
        if std::env::var_os("COZYCLAY_LIVE_PORT").is_none() {
            if let Some(live) = free_port().filter(|&p| p != port) {
                command.env("COZYCLAY_LIVE_PORT", live.to_string());
            }
        }
        if std::env::var_os("COZYCLAY_KERNEL_BIN").is_none() {
            // Keep explicit --kernel bundles working. Normally the window already links cc-cli.
            command.env("COZYCLAY_KERNEL_BIN", bundled(resources, "cozykernel").unwrap_or(me));
        }
        let mut guard = command.spawn().map_err(|e| {
            let _ = std::fs::remove_file(&secret_file);
            format!("cannot start the launcher with {}: {e}", node.display())
        })?;
        let watch = guard.stdin.take();
        let stdout = guard.stdout.take().expect("piped stdout");

        // Read lines until the ready line; afterwards keep draining so the launcher never blocks on a full pipe.
        let (tx, rx) = mpsc::channel::<Result<ReadyLine, String>>();
        std::thread::spawn(move || {
            let mut sent = false;
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                eprintln!("[studio] {line}");
                if sent {
                    continue;
                }
                if let Some(ready) = parse_ready_line(&line) {
                    sent = true;
                    let _ = tx.send(Ok(ready));
                } else if let Some(url) = line.strip_prefix("CozyClay is running at ") {
                    sent = true;
                    let _ = tx.send(Err(format!("the launcher printed no ready line before {} (it predates the host contract)", url.trim())));
                }
            }
            if !sent {
                let _ = tx.send(Err("the launcher ended before it was ready".to_string()));
            }
        });

        let mut sidecar = Sidecar { origin, guard: Some(guard), watch, url: String::new(), secret, studio_version: String::new(), capabilities: Vec::new() };
        let ready = rx.recv_timeout(READY_WAIT);
        // Normally takeHostSecret already removed it. Also clean up if Node failed to start.
        let _ = std::fs::remove_file(&secret_file);
        match ready {
            Ok(Ok(ready)) if ready.url.ends_with(&format!(":{port}/app/")) => {
                sidecar.url = ready.url;
                sidecar.studio_version = ready.version;
                sidecar.capabilities = ready.capabilities;
                sidecar.origin.remember()?;
                Ok(sidecar)
            }
            Ok(Ok(_)) => Err("the launcher chose a different origin".to_string()),
            Ok(Err(why)) => {
                sidecar.stop();
                Err(why)
            }
            Err(_) => {
                sidecar.stop();
                Err(format!("the launcher was not ready within {} s", READY_WAIT.as_secs()))
            }
        }
    }

    /// Where the window loads the Studio's page from.
    pub fn url(&self) -> String {
        self.url.clone()
    }

    /// The secret every request of the page carries (cookie `cozyclay_host`, bin/host-secret.mjs).
    pub fn secret(&self) -> &str {
        &self.secret
    }

    /// Script evaluated in the page before its own scripts run (what the page must know about this launch).
    pub fn init_script(&self) -> String {
        format!(
            "window.__COZYCLAY_APP__ = Object.freeze({{ studioVersion: {}, capabilities: {}, nativeVideo: {} }});",
            serde_json::Value::String(self.studio_version.clone()),
            serde_json::Value::from(self.capabilities.clone()),
            cfg!(any(target_os = "macos", windows))
        )
    }

    /// Stops the launcher and every process it started.
    pub fn stop(&mut self) {
        // Closing the watch pipe is the stop signal; the guard ends the group and then itself.
        self.watch.take();
        if let Some(mut guard) = self.guard.take() {
            let deadline = Instant::now() + STOP_WAIT + Duration::from_secs(2);
            loop {
                match guard.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
                    _ => {
                        let _ = guard.kill();
                        let _ = guard.wait();
                        break;
                    }
                }
            }
        }
    }
}

impl Drop for Sidecar {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The launcher's ready line (bin/host-contract.mjs).
#[derive(Debug, PartialEq)]
struct ReadyLine {
    url: String,
    version: String,
    capabilities: Vec<String>,
}

fn parse_ready_line(line: &str) -> Option<ReadyLine> {
    let value: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    if value.get("cozyclay")?.as_str()? != "ready" {
        return None;
    }
    let url = value.get("url")?.as_str()?.to_string();
    let address = url.strip_suffix("/app/")?;
    let port = address.strip_prefix("http://127.0.0.1:").or_else(|| address.strip_prefix("http://localhost:"))?;
    if port.parse::<u16>().ok()? == 0 || !port.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let version = value.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let capabilities = value
        .get("capabilities")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    Some(ReadyLine { url, version, capabilities })
}

/// Portable apps always use their own runtime. The system-node build reuses an
/// installation outside the app. Finder often launches with a minimal PATH.
fn node_program(resources: &Path) -> Result<PathBuf, String> {
    if let Some(path) = bundled(resources, "node") {
        return Ok(path);
    }
    if let Some(explicit) = std::env::var_os("COZYCLAY_NODE_BIN") {
        let path = PathBuf::from(explicit);
        return if path.is_absolute() && path.is_file() {
            Ok(path)
        } else {
            Err("COZYCLAY_NODE_BIN must be an absolute path to Node.js 22.19 or later".into())
        };
    }
    let exe = format!("node{}", std::env::consts::EXE_SUFFIX);
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::env::split_paths(&paths);
    #[cfg(target_os = "macos")]
    let dirs = dirs.chain([PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")]);
    dirs.filter(|d| d.is_absolute()).map(|d| d.join(&exe)).find(|p| p.is_file())
        .ok_or_else(|| "Install Node.js 22.19 or later, set COZYCLAY_NODE_BIN, or use the portable app".into())
}

/// A program the bundle ships beside the package (`Resources/runtime/<name>`, tools/app/bundle-mac.mjs).
fn bundled(resources: &Path, name: &str) -> Option<PathBuf> {
    let path = resources.parent()?.join("runtime").join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    path.is_file().then_some(path)
}

/// A loopback port the system chooses now. The launcher binds it a moment later.
fn free_port() -> Option<u16> {
    TcpListener::bind(("127.0.0.1", 0)).ok()?.local_addr().ok().map(|a| a.port())
}

/// The web view stores projects by origin. Changing a busy port would silently open an
/// empty workspace, and a second process must never replace the first process's cookie.
struct StudioOrigin {
    port: u16,
    file: std::fs::File,
    first_start: bool,
}

impl StudioOrigin {
    fn reserve(dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create the app folder: {e}"))?;
        let mut file = std::fs::OpenOptions::new()
            .read(true).write(true).create(true).truncate(false).open(dir.join("studio-port"))
            .map_err(|e| format!("cannot open the Studio port file: {e}"))?;
        file.try_lock().map_err(|e| format!("Close the other CozyClay window and try again. The project store is busy ({e})."))?;
        let mut saved = String::new();
        file.read_to_string(&mut saved).map_err(|e| format!("cannot read the Studio port: {e}"))?;
        let first_start = saved.is_empty();
        let port = if first_start {
            free_port().ok_or_else(|| "no loopback port for the Studio".to_string())?
        } else {
            let port = saved.trim().parse::<u16>().ok().filter(|&n| n != 0)
                .ok_or_else(|| "The Studio port file is invalid. Restore it to reopen your saved projects.".to_owned())?;
            TcpListener::bind(("127.0.0.1", port)).map_err(|e|
                format!("The port for your saved projects ({port}) is unavailable. Close the app using it and try again ({e})."))?;
            port
        };
        Ok(Self { port, file, first_start })
    }

    fn remember(&mut self) -> Result<(), String> {
        if self.first_start {
            writeln!(self.file, "{}", self.port).and_then(|_| self.file.sync_data())
                .map_err(|e| format!("cannot remember the Studio port: {e}"))?;
            self.first_start = false;
        }
        Ok(())
    }
}

/// Application data belongs to the signed-in user, including when the install folder is read only.
pub fn app_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("AppData").join("Local")));
    #[cfg(unix)]
    let base = std::env::var_os("HOME").map(|p| PathBuf::from(p).join("Library").join("Application Support"));
    base.unwrap_or_else(std::env::temp_dir).join("org.cozyclay.app")
}

/// 32 random bytes as URL-safe text (the launcher takes 32 to 256 of [A-Za-z0-9_-]).
fn new_secret() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| format!("no random bytes for the host secret: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Unix restricts permissions at creation. Windows inherits the user's profile ACL.
fn write_secret_file(secret: &str) -> Result<PathBuf, String> {
    let dir = app_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create the app folder: {e}"))?;
    let path = dir.join(format!("{}-{}.secret", std::process::id(), new_secret()?));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&path).map_err(|e| format!("cannot create the host secret file: {e}"))?;
    if let Err(e) = file.write_all(secret.as_bytes()) {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return Err(format!("cannot write the host secret file: {e}"));
    }
    Ok(path)
}

/// The guard (`<this binary> --sidecar-guard <node> <script> <flags...>`): runs the launcher in a process group of
/// its own and stops that group when its standard input closes or the launcher ends. The process exit code.
pub fn guard_main(args: &[String]) -> i32 {
    let Some((program, rest)) = args.split_first() else {
        eprintln!("cozyclay-app: {GUARD_FLAG} needs a program");
        return 2;
    };
    let mut launcher = Command::new(program);
    launcher.args(rest).stdin(Stdio::null());
    #[cfg(unix)]
    launcher.process_group(0);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
        if let Err(e) = watch_job() {
            eprintln!("cozyclay-app: cannot start a guarded launcher: {e}");
            return 1;
        }
        launcher.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = match launcher.spawn() {
        Ok(child) => child,
        Err(e) => {
            eprintln!("cozyclay-app: cannot start {program}: {e}");
            return 127;
        }
    };
    #[cfg(unix)]
    let group = child.id() as libc::pid_t;
    let (tx, rx) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let mut sink = [0u8; 256];
        let mut stdin = std::io::stdin();
        while matches!(stdin.read(&mut sink), Ok(n) if n > 0) {}
        let _ = tx.send(());
    });
    let code = loop {
        if let Ok(Some(status)) = child.try_wait() {
            break status.code().unwrap_or(1);
        }
        if rx.recv_timeout(Duration::from_millis(100)).is_ok() {
            #[cfg(unix)]
            {
                signal_group(group, libc::SIGTERM);
                let deadline = Instant::now() + STOP_WAIT;
                while Instant::now() < deadline {
                    if let Ok(Some(_)) = child.try_wait() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            break 0;
        }
    };
    #[cfg(unix)]
    {
        // Whatever of the group is still there (the launcher's own children) goes too.
        signal_group(group, libc::SIGTERM);
        std::thread::sleep(Duration::from_millis(200));
        signal_group(group, libc::SIGKILL);
        let _ = child.try_wait();
    }
    code
}

/// Put the guard into a job *before* launching Node, so even a child spawned immediately belongs to it.
/// The last handle is closed by Windows as the guard exits, including on a forced exit.
#[cfg(windows)]
fn watch_job() -> std::io::Result<()> {
    use std::os::windows::io::{FromRawHandle, IntoRawHandle, OwnedHandle};
    use std::ptr::null;
    use windows_sys::Win32::System::{JobObjects::*, Threading::GetCurrentProcess};
    // SAFETY: both optional creation arguments are null. The returned handle is owned by this process
    // and non-inheritable. The limits buffer is initialized and stays live for the entire call.
    unsafe {
        let job = CreateJobObjectW(null(), null());
        if job.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let owned = OwnedHandle::from_raw_handle(job);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(job, JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(), std::mem::size_of_val(&limits) as u32) == 0
            || AssignProcessToJobObject(job, GetCurrentProcess()) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        // Closing it here would also terminate the guard itself.
        let _ = owned.into_raw_handle();
    }
    Ok(())
}

#[cfg(unix)]
fn signal_group(group: libc::pid_t, signal: libc::c_int) {
    // SAFETY: killpg only sends a signal; a group that is gone answers ESRCH, which is fine here.
    unsafe {
        libc::killpg(group, signal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A fork on another test thread can keep a just-closed listener or file
    // lock alive until exec. Only exclude the spawn from the rebind check.
    #[cfg(unix)]
    static FORK_AND_REBIND: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn reads_the_ready_line_of_the_contract() {
        let line = r#"{"cozyclay":"ready","url":"http://127.0.0.1:51234/app/","version":"3.3.7","contract":1,"capabilities":["host-secret","stage-video"]}"#;
        assert_eq!(
            parse_ready_line(line),
            Some(ReadyLine {
                url: "http://127.0.0.1:51234/app/".into(),
                version: "3.3.7".into(),
                capabilities: vec!["host-secret".into(), "stage-video".into()],
            })
        );
    }

    #[test]
    fn other_lines_are_not_ready_lines() {
        assert_eq!(parse_ready_line("CozyClay is running at http://127.0.0.1:5/app/"), None);
        assert_eq!(parse_ready_line(r#"{"cozyclay":"ready","url":"http://example.com/app/"}"#), None);
        assert_eq!(parse_ready_line(r#"{"cozyclay":"starting","url":"http://127.0.0.1:5/app/"}"#), None);
    }

    #[test]
    fn refuses_lookalike_origins() {
        for url in ["http://127.0.0.1:4321@other.test/app/", "http://localhost:65536/app/",
                    "http://127.0.0.1:0/app/", "http://localhost:42/untrusted"] {
            let line = serde_json::json!({"cozyclay":"ready", "url":url});
            assert_eq!(parse_ready_line(&line.to_string()), None);
        }
    }

    #[test]
    fn a_second_window_or_busy_port_does_not_hide_saved_projects() {
        #[cfg(unix)]
        let _guard = FORK_AND_REBIND.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("cozyclay-port-{}", new_secret().unwrap()));
        let mut origin = StudioOrigin::reserve(&dir).unwrap();
        assert!(StudioOrigin::reserve(&dir).is_err());
        let port = origin.port;
        origin.remember().unwrap();
        drop(origin);
        let taken = TcpListener::bind(("127.0.0.1", port)).unwrap();
        assert!(StudioOrigin::reserve(&dir).is_err());
        drop(taken);
        assert_eq!(StudioOrigin::reserve(&dir).unwrap().port, port);
        std::fs::write(dir.join("studio-port"), "invalid").unwrap();
        assert!(StudioOrigin::reserve(&dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_secret_is_what_the_launcher_accepts() {
        let s = new_secret().unwrap();
        assert_eq!(s.len(), 64);
        assert!(s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        assert_ne!(s, new_secret().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn stopping_the_group_stops_the_launchers_children_too() {
        // What the guard does when its input closes: a group leader that started a child of its own is signalled as
        // a group, and the child is gone with it.
        let marker = std::env::temp_dir().join(format!("cc-app-guard-{}", std::process::id()));
        let script = format!("sleep 30 & echo $! > {}; wait", marker.display());
        let args = ["/bin/sh".to_string(), "-c".to_string(), script];
        let child = {
            let _guard = FORK_AND_REBIND.lock().unwrap();
            Command::new(&args[0]).args(&args[1..]).stdin(Stdio::null()).process_group(0).spawn().unwrap()
        };
        let group = child.id() as libc::pid_t;
        let mut grandchild = None;
        for _ in 0..100 {
            if let Some(pid) = std::fs::read_to_string(&marker).ok().and_then(|s| s.trim().parse::<i32>().ok()) {
                grandchild = Some(pid);
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let grandchild = grandchild.expect("the grandchild started");
        signal_group(group, libc::SIGTERM);
        std::thread::sleep(Duration::from_millis(300));
        signal_group(group, libc::SIGKILL);
        let mut child = child;
        let _ = child.wait();
        std::thread::sleep(Duration::from_millis(100));
        // SAFETY: signal 0 only asks whether the process exists.
        let alive = unsafe { libc::kill(grandchild, 0) } == 0;
        let _ = std::fs::remove_file(&marker);
        assert!(!alive, "the grandchild {grandchild} outlived its group");
    }
}
