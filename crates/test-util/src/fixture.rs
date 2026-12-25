use std::env;
use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;

use anyhow::{Context as _, bail};
use async_tempfile::TempDir;
use git2::Repository;
use state_for_testing::TESTING_MODE;
use tokio::fs;
use tokio::fs::create_dir_all;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tracing::info;

use crate::environment::{ENV_FILTER_VAR, TestEnvironment};
use crate::fixture::subject::Subject;

pub struct Fixture {
    environment: TestEnvironment,
    root: TempDir,
    subject_path: &'static str,
    browser: Option<String>,
}

impl Fixture {
    pub async fn init(subject_path: &'static str) -> anyhow::Result<Self> {
        let environment = TestEnvironment::init().await.context("init environment")?;
        let root = TempDir::new().await.context("create fixture dir")?;
        info!("fixture {:?}", root.dir_path());
        let browser = if let Ok(browser) = std::env::var("CHROMIUM_EXE_OVERRIDE") {
            browser
        } else {
            std::env::var("CHROMIUM_EXE").context("read CHROMIUM_EXE")?
        };

        Repository::init(&root).context("git init")?;
        info!("git init success");

        let fixture = Self {
            environment,
            root,
            subject_path,
            browser: Some(browser),
        };

        Ok(fixture)
    }

    pub fn root(&self) -> &Path {
        self.root.dir_path()
    }

    pub async fn write_file(
        &self,
        path: impl AsRef<Path>,
        content: impl AsRef<[u8]>,
    ) -> anyhow::Result<()> {
        let path = self.root().join(path);
        create_dir_all(path.parent().context("path parent")?)
            .await
            .context("create dir all")?;

        fs::write(&path, content).await.context("write file")?;
        info!("wrote file {path:?}");
        Ok(())
    }

    pub async fn spawn_subject(
        &self,
        args: impl IntoIterator<Item = impl AsRef<OsStr>>,
    ) -> anyhow::Result<Subject> {
        let mut command = Command::new(self.subject_path);

        command
            .current_dir(&self.root)
            .env_clear()
            .env("HOME", self.environment.home().dir_path())
            .env(TESTING_MODE, "true")
            .env(
                ENV_FILTER_VAR,
                "warn,chromiumoxide=debug,conveyorbelt=debug",
            )
            .env("FONTCONFIG_FILE", env!("_FONTCONFIG_FILE"))
            .args(args);

        #[cfg(target_os = "linux")]
        command
            .env("WAYLAND_DISPLAY", self.environment.weston().socket())
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                self.environment.dbus().socket_address(),
            )
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                self.environment.dbus().socket_address(),
            );

        if let Some(ref browser) = self.browser {
            command.env("CHROME", browser);
        }

        match env::var(ENV_FILTER_VAR) {
            Ok(log_filter) => {
                info!("passing through `EnvFilter` {log_filter}");
                command.env(ENV_FILTER_VAR, log_filter);
            }
            Err(env::VarError::NotPresent) => {}
            Err(error @ env::VarError::NotUnicode(_)) => {
                bail!("read log filter env var: {error}");
            }
        }

        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        info!("{command:?}");
        let mut process = command.spawn().context("spawn subject")?;
        let id = process.id().context("get pid")?;
        info!("subject spawned {id}");
        let (stderr_tx, stderr_rx) = mpsc::channel(tokio::sync::Semaphore::MAX_PERMITS);

        let lines = process.stderr.take().context("take stderr")?;
        let mut lines = BufReader::new(lines).lines();
        tokio::spawn(async move {
            while let Ok(Some(line)) = lines.next_line().await {
                info!("subject stderr: {line}");
                _ = stderr_tx.send(line).await;
            }
        });

        Ok(Subject::new(process, stderr_rx))
    }

    pub fn remove_browser(&mut self) {
        self.browser = None;
    }
}

mod subject {
    use std::{net::Ipv4Addr, process::ExitStatus};

    use anyhow::{Context as _, Ok, bail};
    use chromiumoxide::Browser;
    use futures::{
        FutureExt, StreamExt as _,
        future::{BoxFuture, Either, select},
    };
    use regex::Regex;
    use rustix::process::{Pid, Signal, kill_process, kill_process_group};
    use state_for_testing::StateForTesting;
    use tokio::{
        io::{AsyncBufReadExt as _, BufReader},
        process::Child,
        sync::mpsc,
        task::yield_now,
    };
    use tracing::{error, info, warn};

    #[derive(Debug)]
    pub struct Subject {
        process: Child,
        state_for_testing: Option<StateForTesting>,
        stderr_rx: mpsc::Receiver<String>,
    }

    impl Drop for Subject {
        fn drop(&mut self) {
            let Some(id) = self.process.id() else {
                eprintln!("failed to obtain subject pid on drop");
                return;
            };
            let Some(pid) = Pid::from_raw(id as i32) else {
                eprintln!("subject pid is zero on drop");
                return;
            };
            if let Err(error) = kill_process_group(pid, Signal::INT) {
                eprintln!("error killing subject process group on drop: {error}");
            }
        }
    }

