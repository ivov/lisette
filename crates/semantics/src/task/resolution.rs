use crate::input::loader;
use crate::task::*;
use crate::types::promotion::{self, MethodSelection};
use diagnostics::resolve;
use std::iter;
use syntax::ast::OwnerName;
use syntax::package_id::go_import_default_name;
use syntax::package_id::{PRELUDE_PACKAGE_ID, PRELUDE_PREFIX, is_go_import};
use syntax::program::{AliasKind, method_lookup_key};
use syntax::types::{SELF_TYPE_NAME, TypeKind, TypeScheme};

pub(crate) struct TypeOwner {
    pub(crate) written: OwnerName,
    pub(crate) target: Symbol,
    pub(crate) ty: TypeScheme,
    pub(crate) fixes_arguments: bool,
}

impl TypeOwner {
    pub(crate) fn is_specialized_alias(&self) -> bool {
        matches!(self.written, OwnerName::Alias(_)) && !self.ty.is_generic()
    }

    pub(crate) fn of(store: &Store, name: Symbol) -> Option<Self> {
        let definition = store.get_definition(&name)?;
        match &definition.body {
            DefinitionBody::Struct { .. }
            | DefinitionBody::Enum { .. }
            | DefinitionBody::Interface { .. }
            | DefinitionBody::TypeAlias {
                alias: AliasKind::Opaque(_),
                ..
            } => Some(Self {
                written: OwnerName::Type(name.clone()),
                target: name,
                ty: definition.ty.clone(),
                fixes_arguments: false,
            }),
            DefinitionBody::TypeAlias { .. } => Some(Self {
                written: OwnerName::Alias(name),
                target: transparent_alias_target(definition)?,
                ty: definition.ty.clone(),
                fixes_arguments: true,
            }),
            _ => None,
        }
    }

    pub(crate) fn is_generic_alias(&self) -> bool {
        matches!(self.written, OwnerName::Alias(_)) && self.ty.is_generic()
    }
}

fn transparent_alias_target(definition: &Definition) -> Option<Symbol> {
    definition
        .alias_target()
        .and_then(|_| method_lookup_key(&definition.ty.body))
}

