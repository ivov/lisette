use syntax::types::{CompoundKind, SimpleKind, Type, TypeKind};
use syntax::types::{FunctionParameter, Symbol};

pub fn int_type() -> Type {
    Type::simple(SimpleKind::Int)
}

pub fn int8_type() -> Type {
    Type::simple(SimpleKind::Int8)
}

pub fn int16_type() -> Type {
    Type::simple(SimpleKind::Int16)
}

pub fn float32_type() -> Type {
    Type::simple(SimpleKind::Float32)
}

pub fn bool_type() -> Type {
    Type::simple(SimpleKind::Bool)
}

pub fn string_type() -> Type {
    Type::simple(SimpleKind::String)
}

pub fn float_type() -> Type {
    Type::simple(SimpleKind::Float64)
}

pub fn rune_type() -> Type {
    Type::rune()
}

pub fn byte_type() -> Type {
    Type::simple(SimpleKind::Uint8)
}

pub fn unit_type() -> Type {
    Type::simple(SimpleKind::Unit)
}

pub fn slice_type(inner: Type) -> Type {
    Type::compound(CompoundKind::Slice, vec![inner])
}

pub fn ref_type(inner: Type) -> Type {
    Type::compound(CompoundKind::Ref, vec![inner])
}

pub fn tuple_type(types: Vec<Type>) -> Type {
    Type::tuple(types)
}

pub fn array_type(length: u64, element: Type) -> Type {
    TypeKind::Array {
        length,
        element: Box::new(element),
    }
    .into()
}

pub fn con_type(name: &str, args: Vec<Type>) -> Type {
    TypeKind::Nominal {
        id: Symbol::from_raw(format!("_entry_.{}", name)),
        params: args.into(),
        writable: false,
    }
    .into()
}

pub fn fun_type(args: Vec<Type>, ret: Type) -> Type {
    Type::function(
        args.into_iter().map(FunctionParameter::new).collect(),
        vec![],
        Box::new(ret),
    )
}
