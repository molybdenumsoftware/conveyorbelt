use tracing::subscriber::{self, DefaultGuard};
use tracing_subscriber::fmt::time::UtcTime;

pub(crate) fn init() -> DefaultGuard {
    subscriber::set_default(
        tracing_subscriber::fmt()
            .with_test_writer()
            .with_ansi_sanitization(false)
            .with_target(false)
            .with_level(false)
            .with_timer(UtcTime::new(time::macros::format_description!(
                "[hour]:[minute]:[second].[subsecond digits:3]Z"
            )))
            .finish(),
    )
}
