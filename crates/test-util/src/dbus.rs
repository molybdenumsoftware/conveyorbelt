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
pub(crate) struct DBusSession {
    #[allow(dead_code)]
    process: Child,
    _socket_dir: TempDir,
    socket_address: String,
}

impl DBusSession {
    pub(crate) fn socket_address(&self) -> &str {
        &self.socket_address
    }

    pub(crate) async fn spawn() -> anyhow::Result<DBusSession> {
        let socket_dir = TempDir::new().await.context("temp dir")?;
        let socket_path = socket_dir.dir_path().join("socket");
        let socket_path = socket_path.as_path().to_str().context("path to str")?;
        let socket_address = format!("unix:path={socket_path}");
        let mut command = Command::new(env!("DBUS_DAEMON_EXE"));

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
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        info!("{command:?}");
        let mut process = spawn_dying_with_parent_async(command).context("spawn dbus-daemon")?;
        info!("dbus-daemon spawned {:?}", process.id());

        process.for_stderr_line(|line| {
            info!("dbus-daemon stderr: {line}");
            async {}.boxed()
        });

        process.for_stdout_line(|line| {
            info!("dbus-daemon stdout: {line}");
            async {}.boxed()
        });

        Ok(Self {
            process,
            _socket_dir: socket_dir,
            socket_address,
        })
    }
}
