use crate::{Delivery, Runtime, Session};
use std::{
    io::{self, Read},
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const TITLE: &str = "Shumi";
const DEADLINE: Duration = Duration::from_secs(5);
const INTERVAL: Duration = Duration::from_millis(20);
const CAPACITY: usize = 4096;
const TIMEOUT: i32 = 124;

impl Session {
    pub(crate) fn deliver(&self, message: &str) -> Delivery {
        match self.runtime {
            Runtime::Agy => {
                let args = ["send-message", "--title", TITLE, &self.session, message];
                send(Command::new("agentapi").args(args)).unwrap_or_else(|_| {
                    send(Command::new("agy").arg("agentapi").args(args)).unwrap_or(Delivery::Failed)
                })
            }
            Runtime::Codex => send(Command::new("codex").args([
                "queue",
                "--thread",
                &self.session,
                "--message",
                message,
                "--resume",
            ]))
            .unwrap_or(Delivery::Failed),
        }
    }
}

fn send(command: &mut Command) -> Result<Delivery, ()> {
    let mut child = match command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(()),
        Err(_) => return Ok(Delivery::Failed),
    };
    let limit = Instant::now() + DEADLINE;
    let stream = child.stderr.take().expect("piped stderr");
    let (sender, receiver) = mpsc::sync_channel(1);
    let reader = thread::Builder::new().spawn(move || {
        let _ = sender.send(read(stream));
    });
    if reader.is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return Ok(Delivery::Unknown);
    }
    let Some(status) = wait(&mut child, limit) else {
        return Ok(Delivery::Unknown);
    };
    let Ok(Ok(detail)) = receiver.recv_timeout(limit.saturating_duration_since(Instant::now()))
    else {
        return Ok(Delivery::Unknown);
    };
    Ok(observe(status, &detail))
}

fn read(mut stream: impl Read) -> io::Result<String> {
    let mut bytes = Vec::new();
    stream
        .by_ref()
        .take(CAPACITY as u64)
        .read_to_end(&mut bytes)?;
    io::copy(&mut stream, &mut io::sink())?;
    Ok(String::from_utf8_lossy(&bytes).to_ascii_lowercase())
}

fn wait(child: &mut Child, limit: Instant) -> Option<ExitStatus> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() < limit => thread::sleep(INTERVAL),
            _ => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

fn observe(status: ExitStatus, detail: &str) -> Delivery {
    let ambiguous = [
        "timed out",
        "timeout",
        "broken pipe",
        "connection reset",
        "unexpected eof",
        "warning",
    ];
    if status.code().is_none_or(|code| code == TIMEOUT)
        || ambiguous.iter().any(|pattern| detail.contains(pattern))
    {
        return Delivery::Unknown;
    }
    if status.success() {
        return Delivery::Delivered;
    }
    Delivery::Failed
}
