use crate::audio_services::{LOCAL_WHISPER_URL, ollama_url, whisper_url};
use anyhow::{Context, Result, bail};
use reqwest::{Url, blocking::Client};
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

const COMPOSE: &str = include_str!("../../compose.yaml");
const LOG_CAPACITY: usize = 200;

#[derive(Clone, Default)]
pub struct OllamaLogs(Arc<Mutex<VecDeque<String>>>);

impl OllamaLogs {
    pub fn snapshot(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .iter()
            .cloned()
            .collect()
    }

    fn append(&self, line: impl Into<String>) {
        let mut lines = self.0.lock().unwrap_or_else(|error| error.into_inner());
        if lines.len() == LOG_CAPACITY {
            lines.pop_front();
        }
        lines.push_back(line.into());
    }

    fn capture(&self, stream: impl Read + Send + 'static) {
        let logs = self.clone();
        thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            let mut bytes = Vec::new();
            while reader
                .read_until(b'\n', &mut bytes)
                .is_ok_and(|count| count > 0)
            {
                let line = String::from_utf8_lossy(&bytes);
                let entry: String = line.trim_end().chars().take(2000).collect();
                if !entry.is_empty() {
                    logs.append(entry);
                }
                bytes.clear();
            }
        });
    }
}

#[derive(Default)]
pub struct AudioProcesses {
    ollama: Option<Child>,
    whisper: Option<WhisperContainer>,
    started_docker: bool,
    pub logs: OllamaLogs,
}

impl Drop for AudioProcesses {
    fn drop(&mut self) {
        if let Some(mut child) = self.ollama.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        drop(self.whisper.take());
        if self.started_docker {
            let idle = service_command("docker")
                .args(["container", "ls", "--quiet"])
                .output()
                .is_ok_and(|output| output.status.success() && output.stdout.is_empty());
            if idle {
                let _ = service_command("docker")
                    .args(["desktop", "stop", "--detach"])
                    .output();
            }
        }
    }
}

struct WhisperContainer(String);

