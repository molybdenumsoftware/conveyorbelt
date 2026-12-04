use std::ffi::OsString;

use clap::Parser as _;
use indoc::concatdoc;
use tracing::debug;

use crate::serve_path::ServePath;

#[derive(Debug, Clone, clap::Parser)]
#[clap(
    long_about=concatdoc! {
        env!("_CARGO_PKG_DESCRIPTION"),"

        A CLI daemon that can:

        - watch source
        - invoke arbitrary build command
        - statically serve
        - launch browser
        - trigger page reload
        - politely report what it's doing
    "}
)]
pub(crate) struct Args {
    /// A path to statically serve
    ///
    /// Statically served at `http://localhost:<available port>/`.
    /// Supposedly, this is where your build command writes to.
    /// It is resolved at request time, so it may be re-created and may be a symlink.
    /// A chromium browser is launched with that URL.
    pub(crate) serve_path: ServePath,
    /// A build command to invoke on change
    ///
    /// Project files, as determined by git, are watched for changes.
    /// On change, this command is invoked.
    /// If that process exits successfully, the browser page is reloaded.
    #[arg(last = true, required = true, value_hint = clap::ValueHint::CommandWithArguments)]
    pub(crate) build_command: Vec<OsString>,
}

pub(crate) fn parse() -> Args {
    let args = Args::parse();
    debug!("arguments parsed: {args:?}");
    args
}
