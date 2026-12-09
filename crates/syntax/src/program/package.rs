use crate::collections::DenseMap;
use ecow::EcoString;
use rustc_hash::{FxHashMap, FxHashSet};

use super::file::File;
use super::{Definition, Visibility};
use crate::types::Symbol;

#[derive(Debug, Clone)]
pub struct Package {
    pub id: String,
    pub files: FxHashMap<u32, File>,
    pub definitions: DenseMap<Symbol, Definition>,
    pub unsupported_go_symbols: FxHashMap<EcoString, String>,
    pub uninferred_exports: Option<UninferredExports>,
}

#[derive(Debug, Clone)]
pub enum UninferredExports {
    Known(FxHashSet<EcoString>),
    Unreadable,
}

impl UninferredExports {
    pub fn may_contain(&self, member: &str) -> bool {
        match self {
            Self::Known(names) => names.contains(member),
            Self::Unreadable => true,
        }
    }
}

impl Package {
    pub fn new(id: &str) -> Package {
        Package {
            id: id.to_string(),
            files: Default::default(),
            definitions: Default::default(),
            unsupported_go_symbols: Default::default(),
            uninferred_exports: None,
        }
    }

    pub fn nominal() -> Package {
        Package::new("**nominal")
    }

    pub fn is_public(&self, qualified_name: &str) -> bool {
        if let Some(definition) = self.definitions.get(qualified_name) {
            return definition.visibility == Visibility::Public;
        }

        false
    }

    pub fn get_file(&self, file_id: u32) -> Option<&File> {
        self.files.get(&file_id)
    }

    pub fn file_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.source_file_entries().map(|(file_id, _)| *file_id)
    }

    pub fn source_files(&self) -> impl Iterator<Item = &File> {
        self.files.values().filter(|file| !file.is_d_lis())
    }

    pub fn source_file_entries(&self) -> impl Iterator<Item = (&u32, &File)> {
        self.files.iter().filter(|(_, file)| !file.is_d_lis())
    }

    pub fn typedef_files(&self) -> impl Iterator<Item = &File> {
        self.files.values().filter(|file| file.is_d_lis())
    }

    pub fn is_typedef(&self, file_id: u32) -> bool {
        self.files.get(&file_id).is_some_and(File::is_d_lis)
    }

    pub fn is_empty_stub(&self) -> bool {
        self.files.is_empty() && self.definitions.is_empty()
    }
}
