pub use crate::_harness::{
    InferResult, MockFileSystem, array_type, bool_type, byte_type, con_type, float_type,
    float32_type, fun_type, infer, infer_package, infer_with_go_typedefs, int_type, int8_type,
    int16_type, ref_type, slice_type, string_type, tuple_type, unit_type,
};

mod alias_transparency;
mod arrays;
mod basics;
mod bounds;
mod control_flow;
mod equality;
mod expressions;
mod functions;
mod names;
mod opaque_handle;
mod parentheses;
mod places;
mod poisoning;
mod post_inference;
mod recover;
mod refutability;
mod self_values;
mod r#try;
mod type_paths;
mod types;
mod unsupported_go_symbol;
mod write_permission;
mod zero;
