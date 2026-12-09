use std::borrow::Borrow;
use std::fmt;
use std::ops::Deref;

pub const ENTRY_PACKAGE_ID: &str = "_entry_";

pub const ROOT_IMPORT: &str = "root";

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackageId(String);

impl PackageId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for PackageId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for PackageId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl Borrow<str> for PackageId {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for PackageId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl Deref for PackageId {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.as_str()
    }
}

impl fmt::Display for PackageId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl PartialEq<str> for PackageId {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for PackageId {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

pub const GO_IMPORT_PREFIX: &str = "go:";

pub const PRELUDE_PACKAGE_ID: &str = "prelude";

pub const PRELUDE_PREFIX: &str = "prelude.";

pub fn is_go_import(id: &str) -> bool {
    id.starts_with(GO_IMPORT_PREFIX)
}

pub fn strip_go_prefix(id: &str) -> Option<&str> {
    id.strip_prefix(GO_IMPORT_PREFIX)
}

pub fn is_prelude_symbol(id: &str) -> bool {
    id.starts_with(PRELUDE_PREFIX)
}

pub fn strip_prelude_prefix(id: &str) -> Option<&str> {
    id.strip_prefix(PRELUDE_PREFIX)
}

pub fn is_internal_package_id(id: &str) -> bool {
    id == PRELUDE_PACKAGE_ID || id == "**test_prelude" || id == "**nominal" || is_go_import(id)
}

pub fn go_import_default_name(import_path: &str) -> &str {
    let path = strip_go_prefix(import_path).unwrap_or(import_path);
    let mut segments = path.rsplit('/');
    let last = segments.next().unwrap_or(path);
    if is_major_version_segment(last)
        && let Some(preceding) = segments.next()
    {
        return preceding;
    }
    last
}

fn is_major_version_segment(segment: &str) -> bool {
    segment
        .strip_prefix('v')
        .and_then(|digits| digits.parse::<u32>().ok())
        .is_some_and(|major| major >= 2)
}
