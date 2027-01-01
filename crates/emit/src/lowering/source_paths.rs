use std::path::{Path, PathBuf};

const TRIMMED_ROOT: &str = if cfg!(windows) {
    "C:/__lisette__"
} else {
    "/__lisette__"
};

#[derive(Clone, Debug)]
pub struct SourcePaths {
    working_dir: PathBuf,
    trimmed_dir: Option<TrimmedDir>,
}

#[derive(Clone, Debug)]
struct TrimmedDir {
    dir: PathBuf,
    replacement: String,
}

impl SourcePaths {
    pub fn absolute(working_dir: PathBuf) -> Self {
        Self {
            working_dir,
            trimmed_dir: None,
        }
    }

    pub fn trimmed(working_dir: PathBuf, dir: PathBuf, go_module: &str) -> Self {
        Self {
            working_dir,
            trimmed_dir: Some(TrimmedDir {
                dir,
                replacement: format!("{TRIMMED_ROOT}/{go_module}@/"),
            }),
        }
    }

    pub fn is_named_by(&self, go_path: &str, display_path: &str) -> bool {
        go_path == self.directive_path(display_path)
    }

    pub fn restore(&self, go_output: &str) -> String {
        let Some(trimmed) = &self.trimmed_dir else {
            return go_output.to_string();
        };
        let dir = trimmed.dir.join("").display().to_string();
        let restored = go_output.replace(&trimmed.replacement, &dir);
        if cfg!(windows) {
            restored.replace(&trimmed.replacement.replace('/', "\\"), &dir)
        } else {
            restored
        }
    }

    pub(crate) fn directive_path(&self, display_path: &str) -> String {
        let path = self.working_dir.join(display_path);
        self.trimmed_dir
            .as_ref()
            .and_then(|trimmed| trimmed.path_of(&path))
            .unwrap_or_else(|| path.display().to_string())
    }
}

impl TrimmedDir {
    fn path_of(&self, path: &Path) -> Option<String> {
        let source = path.parent()?.canonicalize().ok()?.join(path.file_name()?);
        let relative = source.strip_prefix(&self.dir).ok()?.to_str()?;
        let relative = if cfg!(windows) {
            relative.replace('\\', "/")
        } else {
            relative.to_string()
        };
        Some(format!("{}{relative}", self.replacement))
    }
}
