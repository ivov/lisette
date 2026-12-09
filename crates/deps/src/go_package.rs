use std::path::{Path, PathBuf};

use stdlib::Target;

#[derive(Clone, Copy)]
pub struct Replacement<'a> {
    pub path: &'a str,
    pub version: &'a str,
}

#[derive(Clone, Copy)]
pub enum ReplacementTarget<'a> {
    Module(Replacement<'a>),
    LocalDirectory,
}

#[derive(Clone, Copy)]
pub struct GoModule<'a> {
    pub path: &'a str,
    pub version: &'a str,
    pub replacement: Option<ReplacementTarget<'a>>,
}

pub struct GoPackage<'a> {
    pub module: GoModule<'a>,
    pub package: &'a str,
}

impl GoPackage<'_> {
    pub fn typedef_path(&self, base_dir: &Path, target: Target) -> PathBuf {
        let target_dir = base_dir.join(target.cache_segment());
        let module_dir = match self.module.replacement {
            Some(ReplacementTarget::Module(replacement)) => target_dir
                .join("replaced")
                .join(self.module.path)
                .join("module")
                .join(format!("{}@{}", replacement.path, replacement.version)),
            Some(ReplacementTarget::LocalDirectory) => target_dir
                .join("replaced")
                .join(self.module.path)
                .join("local"),
            None => target_dir.join(format!("{}@{}", self.module.path, self.module.version)),
        };

        let relative = if self.package == self.module.path {
            ""
        } else {
            self.package
                .strip_prefix(self.module.path)
                .and_then(|s| s.strip_prefix('/'))
                .unwrap_or("")
        };

        let last_segment = self.package.rsplit('/').next().unwrap_or(self.package);

        let filename = format!("{}.d.lis", last_segment);

        if relative.is_empty() {
            module_dir.join(filename)
        } else {
            module_dir.join(relative).join(&filename)
        }
    }
}
