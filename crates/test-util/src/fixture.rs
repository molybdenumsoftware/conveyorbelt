use std::env;
use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;

use anyhow::{Context as _, bail};
use for_stdoutput_line::ForStdoutputLine as _;
use futures::FutureExt as _;
use git2::Repository;
use state_for_testing::TESTING_MODE;
use tempfile::TempDir;
use tokio::fs;
use tokio::fs::create_dir_all;
use tokio::process::Command;
use tokio::sync::Mutex;
use tracing::info;

use crate::ENV_FILTER_VAR;
use crate::TEST_ENVIRONMENT;
use crate::fixture::subject::Subject;

pub struct Fixture {
    root: TempDir,
    subject_path: &'static str,
    browser: Option<&'static str>,
}

impl Fixture {
    pub fn init(subject_path: &'static str) -> anyhow::Result<Self> {
        let root = TempDir::new().context("create fixture dir")?;
        info!("fixture {:?}", root.path());
        let browser = Some(env!("CHROMIUM_EXE"));

        Repository::init(&root).context("git init")?;
        info!("git init success");

        let fixture = Self {
            root,
            subject_path,
            browser,
        };

        Ok(fixture)
    }

    pub fn root(&self) -> &Path {
        self.root.path()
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
            .env("WAYLAND_DISPLAY", TEST_ENVIRONMENT.weston().socket())
            .env(TESTING_MODE, "true")
            .env(ENV_FILTER_VAR, "warn,conveyorbelt=debug")
            .args(args)
            .kill_on_drop(true);

        if let Some(browser) = self.browser {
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
        let stderr = Arc::new(Mutex::new(String::new()));
        let stderr_clone = Arc::clone(&stderr);

        process.for_stderr_line(move |line| {
            let line = line.to_owned();
            let stderr_clone = stderr_clone.clone();
            async move {
                info!("subject stderr: {line}");
                let mut lock = stderr_clone.lock().await;
                lock.push_str(&line);
                lock.push('\n');
            }
            .boxed()
        });

        Ok(Subject::new(process, stderr))
    }

    pub fn remove_browser(&mut self) {
        self.browser = None;
    }
}

mod subject {
    use std::{net::Ipv4Addr, sync::Arc};

    use anyhow::Context as _;
    use chromiumoxide::Browser;
    use futures::StreamExt as _;
    use state_for_testing::StateForTesting;
    use tokio::{
        io::{AsyncBufReadExt as _, BufReader},
        process::Child,
        sync::Mutex,
        task::yield_now,
    };
    use tracing::{info, warn};

    #[derive(Debug, derive_more::Deref, derive_more::DerefMut)]
    pub struct Subject {
        #[deref]
        #[deref_mut]
        process: Child,
        state_for_testing: Option<StateForTesting>,
        stderr: Arc<Mutex<String>>,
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

        pub async fn wait_stderr(&mut self, pat: impl AsRef<str>) -> anyhow::Result<String> {
            let pat = pat.as_ref();
            info!("wait stderr line with: {pat}");

            loop {
                yield_now().await;
                let mut stderr_lock = self.stderr.lock().await;

                let Some(line_feed_index) = stderr_lock
                    .char_indices()
                    .find_map(|(i, c)| if c == '\n' { Some(i) } else { None })
                else {
                    continue;
                };

                let line = stderr_lock
                    .drain(0..=line_feed_index)
                    .take(line_feed_index)
                    .collect::<String>();

                let line = strip_ansi_escapes::strip_str(&line);

                if line.contains(pat) {
                    return Ok(line);
                }
            }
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
                .as_mut()
                .context("obtain subject stdout mutable reference")?;

            let mut stdout_lines = BufReader::new(stdout).lines();

            let line = loop {
                yield_now().await;
                if let Some(line) = stdout_lines.next_line().await.context("read line")? {
                    break line;
                }
            };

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

        pub(crate) fn new(process: Child, stderr: Arc<Mutex<String>>) -> Self {
            Self {
                process,
                state_for_testing: None,
                stderr,
            }
        }
    }
}
