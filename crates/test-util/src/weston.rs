#![cfg(target_os = "linux")]

use std::process::Stdio;

use anyhow::Context as _;
use async_tempfile::TempDir;
use for_stdoutput_line::ForStdoutputLine as _;
use futures::FutureExt;
use tokio::process::{Child, Command};
use tracing::info;
use ur_taking_me_with_you::spawn_dying_with_parent_async;

#[derive(Debug)]
pub struct Weston {
    _socket_dir: TempDir,
    socket: String,
    _child: Child,
}

impl Weston {
    const WIDTH: u16 = 1920;
    const HEIGHT: u16 = 1080;

    pub(crate) async fn spawn(home: &TempDir) -> anyhow::Result<Self> {
        let socket_dir = TempDir::new().await.context("create temp dir")?;
        let socket_dir_path = socket_dir.dir_path();
        info!("weston socket dir {socket_dir_path:?}");

        let socket = socket_dir_path
            .join("socket")
            .to_str()
            .context("socket path to str")?
            .to_string();

        let mut command = Command::new(env!("WESTON_EXE"));

        command
            .env_clear()
            .args([
                "--backend=headless",
                &format!("--socket={}", socket),
                &format!("--height={}", Self::HEIGHT),
                &format!("--width={}", Self::WIDTH),
            ])
            .env("HOME", home.dir_path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        info!("{command:?}");
        let mut process = spawn_dying_with_parent_async(command).context("spawn weston")?;
        info!("weston spawned {:?}", process.id());

        process.for_stdout_line(|line| {
            info!("weston stdout: {line}");
            async {}.boxed()
        });

        process.for_stderr_line(|line| {
            info!("weston stderr: {line}");
            async {}.boxed()
        });

        Ok(Self {
            _socket_dir: socket_dir,
            socket,
            _child: process,
        })
    }

    pub fn socket(&self) -> &str {
        &self.socket
    }
}
