use std::env;
use std::path::{Component, Path, PathBuf};

pub fn relative_to_cwd(path: &Path) -> Option<String> {
    relative_to_cwd_with(path, env::current_dir().ok().as_deref())
}

pub struct DisplayPathBase {
    resolution: Option<(PathBuf, PathBuf)>,
}

impl DisplayPathBase {
    pub fn new(base_dir: &Path) -> Self {
        let Ok(cwd) = env::current_dir() else {
            return Self { resolution: None };
        };
        let absolute_base = if base_dir.is_absolute() {
            base_dir.to_path_buf()
        } else {
            cwd.join(base_dir)
        };
        let resolution = match (cwd.canonicalize(), absolute_base.canonicalize()) {
            (Ok(cwd), Ok(base)) => (base, cwd),
            _ => (absolute_base, cwd),
        };
        Self {
            resolution: Some(resolution),
        }
    }

    pub fn display_path(&self, rel: &Path) -> Option<String> {
        let (base, cwd) = self.resolution.as_ref()?;
        let path = base.join(rel);
        let relative = path.strip_prefix(cwd).ok().and_then(relativize);
        Some(relative.unwrap_or_else(|| path.display().to_string()))
    }
}

fn relative_to_cwd_with(path: &Path, cwd: Option<&Path>) -> Option<String> {
    let cwd = cwd?;
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };

    if let (Ok(base), Ok(target)) = (cwd.canonicalize(), absolute.canonicalize()) {
        return relativize(target.strip_prefix(&base).ok()?);
    }
    relativize(absolute.strip_prefix(cwd).ok()?)
}

fn relativize(rel: &Path) -> Option<String> {
    let mut segments = Vec::new();
    for component in rel.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(segment) => segments.push(segment.to_str()?),
            _ => return None,
        }
    }
    (!segments.is_empty()).then(|| segments.join("/"))
}
