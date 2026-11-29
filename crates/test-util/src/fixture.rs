use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::{env, fs};

use anyhow::{Context as _, bail};
use for_stdoutput_line::ForStdoutputLine as _;
use indoc::formatdoc;
use state_for_testing::TESTING_MODE;
use tempfile::TempDir;
use tracing::info;

use crate::ENV_FILTER_VAR;
use crate::fixture::subject::Subject;
use crate::html_page::HtmlPage;
use crate::script::{Script, ScriptFile};
use crate::{SERVE_PATH, TEST_ENVIRONMENT};

pub struct Fixture {
    root: TempDir,
    subject_path: &'static str,
    build_command: ScriptFile,
    subject_path_env_var: BTreeSet<&'static str>,
}

pub const SRC_PATH: &str = "src";

impl Fixture {
    pub fn init(subject_path: &'static str) -> anyhow::Result<Self> {
        let root = TempDir::new().context("create fixture dir")?;
        info!("fixture {:?}", root.path());
        let subject_path_env_var = BTreeSet::from_iter([env!("CHROMIUM_BIN_PATH")].to_vec());
        fs::write(root.path().join(".gitignore"), format!("{SERVE_PATH}\n"))
            .context("write .gitignore")?;

        let build_command = Script::new(
            env!("NU_EXECUTABLE"),
            formatdoc! {r#"
                if ("{SERVE_PATH}" | path exists) {{
                    rm --recursive {SERVE_PATH}
                }}
                mkdir {SRC_PATH}
                cp --verbose --recursive --preserve [mode, link] {SRC_PATH} {SERVE_PATH}
            "#},
        )
        .into_executable()
        .context("build command into executable")?;

        info!("build command is {:?}", build_command);

        let mut git_init_command =
            std::process::Command::new(Path::new(env!("GIT_BIN_PATH")).join("git"));

        git_init_command
            .current_dir(&root)
            .args(["init", "--quiet"]);

        info!("{git_init_command:?}");
        let git_init_exit_status = git_init_command.status().context("spawn git init")?;

        if !git_init_exit_status.success() {
            bail!("exited with {git_init_exit_status}: {git_init_command:?}");
        }
        info!("git init success");

        let fixture = Self {
            root,
            subject_path,
            subject_path_env_var,
            build_command,
        };

        let source_path = fixture.src_path();
        fs::create_dir(&source_path).context("create fixture source dir")?;
        info!("created fixture source dir {source_path:?}");

        fixture
            .write_source_file(
                "index.html",
                HtmlPage::default()
                    .title("Default fixture title")
                    .to_string(),
            )
            .context("write default index.html")?;

        Ok(fixture)
    }

    pub fn root(&self) -> &Path {
        self.root.path()
    }

    pub fn build_command(&self) -> &Path {
        &self.build_command
    }

    pub fn set_build_command_nu(&mut self, script: impl Into<String>) -> anyhow::Result<()> {
        fs::write(
            &self.build_command,
            Script::new(env!("NU_EXECUTABLE"), script.into()),
        )
        .context("write build command nu")?;
        info!("wrote build command (nu)");
        Ok(())
    }

    pub fn set_build_command_bash(&mut self, script: impl Into<String>) -> anyhow::Result<()> {
        fs::write(
            &self.build_command,
            Script::new(env!("_BASH_EXECUTABLE"), script.into()),
        )
        .context("write build command bash")?;
        info!("wrote build command (bash)");
        Ok(())
    }

    pub fn write_source_file(
        &self,
        path: impl AsRef<Path>,
        content: impl AsRef<[u8]>,
    ) -> anyhow::Result<()> {
        let path = path.as_ref();
        fs::write(self.src_path().join(path), content).context("write source file")?;
        info!("wrote source file {path:?}");
        Ok(())
    }

    pub fn spawn_subject(&self) -> anyhow::Result<Subject> {
        let mut command = std::process::Command::new(self.subject_path);

        command
            .current_dir(&self.root)
            .env_clear()
            .env("WAYLAND_DISPLAY", TEST_ENVIRONMENT.read().weston().socket())
            .env(TESTING_MODE, "true")
            .env(
                "PATH",
                std::env::join_paths(&self.subject_path_env_var).unwrap(),
            )
            .env(ENV_FILTER_VAR, "warn,conveyorbelt=debug")
            .args([self.build_command.as_os_str(), SERVE_PATH.as_ref()]);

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
        info!("subject spawned {}", process.id());
        let stderr = Arc::new(Mutex::new(String::new()));
        let stderr_clone = Arc::clone(&stderr);

        process.for_stderr_line(move |line| {
            info!("subject stderr: {line}");
            let mut lock = stderr_clone.lock().unwrap();
            lock.push_str(line);
            lock.push('\n');
        });

        Ok(Subject::new(process, stderr))
    }

    pub fn src_path(&self) -> PathBuf {
        self.root.path().join(SRC_PATH)
    }

    pub fn remove_browser(&mut self) {
        self.subject_path_env_var.remove(env!("CHROMIUM_BIN_PATH"));
    }
}

mod subject {
    use std::{
        io::BufRead as _,
        net::Ipv4Addr,
        sync::{Arc, Mutex},
    };

