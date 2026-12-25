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
pub(crate) struct DBusSession {
    #[allow(dead_code)]
    process: Child,
    _socket_dir: TempDir,
    _xdg_runtime_dir: TempDir,
    socket_address: String,
    _notify_socket: UnixDatagram,
}

impl DBusSession {
    pub(crate) fn socket_address(&self) -> &str {
        &self.socket_address
    }

    pub(crate) async fn spawn(home: &TempDir) -> anyhow::Result<DBusSession> {
        let socket_dir = TempDir::new().await.context("temp socket dir")?;
        let xdg_runtime_dir = TempDir::new().await.context("temp xdg_runtime_dir")?;
        let socket_path = socket_dir.dir_path().join("socket");
        let socket_path = socket_path.as_path().to_str().context("path to str")?;
        let socket_address = format!("unix:path={socket_path}");
        let mut command = Command::new(env!("DBUS_DAEMON_EXE"));

        let notify_socket_path = socket_dir.join("notify.sock");
        let notify_socket =
            UnixDatagram::bind(&notify_socket_path).context("bind notify socket")?;

        command
            .env_clear()
            .args([
                "--nopidfile",
                "--nofork",
                "--config-file",
                env!("DBUS_SESSION_CONFIG_FILE"),
            ])
            .arg("--address")
            .arg(&socket_address)
            .env("NOTIFY_SOCKET", notify_socket_path)
            .env("HOME", home.dir_path())
            .env("XDG_RUNTIME_DIR", xdg_runtime_dir.dir_path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        info!("{command:?}");
        let mut process = spawn_dying_with_parent_async(command).context("spawn dbus-daemon")?;
        info!("dbus-daemon spawned {:?}", process.id());

        let stderr = process.stderr.take().context("take stderr")?;
        let mut stderr = BufReader::new(stderr).lines();
        tokio::spawn(async move {
            while let Ok(Some(line)) = stderr.next_line().await {
                info!("dbus-daemon stderr: {line}");
            }
        });

        let stdout = process.stdout.take().context("take stdout")?;
        let mut stdout = BufReader::new(stdout).lines();
        tokio::spawn(async move {
            while let Ok(Some(line)) = stdout.next_line().await {
                info!("dbus-daemon stdout: {line}");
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

        info!("dbus ready");

        Ok(Self {
            process,
            _socket_dir: socket_dir,
            _xdg_runtime_dir: xdg_runtime_dir,
            socket_address,
            _notify_socket: notify_socket,
        })
    }
}
