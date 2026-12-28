use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const LOCAL_TIMEOUT: Duration = Duration::from_secs(300);
const NETWORK_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const PIPE_GRACE: Duration = Duration::from_secs(10);

#[derive(Clone, Debug)]
pub struct Git {
    pub bin: PathBuf,
    pub bundled: bool,
}

#[derive(Debug)]
pub struct GitOut {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

impl GitOut {
    pub fn ok(&self) -> bool {
        self.code == 0
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).to_string()
    }

    pub fn err_text(&self) -> String {
        let err = self.stderr.trim();
        if err.is_empty() {
            self.text().trim().to_string()
        } else {
            err.to_string()
        }
    }
}

pub fn resolve() -> Result<Git, String> {
    let (bin, bundled) = if let Some(bin) = on_path() {
        (bin, false)
    } else if let Some(bin) = bundled_bin() {
        (bin, true)
    } else {
        return Err("No se encontró git en el PATH ni una copia empaquetada.".into());
    };
    let bin = bin
        .canonicalize()
        .map_err(|e| format!("No se pudo resolver la ruta de git: {e}"))?;
    Ok(Git { bin, bundled })
}

pub fn on_path() -> Option<PathBuf> {
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn bundled_bin() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("STASHMANGO_GIT") {
        let path = PathBuf::from(p);
        if path.is_file() {
            return Some(path);
        }
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let candidates = [
        dir.join("git").join("cmd").join(name),
        dir.join("git").join(name),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

pub fn bundled_dir() -> Option<PathBuf> {
    bundled_bin().and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

pub fn run(
    git: &Path,
    cwd: &Path,
    args: &[&str],
    extra_env: &[(&str, &str)],
    stdin_data: Option<&[u8]>,
) -> Result<GitOut, String> {
    run_timeout(git, cwd, args, extra_env, stdin_data, LOCAL_TIMEOUT)
}

pub fn run_slow(
    git: &Path,
    cwd: &Path,
    args: &[&str],
    extra_env: &[(&str, &str)],
    stdin_data: Option<&[u8]>,
) -> Result<GitOut, String> {
    run_timeout(git, cwd, args, extra_env, stdin_data, NETWORK_TIMEOUT)
}

fn run_timeout(
    git: &Path,
    cwd: &Path,
    args: &[&str],
    extra_env: &[(&str, &str)],
    stdin_data: Option<&[u8]>,
    timeout: Duration,
) -> Result<GitOut, String> {
    let mut cmd = Command::new(git);
    cmd.args(args)
        .current_dir(cwd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_MERGE_AUTOEDIT", "no")
        .stdin(if stdin_data.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("No se pudo arrancar git: {e}"))?;
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let (out_tx, out_rx) = mpsc::channel();
    let (err_tx, err_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = out_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buf);
        }
        let _ = out_tx.send(buf);
    });
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = err_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buf);
        }
        let _ = err_tx.send(buf);
    });
    // Los pipes ya se vacían en hilos: escribir stdin aquí no puede
    // bloquear aunque el hijo llene stdout/stderr mientras lee.
    if let Some(data) = stdin_data {
        if let Some(mut sin) = child.stdin.take() {
            sin.write_all(data).map_err(|e| e.to_string())?;
        }
    }
    let deadline = Instant::now() + timeout;
    let status: ExitStatus = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("git no terminó a tiempo; se canceló el proceso.".into());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(format!("git no terminó: {e}")),
        }
    };
    // Un proceso hijo puede quedar vivo heredando los pipes; no esperamos
    // eternamente a que cierren aunque git ya haya salido.
    let stdout = out_rx.recv_timeout(PIPE_GRACE).unwrap_or_default();
    let stderr_raw = err_rx.recv_timeout(PIPE_GRACE).unwrap_or_default();
    Ok(GitOut {
        code: status.code().unwrap_or(1),
        stdout,
        stderr: String::from_utf8_lossy(&stderr_raw).to_string(),
    })
}

pub fn run_ok(
    git: &Path,
    cwd: &Path,
    args: &[&str],
    extra_env: &[(&str, &str)],
    stdin_data: Option<&[u8]>,
) -> Result<GitOut, String> {
    let out = run(git, cwd, args, extra_env, stdin_data)?;
    if out.ok() {
        Ok(out)
    } else {
        Err(out.err_text())
    }
}

pub fn run_ok_slow(
    git: &Path,
    cwd: &Path,
    args: &[&str],
    extra_env: &[(&str, &str)],
    stdin_data: Option<&[u8]>,
) -> Result<GitOut, String> {
    let out = run_slow(git, cwd, args, extra_env, stdin_data)?;
    if out.ok() {
        Ok(out)
    } else {
        Err(out.err_text())
    }
}
