use std::{ffi::OsString, path::PathBuf, process};

use clap::{CommandFactory, Parser as _};
use clap_help::Printer;
use indoc::formatdoc;
use tracing::debug;

#[derive(Debug, Clone, clap::Parser)]
#[clap(version)]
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
        let error = match Self::try_parse() {
            Ok(args) => {
                debug!("arguments parsed: {args:?}");
                return args;
            }
            Err(e) => e,
        };

        let clap::error::ErrorKind::DisplayHelp = error.kind() else {
            error.exit();
        };

        let introduction = formatdoc! {r#"
            - statically serves (Static Web Server¹) 🫴🏼
            - launches chromium-based browser (²) 🌐
            - watches (git) source 🔍
            - invokes your arbitrary build command ⚡
            - reloads page (via Chrome DevTools Protocol³) 🔃
            - logs (configurable⁴) 📜

            Browsers other than the one automatically launched can be used, but only that one will automatically reload the page.
        "#};

        let footnotes = formatdoc! {r#"
            1. https://static-web-server.net/
            2. default chromiumoxide detection (overridable via `CHROME`)
            3. https://chromedevtools.github.io/devtools-protocol/
            4. See Rust item `tracing_subscriber::EnvFilter`
        "#};

        let mut printer = Printer::new(Args::command())
            .with_width(80)
            .with("introduction", &introduction)
            .with("footnotes", &footnotes)
            .with(
                "description",
                option_env!("_CARGO_PKG_DESCRIPTION")
                    .unwrap_or_else(|| env!("CARGO_PKG_DESCRIPTION")),
            )
            .without("author");

        let keys = printer.template_keys_mut();

        let index_of_title = keys
            .iter()
            .enumerate()
            .find_map(|(i, k)| if *k == "title" { Some(i) } else { None })
            .expect("title key guaranteed");

        keys.insert(index_of_title + 1, "description");
        keys.push("footnotes");
        printer.print_help();
        process::exit(0);
    }
}
