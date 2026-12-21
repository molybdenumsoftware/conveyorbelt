mod dbus;
mod fixture;
mod html_page;
mod script;
mod timeout;
mod weston;

use anyhow::Context as _;
use async_tempfile::TempDir;
use tokio::sync::OnceCell;
use tracing::info;
use tracing_subscriber::fmt::time::UtcTime;

pub use fixture::Fixture;
pub use html_page::HtmlPage;
pub use script::Script;
pub use timeout::timeout;

const ENV_FILTER_VAR: &str = "LOG";

static TEST_ENVIRONMENT: OnceCell<TestEnvironment> = OnceCell::const_new();

pub async fn test_environment() -> &'static TestEnvironment {
    TEST_ENVIRONMENT
        .get_or_init(|| async { TestEnvironment::init().await.unwrap() })
        .await
}

#[derive(Debug)]
pub struct TestEnvironment {
    #[cfg(target_os = "linux")]
    weston: weston::Weston,
    #[cfg(target_os = "linux")]
    dbus: crate::dbus::DBusSession,
    _home: TempDir,
}

impl TestEnvironment {
    async fn init() -> anyhow::Result<Self> {
        tracing_subscriber::fmt()
            .with_test_writer()
            .with_ansi_sanitization(false)
            .with_target(false)
            .with_level(false)
            .with_timer(UtcTime::new(time::macros::format_description!(
                "[hour]:[minute]:[second].[subsecond digits:3]Z"
            )))
            .init();

        let home = TempDir::new().await.context("create temp home")?;

        let shared_environment = Self {
            #[cfg(target_os = "linux")]
            weston: weston::Weston::spawn(&home).await?,
            #[cfg(target_os = "linux")]
            dbus: crate::dbus::DBusSession::spawn().await?,
            _home: home,
        };

        info!("shared environment initialized");
        Ok(shared_environment)
    }

    #[cfg(target_os = "linux")]
    pub fn weston(&self) -> &weston::Weston {
        &self.weston
    }
}

pub async fn test(test: impl AsyncFn()) {
    // initialize tracing-subscriber
    let _ = test_environment().await;

    timeout::timeout(test()).await;
}