    use anyhow::{Context as _, anyhow};
    use chromiumoxide::Browser;
    use droppy_child::DroppyChild;
    use futures::StreamExt as _;
    use state_for_testing::StateForTesting;
    use tracing::{info, warn};

    #[derive(Debug, derive_more::Deref, derive_more::DerefMut)]
    pub struct Subject {
        #[deref]
        #[deref_mut]
        process: DroppyChild,
        state_for_testing: Option<StateForTesting>,
        stderr: Arc<Mutex<String>>,
    }

    impl Subject {
        pub async fn connect_to_browser(&mut self) -> anyhow::Result<Browser> {
            let state_for_testing = self.state_for_testing().context("read state for testing")?;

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

        pub fn url(&mut self, path: &'static str) -> anyhow::Result<String> {
            Ok(format!(
                "http://{}:{}{path}",
                Ipv4Addr::LOCALHOST,
                self.state_for_testing()
                    .context("read state for testing")?
                    .serve_port
            ))
        }

        pub fn wait_stderr(&mut self, pat: impl AsRef<str>) -> anyhow::Result<String> {
            let pat = pat.as_ref();
            info!("wait stderr line with: {pat}");

            loop {
                let mut stderr_lock = self.stderr.lock().map_err(|e| anyhow!("{e}"))?;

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

        pub fn wait_build_success(&mut self) -> anyhow::Result<()> {
            self.wait_stderr("build: success")
                .context("wait build success")?;
            Ok(())
        }

        pub fn state_for_testing(&mut self) -> anyhow::Result<StateForTesting> {
            if let Some(state_for_testing) = &self.state_for_testing {
                return Ok(state_for_testing.clone());
            }

            let stdout = self
                .process
                .stdout
                .as_mut()
                .context("obtain subject stdout mutable reference")?;

            let mut stdout_lines = std::io::BufReader::new(stdout).lines();

            let line = loop {
                if let Some(line) = stdout_lines.next() {
                    break line?;
                }
            };

            let state_for_testing = serde_json::from_str(&line)
                .with_context(|| format!("parse state for testing {line:?}"))?;

            info!("{state_for_testing:?}");
            let _ = self.state_for_testing.insert(state_for_testing);
            Ok(self.state_for_testing.as_ref().unwrap().clone())
        }

        pub fn wait_browser_spawned(&mut self) -> anyhow::Result<()> {
            self.wait_stderr("browser: launched ")
                .context("wait browser launch")?;

            Ok(())
        }

        pub(crate) fn new(process: std::process::Child, stderr: Arc<Mutex<String>>) -> Self {
            Self {
                process: DroppyChild::new(process),
                state_for_testing: None,
                stderr,
            }
        }
    }
}
