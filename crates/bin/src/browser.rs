use anyhow::{Context as _, anyhow};
use async_tempfile::{TempDir, TempFile};
use chromiumoxide::{BrowserConfig, Page, cdp::browser_protocol::target::EventTargetDestroyed};
use futures::StreamExt as _;
use notify::{EventKindMask, Watcher};
use state_for_testing::TESTING_MODE;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    task::yield_now,
};
use tracing::{debug, info, warn};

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
        let mut log_file = TempFile::new().await.context("create temp log file")?;
        let log_file_path = log_file.file_path().to_owned();
        let log_file_path_str = log_file_path.to_str().context("path to str")?;

        let mut config = BrowserConfig::builder()
            .respect_https_errors()
            .with_head()
            .arg("enable-logging")
            // TODO: parse and map browser log levels to that of tracing
            .arg(("log-level", "1")) // 1 means WARN
            .arg(("log-file", log_file_path_str))
            .viewport(None)
            .user_data_dir(dir.dir_path())
            .port(0);

        let watcher_config = notify::Config::default().with_event_kinds(EventKindMask::MODIFY_DATA);
        let (log_notifier, mut log_rx) = tokio::sync::mpsc::unbounded_channel();

        let mut log_watcher = notify::RecommendedWatcher::new(log_notifier, watcher_config)
            .context("create log watcher")?;

        tokio::spawn(async move {
            while let Some(result) = log_rx.recv().await {
                yield_now().await;
                if let Err(error) = result {
                    warn!("error watching browser log file {error}");
                    continue;
                }
                let mut lines = BufReader::new(&mut log_file).lines();
                loop {
                    let line = match lines.next_line().await {
                        Err(error) => {
                            warn!("error reading browser log file {error}");
                            break;
                        }
                        Ok(None) => break,
                        Ok(Some(line)) => line,
                    };
                    debug!("{line}");
                }
            }
        });

        log_watcher
            .watch(&log_file_path, notify::RecursiveMode::NonRecursive)
            .context("init log watcher")?;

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