impl Drop for WhisperContainer {
    fn drop(&mut self) {
        let _ = service_command("docker")
            .args(["container", "rm", "--force", &self.0])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

impl AudioProcesses {
    pub fn initialize(&mut self) -> (String, bool) {
        let mut notice = String::new();
        if whisper_url() == LOCAL_WHISPER_URL
            && let Err(error) = self.start("Whisper")
        {
            notice = format!("Avvio di Whisper non riuscito: {error:#}");
        }
        let base = ollama_url();
        (notice, ollama_bind(&base).is_some() && !ollama_ready(&base))
    }

    pub fn start(&mut self, service: &str) -> Result<()> {
        if service == "Whisper" {
            if whisper_url() != LOCAL_WHISPER_URL {
                bail!("Whisper is configured remotely")
            }
            if self.whisper.is_none() {
                self.whisper = start_whisper(&mut self.started_docker)?;
            }
            return Ok(());
        }
        let base = ollama_url();
        if ollama_ready(&base) {
            return Ok(());
        }
        let bind =
            ollama_bind(&base).context("Koin can only start Ollama for a local HTTP endpoint")?;
        start_ollama(&base, bind, self)
    }
}
fn service_command(name: &str) -> Command {
    #[cfg(target_os = "macos")]
    {
        use std::{env, path::PathBuf};
        // Finder launches apps without the shell's Homebrew and Docker paths.
        let mut paths: Vec<PathBuf> =
            env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect();
        if let Some(home) = dirs::home_dir() {
            paths.push(home.join(".docker/bin"));
        }
        paths.extend([
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
            PathBuf::from("/Applications/Docker.app/Contents/Resources/bin"),
            PathBuf::from("/Applications/Ollama.app/Contents/Resources"),
        ]);
        if let Some(path) = paths
            .into_iter()
            .map(|dir| dir.join(name))
            .find(|path| path.is_file())
        {
            return Command::new(path);
        }
    }
    Command::new(name)
}

fn docker_ready() -> bool {
    service_command("docker")
        .args(["info", "--format", "{{.ServerVersion}}"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn start_whisper(started_docker: &mut bool) -> Result<Option<WhisperContainer>> {
    let status = service_command("docker")
        .args(["compose", "version"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("Docker and its Compose plugin must be installed")?;
    if !status.success() {
        bail!("The Docker Compose plugin is unavailable");
    }
    if !docker_ready() {
        start_docker(started_docker)?;
    }
    if running_whisper()?.is_some() {
        return Ok(None);
    }
    let mut child = service_command("docker")
        .args([
            "compose",
            "--project-name",
            "koin",
            "--file",
            "-",
            "up",
            "-d",
            "--pull",
            "never",
            "whisper",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context("Could not start Docker Compose")?;
    let write = child
        .stdin
        .take()
        .context("Could not write to Docker Compose")?
        .write_all(COMPOSE.as_bytes());
    let output = child.wait_with_output()?;
    let started = running_whisper()?.map(WhisperContainer);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.lines().last().unwrap_or("unknown error").trim();
        bail!("{detail}");
    }
    write?;
    Ok(Some(started.context("Whisper's container did not start")?))
}

fn running_whisper() -> Result<Option<String>> {
    let output = service_command("docker")
        .args([
            "container",
            "ls",
            "--no-trunc",
            "--filter",
            "label=com.docker.compose.project=koin",
            "--filter",
            "label=com.docker.compose.service=whisper",
            "--filter",
            "status=running",
            "--format",
            "{{.ID}}",
        ])
        .output()
        .context("Could not look up the Whisper container")?;
    if !output.status.success() {
        bail!(
            "Could not look up the Whisper container: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let ids = String::from_utf8(output.stdout).context("Invalid Whisper container ID")?;
    let mut ids = ids.lines();
    let id = ids.next().map(str::to_owned);
    if ids.next().is_some() {
        bail!("More than one Whisper container is running");
    }
    Ok(id)
}

fn start_docker(started_docker: &mut bool) -> Result<()> {
    if !cfg!(target_os = "macos") {
        bail!("Start Docker and reopen Koin");
    }
    let was_stopped = Command::new("/usr/bin/pgrep")
        .args(["-x", "com.docker.backend"])
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|status| status.code() == Some(1));
    let status = Command::new("open")
        .args(["-a", "Docker"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("Could not open Docker Desktop")?;
    if !status.success() {
        bail!("Could not open Docker Desktop");
    }
    *started_docker |= was_stopped;
    let deadline = Instant::now() + Duration::from_secs(40);
    while Instant::now() < deadline {
        if docker_ready() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(450));
    }
    bail!("Docker Desktop is not ready yet");
}

fn ollama_bind(base: &str) -> Option<SocketAddr> {
    let url = Url::parse(base).ok()?;
    if url.scheme() != "http"
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let host = match url.host_str()? {
        "localhost" => IpAddr::V4(Ipv4Addr::LOCALHOST),
        host => host.trim_matches(['[', ']']).parse::<IpAddr>().ok()?,
    };
    if !host.is_loopback() {
        return None;
    }
    Some(SocketAddr::new(host, url.port()?))
}

fn ollama_ready(base: &str) -> bool {
    let Ok(mut endpoint) = Url::parse(base) else {
        return false;
    };
    endpoint.set_path("/api/tags");
    Client::builder()
        .timeout(Duration::from_millis(500))
        .no_proxy()
        .build()
        .and_then(|client| client.get(endpoint).send())
        .is_ok_and(|response| response.status().is_success())
}

fn start_ollama(base: &str, bind: SocketAddr, processes: &mut AudioProcesses) -> Result<()> {
    let running = match processes.ollama.as_mut() {
        Some(child) => child.try_wait()?.is_none(),
        None => false,
    };
    if !running {
        let mut child = service_command("ollama")
            .arg("serve")
            .env("OLLAMA_HOST", bind.to_string())
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Could not run ollama serve")?;
        if let Some(stdout) = child.stdout.take() {
            processes.logs.capture(stdout);
        }
        if let Some(stderr) = child.stderr.take() {
            processes.logs.capture(stderr);
        }
        processes.ollama = Some(child);
    }
    let child = processes
        .ollama
        .as_mut()
        .context("Ollama process is unavailable")?;
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        if ollama_ready(base) {
            return Ok(());
        }
        if let Some(status) = child.try_wait()? {
            bail!("Ollama exited during startup ({status})");
        }
        thread::sleep(Duration::from_millis(250));
    }
    bail!("Ollama has not responded on {bind}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_buffer_keeps_the_most_recent_lines_in_order() {
        let logs = OllamaLogs::default();
        let reader = logs.clone();
        for index in 0..LOG_CAPACITY + 10 {
            logs.append(index.to_string());
        }
        let snapshot = reader.snapshot();
        assert_eq!(snapshot.len(), LOG_CAPACITY);
        assert_eq!(snapshot.first().map(String::as_str), Some("10"));
        assert_eq!(snapshot.last(), Some(&(LOG_CAPACITY + 9).to_string()));
    }
}
