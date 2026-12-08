#![cfg(target_os = "linux")]

use std::process::Stdio;

use anyhow::Context as _;
use droppy_child::DroppyChild;
use for_stdoutput_line::ForStdoutputLineStd as _;
use tempfile::TempDir;
use tracing::info;

#[derive(Debug)]
pub struct Weston {
    _socket_dir: TempDir,
    socket: String,
    _child: DroppyChild,
}

impl Weston {
    const WIDTH: u16 = 1920;
    const HEIGHT: u16 = 1080;

    pub(crate) fn spawn(home: &TempDir) -> anyhow::Result<Self> {
        let socket_dir = TempDir::new().context("create temp dir")?;
        let socket_dir_path = socket_dir.path();
        info!("weston socket dir {socket_dir_path:?}");

        let socket = socket_dir_path
            .join("socket")
            .to_str()
            .context("socket path to str")?
            .to_string();

        let mut command = std::process::Command::new(env!("WESTON_EXE"));

        command
            .env_clear()
            .args([
                "--backend=headless",
                &format!("--socket={}", socket),
                &format!("--height={}", Self::HEIGHT),
                &format!("--width={}", Self::WIDTH),
            ])
            .env("HOME", home.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        info!("{command:?}");
        let mut process = command.spawn().context("spawn weston")?;
        info!("weston spawned {}", process.id());

        process.for_stdout_line(|line| {
            info!("weston stdout: {line}");
        });

        process.for_stderr_line(|line| {
            info!("weston stderr: {line}");
        });

        Ok(Self {
            _socket_dir: socket_dir,
            socket,
            _child: DroppyChild::new(process),
        })
    }

    pub fn socket(&self) -> &str {
        &self.socket
    }
}
