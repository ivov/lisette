#[macro_use]
mod expression_kinds;
pub(crate) mod callables;
pub(crate) mod catalog;
pub(crate) mod component_uses;
pub(crate) mod context;
pub(crate) mod definition_key;
#[expect(clippy::disallowed_methods)]
pub(crate) mod emit_facts;
pub(crate) mod inline_uses;
pub(crate) mod member_names;
pub(crate) mod member_slot;
pub(crate) mod package_names;
#[expect(clippy::disallowed_methods)]
pub(crate) mod queries;
pub(crate) mod return_abi_rules;
pub(crate) mod reusable_bindings;
pub(crate) mod synthesized_methods;
#[expect(clippy::disallowed_methods)]
pub(crate) mod type_layouts;
pub(crate) mod value_layout;
