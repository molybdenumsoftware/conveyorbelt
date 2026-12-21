use std::{fs::Permissions, os::unix::fs::PermissionsExt as _};

use anyhow::Context as _;
use async_tempfile::TempPath;
use indoc::formatdoc;
use tokio::fs;
use tracing::info;

#[derive(Debug, Clone, derive_more::AsRef)]
#[as_ref(forward)]
pub struct Script(String);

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
        Self::new(env!("_BASH_EXE"), content)
    }

    pub fn nu(content: impl Into<String>) -> Self {
        Self::new(env!("NU_EXE"), content)
    }

    pub fn noop() -> Self {
        Self::nu("")
    }

    pub async fn into_executable(self) -> anyhow::Result<ScriptFile> {
        let temp_file = TempPath::new()
            .await
            .context("temporary build command file")?;

        fs::set_permissions(&temp_file, Permissions::from_mode(0o755))
            .await
            .context("set temporary file permissions")?;

        fs::write(&temp_file, self.0.as_bytes()).await?;
        info!("wrote executable script {:?}", temp_file.path());
        Ok(ScriptFile(temp_file))
    }

    pub fn copying(src_dir: &'static str, out_dir: &'static str) -> Self {
        Script::nu(formatdoc! {r#"
            if (r#'{src_dir}'# | path exists) {{
                rm --verbose --recursive r#'{out_dir}'#
            }}
            cp --verbose --recursive --preserve [mode, link] r#'{src_dir}'# r#'{out_dir}'#
        "#})
    }
}

#[derive(Debug, derive_more::AsRef)]
#[as_ref(forward)]
pub struct ScriptFile(TempPath);

impl std::ops::Deref for ScriptFile {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.0.path().to_str().expect("library guarantee")
    }
}
