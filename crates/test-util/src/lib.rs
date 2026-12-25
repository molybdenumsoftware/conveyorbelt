mod dbus;
mod environment;
mod fixture;
mod html_page;
mod script;
mod timeout;
mod trace;
mod weston;

use std::sync::LazyLock;

pub use fixture::Fixture;
pub use html_page::HtmlPage;
pub use script::Script;
pub use timeout::timeout;
use tokio::runtime::Runtime;

use crate::environment::test_environment;

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .thread_name("test-rt")
        .enable_all()
        .build()
        .expect("build runtime")
});

pub fn test(test: impl AsyncFn()) {
    RUNTIME.block_on(async {
        // initialize tracing-subscriber
        let _ = test_environment().await;

        timeout::timeout(test()).await;
    });
}
