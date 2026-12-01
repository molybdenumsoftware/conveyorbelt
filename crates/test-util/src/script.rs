use std::{fs::Permissions, io::Write as _, os::unix::fs::PermissionsExt as _};

use anyhow::Context as _;
use indoc::formatdoc;
use tempfile::TempPath;
use tracing::info;

use crate::SERVE_PATH;
use crate::SRC_PATH;

#[derive(Debug, Clone, derive_more::AsRef)]
#[as_ref(forward)]
pub struct Script(String);

#[static_init::dynamic(lazy, drop)]
pub static mut NOOP: ScriptFile = Script::noop()
    .into_executable()
    .context("write noop script")
    .unwrap();

impl Script {
    pub(crate) fn new(executable_path: &'static str, content: impl Into<String>) -> Self {
        let content = content.into();

        let content = formatdoc! {r#"
            #! {executable_path}
            {content}
        "#};

        Self(content)
    }

    pub fn bash(content: impl Into<String>) -> Self {
        Self::new(env!("_BASH_EXECUTABLE"), content)
    }

    pub fn nu(content: impl Into<String>) -> Self {
        Self::new(env!("NU_EXECUTABLE"), content)
    }

    pub fn noop() -> Self {
        Self::nu("")
    }

    pub fn into_executable(self) -> anyhow::Result<ScriptFile> {
        let mut temp_file = tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o755))
            .tempfile()
            .context("temporary build command file")?;

        temp_file.as_file_mut().write_all(self.0.as_bytes())?;
        let temp_path = temp_file.into_temp_path();
        info!("wrote executable script {:?}", temp_path);
        Ok(ScriptFile(temp_path))
    }

    pub fn trivial_copying() -> Self {
        Script::nu(formatdoc! {r#"
            if ("{SERVE_PATH}" | path exists) {{
                rm --recursive {SERVE_PATH}
            }}
            mkdir {SRC_PATH}
            cp --verbose --recursive --preserve [mode, link] {SRC_PATH} {SERVE_PATH}
        "#})
    }
}

#[derive(Debug, derive_more::Deref, derive_more::AsRef)]
#[deref(forward)]
#[as_ref(forward)]
pub struct ScriptFile(TempPath);
