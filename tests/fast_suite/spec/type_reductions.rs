use crate::_harness::pipeline::{InferenceResult, TestPipeline};
use syntax::program::Definition;
use syntax::type_queries;
use syntax::types::Type;

const SOURCE: &str = r#"
interface Named { fn name() -> string }
enum Shape { Dot, Line(int) }

type UnitAlias = ()
type UnitRef = Ref<UnitAlias>
type OptionAlias = Option<int>
type OptionRef = Ref<OptionAlias>
type ResultAlias = Result<int, string>
type ResultRef = Ref<ResultAlias>
type PartialAlias = Partial<int, error>
type PartialRef = Ref<PartialAlias>
type PairAlias = (int, string)
type PairRef = Ref<PairAlias>
type ShapeAlias = Shape
type ShapeRef = Ref<ShapeAlias>
type ErrorAlias = error
type NamedAlias = Named
type FnAlias = fn(int) -> int
type FnRef = Ref<FnAlias>
type SliceAlias = Slice<int>
type SliceRef = Ref<SliceAlias>
type SliceRefRef = Ref<SliceRef>
"#;

fn program() -> InferenceResult {
    let result = TestPipeline::new(SOURCE).compile().run_inference();
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    result
}

fn named(result: &InferenceResult, name: &str) -> Type {
    let suffix = format!(".{name}");
    result
        .definitions
        .iter()
        .find(|(id, _)| id.ends_with(&suffix))
        .map(|(_, definition)| definition.ty.body.clone())
        .unwrap_or_else(|| panic!("the program defines {name}"))
}

type ShapeQuery<'a> = (&'a str, Option<&'a str>, &'a dyn Fn(&Type) -> bool);

fn lookup<'a>(result: &'a InferenceResult) -> impl Fn(&str) -> Option<&'a Definition> + 'a {
    move |id| result.definitions.get(id)
}

#[test]
fn each_shape_query_sees_through_an_alias_but_not_through_a_reference_to_it() {
    let result = program();
    let lookup = lookup(&result);
    let ty = |name: &str| named(&result, name);
    let queries: [ShapeQuery<'_>; 11] = [
        ("UnitAlias", Some("UnitRef"), &|t| t.is_unit()),
        ("OptionAlias", Some("OptionRef"), &|t| t.is_option()),
        ("ResultAlias", Some("ResultRef"), &|t| {
            t.is_option_or_result()
        }),
        ("PartialAlias", Some("PartialRef"), &|t| t.is_partial()),
        ("PairAlias", Some("PairRef"), &|t| t.is_tuple()),
        ("PairAlias", Some("PairRef"), &|t| {
            t.tuple_or_type_arguments().len() == 2
        }),
        ("ShapeAlias", Some("ShapeRef"), &|t| {
            type_queries::is_lisette_enum(t, &lookup)
        }),
        ("ErrorAlias", None, &|t| t.is_prelude_error()),
        ("NamedAlias", None, &|t| {
            type_queries::as_interface(t, &lookup).is_some()
        }),
        ("FnAlias", Some("FnRef"), &|t| {
            type_queries::resolve_to_function_type(t, &lookup).is_some()
        }),
        ("ResultAlias", None, &|t| t.err_type().is_string()),
    ];
    for (alias, reference, query) in queries {
        assert!(query(&ty(alias)), "{alias}");
        if let Some(reference) = reference {
            assert!(!query(&ty(reference)), "{reference}");
        }
    }
    assert!(ty("OptionAlias").ok_type() == Type::int(), "OptionAlias");
}

#[test]
fn reference_queries_see_through_an_alias_of_a_reference_to_an_alias() {
    let result = program();
    let ty = |name: &str| named(&result, name);
    assert!(ty("SliceRef").is_ref());
    assert!(!ty("SliceAlias").is_ref());
    assert!(ty("SliceRefRef").points_to_ref());
    assert!(!ty("SliceRef").points_to_ref());
    for name in ["SliceAlias", "SliceRef", "SliceRefRef"] {
        let shape = ty(name).receiver_shape();
        assert!(shape.is_slice(), "{name}: {shape:?}");
    }
}
