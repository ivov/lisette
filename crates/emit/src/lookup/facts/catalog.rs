use crate::lookup::facts::definition_key::type_query_lookup;
use rustc_hash::FxHashMap;
use syntax::package_id::is_go_import;
use syntax::program::GoHint;
use syntax::program::{Definition, DefinitionBody, ValueKind};
use syntax::resolution::{CalleeName, MethodName};
use syntax::types::{Symbol, Type, TypeKind};

use crate::target::types::return_abi::LoweredReturnAbi;
use crate::target::types::return_abi::go_return_abi;
use syntax::program::SlotOrigin;

#[derive(Debug, Default)]
pub(crate) struct GoAbiCatalog {
    callables: FxHashMap<CalleeName, GoCallableSlots>,
    fields: FxHashMap<String, FxHashMap<String, GoSlotDescriptor>>,
    variables: FxHashMap<String, GoSlotDescriptor>,
}

#[derive(Debug)]
struct GoCallableSlots {
    parameters: Vec<GoSlotDescriptor>,
    return_slot: GoSlotDescriptor,
    return_abi: Option<LoweredReturnAbi>,
}

#[derive(Debug, Clone)]
pub(crate) struct GoSlotDescriptor {
    pub(crate) origin: SlotOrigin,
    pub(crate) declared_type: Type,
}

impl GoAbiCatalog {
    pub(crate) fn from_definitions(definitions: &FxHashMap<Symbol, Definition>) -> Self {
        let mut catalog = Self::default();
        #[expect(clippy::iter_over_hash_type)]
        for (qualified_name, definition) in definitions {
            if !is_go_import(qualified_name) {
                continue;
            }
            catalog.register_callable(
                definitions,
                CalleeName::Definition(qualified_name.clone()),
                &definition.ty.body,
                definition.go_hints(),
            );
            if let Some(methods) = definition.methods() {
                for method in methods.values() {
                    catalog.register_callable(
                        definitions,
                        CalleeName::Method(MethodName::new(
                            qualified_name.clone(),
                            &method.source_name,
                        )),
                        &method.ty.body,
                        &method.go_hints,
                    );
                }
            }
            catalog.register_fields(qualified_name, definition);
            catalog.register_variable(qualified_name, definition);
        }
        catalog
    }

    pub(crate) fn callable_parameter(
        &self,
        qualified_name: &CalleeName,
        index: usize,
    ) -> Option<&GoSlotDescriptor> {
        self.callables.get(qualified_name)?.parameters.get(index)
    }

    pub(crate) fn callable_return_slot(
        &self,
        qualified_name: &CalleeName,
    ) -> Option<&GoSlotDescriptor> {
        self.callables
            .get(qualified_name)
            .map(|callable| &callable.return_slot)
    }

    pub(crate) fn callable_return_abi(
        &self,
        qualified_name: &CalleeName,
    ) -> Option<&LoweredReturnAbi> {
        self.callables.get(qualified_name)?.return_abi.as_ref()
    }

    pub(crate) fn field(&self, owner: &str, field: &str) -> Option<&GoSlotDescriptor> {
        self.fields.get(owner)?.get(field)
    }

    pub(crate) fn variable(&self, qualified_name: &str) -> Option<&GoSlotDescriptor> {
        self.variables.get(qualified_name)
    }

    pub(crate) fn is_imported_type(&self, qualified_name: &str) -> bool {
        self.fields.contains_key(qualified_name)
    }

    fn register_callable(
        &mut self,
        definitions: &FxHashMap<Symbol, Definition>,
        qualified_name: CalleeName,
        ty: &Type,
        go_hints: &[GoHint],
    ) {
        let TypeKind::Function(function) = ty.kind() else {
            return;
        };
        let parameters = function
            .params
            .iter()
            .map(|parameter| GoSlotDescriptor {
                origin: SlotOrigin::of_go_declaration(SlotOrigin::GoParameter, &parameter.ty),
                declared_type: parameter.ty.clone(),
            })
            .collect();

        let return_slot = GoSlotDescriptor {
            origin: SlotOrigin::of_go_declaration(SlotOrigin::GoReturn, &function.return_type),
            declared_type: (*function.return_type).clone(),
        };

        let return_abi = go_return_abi(
            &function.return_type,
            go_hints,
            type_query_lookup(definitions),
        );
        self.callables.insert(
            qualified_name,
            GoCallableSlots {
                parameters,
                return_slot,
                return_abi,
            },
        );
    }

    fn register_fields(&mut self, qualified_name: &str, definition: &Definition) {
        let DefinitionBody::Struct { fields, .. } = &definition.body else {
            return;
        };
        let slots = self.fields.entry(qualified_name.to_string()).or_default();
        for field in fields {
            slots.insert(
                field.name.to_string(),
                GoSlotDescriptor {
                    origin: SlotOrigin::of_go_declaration(SlotOrigin::GoField, &field.ty),
                    declared_type: field.ty.clone(),
                },
            );
        }
    }

    fn register_variable(&mut self, qualified_name: &str, definition: &Definition) {
        let DefinitionBody::Value {
            kind: ValueKind::Variable,
            ..
        } = definition.body
        else {
            return;
        };

        if definition.ty.body.is_function() {
            return;
        }
        self.variables.insert(
            qualified_name.to_string(),
            GoSlotDescriptor {
                origin: SlotOrigin::of_go_declaration(SlotOrigin::GoField, &definition.ty.body),
                declared_type: definition.ty.body.clone(),
            },
        );
    }
}