enum MethodSource<'a> {
    Bounds(&'a [Type]),
    Direct(Type),
    Promoted(Type),
    None,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ImportState {
    pub(super) prefixed: FxHashMap<String, PrefixedImport>,
    pub(crate) unprefixed_imports: FxHashSet<String>,
    has_unnamed_failure: bool,
    statements: FxHashMap<String, Span>,
}

#[derive(Debug, Clone)]
pub(super) enum PrefixedImport {
    Namespace { package_id: String },
    LookupOnly { package_id: String },
    Failed,
}

impl ImportState {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn package_id(&self, prefix: &str) -> Option<&str> {
        match self.prefixed.get(prefix)? {
            PrefixedImport::Namespace { package_id }
            | PrefixedImport::LookupOnly { package_id } => Some(package_id),
            PrefixedImport::Failed => None,
        }
    }

    pub(crate) fn namespace(&self, prefix: &str) -> Option<&str> {
        match self.prefixed.get(prefix)? {
            PrefixedImport::Namespace { package_id } => Some(package_id),
            PrefixedImport::LookupOnly { .. } | PrefixedImport::Failed => None,
        }
    }

    pub(crate) fn packages(&self) -> impl Iterator<Item = (&str, &str)> {
        self.prefixed.iter().filter_map(|(prefix, import)| {
            let package_id = match import {
                PrefixedImport::Namespace { package_id }
                | PrefixedImport::LookupOnly { package_id } => package_id,
                PrefixedImport::Failed => return None,
            };
            Some((prefix.as_str(), package_id.as_str()))
        })
    }

    pub(crate) fn namespaces(&self) -> impl Iterator<Item = &str> {
        self.prefixed.values().filter_map(|import| match import {
            PrefixedImport::Namespace { package_id } => Some(package_id.as_str()),
            PrefixedImport::LookupOnly { .. } | PrefixedImport::Failed => None,
        })
    }

    pub(crate) fn statement_span(&self, prefix: &str) -> Option<Span> {
        self.statements.get(prefix).copied()
    }

    pub(crate) fn is_failed(&self, prefix: &str) -> bool {
        matches!(self.prefixed.get(prefix), Some(PrefixedImport::Failed))
    }

    pub(crate) fn may_name_failed_import(&self, prefix: &str) -> bool {
        match self.prefixed.get(prefix) {
            Some(import) => matches!(import, PrefixedImport::Failed),
            None => self.has_unnamed_failure,
        }
    }
}

impl TaskState {
    pub(crate) fn may_name_uninferred_export(&self, store: &Store, name: &str) -> bool {
        let Some((prefix, member)) = name.split_once('.') else {
            return false;
        };
        self.imports
            .package_id(prefix)
            .is_some_and(|package_id| store.uninferred_package_may_export(package_id, member))
    }

    pub(crate) fn unsupported_go_name_error(
        &self,
        store: &Store,
        name: &str,
        span: Span,
    ) -> Option<diagnostics::LisetteDiagnostic> {
        let (prefix, member) = name.split_once('.')?;
        let package_id = self.imports.package_id(prefix)?;
        let reason = store.unsupported_go_symbol(package_id, member)?;
        Some(resolve::unsupported_go_symbol(
            member,
            go_import_default_name(package_id),
            reason,
            span,
        ))
    }

    pub(crate) fn resolve_in_imported_package<'m>(
        &self,
        store: &Store,
        package: &'m Package,
        simple_name: &str,
    ) -> Option<(String, &'m Definition)> {
        let direct = Symbol::from_parts(&package.id, simple_name);
        if let Some(definition) = package.definitions.get(direct.as_str())
            && definition.visibility.is_public()
            && !store.is_test_definition(definition)
        {
            return Some((direct.to_string(), definition));
        }

        let package_prefix = format!("{}.", package.id);
        let suffix = format!(".{}", simple_name);
        package
            .definitions
            .iter()
            .find(|(qualified_name, definition)| {
                qualified_name.ends_with(suffix.as_str())
                    && qualified_name.starts_with(package_prefix.as_str())
                    && definition.visibility.is_public()
                    && !store.is_test_definition(definition)
                    && qualified_name[package_prefix.len()..].contains('.')
            })
            .map(|(qualified_name, definition)| (qualified_name.to_string(), definition))
    }

    pub(crate) fn resolve_type_owner(
        &self,
        store: &Store,
        written: &Expression,
    ) -> Option<TypeOwner> {
        let root = written.root_identifier()?;
        if self.scopes.lookup_binding_id(root).is_some() {
            return None;
        }
        self.resolve_type_owner_path(store, &written.as_dotted_path()?)
    }

    pub(crate) fn resolve_type_owner_path(&self, store: &Store, path: &str) -> Option<TypeOwner> {
        if path == SELF_TYPE_NAME {
            let impl_ty = self.scopes.impl_receiver_type()?;
            let TypeKind::Nominal { id, .. } = impl_ty.kind() else {
                return None;
            };
            return Some(TypeOwner {
                written: OwnerName::Type(id.clone()),
                target: id.clone(),
                ty: TypeScheme::mono(impl_ty.clone()),
                fixes_arguments: true,
            });
        }
        if self.imports.namespace(path).is_some() {
            return None;
        }
        let name = self.lookup_qualified_name(store, path)?;
        TypeOwner::of(store, Symbol::from_raw(name))
    }

    pub(crate) fn resolve_qualifier_owner<'p>(
        &self,
        store: &Store,
        path: &'p str,
    ) -> Option<(TypeOwner, &'p str, &'p str)> {
        let (owner_path, member) = path.rsplit_once('.')?;
        let owner = self.resolve_type_owner_path(store, owner_path)?;
        Some((owner, owner_path, member))
    }

    pub(crate) fn lookup_qualified_name(
        &self,
        store: &Store,
        type_name: &str,
    ) -> Option<EcoString> {
        self.lookup_qualified_name_in_scope(store, type_name, false)
    }

    pub(crate) fn lookup_qualified_name_in_type_position(
        &self,
        store: &Store,
        type_name: &str,
    ) -> Option<EcoString> {
        self.lookup_qualified_name_in_scope(store, type_name, true)
    }

    pub(crate) fn current_file_is_test(&self, store: &Store) -> bool {
        self.cursor
            .file_id()
            .is_some_and(|file_id| store.is_test_file(file_id))
    }

    fn is_definition_visible_here(
        &self,
        store: &Store,
        definition: &Definition,
        package_id: &str,
        in_test_file: bool,
    ) -> bool {
        !store.is_test_definition(definition)
            || (in_test_file && package_id == self.cursor.package_id())
    }

    fn lookup_qualified_name_in_scope(
        &self,
        store: &Store,
        type_name: &str,
        prefer_type: bool,
    ) -> Option<EcoString> {
        if !prefer_type && let Some(qualified_name) = self.self_qualified_name(type_name) {
            return Some(qualified_name);
        }
        if let Some((prefix, simple_name)) = type_name.split_once('.')
            && let Some(package_id) = self.imports.package_id(prefix)
            && let Some(imported_package) = store.get_package(package_id)
            && let Some((qualified_name, _)) =
                self.resolve_in_imported_package(store, imported_package, simple_name)
        {
            return Some(qualified_name.into());
        }

        let in_test_file = self.current_file_is_test(store);
        let package_ids = iter::once(self.cursor.package_id())
            .chain(self.imports.unprefixed_imports.iter().map(String::as_str));

        let mut value_fallback: Option<EcoString> = None;
        for package_id in package_ids {
            let Some(package) = store.get_package(package_id) else {
                continue;
            };
            let qualified_name = Symbol::from_parts(package_id, type_name);
            let Some(definition) = package.definitions.get(qualified_name.as_str()) else {
                continue;
            };
            if !self.is_definition_visible_here(store, definition, package_id, in_test_file) {
                continue;
            }

            if prefer_type && definition.is_value(qualified_name.as_str()) {
                if value_fallback.is_none() {
                    value_fallback = Some(qualified_name.as_eco().clone());
                }
            } else {
                return Some(qualified_name.as_eco().clone());
            }
        }

        value_fallback
    }

    pub(crate) fn names_self_outside_impl(&self, name: &str) -> bool {
        self_member(name).is_some() && self.scopes.impl_receiver_type().is_none()
    }

    fn self_qualified_name(&self, name: &str) -> Option<EcoString> {
        let member = self_member(name)?;
        let TypeKind::Nominal { id, .. } = self.scopes.impl_receiver_type()?.kind() else {
            return None;
        };
        Some(match member {
            Some(member) => id.with_segment(member).as_eco().clone(),
            None => id.as_eco().clone(),
        })
    }

    pub(crate) fn get_definition_name_span(
        &self,
        store: &Store,
        qualified_name: &str,
    ) -> Option<Span> {
        store.get_definition(qualified_name)?.name_span
    }

    pub(crate) fn is_const_name(&self, store: &Store, qualified_name: &str) -> bool {
        if is_go_import(qualified_name) {
            return false;
        }
        store.is_const(qualified_name)
    }

    pub(crate) fn is_const_var(&self, store: &Store, var_name: &str) -> bool {
        if self.scopes.lookup_value(var_name).is_some() {
            return self.scopes.is_local_const(var_name);
        }
        self.lookup_qualified_name(store, var_name)
            .is_some_and(|qname| self.is_const_name(store, &qname))
    }

    pub(crate) fn track_name_usage(
        &mut self,
        store: &Store,
        qualified_name: &str,
        written: &str,
        span: Span,
    ) {
        if let Some(definition_span) = self.get_definition_name_span(store, qualified_name) {
            self.record_name_use(store, written, span, definition_span);
        }
    }

    pub(crate) fn record_name_use(
        &mut self,
        store: &Store,
        written: &str,
        span: Span,
        definition_span: Span,
    ) {
        let source = store
            .get_file(span.file_id)
            .map(|file| file.source.as_str());
        let segments = source
            .and_then(|source| span.name_segments(source, written))
            .unwrap_or_default();
        let last_segment = written.rsplit('.').next().unwrap_or(written);
        let name_span = segments
            .last()
            .copied()
            .or_else(|| span.trailing_name(source?, last_segment))
            .unwrap_or(span);
        self.facts.add_usage(name_span, definition_span);
        for (qualifier, (prefix_end, _)) in segments.iter().zip(written.match_indices('.')) {
            let prefix = &written[..prefix_end];
            let target = self.imports.statement_span(prefix).or_else(|| {
                let qualified = self.lookup_qualified_name(store, prefix)?;
                self.get_definition_name_span(store, &qualified)
            });
            if let Some(target) = target {
                self.facts.add_usage(*qualifier, target);
            }
        }
    }

    pub(crate) fn definition_value_type(
        &self,
        store: &Store,
        definition: &Definition,
    ) -> TypeScheme {
        if let Some(constructor_ty) = definition.constructor_type() {
            return constructor_ty;
        }

        if let Some(target) = transparent_alias_target(definition)
            && let Some(constructor_ty) = store
                .get_definition(&target)
                .and_then(Definition::constructor_type)
        {
            return constructor_ty;
        }

        definition.ty.clone()
    }

    pub(crate) fn lookup_type(&self, store: &Store, value_name: &str) -> Option<TypeScheme> {
        if let Some(ty) = self.scopes.lookup_value(value_name) {
            return Some(ty.clone());
        }

        if let Some(qualified_name) = self.self_qualified_name(value_name) {
            let definition = store.get_definition(&qualified_name)?;
            return Some(self.definition_value_type(store, definition));
        }

        if let Some(package_id) = self.imports.namespace(value_name) {
            return Some(TypeScheme::mono(
                TypeKind::ImportNamespace(package_id.into()).into(),
            ));
        }

        if let Some((prefix, rest)) = value_name.split_once('.')
            && let Some(package_id) = self.imports.package_id(prefix)
            && let Some(imported_package) = store.get_package(package_id)
            && let Some((_, definition)) =
                self.resolve_in_imported_package(store, imported_package, rest)
        {
            return Some(self.definition_value_type(store, definition));
        }

        let in_test_file = self.current_file_is_test(store);
        let package = store.get_package(self.cursor.package_id())?;
        let qualified_name = Symbol::from_parts(&package.id, value_name);

        if let Some(definition) = package.definitions.get(qualified_name.as_str())
            && self.is_definition_visible_here(store, definition, &package.id, in_test_file)
        {
            return Some(self.definition_value_type(store, definition));
        }

        for imported_package_id in &self.imports.unprefixed_imports {
            let Some(imported_package) = store.get_package(imported_package_id) else {
                continue;
            };
            let qualified_name = Symbol::from_parts(imported_package_id, value_name);
            if let Some(definition) = imported_package.definitions.get(qualified_name.as_str())
                && !store.is_test_definition(definition)
            {
                return Some(self.definition_value_type(store, definition));
            }
            if let Some((owner, method)) = value_name.rsplit_once('.')
                && let Some(method) =
                    store.get_method(&Symbol::from_parts(imported_package_id, owner), method)
            {
                return Some(method.ty.clone());
            }
        }

        None
    }

    pub(crate) fn is_enum_type(&self, store: &Store, ty: &Type) -> bool {
        let TypeKind::Nominal { id, .. } = ty.kind() else {
            return false;
        };
        let Some(definition) = store.get_definition(id) else {
            return false;
        };
        matches!(definition.body, DefinitionBody::Enum { .. })
    }

    pub(crate) fn resolve_type_name(
        &self,
        store: &Store,
        type_name: &str,
    ) -> Option<(String, TypeScheme)> {
        if self.scopes.has_type_param(type_name) {
            return None;
        }

        let qualified_name = self.lookup_qualified_name_in_type_position(store, type_name)?;
        let ty = store.get_type(&qualified_name)?.clone();

        Some((qualified_name.to_string(), ty))
    }

    pub(crate) fn resolve_type_from_prelude(
        &self,
        store: &Store,
        type_name: &str,
    ) -> Option<(String, TypeScheme)> {
        let qualified_name = format!("{PRELUDE_PREFIX}{type_name}");
        let ty = store.get_type(&qualified_name)?.clone();
        Some((qualified_name, ty))
    }

    pub(crate) fn get_all_methods(&self, store: &Store, ty: &Type) -> Methods {
        match self.method_source(store, ty) {
            MethodSource::Bounds(bounds) => bounds
                .iter()
                .flat_map(|bound| store.get_all_methods(bound))
                .collect(),
            MethodSource::Direct(ty) => store.get_all_methods(&ty),
            MethodSource::Promoted(ty) => promotion::method_set_through_embeds(store, &ty),
            MethodSource::None => Methods::default(),
        }
    }

    pub(crate) fn method_of_type(
        &self,
        store: &Store,
        ty: &Type,
        name: &str,
    ) -> Option<MethodSelection> {
        match self.method_source(store, ty) {
            MethodSource::Bounds(bounds) => bounds.iter().rev().find_map(|bound| {
                Some(MethodSelection {
                    method: store.get_method_for_type(bound, name)?,
                    bound: Some(bound.clone()),
                    declaring_type_arguments: SubstitutionMap::default(),
                })
            }),
            MethodSource::Direct(ty) => Some(MethodSelection {
                method: store.get_method_for_type(&ty, name)?,
                bound: None,
                declaring_type_arguments: SubstitutionMap::default(),
            }),
            MethodSource::Promoted(ty) => promotion::method_through_embeds(store, &ty, name),
            MethodSource::None => None,
        }
    }

    fn method_source(&self, store: &Store, ty: &Type) -> MethodSource<'_> {
        if let TypeKind::Parameter(name) = ty.kind() {
            return MethodSource::Bounds(self.scopes.bounds_on_param(name));
        }
        let resolved = ty.strip_refs().resolve_in(&self.env);
        if !matches!(
            resolved.kind(),
            TypeKind::Nominal { .. }
                | TypeKind::Compound { .. }
                | TypeKind::Simple(_)
                | TypeKind::Array { .. }
        ) {
            return MethodSource::None;
        }
        if let TypeKind::Nominal { id, .. } = resolved.kind()
            && store.get_interface(id).is_some()
        {
            MethodSource::Direct(resolved)
        } else if promotion::has_direct_embed(store, &resolved) {
            MethodSource::Promoted(resolved)
        } else {
            MethodSource::Direct(resolved)
        }
    }

    pub fn put_prelude_in_scope(&mut self, store: &Store) {
        self.put_unprefixed_package_in_scope(store, PRELUDE_PACKAGE_ID);
        if self.imports.namespace(PRELUDE_PACKAGE_ID).is_some() {
            return;
        }
        self.put_package_in_scope(
            store,
            PRELUDE_PACKAGE_ID,
            Some(PRELUDE_PACKAGE_ID.to_string()),
        );
    }

    pub(super) fn put_unprefixed_package_in_scope(&mut self, store: &Store, package_id: &str) {
        self.put_package_in_scope(store, package_id, None)
    }

    pub(super) fn put_imported_packages_in_scope(&mut self, store: &Store, imports: &[FileImport]) {
        let mut seen_aliases: FxHashMap<String, String> = FxHashMap::default();
        let mut seen_paths: FxHashSet<String> = FxHashSet::default();

        for import in imports {
            if seen_paths.contains(import.name.as_str()) {
                self.sink.push(resolve::duplicate_import(
                    loader::import_display_name(&import.name),
                    import.name_span,
                ));
                continue;
            }
            seen_paths.insert(import.name.to_string());

            if matches!(import.alias, Some(ImportAlias::Blank(_))) {
                continue;
            }

            let Some(effective) = import.effective_alias(&store.go_package_names) else {
                continue;
            };

            let (reserved, span) = match &import.alias {
                Some(ImportAlias::Named(alias, alias_span)) => {
                    (is_reserved_import_alias(alias), *alias_span)
                }
                _ => (
                    NativeTypeKind::from_name(&effective).is_some(),
                    import.name_span,
                ),
            };

            if effective == SELF_TYPE_NAME {
                self.sink
                    .push(resolve::self_name_is_reserved("import alias", span));
                self.imports
                    .prefixed
                    .insert(effective, PrefixedImport::Failed);
                continue;
            }

            if reserved {
                self.sink
                    .push(resolve::reserved_import_alias(&effective, span));
                self.imports
                    .prefixed
                    .insert(effective, PrefixedImport::Failed);
                continue;
            }

            if let Some(existing_path) = seen_aliases.get(&effective)
                && existing_path != &import.name
            {
                self.sink.push(resolve::import_conflict(
                    &effective,
                    loader::import_display_name(existing_path),
                    loader::import_display_name(&import.name),
                    import.name_span,
                ));
                continue;
            }

            seen_aliases.insert(effective.clone(), import.name.to_string());
            self.imports
                .statements
                .insert(effective.clone(), import.span);

            let package = store.get_package(&import.name);
            if package.is_none() || package.is_some_and(Package::is_empty_stub) {
                if import.alias.is_none()
                    && is_go_import(&import.name)
                    && !store.go_package_names.contains_key(import.name.as_str())
                {
                    self.imports.has_unnamed_failure = true;
                }
                self.imports
                    .prefixed
                    .insert(effective, PrefixedImport::Failed);
                continue;
            }

            self.put_package_in_scope(store, &import.name, Some(effective));
        }
    }

    fn put_package_in_scope(&mut self, store: &Store, package_id: &str, prefix: Option<String>) {
        let Some(prefix) = prefix else {
            self.imports
                .unprefixed_imports
                .insert(package_id.to_string());
            return;
        };

        let package = store
            .get_package(package_id)
            .expect("package must exist when putting in scope");

        let imported_package_id = package.id.clone();

        self.imports.prefixed.insert(
            prefix,
            PrefixedImport::Namespace {
                package_id: imported_package_id,
            },
        );
    }
}

