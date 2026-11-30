use std::{fs::Permissions, io::Write as _, os::unix::fs::PermissionsExt as _};

use anyhow::Context as _;
use indoc::formatdoc;
use tempfile::TempPath;
use tracing::info;

use crate::SERVE_PATH;
use crate::SRC_PATH;

#[derive(Debug, Clone, derive_more::AsRef)]
#[as_ref(forward)]
pub(crate) struct Script(String);

impl Script {
    pub(crate) fn new(executable_path: &'static str, content: impl Into<String>) -> Self {
        let content = content.into();

        let content = formatdoc! {r#"
            #! {executable_path}
            {content}
        "#};

        Self(content)
    }

    pub(crate) fn into_executable(self) -> anyhow::Result<ScriptFile> {
        let mut temp_file = tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o755))
            .tempfile()
            .context("temporary build command file")?;

        temp_file.as_file_mut().write_all(self.0.as_bytes())?;
        let temp_path = temp_file.into_temp_path();
        info!("wrote executable script {:?}", temp_path);
        Ok(ScriptFile(temp_path))
    }

    pub(crate) fn trivial_copying() -> Self {
        Script::new(
            env!("NU_EXECUTABLE"),
            formatdoc! {r#"
                if ("{SERVE_PATH}" | path exists) {{
                    rm --recursive {SERVE_PATH}
                }}
                mkdir {SRC_PATH}
                cp --verbose --recursive --preserve [mode, link] {SRC_PATH} {SERVE_PATH}
            "#},
        )
    }
}

#[derive(Debug, derive_more::Deref, derive_more::AsRef)]
#[deref(forward)]
#[as_ref(forward)]
pub(crate) struct ScriptFile(TempPath);
