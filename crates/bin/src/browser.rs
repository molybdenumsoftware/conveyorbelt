use std::os::fd::AsRawFd;

use anyhow::{Context as _, anyhow};
use async_tempfile::TempDir;
use chromiumoxide::{BrowserConfig, Page, cdp::browser_protocol::target::EventTargetDestroyed};
use futures::StreamExt as _;
use rustix::io::{FdFlags, fcntl_getfd, fcntl_setfd};
use state_for_testing::TESTING_MODE;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    task::yield_now,
};
use tracing::{debug, info};

#[derive(Debug)]
pub(crate) struct Browser {
    websocket_address: String,
    page: Page,
    _inner: chromiumoxide::Browser,
    _dir: TempDir,
}

impl Browser {
    pub(crate) fn websocket_address(&self) -> &str {
        &self.websocket_address
    }

    pub(crate) async fn init(url: &str) -> anyhow::Result<Self> {
        let dir = TempDir::new().await.context("create data dir")?;
        debug!("data dir {:?}", dir.dir_path());

        let (log_tx, log_rx) = tokio::net::unix::pipe::pipe().context("create pipe")?;
        let mut log_tx_flags = fcntl_getfd(&log_tx).context("get fd flags")?;
        log_tx_flags.remove(FdFlags::CLOEXEC);
        fcntl_setfd(&log_tx, log_tx_flags).context("set fd flags")?;
        let log_tx_fd = log_tx.as_raw_fd();

        let mut config = BrowserConfig::builder()
            .respect_https_errors()
            .with_head()
            .arg("enable-logging")
            // TODO: parse and map browser log levels to that of tracing
            .arg(("log-level", "1")) // 1 means WARN
            .arg(("log-file", format!("/dev/fd/{log_tx_fd}").as_str()))
            .viewport(None)
            .user_data_dir(dir.dir_path())
            .port(0);

        let mut log_rx = BufReader::new(log_rx).lines();
        tokio::spawn(async move {
            while let Ok(Some(line)) = log_rx.next_line().await {
                debug!("{line}");
                yield_now().await;
            }
        });

        if std::env::var(TESTING_MODE).is_ok() {
            config = config.no_sandbox();
        }

        let config = config
            .build()
            .map_err(|s| anyhow!("{s}"))
            .context("build config")?;

        debug!("launching {config:?}");

        let (mut browser, mut handler) = chromiumoxide::Browser::launch(config)
            .await
            .context("launch")?;

        let pid = browser
            .get_mut_child()
            .context("get child")?
            .as_mut_inner()
            .id()
            .context("get pid")?;

        info!("launched {pid}");

        tokio::spawn(async move { while handler.next().await.is_some() {} });

        let websocket_address = browser.websocket_address().clone();
        info!("create page and navigate to {url}");
        debug!("create blank page");
        let page = browser
            .new_page("about:blank")
            .await
            .context("create page")?;
        debug!("page created {page:?}");

        let mut target_destroyed_events = browser
            .event_listener::<EventTargetDestroyed>()
            .await
            .unwrap();

        tokio::spawn(async move {
            while let Some(event) = target_destroyed_events.next().await {
                debug!("page closed: {:?}", event.target_id);
            }
        });

        for some_page in browser.pages().await.context("get pages")? {
            if some_page.target_id() == page.target_id() {
                continue;
            }
            debug!("closing {some_page:?}");
            some_page.close().await.context("close newtab page")?;
        }

        debug!("navigate to {url}");
        page.goto(url)
            .await
            .with_context(|| format!("navigate page to {url}"))?;

        info!("page loaded");

        Ok(Browser {
            _inner: browser,
            websocket_address,
            page,
            _dir: dir,
        })
    }

    pub(crate) async fn reload_page(&mut self) -> anyhow::Result<()> {
        debug!("reload page");
        self.page.reload().await.context("reload page")?;
        info!("reloaded page");
        Ok(())
    }
}
