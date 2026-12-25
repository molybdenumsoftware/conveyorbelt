use std::sync::OnceLock;

use tracing_subscriber::fmt::time::UtcTime;

static _TRACE_INIT_LOCK: OnceLock<()> = OnceLock::new();

pub(crate) fn init() {
    _TRACE_INIT_LOCK.get_or_init(|| {
        tracing_subscriber::fmt()
            .with_test_writer()
            .with_ansi_sanitization(false)
            .with_target(false)
            .with_level(false)
            .with_timer(UtcTime::new(time::macros::format_description!(
                "[hour]:[minute]:[second].[subsecond digits:3]Z"
            )))
            .init();
    });
}
