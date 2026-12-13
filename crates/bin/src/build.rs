use std::{
    ffi::{OsStr, OsString},
    process::Stdio,
};

use anyhow::{Context, Ok};
use for_stdoutput_line::ForStdoutputLine as _;
use futures::FutureExt;
use rustix::process::{Pid, Signal, kill_process};
use tokio::{
    process::{Child, Command},
    task,
};
use tracing::{debug, info};

#[derive(Debug)]
pub(crate) struct Build {
    child: Child,
    pub(crate) id: Pid,
    stdout_join_handle: task::JoinHandle<()>,
    stderr_join_handle: task::JoinHandle<()>,
}

impl Build {
    pub(crate) async fn spawn(command: &OsStr, args: &[OsString]) -> anyhow::Result<Self> {
        debug!("spawning");
        let mut command = Command::new(command);
        command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .args(args);
        let mut child = command.spawn().context("spawn command")?;
        let id = Pid::from_raw(child.id().context("get id")? as i32).context("pid from raw")?;

        let stdout_join_handle = child.for_stdout_line(move |line| {
            info!("stdout: {line}");
            async {}.boxed()
        });

        let stderr_join_handle = child.for_stderr_line(move |line| {
            info!("stderr: {line}");
            async {}.boxed()
        });

        info!("spawned {id:?}");

        Ok(Self {
            child,
            id,
            stdout_join_handle,
            stderr_join_handle,
        })
    }

    pub(crate) async fn wait(self) -> anyhow::Result<bool> {
        let Self {
            mut child,
            stdout_join_handle,
            stderr_join_handle,
            ..
        } = self;

        let id = self.id;

        let code = child
            .wait()
            .await
            .with_context(|| format!("wait {id}"))?
            .code();

        tokio::try_join!(stdout_join_handle, stderr_join_handle).context("join output tasks")?;

        let success = match code {
            None => {
                info!("{id} exit without code");
                false
            }
            Some(code @ (..0 | 1..)) => {
                info!("{id} exit with {code}");
                false
            }
            Some(0) => {
                info!("success");
                true
            }
        };

        Ok(success)
    }

    pub(crate) fn terminate(pid: Pid) {
        info!("SIGTERM {pid}");
        if let Err(e) = kill_process(pid, Signal::TERM) {
            info!("{e}");
        }
    }
}
