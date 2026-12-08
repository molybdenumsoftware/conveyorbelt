#![cfg(target_os = "linux")]

use std::process::Stdio;

use anyhow::Context as _;
use droppy_child::DroppyChild;
use for_stdoutput_line::ForStdoutputLineStd as _;
use tracing::info;

#[derive(Debug)]
pub(crate) struct DBusSession(#[allow(dead_code)] DroppyChild);

impl DBusSession {
    pub(crate) fn spawn() -> anyhow::Result<DBusSession> {
        let mut command = std::process::Command::new(env!("DBUS_DAEMON_EXE"));

        command
            .env_clear()
            .args([
                "--nopidfile",
                "--nofork",
                "--config-file",
                env!("DBUS_SESSION_CONFIG_FILE"),
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        info!("{command:?}");
        let mut process = command.spawn().context("spawn dbus-daemon")?;
        info!("dbus-daemon spawned {}", process.id());

        process.for_stderr_line(|line| {
            info!("dbus-daemon stderr: {line}");
        });

        process.for_stdout_line(|line| {
            info!("dbus-daemon stdout: {line}");
        });

        Ok(Self(DroppyChild::new(process)))
    }
}
