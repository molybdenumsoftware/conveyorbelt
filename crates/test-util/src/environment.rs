use anyhow::Context as _;
use async_tempfile::TempDir;
use futures::future::try_join;
use tokio::sync::OnceCell;
use tracing::info;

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
        crate::trace::init();
        let home = TempDir::new().await.context("create temp home")?;

        #[cfg(target_os = "linux")]
        let (dbus, weston) = try_join(
            Box::pin(crate::dbus::DBusSession::spawn(&home)),
            Box::pin(crate::weston::Weston::spawn(&home)),
        )
        .await?;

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
