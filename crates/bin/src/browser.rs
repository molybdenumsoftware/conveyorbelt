use anyhow::{Context as _, anyhow};
use chromiumoxide::{BrowserConfig, Page, cdp::browser_protocol::target::EventTargetDestroyed};
use futures::StreamExt as _;
use state_for_testing::TESTING_MODE;
use tempfile::tempdir;
use tracing::{debug, info};

#[derive(Debug)]
pub(crate) struct Browser {
    websocket_address: String,
    page: Page,
    _inner: chromiumoxide::Browser,
}

impl Browser {
    pub(crate) fn websocket_address(&self) -> &str {
        &self.websocket_address
    }

    pub(crate) async fn launch(url: &str) -> anyhow::Result<Self> {
        let dir = tempdir().context("create data dir")?;
        debug!("data dir {:?}", dir.path());

        let mut config = BrowserConfig::builder()
            .with_head()
            .viewport(None)
            .user_data_dir(dir.path())
            .port(0);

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
        info!("navigate {url}");
        let page = browser.new_page(url).await.context("create page")?;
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

        Ok(Browser {
            _inner: browser,
            websocket_address,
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
