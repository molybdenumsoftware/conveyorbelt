use std::{ffi::OsString, path::PathBuf};

use clap::Parser as _;
use indoc::concatdoc;
use tracing::debug;

#[derive(Debug, Clone, clap::Parser)]
#[clap(
    long_about=concatdoc! {
        env!("_CARGO_PKG_DESCRIPTION"),"

        - statically serves (Static Web Server¹) 🫴🏼
        - launches chromium-based browser (²) 🌐
        - watches (git) source 🔍
        - invokes your arbitrary build command ⚡
        - reloads page (via Chrome DevTools Protocol³) 🔃
        - logs (configurable⁴) 📜

        ---

        1. https://static-web-server.net/
        2. https://docs.rs/chromiumoxide/", env!("CHROMIUMOXIDE_VERSION"), "/chromiumoxide/detection/fn.default_executable.html
        3. https://chromedevtools.github.io/devtools-protocol/
        4. See Rust item `tracing_subscriber::EnvFilter`
    "}
)]
pub(crate) struct Args {
    /// Path to serve
    ///
    /// Presumably, this is where your build command writes to.
    ///
    /// Resolved at request time, so it may be re-created.
    /// May be a symlink.
    pub(crate) serve_path: PathBuf,
    /// Build command to invoke on change
    ///
    /// On success, page reloads.
    #[arg(last = true, required = true, value_hint = clap::ValueHint::CommandWithArguments)]
    pub(crate) build_command: Vec<OsString>,
}

impl Args {
    pub(crate) fn obtain() -> Self {
        let args = Self::parse();
        debug!("arguments parsed: {args:?}");
        args
    }
}
