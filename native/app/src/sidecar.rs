//! The Studio's launcher and agent as a child of this app: started when the app starts, stopped when it ends.
//!
//! The launcher is `bin/cozyclay.mjs`, started through its host contract (bin/host-contract.mjs): `--no-open`,
//! `--no-star`, `--no-update-check`, `--port <n>`, `COZYCLAY_DESKTOP=1` for the ready line and
//! `COZYCLAY_HOST_SECRET_FILE` so that its server answers only this app (bin/host-secret.mjs). The window talks to
//! it over a loopback socket inside this machine.
//!
//! A guard stands between the app and the launcher: this same binary run as `--sidecar-guard`. It starts the
//! launcher as the leader of a process group of its own and watches its own standard input, a pipe from the app.
//! When the app ends in any way, even killed, the pipe closes and the guard stops the whole group (the launcher and
//! every process it started, such as the scene kernel), first asking, then forcing.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::OpenOptionsExt;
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
        let node = node_program(resources);
        let port = studio_port();
        let secret = new_secret()?;
        let secret_file = write_secret_file(&secret)?;
        let me = std::env::current_exe().map_err(|e| format!("this program's own path: {e}"))?;

        let mut command = Command::new(me);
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
            if let Some(live) = free_port() {
                command.env("COZYCLAY_LIVE_PORT", live.to_string());
            }
        }
        if std::env::var_os("COZYCLAY_KERNEL_BIN").is_none() {
            if let Some(kernel) = bundled(resources, "cozykernel") {
                command.env("COZYCLAY_KERNEL_BIN", kernel);
            }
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

        let mut sidecar = Sidecar { guard: Some(guard), watch, url: String::new(), secret, studio_version: String::new(), capabilities: Vec::new() };
        match rx.recv_timeout(READY_WAIT) {
            Ok(Ok(ready)) => {
                sidecar.url = ready.url;
                sidecar.studio_version = ready.version;
                sidecar.capabilities = ready.capabilities;
                remember_port(port);
                Ok(sidecar)
            }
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
            "window.__COZYCLAY_APP__ = Object.freeze({{ studioVersion: {}, capabilities: {} }});",
            serde_json::Value::String(self.studio_version.clone()),
            serde_json::Value::from(self.capabilities.clone())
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
    if !(url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:")) {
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

/// The Node program that runs the launcher: the one inside the bundle when there is one, else `node` on the PATH.
fn node_program(resources: &Path) -> PathBuf {
    bundled(resources, "node").unwrap_or_else(|| PathBuf::from("node"))
}

/// A program the bundle ships beside the package (`Resources/runtime/<name>`, tools/app/bundle-mac.mjs).
fn bundled(resources: &Path, name: &str) -> Option<PathBuf> {
    let path = resources.parent()?.join("runtime").join(name);
    path.is_file().then_some(path)
}

/// A loopback port the system chooses now. The launcher binds it a moment later.
fn free_port() -> Option<u16> {
    TcpListener::bind(("127.0.0.1", 0)).ok()?.local_addr().ok().map(|a| a.port())
}

/// The Studio keeps its projects in the page's own storage, which belongs to one origin (address and port). The
/// port the system chose the first time is asked for again so that the projects are there on the next start; when
/// it is taken the system chooses another.
fn studio_port() -> u16 {
    let remembered = std::fs::read_to_string(port_file()).ok().and_then(|s| s.trim().parse::<u16>().ok());
    if let Some(port) = remembered {
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
        eprintln!("cozyclay-app: port {port} of the last start is taken; projects saved in the page under it are not shown this time");
    }
    free_port().unwrap_or(0)
}

fn port_file() -> PathBuf {
    crate::shell::app_dir().join("studio-port")
}

fn remember_port(port: u16) {
    let _ = std::fs::create_dir_all(crate::shell::app_dir());
    let _ = std::fs::write(port_file(), format!("{port}\n"));
}

/// 32 random bytes as URL-safe text (the launcher takes 32 to 256 of [A-Za-z0-9_-]).
fn new_secret() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| format!("no random bytes for the host secret: {e}"))?;
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::with_capacity(64);
    for b in bytes {
        text.push(ALPHABET[(b & 63) as usize] as char);
        text.push(ALPHABET[(b >> 6) as usize] as char);
    }
    Ok(text)
}

/// The secret in a file only this user can read; the launcher reads it and deletes it.
fn write_secret_file(secret: &str) -> Result<PathBuf, String> {
    let path = std::env::temp_dir().join(format!("cozyclay-app-{}-{}.secret", std::process::id(), &secret[..8]));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .map_err(|e| format!("cannot write the host secret file: {e}"))?;
    file.write_all(secret.as_bytes()).map_err(|e| format!("cannot write the host secret file: {e}"))?;
    Ok(path)
}

/// The guard (`<this binary> --sidecar-guard <node> <script> <flags...>`): runs the launcher in a process group of
/// its own and stops that group when its standard input closes or the launcher ends. The process exit code.
pub fn guard_main(args: &[String]) -> i32 {
    let Some((program, rest)) = args.split_first() else {
        eprintln!("cozyclay-app: {GUARD_FLAG} needs a program");
        return 2;
    };
    let mut child = match Command::new(program).args(rest).stdin(Stdio::null()).process_group(0).spawn() {
        Ok(child) => child,
        Err(e) => {
            eprintln!("cozyclay-app: cannot start {program}: {e}");
            return 127;
        }
    };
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
            signal_group(group, libc::SIGTERM);
            let deadline = Instant::now() + STOP_WAIT;
            while Instant::now() < deadline {
                if let Ok(Some(_)) = child.try_wait() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            break 0;
        }
    };
    // Whatever of the group is still there (the launcher's own children) goes too.
    signal_group(group, libc::SIGTERM);
    std::thread::sleep(Duration::from_millis(200));
    signal_group(group, libc::SIGKILL);
    let _ = child.try_wait();
    code
}

fn signal_group(group: libc::pid_t, signal: libc::c_int) {
    // SAFETY: killpg only sends a signal; a group that is gone answers ESRCH, which is fine here.
    unsafe {
        libc::killpg(group, signal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_secret_is_what_the_launcher_accepts() {
        let s = new_secret().unwrap();
        assert_eq!(s.len(), 64);
        assert!(s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        assert_ne!(s, new_secret().unwrap());
    }

    #[test]
    fn stopping_the_group_stops_the_launchers_children_too() {
        // What the guard does when its input closes: a group leader that started a child of its own is signalled as
        // a group, and the child is gone with it.
        let marker = std::env::temp_dir().join(format!("cc-app-guard-{}", std::process::id()));
        let script = format!("sleep 30 & echo $! > {}; wait", marker.display());
        let args = ["/bin/sh".to_string(), "-c".to_string(), script];
        let child = Command::new(&args[0]).args(&args[1..]).stdin(Stdio::null()).process_group(0).spawn().unwrap();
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
