#![cfg(target_os = "linux")]

use std::process::Stdio;

use anyhow::{Context as _, bail};
use async_tempfile::TempDir;
use tokio::{
    io::{AsyncBufReadExt as _, BufReader},
    net::UnixDatagram,
    process::{Child, Command},
};
use tracing::info;
use ur_taking_me_with_you::spawn_dying_with_parent_async;

#[derive(Debug)]
pub struct Weston {
    _socket_dir: TempDir,
    socket: String,
    _child: Child,
    _notify_socket: UnixDatagram,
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

        let notify_socket_path = socket_dir.join("notify.sock");
        let notify_socket =
            UnixDatagram::bind(&notify_socket_path).context("bind notify socket")?;

        let mut command = Command::new(env!("WESTON_EXE"));

        command
            .env_clear()
            .args([
                "--backend=headless",
                &format!("--socket={}", socket),
                &format!("--height={}", Self::HEIGHT),
                &format!("--width={}", Self::WIDTH),
                // seems to avoid some supposedly harmless browser log line
                // ERROR:content/browser/browser_main_loop.cc:293] Gdk: gdk_seat_get_keyboard: assertion 'GDK_IS_SEAT (seat)' failed
                "--fake-seat",
            ])
            .env("HOME", home.dir_path())
            .arg("--modules=systemd-notify.so")
            .env("NOTIFY_SOCKET", notify_socket_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        info!("{command:?}");
        let mut process = spawn_dying_with_parent_async(command).context("spawn weston")?;
        info!("weston spawned {:?}", process.id());

        let stdout = process.stdout.take().context("take stdout")?;
        let mut stdout = BufReader::new(stdout).lines();
        tokio::spawn(async move {
            while let Ok(Some(line)) = stdout.next_line().await {
                info!("weston stdout: {line}");
            }
        });

        let stderr = process.stderr.take().context("take stderr")?;
        let mut stderr = BufReader::new(stderr).lines();
        tokio::spawn(async move {
            while let Ok(Some(line)) = stderr.next_line().await {
                info!("weston stderr: {line}");
            }
        });

        let mut notification = [0; 7];
        notify_socket
            .recv(&mut notification)
            .await
            .context("receive from notify socket")?;

        let notification =
            String::from_utf8(notification.into()).context("notification to string")?;

        if notification != "READY=1" {
            bail!("{notification:?}");
        }

        info!("weston ready");

        Ok(Self {
            _socket_dir: socket_dir,
            socket,
            _child: process,
            _notify_socket: notify_socket,
        })
    }

    pub fn socket(&self) -> &str {
        &self.socket
    }
}
