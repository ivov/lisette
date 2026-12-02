use crate::model::facts::obligations::{GenericBoundObligation, GenericBoundOrigin};
use syntax::types::{Type, unqualified_name};

use crate::model::store::Store;
use crate::task::WrittenTypeArguments;
use crate::types::bounds::{apply_bounds, bound_needs_obligation};

pub(crate) fn written_type_argument_bounds(
    store: &Store,
    written: Vec<WrittenTypeArguments>,
    package_id: &str,
) -> Vec<GenericBoundObligation> {
    let mut obligations = Vec::new();
    for position in written {
        let Some(definition) = store.get_definition(&position.definition) else {
            continue;
        };
        let generics = definition.body.generics().unwrap_or_default();
        let origin = GenericBoundOrigin::Written {
            name: unqualified_name(&position.definition).into(),
            has_equals_method: store.definition_has_equals_method(&position.definition),
        };
        for applied in apply_bounds(generics, &position.arguments) {
            if applied.required.get_qualified_id() == Some(position.definition.as_str())
                || applied.required.contains_error()
                || !bound_needs_obligation(store, &applied.required)
            {
                continue;
            }
            let argument = store.unaliased(&applied.argument).into_type();
            if argument.contains_error() || argument.has_unbound_variables() {
                continue;
            }
            let span = match &argument {
                Type::Parameter(name) => position
                    .parameter_spans
                    .iter()
                    .find(|(parameter, _)| parameter == name)
                    .map_or(position.span, |(_, span)| *span),
                _ => position.span,
            };
            obligations.push(GenericBoundObligation {
                argument: applied.argument,
                required: applied.required,
                span,
                package_id: package_id.to_string(),
                param_name: applied.parameter_name,
                available_bounds: position.available_bounds.clone(),
                origin: origin.clone(),
            });
        }
    }
    obligations
}
