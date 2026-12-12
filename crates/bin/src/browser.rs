use std::os::fd::AsRawFd;

use anyhow::{Context as _, anyhow};
use chromiumoxide::{
    BrowserConfig, Page,
    cdp::browser_protocol::target::{
        CloseTargetParams, EventTargetCreated, EventTargetDestroyed, GetTargetsParams,
    },
};
use futures::StreamExt as _;
use state_for_testing::TESTING_MODE;
use tempfile::tempdir;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    task::yield_now,
};
use tracing::{debug, info};

#[derive(Debug)]
pub(crate) struct Browser {
    websocket_address: String,
    page: Page,
    log_tx: tokio::net::unix::pipe::Sender,
    _inner: chromiumoxide::Browser,
}

impl Browser {
    pub(crate) fn websocket_address(&self) -> &str {
        &self.websocket_address
    }

    pub(crate) async fn launch(url: &str) -> anyhow::Result<Self> {
        let dir = tempdir().context("create data dir")?;
        debug!("data dir {:?}", dir.path());

        let (log_tx, log_rx) = tokio::net::unix::pipe::pipe().context("create pipe")?;
        let log_tx_fd = log_tx.as_raw_fd();
        let mut config = BrowserConfig::builder()
            .with_head()
            .arg("enable-logging")
            .arg(("v", "1"))
            .arg(("log-file", format!("/dev/fd/{log_tx_fd}").as_str()))
            .viewport(None)
            .user_data_dir(dir.path())
            .port(0);

        let mut log_rx = BufReader::new(log_rx).lines();
        tokio::spawn(async move {
            loop {
                yield_now().await;
                let line = log_rx.next_line().await;
                if let Ok(Some(line)) = line {
                    debug!("itself {line}");
                }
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

        let mut target_created = browser
            .event_listener::<EventTargetCreated>()
            .await
            .context("listen target created")?;

        let pid = browser
            .get_mut_child()
            .context("get child")?
            .as_mut_inner()
            .id()
            .context("get pid")?;

        info!("launched {pid}");

        tokio::spawn(async move { while handler.next().await.is_some() {} });

        if let Some(target_created) = target_created.next().await {
            debug!("{target_created:?}")
        }

        let targets = browser
            .execute(GetTargetsParams { filter: None })
            .await
            .context("get targets")?;

        for target in &targets.target_infos {
            if target.url != "chrome://newtab/" {
                continue;
            }

            let mut destroyed = browser
                .event_listener::<EventTargetDestroyed>()
                .await
                .context("listen target destroyed")?;

            tokio::spawn(async move {
                if let Some(destroyed) = destroyed.next().await {
                    debug!("{destroyed:?}");
                }
            });

            debug!("destroying {target:?}");

            browser
                .execute(CloseTargetParams {
                    target_id: target.target_id.clone(),
                })
                .await
                .context("close newtab page")?;
        }

        let websocket_address = browser.websocket_address().clone();
        info!("navigate {url}");
        let page = browser.new_page(url).await.context("create page")?;

        Ok(Browser {
            _inner: browser,
            websocket_address,
            log_tx,
            page,
        })
    }

    pub(crate) async fn reload_page(&mut self) -> anyhow::Result<()> {
        debug!("reload page");
        self.page.reload().await.context("reload page")?;
        info!("reloaded page");
        Ok(())
    }
}
