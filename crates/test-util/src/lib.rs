mod dbus;
mod fixture;
mod html_page;
mod script;
mod weston;

use anyhow::Context as _;
use tempfile::TempDir;
use tracing::info;
use tracing_subscriber::fmt::time::UtcTime;

use crate::dbus::DBusSession;
#[cfg(target_os = "linux")]
use crate::weston::Weston;

pub use fixture::Fixture;
pub use html_page::HtmlPage;
pub use script::{NOOP, Script};

const ENV_FILTER_VAR: &str = "LOG";

#[static_init::dynamic(drop)]
pub static mut TEST_ENVIRONMENT: TestEnvironment = TestEnvironment::init().unwrap();

#[derive(Debug)]
pub struct TestEnvironment {
    #[cfg(target_os = "linux")]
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
            #[cfg(target_os = "linux")]
            weston: Weston::spawn(&home)?,
            _dbus: DBusSession::spawn()?,
            _home: home,
        };

        info!("shared environment initialized");
        Ok(shared_environment)
    }

    #[cfg(target_os = "linux")]
    pub fn weston(&self) -> &Weston {
        &self.weston
    }
}
