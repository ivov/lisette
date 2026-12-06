use crate::infer::core::context::InferCtx;
use crate::task::EnvResolve;
use diagnostics::resolve;
use syntax::ast::Span;
use syntax::program::DefinitionBody;
use syntax::types::{ErrorReported, Type};

impl InferCtx<'_> {
    pub(super) fn report_name_not_found(
        &mut self,
        variable_name: &str,
        span: Span,
        expected_ty: &Type,
    ) -> ErrorReported {
        let store = self.store;
        let failed_import = if self.is_dot_access_base() {
            self.imports.may_name_failed_import(variable_name)
        } else {
            self.imports.is_failed(variable_name)
        };
        if failed_import {
            return self
                .sink
                .delay_error("a name from a failed import has no diagnostic");
        }

        let mut available_names = self.scopes.collect_all_value_names();

        let package = self.current_package(store);
        for qualified_name in package.definitions.keys() {
            let parts: Vec<&str> = qualified_name.rsplitn(2, '.').collect();
            if parts.len() == 2 {
                let package_name = parts[1];
                let name = parts[0];
                if package_name == package.id {
                    available_names.push(name.to_string());
                }
            }
        }

        let hint_ty = if matches!(variable_name, "nil" | "null" | "Nil" | "undefined") {
            let resolved = expected_ty.resolve_in(&self.env);
            (!resolved.is_variable() && !resolved.is_error()).then_some(resolved)
        } else {
            None
        };

        let qualified = self.qualified_name_suggestion(variable_name, expected_ty);
        let suggestion = if qualified.is_none() {
            resolve::name_not_found_suggestion(variable_name, &available_names)
        } else {
            None
        };
        if let Some(suggested) = &suggestion {
            match self.scopes.lookup_binding_id(suggested) {
                Some(binding_id) => self.facts.mark_used(binding_id),
                None => self
                    .facts
                    .add_suggested_name(package.id.clone(), suggested.clone()),
            }
        }
        let test_fn_name = self.scopes.test_fn_name().map(str::to_string);
        self.sink.report(resolve::name_not_found(
            variable_name,
            span,
            suggestion.as_deref(),
            hint_ty.as_ref(),
            qualified.as_deref(),
            test_fn_name.as_deref(),
        ))
    }

    fn qualified_name_suggestion(&self, name: &str, expected_ty: &Type) -> Option<String> {
        self.expected_enum_variant(name, expected_ty)
            .or_else(|| self.receiver_field(name))
    }

    fn expected_enum_variant(&self, name: &str, expected_ty: &Type) -> Option<String> {
        let declared = expected_ty.resolve_in(&self.env);
        let peeled = declared.without_spelling();
        self.store.variant_of(peeled.get_qualified_id()?, name)?;
        let written = declared.written_alias().unwrap_or(declared);
        self.qualified_variant(&written, name)
            .or_else(|| self.qualified_variant(&peeled, name))
    }

    fn qualified_variant(&self, ty: &Type, name: &str) -> Option<String> {
        let id = ty.get_qualified_id()?;
        if matches!(
            self.store.get_definition(id).map(|definition| &definition.body),
            Some(DefinitionBody::TypeAlias { generics, .. }) if !generics.is_empty()
        ) {
            return None;
        }
        let local = ty.display_name()?;
        let package = self.store.package_for_qualified_name(id)?;
        if package == self.cursor.package_id() || self.imports.unprefixed_imports.contains(package)
        {
            return Some(format!("{local}.{name}"));
        }
        let (prefix, _) = self
            .imports
            .packages()
            .find(|(_, package_id)| *package_id == package)?;
        Some(format!("{prefix}.{local}.{name}"))
    }

    fn receiver_field(&self, name: &str) -> Option<String> {
        let receiver = self.scopes.lookup_value("self")?.body.resolve_in(&self.env);
        let receiver = receiver.strip_refs();
        let fields = self.store.fields_of(receiver.get_qualified_id()?)?;
        fields
            .iter()
            .any(|field| field.name == name)
            .then(|| format!("self.{name}"))
    }
}
