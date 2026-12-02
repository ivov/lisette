use crate::declare::Declarer;
use crate::model::store::Store;
use syntax::program::DefinitionBody;
use syntax::types::{Type, unqualified_name};

impl Declarer<'_> {
    /// Classifies `Enum.Variant` in type position before its constructor value exists.
    pub(super) fn classify_unregistered_variant(
        &self,
        store: &Store,
        type_name: &str,
    ) -> Option<(&'static str, Option<String>)> {
        let (parent, variant_name) = type_name.rsplit_once('.')?;
        let qualified = self.lookup_qualified_name_in_type_position(store, parent)?;
        let Some(DefinitionBody::Enum { variants, .. }) =
            store.get_definition(&qualified).map(|d| &d.body)
        else {
            return None;
        };
        let variant = variants.by_name(variant_name)?;
        let enum_name = unqualified_name(&qualified);
        let help = if variant.fields.is_empty() {
            format!("Use `{}` for the enum type", enum_name)
        } else {
            format!(
                "Use `{}` for the enum type, or call `{}(...)` to construct a value",
                enum_name, type_name
            )
        };
        Some(("enum variant", Some(help)))
    }

    pub(super) fn classify_non_type_name(
        &self,
        store: &Store,
        qualified_name: &str,
        type_name: &str,
    ) -> Option<(&'static str, Option<String>)> {
        let definition = store.get_definition(qualified_name)?;
        if !definition.is_value(qualified_name) {
            return None;
        }
        let body = definition.ty.unwrap_forall();

        let is_function = matches!(body, Type::Function(_));
        let enum_id = match body {
            Type::Function(f) => f.return_type.get_qualified_id(),
            other => other.get_qualified_id(),
        };
        let variant_name = unqualified_name(qualified_name);
        let parent_enum = enum_id.filter(|id| {
            store.get_definition(id).is_some_and(|d| match &d.body {
                DefinitionBody::Enum { variants, .. } => variants.contains_name(variant_name),
                _ => false,
            })
        });

        if let Some(enum_id) = parent_enum {
            let enum_name = unqualified_name(enum_id);
            let mut help = if is_function {
                format!(
                    "Use `{}` for the enum type, or call `{}(...)` to construct a value",
                    enum_name, type_name
                )
            } else {
                format!("Use `{}` for the enum type", enum_name)
            };
            if enum_id == "prelude.Result" && variant_name == "Err" {
                help.push_str(". If you meant an error type, use `error`");
            }
            return Some(("enum variant", Some(help)));
        }

        if is_function {
            return Some((
                "function",
                Some("Use a function type alias or write the function type directly".to_string()),
            ));
        }

        Some(("value", Some("Only a type is allowed here".to_string())))
    }
}
