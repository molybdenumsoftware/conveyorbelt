use std::ffi::OsString;

use clap::Parser as _;
use indoc::concatdoc;
use tracing::debug;

use crate::serve_path::ServePath;

#[derive(Debug, Clone, clap::Parser)]
#[clap(
    long_about=concatdoc! {
        env!("_CARGO_PKG_DESCRIPTION"),"

        - statically serves 🫴🏼
        - launches browser 🌐
        - watches (git) source 🔍
        - invokes your build command ⚡
        - reloads page 🔃
        - logs everything 📜
    "}
)]
pub(crate) struct Args {
    /// Path to serve
    ///
    /// Presumably, this is where your build command writes to.
    ///
    /// Resolved at request time, so it may be re-created.
    /// May be a symlink.
    pub(crate) serve_path: ServePath,
    /// Build command to invoke on change
    ///
    /// On success, page reloads.
    #[arg(last = true, required = true, value_hint = clap::ValueHint::CommandWithArguments)]
    pub(crate) build_command: Vec<OsString>,
}

pub(crate) fn parse() -> Args {
    let args = Args::parse();
    debug!("arguments parsed: {args:?}");
    args
}