fn is_reserved_import_alias(name: &str) -> bool {
    if NativeTypeKind::from_name(name).is_some() {
        return true;
    }
    matches!(
        name,
        "break"
            | "case"
            | "chan"
            | "const"
            | "continue"
            | "default"
            | "defer"
            | "else"
            | "fallthrough"
            | "for"
            | "func"
            | "go"
            | "goto"
            | "if"
            | "interface"
            | "map"
            | "package"
            | "range"
            | "return"
            | "select"
            | "struct"
            | "switch"
            | "type"
            | "var"
            | "nil"
            | "iota"
            | "true"
            | "false"
            | "bool"
            | "byte"
            | "complex64"
            | "complex128"
            | "error"
            | "float32"
            | "float64"
            | "int"
            | "int8"
            | "int16"
            | "int32"
            | "int64"
            | "rune"
            | "string"
            | "uint"
            | "uint8"
            | "uint16"
            | "uint32"
            | "uint64"
            | "uintptr"
            | "append"
            | "cap"
            | "clear"
            | "close"
            | "complex"
            | "copy"
            | "delete"
            | "imag"
            | "len"
            | "make"
            | "max"
            | "min"
            | "new"
            | "panic"
            | "print"
            | "println"
            | "real"
            | "recover"
            | "any"
            | "comparable"
            | "init"
            | "main"
            | "Option"
            | "Result"
            | "Comparable"
            | "Ordered"
            | "Zeroable"
            | "Some"
            | "None"
            | "Ok"
            | "Err"
            | "assert_type"
            | "imaginary"
            | "zero"
    )
}

fn self_member(name: &str) -> Option<Option<&str>> {
    match name.strip_prefix(SELF_TYPE_NAME)? {
        "" => Some(None),
        rest => rest.strip_prefix('.').map(Some),
    }
}
