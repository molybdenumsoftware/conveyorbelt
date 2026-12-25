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

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    // stay on the single test thread to isolate traces
    tokio::runtime::Builder::new_current_thread()
        .thread_name("test-rt")
        .enable_all()
        .build()
        .expect("build runtime")
});

pub fn test(test: impl Future<Output = ()>) {
    RUNTIME.block_on(async {
        timeout::timeout(test).await;
    });
}
