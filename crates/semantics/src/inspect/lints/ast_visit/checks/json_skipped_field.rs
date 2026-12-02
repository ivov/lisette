use diagnostics::lint::JsonDirection;
use syntax::ast::{Expression, Span, StructFieldDefinition, StructFields};
use syntax::go_names::struct_field_is_exported;
use syntax::program::{DefinitionBody, TypeAttribute, is_internal_package_id};
use syntax::types::{CompoundKind, Symbol, Type, unqualified_name};

use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;

const JSON_PACKAGE: &str = "go:encoding/json";

const MARSHALERS: &[&str] = &["MarshalJSON", "MarshalText"];
const UNMARSHALERS: &[&str] = &["UnmarshalJSON", "UnmarshalText"];

pub(crate) fn check_json_skipped_field(expression: &Expression, state: &FileVisitState) {
    let Expression::Call {
        expression: callee,
        args,
        ..
    } = expression
    else {
        return;
    };
    let Some((index, direction)) = json_record_argument(callee) else {
        return;
    };
    let Some(argument) = args.get(index) else {
        return;
    };
    let Some(id) = nominal_id(state.store, &argument.get_type()) else {
        return;
    };
    if state
        .store
        .package_for_qualified_name(&id)
        .is_none_or(is_internal_package_id)
    {
        return;
    }
    if declares_json_marshaler(state.store, &id, direction) {
        return;
    }
    let Some(definition) = state.store.get_definition(&id) else {
        return;
    };
    let DefinitionBody::Struct {
        fields: StructFields::Record(fields),
        attributes,
        ..
    } = &definition.body
    else {
        return;
    };
    if fields.iter().any(StructFieldDefinition::is_embedded) {
        return;
    }

    let exports_all = attributes.contains(&TypeAttribute::Serialized);
    let hidden: Vec<(&str, Span)> = fields
        .iter()
        .filter(|field| !struct_field_is_exported(field, exports_all))
        .map(|field| (field.name.as_str(), field.name_span))
        .collect();
    if hidden.is_empty() {
        return;
    }

    state.sink.push(diagnostics::lint::json_skipped_field(
        &argument.get_span(),
        unqualified_name(&id),
        &hidden,
        direction,
    ));
}

fn json_record_argument(callee: &Expression) -> Option<(usize, JsonDirection)> {
    let Expression::DotAccess {
        expression: base,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return None;
    };
    let argument_and_direction = match member.as_str() {
        "Marshal" | "MarshalIndent" => (0, JsonDirection::Reads),
        "Unmarshal" => (1, JsonDirection::Fills),
        _ => return None,
    };
    (base.get_type().as_import_namespace() == Some(JSON_PACKAGE)).then_some(argument_and_direction)
}

fn nominal_id(store: &Store, ty: &Type) -> Option<Symbol> {
    match store.unaliased(ty).into_type() {
        Type::Nominal { id, .. } => Some(id),
        Type::Compound {
            kind: CompoundKind::Ref,
            args,
            ..
        } => nominal_id(store, args.first()?),
        _ => None,
    }
}

fn declares_json_marshaler(store: &Store, id: &str, direction: JsonDirection) -> bool {
    let marshaler_methods = match direction {
        JsonDirection::Reads => MARSHALERS,
        JsonDirection::Fills => UNMARSHALERS,
    };
    marshaler_methods
        .iter()
        .any(|method| store.get_method(id, method).is_some())
}
