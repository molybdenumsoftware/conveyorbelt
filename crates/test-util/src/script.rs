use std::{fs::Permissions, io::Write as _, os::unix::fs::PermissionsExt as _, sync::LazyLock};

use anyhow::Context as _;
use indoc::formatdoc;
use tempfile::TempPath;
use tracing::info;

#[derive(Debug, Clone, derive_more::AsRef)]
#[as_ref(forward)]
pub struct Script(String);

pub static NOOP: LazyLock<ScriptFile> = LazyLock::new(|| {
    Script::noop()
        .into_executable()
        .context("write noop script")
        .unwrap()
});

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
        self.0.to_str().expect("library guarantee")
    }
}
