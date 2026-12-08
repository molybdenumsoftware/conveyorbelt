mod dbus;
mod fixture;
mod html_page;
mod script;
mod timeout;
mod weston;

use std::sync::LazyLock;

use anyhow::Context as _;
use tempfile::TempDir;
use tracing::info;
use tracing_subscriber::fmt::time::UtcTime;

use crate::{dbus::DBusSession, weston::Weston};

pub use fixture::Fixture;
pub use html_page::HtmlPage;
pub use script::{NOOP, Script};
pub use timeout::timeout;

const ENV_FILTER_VAR: &str = "LOG";

pub static TEST_ENVIRONMENT: LazyLock<TestEnvironment> =
    LazyLock::new(|| TestEnvironment::init().unwrap());

#[derive(Debug)]
pub struct TestEnvironment {
    weston: Weston,
    _dbus: DBusSession,
    _home: TempDir,
}

impl TestEnvironment {
    fn init() -> anyhow::Result<Self> {
        tracing_subscriber::fmt()
            .with_test_writer()
            .with_ansi_sanitization(false)
            .with_target(false)
            .with_level(false)
            .with_timer(UtcTime::new(time::macros::format_description!(
                "[hour]:[minute]:[second].[subsecond digits:3]Z"
            )))
            .init();

        let home = TempDir::new().context("create temp home")?;

        let shared_environment = Self {
            weston: Weston::spawn(&home)?,
            _dbus: DBusSession::spawn()?,
            _home: home,
        };

        info!("shared environment initialized");
        Ok(shared_environment)
    }
    pub fn weston(&self) -> &Weston {
        &self.weston
    }
}

pub async fn test(test: impl AsyncFn()) {
    // initialize tracing-subscriber
    let _ = &*TEST_ENVIRONMENT;

    timeout::timeout(test()).await;
}
