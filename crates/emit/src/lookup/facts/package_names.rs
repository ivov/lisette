use crate::target::names::go_name::GoExport;
use crate::target::names::receiver::ReceiverGenerics;
use rustc_hash::FxHashMap;
use rustc_hash::FxHashSet;
use std::borrow::Cow;
use syntax::EcoString;
use syntax::ast::Generic;
use syntax::go_names::is_go_reserved_word;
use syntax::types::Symbol;

use crate::target::names::go_name;

#[derive(Clone, Default)]
pub(crate) struct PackageNames {
    escape_remap: FxHashMap<String, String>,
    generic_renames: FxHashMap<String, String>,
    generic_go_names: FxHashSet<String>,
    declared_names: FxHashSet<String>,
    import_qualifiers: FxHashSet<String>,
    unexported_type_names: FxHashSet<String>,
    omitted_make_functions: FxHashMap<Symbol, FxHashSet<EcoString>>,
}

impl PackageNames {
    pub(crate) fn generic_go_name<'argument>(
        &'argument self,
        source_name: &'argument str,
    ) -> Cow<'argument, str> {
        match self.generic_rename(source_name) {
            Some(renamed) => Cow::Borrowed(renamed),
            None => go_name::escape_type_name(source_name),
        }
    }

    pub(crate) fn receiver_generics(&self, generics: &[Generic]) -> ReceiverGenerics {
        ReceiverGenerics(
            generics
                .iter()
                .map(|generic| self.generic_go_name(&generic.name).into_owned())
                .collect(),
        )
    }

    pub(crate) fn free_function_go_name(&self, name: &str, export: GoExport) -> String {
        match export {
            GoExport::Exported => go_name::snake_to_camel(name),
            GoExport::Unexported => self
                .escape_remap(name)
                .map(str::to_string)
                .unwrap_or_else(|| go_name::escape_reserved(name).into_owned()),
        }
    }

    pub(crate) fn set_block_names(
        &mut self,
        mut declared_names: FxHashSet<String>,
        import_qualifiers: FxHashSet<String>,
    ) {
        declared_names.retain(|name| !self.is_unexported_type_name(name));
        self.declared_names = declared_names;
        self.import_qualifiers = import_qualifiers;
    }

    pub(crate) fn set_unexported_type_names(&mut self, names: FxHashSet<String>) {
        self.unexported_type_names = names;
    }

    pub(crate) fn is_unexported_type_name(&self, go_name: &str) -> bool {
        self.unexported_type_names.contains(go_name)
    }

    pub(crate) fn set_escape_remap(&mut self, escape_remap: FxHashMap<String, String>) {
        self.escape_remap = escape_remap;
    }

    pub(crate) fn set_generic_names(
        &mut self,
        source_names: &FxHashSet<EcoString>,
        generic_renames: FxHashMap<String, String>,
    ) {
        self.generic_renames = generic_renames;
        self.generic_go_names = source_names
            .iter()
            .map(|name| self.generic_go_name(name).into_owned())
            .collect();
    }

    pub(crate) fn is_generic_name(&self, go_name: &str) -> bool {
        self.generic_go_names.contains(go_name)
    }

    pub(crate) fn set_omitted_make_functions(
        &mut self,
        omitted: FxHashMap<Symbol, FxHashSet<EcoString>>,
    ) {
        self.omitted_make_functions = omitted;
    }

    pub(crate) fn emits_make_function(&self, enum_id: &str, variant: &str) -> bool {
        !self
            .omitted_make_functions
            .get(enum_id)
            .is_some_and(|variants| variants.contains(variant))
    }

    pub(crate) fn escape_remap(&self, lisette_name: &str) -> Option<&str> {
        self.escape_remap.get(lisette_name).map(String::as_str)
    }

    pub(crate) fn generic_rename(&self, source_name: &str) -> Option<&str> {
        self.generic_renames.get(source_name).map(String::as_str)
    }

    pub(crate) fn declares_name(&self, go_name: &str) -> bool {
        self.declared_names.contains(go_name)
    }

    pub(crate) fn is_package_block_name(&self, go_name: &str) -> bool {
        self.declared_names.contains(go_name) || self.import_qualifiers.contains(go_name)
    }

    pub(crate) fn fresh_package_name(
        &self,
        base: &str,
        also_taken: impl Fn(&str) -> bool,
    ) -> String {
        go_name::fresh_suffixed(base, |candidate| {
            self.is_package_block_name(candidate)
                || self.is_unexported_type_name(candidate)
                || is_go_reserved_word(candidate)
                || also_taken(candidate)
        })
    }
}
