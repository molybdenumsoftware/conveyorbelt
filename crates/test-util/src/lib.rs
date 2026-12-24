mod dbus;
mod environment;
mod fixture;
mod html_page;
mod script;
mod timeout;
mod weston;

pub use fixture::Fixture;
pub use html_page::HtmlPage;
pub use script::Script;
pub use timeout::timeout;

use crate::environment::test_environment;

pub async fn test(test: impl AsyncFn()) {
    // initialize tracing-subscriber
    let _ = test_environment().await;

    timeout::timeout(test()).await;
}
