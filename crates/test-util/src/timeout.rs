use core::time::Duration;

use futures::future::{Either, select};
use tracing::{error, info};

pub async fn timeout(test: impl Future<Output = ()>) {
    let duration = Duration::from_secs(30);
    let sleep = tokio::time::sleep(duration);

    match select(Box::pin(test), Box::pin(sleep)).await {
        Either::Left((_test, _sleep)) => info!("pass"),
        Either::Right((_sleep, _test)) => {
            let msg = format!("timed out after {duration:?}");
            error!("{msg}");
            panic!("{msg}");
        }
    };
}
