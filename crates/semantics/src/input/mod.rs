pub(crate) mod diagnostics;
pub mod loader;
pub mod path;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use deps::TypedefLocator;

use loader::{Loader, ParseMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompilePhase {
    #[default]
    Check,
    Emit,
    Test,
}

impl CompilePhase {
    pub fn includes_tests(self) -> bool {
        matches!(self, Self::Check | Self::Test)
    }

    pub(crate) fn emits(self) -> bool {
        matches!(self, Self::Emit | Self::Test)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProjectKind {
    #[default]
    Binary,
    Library,
}

/// The filesystem context in which analysis runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisScope {
    /// One file, with nothing beside it, possibly under a project it is not part of.
    Script {
        inside_project: bool,
    },
    Directory,
    Project(PathBuf),
}

impl AnalysisScope {
    pub(crate) fn script_unit(&self) -> Option<ScriptUnit> {
        match self {
            Self::Script { inside_project } => Some(ScriptUnit {
                inside_project: *inside_project,
            }),
            Self::Directory | Self::Project(_) => None,
        }
    }

    pub(crate) fn has_project_root(&self) -> bool {
        matches!(self, Self::Project(_))
    }

    pub(crate) fn project_root(&self) -> Option<&Path> {
        match self {
            Self::Project(root) => Some(root),
            Self::Script { .. } | Self::Directory => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ScriptUnit {
    pub(crate) inside_project: bool,
}

pub struct EntryFile {
    pub(crate) source: String,
    pub(crate) filename: String,
    pub(crate) display_path: String,
    pub(crate) parse_mode: ParseMode,
}

impl EntryFile {
    /// Creates an entry whose syntax errors stop analysis.
    pub fn new(source: String, filename: String, display_path: String) -> Self {
        Self {
            source,
            filename,
            display_path,
            parse_mode: ParseMode::Strict,
        }
    }

    /// Creates an entry whose parser errors retain the valid partial AST.
    /// Lexer errors remain fatal.
    pub fn recovering(source: String, filename: String, display_path: String) -> Self {
        Self {
            source,
            filename,
            display_path,
            parse_mode: ParseMode::Recover,
        }
    }
}

pub struct AnalyzeInput<'a> {
    pub load_siblings: bool,
    pub scope: AnalysisScope,
    pub loader: &'a dyn Loader,
    /// An explicitly supplied file, when the caller has one. Project files not
    /// supplied here are discovered through the loader.
    pub entry: Option<EntryFile>,
    pub compile_phase: CompilePhase,
    pub project_kind: ProjectKind,
    pub locator: &'a TypedefLocator,
    /// Go module path (from `lisette.toml`); folded into the cache emit-artifact
    /// hash so a project rename invalidates Go outputs.
    pub go_module: &'a str,
    /// When true, `analyze` skips both cache load and save. Set by the CLI for
    /// `--sourcemap` Emit so cwd-decorated Go files are not reused across cwds.
    pub disable_cache: bool,
    /// Which package keeps partial ASTs through parse errors, so that one
    /// broken file does not blank out everything around it.
    pub recover_target: RecoverTarget,
    pub cancellation: Cancellation,
}

#[derive(Debug, Clone, Default)]
pub struct Cancellation(Option<Arc<AtomicBool>>);

impl Cancellation {
    pub fn new() -> Self {
        Self(Some(Arc::new(AtomicBool::new(false))))
    }

    pub fn cancel(&self) {
        if let Some(flag) = &self.0 {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
    }
}

/// The one package, if any, that parses with error recovery.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RecoverTarget {
    #[default]
    None,
    Package(String),
}

impl RecoverTarget {
    pub(crate) fn parse_mode(&self, package_id: &str) -> ParseMode {
        if self.covers(package_id) {
            ParseMode::Recover
        } else {
            ParseMode::Strict
        }
    }

    pub(crate) fn covers(&self, package_id: &str) -> bool {
        match self {
            Self::None => false,
            Self::Package(target) => target == package_id,
        }
    }
}

pub struct GoTypedef<'a> {
    pub source: &'a str,
    /// `None` for an embedded stdlib typedef.
    pub cache_path: Option<PathBuf>,
}