    impl Subject {
        pub async fn connect_to_browser(&mut self) -> anyhow::Result<Browser> {
            let state_for_testing = self
                .state_for_testing()
                .await
                .context("read state for testing")?;

            let (browser, handler) = Browser::connect(state_for_testing.browser_debugging_address)
                .await
                .context("connect to subject browser")?;

            info!("connected to subject browser");

            tokio::spawn(async move {
                handler
                    .for_each(async |v| {
                        if let Err(e) = v {
                            warn!("browser handler: {e}");
                        }
                    })
                    .await;
            });

            Ok(browser)
        }

        pub fn kill(&self, signal: Signal) -> anyhow::Result<()> {
            let pid = self.id().context("get pid")?;
            let pid = Pid::from_raw(pid).context("pid from raw")?;
            kill_process(pid, signal).with_context(|| format!("{signal:?} {pid}"))?;
            Ok(())
        }

        pub async fn url(&mut self, path: &'static str) -> anyhow::Result<String> {
            Ok(format!(
                "http://{}:{}{path}",
                Ipv4Addr::LOCALHOST,
                self.state_for_testing()
                    .await
                    .context("read state for testing")?
                    .serve_port
            ))
        }

        pub async fn wait_stderr_and_exit(
            &mut self,
            pat: impl Into<String>,
        ) -> anyhow::Result<ExitStatus> {
            match self.wait_stderr_or_exit(pat).await? {
                Either::Left((_match, status)) => status.await,
                Either::Right((status, _)) => status,
            }
        }

        pub async fn wait_stderr(&mut self, pat: impl Into<String>) -> anyhow::Result<()> {
            match self.wait_stderr_or_exit(pat).await? {
                Either::Left((_match, _)) => Ok(()),
                Either::Right((exit_status, _)) => {
                    let exit_status = exit_status?;
                    let msg = format!("while waiting stderr process {exit_status}");
                    error!("{msg}");
                    Err(anyhow::anyhow!("{msg}"))
                }
            }
        }

        async fn wait_stderr_or_exit<'a>(
            &'a mut self,
            pat: impl Into<String>,
        ) -> anyhow::Result<
            Either<
                ((), BoxFuture<'a, anyhow::Result<ExitStatus>>),
                (anyhow::Result<ExitStatus>, BoxFuture<'a, ()>),
            >,
        > {
            let pat = pat.into();
            let pat = Regex::new(&pat)?;
            info!("wait stderr line matching {pat:?}");
            let stderr_rx = &mut self.stderr_rx;

            let match_ = async move {
                loop {
                    yield_now().await;
                    let Some(line) = stderr_rx.recv().await else {
                        continue;
                    };

                    let line = strip_ansi_escapes::strip_str(&line);

                    if pat.is_match(&line) {
                        info!("stderr match for: {pat:?}");
                        break;
                    }
                }
            };

            let exit_status = async {
                let status = self
                    .process
                    .wait()
                    .await
                    .context("while waiting for stderr")?;
                Ok(status)
            };

            Ok(select(match_.boxed(), exit_status.boxed()).await)
        }

        pub async fn wait_build_success(&mut self) -> anyhow::Result<()> {
            self.wait_stderr("build: success")
                .await
                .context("wait build success")?;
            Ok(())
        }

        pub async fn wait_browser_reload(&mut self) -> anyhow::Result<()> {
            self.wait_stderr("browser: reloaded page")
                .await
                .context("wait browser reloaded page")?;
            Ok(())
        }

        pub async fn state_for_testing(&mut self) -> anyhow::Result<StateForTesting> {
            if let Some(state_for_testing) = &self.state_for_testing {
                return Ok(state_for_testing.clone());
            }

            let stdout = self
                .process
                .stdout
                .take()
                .context("obtain subject stdout")?;

            let mut stdout_lines = BufReader::new(stdout).lines();
            let line = stdout_lines.next_line();
            let exit = self.process.wait();

            let line = match select(Box::pin(line), Box::pin(exit)).await {
                Either::Left((line, _)) => line,
                Either::Right((exit, _)) => {
                    let status = exit.context("while reading StateForTesting")?;
                    let msg = format!("while reading StateForTesting process {status}");
                    error!("{msg}");
                    bail!("{msg}");
                }
            };

            let line = line.context("read line")?.context("end of stdout")?;

            let state_for_testing = serde_json::from_str(&line)
                .with_context(|| format!("parse state for testing {line:?}"))?;

            info!("{state_for_testing:?}");
            let _ = self.state_for_testing.insert(state_for_testing);
            Ok(self.state_for_testing.as_ref().unwrap().clone())
        }

        pub async fn wait_browser_spawned(&mut self) -> anyhow::Result<()> {
            self.wait_stderr("browser: launched ")
                .await
                .context("wait browser launch")?;

            Ok(())
        }

        pub fn id(&self) -> anyhow::Result<i32> {
            Ok(self.process.id().context("get id")? as i32)
        }

        pub async fn wait(&mut self) -> anyhow::Result<ExitStatus> {
            self.process.wait().await.context("wait process")
        }

        pub(crate) fn new(process: Child, stderr_rx: mpsc::Receiver<String>) -> Self {
            Self {
                process,
                state_for_testing: None,
                stderr_rx,
            }
        }
    }
}
