mod definition;
mod emit_input;
mod file;
mod package;

pub use crate::ast::Visibility;
pub use definition::{
    AliasKind, Attributes, ConstantValue, ConstructorField, ConstructorFields, Definition,
    DefinitionBody, EnumVariants, Interface, InterfaceInstance, InterfaceRequirement, Method,
    MethodOrigin, Methods, TypeAttribute, ValueKind, constructor_fields,
    interface_declares_any_method, interface_instances, interface_requirements, method_for_type,
    method_lookup_key, methods_for_type, type_has_any_method,
};
pub use emit_input::{
    BindingMutation, EmitBindings, EmitInput, EqualityIndex, TestFunction, TestIndex, UnusedImports,
};
pub use file::{File, SourceFileKind, go_filename, is_test_file};
pub use package::{Package, UninferredExports};

mod native_operation;
pub use native_operation::{NativeInlineForm, NativeInlinePackage, NativeOperation};

mod go_interop;
pub use go_interop::{
    GoHint, GoInteropContract, GoOptionRepresentation, GoReturnContract, GoReturnForm,
    GoTypeRecipe, GoTypeTerm, GoTypeTerms, SlotOrigin, go_boundary_converts_container,
    go_boundary_copies_storage, go_option_representation, go_return_contract, go_return_form,
};

mod conformance;
pub use conformance::{CheckedMethod, ConformanceIndex, ConformanceKey, ConformanceWitness};

mod go_method_policy;
pub use go_method_policy::{
    GoMethodPolicy, interface_method_is_tagged, requirement_uses_tagged_counterpart,
    supplying_requirement,
};

mod checked;
pub use checked::{
    Adaptation, CallOperation, CheckedBodies, CheckedBodiesBuilder, CheckedCallee,
    CheckedExpression, CheckedStructLiteral, CheckedValueUse, ElementEquality, EqualityRecipe,
    FieldKey, FieldSelection, InterfaceConversion, PatternPosition, PatternPositions, ValueUseKey,
};
