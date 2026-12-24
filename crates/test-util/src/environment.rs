use anyhow::Context as _;
use async_tempfile::TempDir;
use futures::future::{select, try_join};
use tokio::sync::OnceCell;
use tracing::info;
use tracing_subscriber::fmt::time::UtcTime;

pub(crate) const ENV_FILTER_VAR: &str = "LOG";

pub(crate) static TEST_ENVIRONMENT: OnceCell<TestEnvironment> = OnceCell::const_new();

pub(crate) async fn test_environment() -> &'static TestEnvironment {
    TEST_ENVIRONMENT
        .get_or_init(|| async { TestEnvironment::init().await.unwrap() })
        .await
}

#[derive(Debug)]
pub(crate) struct TestEnvironment {
    #[cfg(target_os = "linux")]
    weston: crate::weston::Weston,
    #[cfg(target_os = "linux")]
    dbus: crate::dbus::DBusSession,
    home: TempDir,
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

        let home = async { TempDir::new().await.context("create temp home") };

        #[cfg(target_os = "linux")]
        let (home, dbus, weston) = {
            use futures::future::Either;

            use crate::dbus::DBusSession;
            use crate::weston::Weston;

            match select(Box::pin(home), Box::pin(DBusSession::spawn())).await {
                Either::Left((home, dbus)) => {
                    let home = home?;
                    let (dbus, weston) = try_join(dbus, Box::pin(Weston::spawn(&home))).await?;
                    (home, dbus, weston)
                }
                Either::Right((dbus, home)) => {
                    let dbus = dbus?;
                    let home = home.await?;
                    let weston = Weston::spawn(&home).await?;
                    (home, dbus, weston)
                }
            }
        };

        #[cfg(not(target_os = "linux"))]
        let home = home.await?;

        let shared_environment = Self {
            #[cfg(target_os = "linux")]
            weston,
            #[cfg(target_os = "linux")]
            dbus,
            home,
        };

        info!("shared environment initialized");
        Ok(shared_environment)
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn weston(&self) -> &crate::weston::Weston {
        &self.weston
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn dbus(&self) -> &crate::dbus::DBusSession {
        &self.dbus
    }

    pub(crate) fn home(&self) -> &TempDir {
        &self.home
    }
}
