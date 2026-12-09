pub(super) mod loader;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use deps::TypedefLocator;

use loader::{Loader, ParseMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompilePhase {
    #[default]
    Check,
    Emit {
        emit_build: u64,
    },
    Test {
        emit_build: u64,
    },
}

impl CompilePhase {
    pub(super) fn includes_tests(self) -> bool {
        matches!(self, Self::Check | Self::Test { .. })
    }

    pub(super) fn emit_build(self) -> Option<u64> {
        match self {
            Self::Check => None,
            Self::Emit { emit_build } | Self::Test { emit_build } => Some(emit_build),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProjectKind {
    #[default]
    Binary,
    Library,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisScope {
    Script { inside_project: bool },
    Directory,
    Project(PathBuf),
}

impl AnalysisScope {
    pub(super) fn script_unit(&self) -> Option<ScriptUnit> {
        match self {
            Self::Script { inside_project } => Some(ScriptUnit {
                inside_project: *inside_project,
            }),
            Self::Directory | Self::Project(_) => None,
        }
    }

    pub(super) fn has_project_root(&self) -> bool {
        matches!(self, Self::Project(_))
    }

    pub(super) fn project_root(&self) -> Option<&Path> {
        match self {
            Self::Project(root) => Some(root),
            Self::Script { .. } | Self::Directory => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ScriptUnit {
    pub(super) inside_project: bool,
}

#[derive(Clone)]
pub struct EntryFile {
    pub(super) source: String,
    pub(super) filename: String,
    pub(super) display_path: String,
    pub(super) parse_mode: ParseMode,
}

impl EntryFile {
    pub fn new(source: String, filename: String, display_path: String) -> Self {
        Self {
            source,
            filename,
            display_path,
            parse_mode: ParseMode::Strict,
        }
    }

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
    pub entry: Option<EntryFile>,
    pub compile_phase: CompilePhase,
    pub project_kind: ProjectKind,
    pub locator: &'a TypedefLocator,
    pub go_module: &'a str,
    pub disable_cache: bool,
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RecoverTarget {
    #[default]
    None,
    Package(String),
}

impl RecoverTarget {
    pub(super) fn parse_mode(&self, package_id: &str) -> ParseMode {
        if self.covers(package_id) {
            ParseMode::Recover
        } else {
            ParseMode::Strict
        }
    }

    pub(super) fn covers(&self, package_id: &str) -> bool {
        match self {
            Self::None => false,
            Self::Package(target) => target == package_id,
        }
    }
}

pub struct GoTypedef<'a> {
    pub source: &'a str,
    pub cache_path: Option<PathBuf>,
}
