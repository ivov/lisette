use crate::LisetteDiagnostic;
use syntax::ast::{BindingKind, Span};
use syntax::types::{CompoundKind, Type};

const NEEDS_WRITABLE: &str = "needs_writable";

const IMMUTABLE: &str = "immutable";

const WRITE_THROUGH_READ_ONLY: &str = "write_through_read_only";

const VALUE_RECEIVER_IMMUTABLE: &str = "value_receiver_immutable";

const ALIASED_WRITABLE_ARGUMENT: &str = "aliased_writable_argument";

const PERMISSION_CODES: [&str; 5] = [
    NEEDS_WRITABLE,
    IMMUTABLE,
    WRITE_THROUGH_READ_ONLY,
    VALUE_RECEIVER_IMMUTABLE,
    ALIASED_WRITABLE_ARGUMENT,
];

pub fn is_permission_error(diagnostic: &LisetteDiagnostic) -> bool {
    PERMISSION_CODES
        .iter()
        .any(|code| diagnostic.has_code("infer", code))
}

pub fn missing_write_permission() -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing write permission").infer_code(NEEDS_WRITABLE)
}

pub fn conversion_grants_permission(source: &str, target: &str, span: Span) -> LisetteDiagnostic {
    missing_write_permission()
        .label(
            &span,
            format!("cannot convert `{source}` to the more permissive `{target}`"),
        )
        .help(
            "Keep the value writable where it is created, or cast a `.clone()`. \
             A cast may drop `mut`, never restore it",
        )
}

pub fn immutable_loop_binding(
    variable_name: &str,
    collection: Option<&str>,
    span: Span,
) -> LisetteDiagnostic {
    let target = match collection {
        Some(collection) => format!("`{collection}[i]`"),
        None => "the collection by index".to_string(),
    };
    LisetteDiagnostic::error("Immutable loop binding")
        .infer_code(IMMUTABLE)
        .label(
            &span,
            format!("`{variable_name}` binds a copy of each element"),
        )
        .help(format!(
            "Bind with `for mut {variable_name}` to write to the copy, \
             or write through {target} to update the collection"
        ))
}

pub fn loop_copy_write(
    variable_name: &str,
    collection: Option<&str>,
    span: Span,
) -> LisetteDiagnostic {
    let help = match collection {
        Some(collection) => format!(
            "Write through `{collection}[i]` to update the collection. \
             `{variable_name}` is a copy of the element, and the loop body does not read it \
             after this write, so the collection keeps its old value"
        ),
        None => format!(
            "`{variable_name}` is a copy of the element, and the loop body does not read it \
             after this write, so the write is lost"
        ),
    };
    LisetteDiagnostic::warn("Write to a loop copy")
        .infer_code("loop_copy_write")
        .label(&span, format!("only changes `{variable_name}`"))
        .help(help)
}

pub fn loop_binding_read_only(variable_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Immutable loop binding")
        .infer_code(IMMUTABLE)
        .label(&span, format!("`{variable_name}` binds read-only elements"))
        .help(format!(
            "Bind with `for mut {variable_name}` to keep the elements writable"
        ))
}

pub fn mut_without_effect(written: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`mut` has no effect")
        .infer_code("mut_without_effect")
        .label(&span, "invalid")
        .help(format!(
            "Use `mut Ref<{written}>` for a writable pointer, or remove `mut` for a copy"
        ))
}

pub fn mut_on_impl_target(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`mut` has no effect")
        .infer_code("mut_on_impl_target")
        .label(&span, "invalid")
        .help(format!(
            "Remove `mut`. An `impl` block names the type being implemented, \
             and each method decides its own receiver, e.g. `self: mut Ref<{target}>`"
        ))
}

pub fn mut_under_read_only_wrapper(
    wrapper: &str,
    wrapper_span: Span,
    contents_span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`mut` has no effect")
        .infer_code("mut_without_effect")
        .label(&wrapper_span, "read-only")
        .label(&contents_span, "`mut` has no effect")
        .help(format!(
            "Write `mut` before `{wrapper}`, or remove the inner `mut`. \
             A read-only container makes its contents read-only"
        ))
}

pub fn assert_type_needs_concrete(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot assert to a type parameter")
        .infer_code(NEEDS_WRITABLE)
        .label(&span, format!("`{target}` is not a concrete type"))
        .help(
            "Assert to a concrete read-only type. A type parameter could stand for a \
             writable type, and an assertion from `Unknown` never grants permission",
        )
}

pub fn assert_type_grants_permission(target: &str, span: Span) -> LisetteDiagnostic {
    missing_write_permission()
        .label(
            &span,
            format!("cannot assert to the more permissive `{target}`"),
        )
        .help(
            "Assert to the read-only type, then write to a `.clone()`. An assertion may \
             narrow `Unknown` to a read-only type, never a writable one",
        )
}

pub fn spread_needs_writable(element_ty: &str, actual_ty: &str, span: Span) -> LisetteDiagnostic {
    missing_write_permission()
        .label(
            &span,
            format!("spreads read-only elements where `{element_ty}` is expected"),
        )
        .help(format!(
            "Keep the elements writable where they are created, or pass clones. \
             Each spread element becomes a `{element_ty}` argument, and `{actual_ty}` \
             holds read-only elements"
        ))
}

pub fn aliased_writable_argument(
    place: &str,
    span: Span,
    indices_may_differ: bool,
) -> LisetteDiagnostic {
    let diagnostic =
        LisetteDiagnostic::error("Aliased writable argument").infer_code(ALIASED_WRITABLE_ARGUMENT);
    if indices_may_differ {
        diagnostic
            .label(
                &span,
                format!("`{place}` and another index in the same call can name the same element"),
            )
            .help(
                "The two indices can be equal when the program runs. \
                 Write one index as a constant offset of the other, such as `i` and `i + 1`, \
                 or pass a `.clone()` of the read-only argument",
            )
    } else {
        diagnostic
            .label(
                &span,
                format!("`{place}` is passed writably and again in the same call"),
            )
            .help(format!(
                "Pass `{place}.clone()` in one position. \
                 The callee's other view of `{place}` would change under it"
            ))
    }
}

#[derive(Debug, Clone)]
pub struct Callee {
    pub path: String,
    pub go: Option<GoCallee>,
}

#[derive(Debug, Clone)]
pub struct GoCallee {
    pub result: Type,
    pub receiver_type: Option<String>,
}

#[derive(Debug, Clone)]
pub enum WriteContext {
    Element(ElementDeclaration),
    Parameter(String),
    Field(String),
    LoopElement {
        binding: String,
        collection: Option<String>,
    },
    LoopCopy {
        binding: String,
        collection: Option<String>,
    },
    AliasOf {
        binding: String,
        source: String,
    },
    ReadOnlyAnnotation(String),
    CallResult {
        callee: Callee,
        binding_source_span: Option<Span>,
    },
    GoFieldCopy {
        place: String,
        index: &'static str,
    },
    ReadOnlyOwner {
        owner: String,
        field: String,
        origin: Option<Callee>,
    },
    ImmutableBinding(String),
}

#[derive(Debug, Clone)]
pub struct ReadOnlyComponent {
    pub kind: ReadOnlyComponentKind,
    pub declared: String,
    pub actual: String,
    pub span: Span,
    pub context: Option<WriteContext>,
}

#[derive(Debug, Clone)]
pub enum ReadOnlyComponentKind {
    Field(String),
    Spread(Vec<String>),
}

#[derive(Debug, Clone)]
pub struct ElementDeclaration {
    pub name: String,
    pub replacement_type: String,
    pub place: String,
    pub index: &'static str,
    pub declaration_span: Option<Span>,
}

const WRITABLE_AT_CREATION: &str =
    "Make the value writable where it is created, or pass a `.clone()`";

pub fn needs_writable_help(expected: &str, actual: &str, context: Option<WriteContext>) -> String {
    if let Some(WriteContext::CallResult {
        callee: Callee { path, go: Some(go) },
        ..
    }) = &context
    {
        return go_result_help(path, go);
    }
    let remedy = needs_writable_remedy(expected, actual, context);
    format!("{remedy}. `{expected}` permits writes, `{actual}` does not")
}

fn needs_writable_remedy(expected: &str, actual: &str, context: Option<WriteContext>) -> String {
    match context {
        Some(WriteContext::ImmutableBinding(name)) => format!("Declare `let mut {name}`"),
        Some(WriteContext::Parameter(name)) => {
            format!("Declare the parameter `{name}` as `{expected}`")
        }
        Some(WriteContext::Field(name)) => format!("Declare the field `{name}` as `{expected}`"),
        Some(WriteContext::ReadOnlyOwner { owner, field, .. }) => format!(
            "Make `{owner}` writable where it is created. \
             `{field}` is declared writable, but `{owner}` is read-only, so its fields are too"
        ),
        Some(WriteContext::AliasOf { binding, source }) => format!(
            "Make `{source}` writable, or pass a `.clone()`. \
             `{binding}` shares storage with `{source}`, which is read-only"
        ),
        Some(WriteContext::ReadOnlyAnnotation(binding)) => {
            format!("Declare `{binding}` as `{expected}`. It is declared as `{actual}`")
        }
        Some(WriteContext::CallResult {
            callee: Callee { path, go: Some(go) },
            ..
        }) => go_result_help(&path, &go),
        Some(WriteContext::CallResult { callee, .. }) => format!(
            "Declare the return type of `{}` as `{expected}`. It returns `{actual}`",
            callee.path
        ),
        Some(WriteContext::GoFieldCopy { place, index }) => go_field_copy_help(&place, index),
        Some(WriteContext::LoopElement {
            binding,
            collection,
        }) => match collection {
            Some(collection) => format!(
                "Declare `let mut {collection}`. \
                 `{binding}` binds elements of `{collection}`, which is read-only"
            ),
            None => format!("`{binding}` binds read-only elements"),
        },
        Some(WriteContext::LoopCopy {
            binding,
            collection,
        }) => match collection {
            Some(collection) => format!(
                "Bind with `for mut {binding}` to write to the copy, or write through \
                 `{collection}[i]` to update the collection. `{binding}` binds a copy of each element"
            ),
            None => format!(
                "Bind with `for mut {binding}` to write to the copy. \
                 `{binding}` binds a copy of each element"
            ),
        },
        _ => WRITABLE_AT_CREATION.to_string(),
    }
}

pub fn needs_writable_argument_help(actual: &str, requirement: &str) -> String {
    format!("{WRITABLE_AT_CREATION}. {requirement}, and `{actual}` does not permit writes")
}

fn go_result_help(path: &str, go: &GoCallee) -> String {
    let (receiver, name) = path.rsplit_once('.').unwrap_or(("", path));
    let result = value_noun(&go.result);
    match &go.receiver_type {
        Some(receiver_type) => format!(
            "`{name}` returns a read-only {result} into `{receiver}`. \
             To change `{receiver}`, call a method that takes `{receiver_type}`"
        ),
        None => format!("`{name}` returns a read-only {result} into its arguments"),
    }
}

fn go_field_copy_help(place: &str, index: &str) -> String {
    format!(
        "Write to `{place}[{index}]` directly. Each read of `{place}` copies it out of \
         a Go field, so a write to the copy does not reach the field"
    )
}

pub fn read_only_construction(
    expected: &str,
    actual: &str,
    constructed: &str,
    behind_ref: bool,
    components: &[ReadOnlyComponent],
) -> LisetteDiagnostic {
    let mut diagnostic = missing_write_permission();
    let mut fields: Vec<&str> = vec![];
    let mut remedies: Vec<String> = vec![];
    for component in components {
        let ReadOnlyComponent {
            kind,
            declared,
            actual,
            span,
            context,
        } = component;
        let label = match kind {
            ReadOnlyComponentKind::Field(name) => {
                fields.push(name);
                format!("`{name}` is declared `{declared}`, but receives `{actual}`")
            }
            ReadOnlyComponentKind::Spread(supplied) => {
                fields.extend(supplied.iter().map(String::as_str));
                let verb = if supplied.len() == 1 { "comes" } else { "come" };
                format!(
                    "`{}` {verb} from a read-only `{actual}`",
                    supplied.join("`, `")
                )
            }
        };
        diagnostic = diagnostic.label(span, label);
        let remedy = needs_writable_remedy(declared, actual, context.clone());
        if !remedies.contains(&remedy) {
            remedies.push(remedy);
        }
    }
    let subject = match fields.as_slice() {
        [field] => format!("`{field}`"),
        [init @ .., last] => format!("`{}` and `{last}`", init.join("`, `")),
        [] => unreachable!("a read-only construction names at least one component"),
    };
    let outcome = if behind_ref {
        format!(
            "so the new `{constructed}` is read-only. A reference to it is `{actual}` \
             where `{expected}` is expected."
        )
    } else {
        format!("so the new `{constructed}` is read-only where `{expected}` is expected.")
    };
    diagnostic.help(format!(
        "{}. {subject} received less `mut` than declared, {outcome}",
        remedies.join(". ")
    ))
}

pub struct WriteTypes<'a> {
    pub governing: &'a str,
    pub root: &'a str,
    pub required: &'a str,
}

fn write_context_help(context: Option<WriteContext>, types: &WriteTypes<'_>) -> String {
    let WriteTypes {
        governing: governing_type,
        root: root_type,
        required: required_type,
    } = types;
    match context {
        Some(WriteContext::Parameter(name)) => {
            format!("Declare the parameter `{name}` as `{required_type}`")
        }
        Some(WriteContext::Field(name)) => {
            format!("Declare the field `{name}` as `mut {governing_type}`")
        }
        Some(WriteContext::LoopElement {
            binding,
            collection: Some(collection),
        }) => format!(
            "Declare `let mut {collection}`. \
             `{binding}` binds elements of `{collection}`, which is read-only"
        ),
        Some(WriteContext::LoopElement { binding, .. }) => format!(
            "Declare the collection with `let mut`. \
             `{binding}` binds read-only elements"
        ),
        Some(WriteContext::LoopCopy { binding, .. }) => format!(
            "Bind with `for mut {binding}` to write to the copy. \
             `{binding}` binds a copy of each element"
        ),
        Some(WriteContext::AliasOf { binding, source }) => format!(
            "Make `{source}` writable, or write to a `.clone()` for an independent copy. \
             `{binding}` shares storage with `{source}`, which is read-only"
        ),
        Some(WriteContext::ReadOnlyAnnotation(binding)) => format!(
            "Declare `{binding}` as `{required_type}` to write through it. \
             It is declared as `{root_type}`"
        ),
        Some(WriteContext::ReadOnlyOwner {
            owner,
            field,
            origin,
        }) => {
            let action = match origin {
                Some(Callee { path, go: Some(go) }) => go_result_help(&path, &go),
                Some(callee) => format!(
                    "Declare the return type of `{}` with `mut`, because `{owner}` comes from it",
                    callee.path
                ),
                None => format!("Make `{owner}` writable where it is created"),
            };
            format!(
                "{action}. `{field}` is declared writable, but `{owner}` is read-only, \
                 so its fields are too"
            )
        }
        Some(WriteContext::GoFieldCopy { place, index }) => go_field_copy_help(&place, index),
        Some(WriteContext::CallResult {
            callee: Callee { path, go: Some(go) },
            ..
        }) => go_result_help(&path, &go),
        Some(WriteContext::CallResult { callee, .. }) => format!(
            "Declare the return type of `{}` as `{required_type}`, or bind the \
             result and write to a `.clone()`. It returns `{root_type}`",
            callee.path
        ),
        _ => format!(
            "Make it `mut {governing_type}` where it is created, \
             or write to a `.clone()` for an independent copy"
        ),
    }
}

pub fn write_through_read_only(
    place: &str,
    hop: &str,
    types: WriteTypes<'_>,
    span: Span,
    context: Option<WriteContext>,
    writer: Option<&str>,
) -> LisetteDiagnostic {
    let with_writer = |help: String| match writer {
        Some(writer) => format!("{help}. {writer} writes to `{place}`"),
        None => help,
    };
    let governing_type = types.governing;
    let diagnostic = LisetteDiagnostic::error(format!("Cannot write to `{place}`"))
        .infer_code(WRITE_THROUGH_READ_ONLY);
    let element = match context {
        Some(WriteContext::Element(element)) => element,
        other => {
            let help = write_context_help(other, &types);
            let label = if hop.is_empty() {
                format!("`{governing_type}` permits no write")
            } else {
                format!("`{hop}` is read-only")
            };
            return diagnostic.label(&span, label).help(with_writer(help));
        }
    };
    let ElementDeclaration {
        name,
        replacement_type,
        place,
        index,
        declaration_span,
    } = element;
    let rule = format!("`mut` makes `{name}` writable, but `{name}[{index}]` is still read-only");
    let remedy = format!(
        "Declare `{name}` as `{replacement_type}` to make both `{name}` and `{name}[{index}]` writable"
    );
    let mut diagnostic = diagnostic.label(&span, format!("this write goes through `{place}`"));
    let help = match declaration_span {
        Some(declaration_span) => {
            diagnostic = diagnostic.label(&declaration_span, &rule);
            remedy
        }
        None => format!("{remedy}. {rule}"),
    };
    diagnostic.help(with_writer(help))
}

pub enum MutationHint<'a> {
    Pointer(&'a str),
    WritingCallee(&'a str),
}

pub fn disallowed_mutation(
    variable_name: &str,
    span: Span,
    self_type_name: Option<&str>,
    binding_kind: Option<BindingKind>,
    is_const_binding: bool,
    hint: Option<MutationHint<'_>>,
) -> LisetteDiagnostic {
    if let Some(MutationHint::Pointer(ref_type)) = hint {
        return LisetteDiagnostic::error("Missing `.*` on a pointer write")
            .infer_code(IMMUTABLE)
            .label(&span, format!("`{variable_name}` is a `{ref_type}`"))
            .help(format!(
                "Write through the pointer with `{variable_name}.*`"
            ));
    }
    if variable_name == "self" {
        if let Some(type_name) = self_type_name {
            LisetteDiagnostic::error("Immutable receiver")
                .infer_code(VALUE_RECEIVER_IMMUTABLE)
                .label(&span, "receiver is immutable")
                .help(format!(
                    "Use `self: mut Ref<{type_name}>` to make the receiver mutable"
                ))
        } else {
            LisetteDiagnostic::error("Immutable receiver")
                .infer_code(VALUE_RECEIVER_IMMUTABLE)
                .label(&span, "receiver is immutable")
                .help(
                    "Use `self: mut Ref<T>` to make the receiver mutable, \
                     where `T` is the type this `impl` targets",
                )
        }
    } else if is_const_binding {
        LisetteDiagnostic::error("Cannot mutate `const`")
            .infer_code(IMMUTABLE)
            .label(&span, "cannot mutate a `const`")
            .help(format!(
                "Rebind with `let mut {variable_name} = {variable_name}` to mutate a local copy. `const` bindings are immutable"
            ))
    } else if binding_kind.is_some_and(|kind| kind.is_pattern_position()) {
        LisetteDiagnostic::error("Immutable variable")
            .infer_code(IMMUTABLE)
            .label(&span, "patterns cannot bind with `mut`")
            .help(format!(
                "Rebind with `let mut {variable_name} = {variable_name}`, then mutate that"
            ))
    } else {
        let help = if binding_kind.is_some_and(|kind| kind.is_param()) {
            format!(
                "Rebind with `let mut {variable_name} = {variable_name}` to mutate a local copy. Parameters are immutable"
            )
        } else if let Some(MutationHint::WritingCallee(callee)) = hint {
            format!(
                "Declare with `let mut {variable_name}` to mark the variable mutable, \
                 because {callee} writes to `{variable_name}`"
            )
        } else {
            format!("Declare using `let mut {variable_name}` to mark the variable mutable")
        };
        LisetteDiagnostic::error("Immutable variable")
            .infer_code(IMMUTABLE)
            .label(
                &span,
                format!("`{variable_name}` was declared without `mut`"),
            )
            .help(help)
    }
}

pub fn mut_not_allowed(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `mut`")
        .infer_code("mut_not_allowed")
        .label(&span, "not allowed here")
        .help("`mut` is not allowed with destructuring patterns")
}

pub fn interface_needs_writable_receiver(
    interface_name: &str,
    type_name: &str,
    methods: &[String],
    span: Span,
) -> LisetteDiagnostic {
    let methods_str = methods
        .iter()
        .map(|m| format!("`{}.{}`", type_name, m))
        .collect::<Vec<_>>()
        .join(", ");
    let writes = if methods.len() == 1 {
        format!(
            "{} writes through `self: mut Ref<{}>`",
            methods_str, type_name
        )
    } else {
        format!(
            "{} write through `self: mut Ref<{}>`",
            methods_str, type_name
        )
    };
    missing_write_permission()
        .label(
            &span,
            format!(
                "expected `mut Ref<{}>`, found `Ref<{}>`",
                type_name, type_name
            ),
        )
        .help(format!(
            "Make the value writable where it is created, or take the reference from a \
             `let mut` binding. {}, so `{}` needs a writable reference",
            writes, interface_name
        ))
}

pub fn reference_aliases_sibling(
    ref_span: Span,
    read_span: Span,
    reference_name: &str,
    read_name: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reference may mutate a value read in the same expression")
        .infer_code("reference_aliases_sibling")
        .label(&ref_span, format!("may mutate `{}`", reference_name))
        .label(&read_span, "may see the mutated value")
        .help(format!(
            "Make evaluation order explicit: to read the value before `&{0}` runs, copy it first \
             with `let before = {1}`, and to read the value after, bind the reference-taking \
             operand to a variable first",
            reference_name, read_name
        ))
}

pub fn go_container_copy(
    slot_noun: &str,
    slot: &str,
    value: Option<&str>,
    clone_suffices: bool,
    span: Span,
) -> LisetteDiagnostic {
    let fix = match (clone_suffices, value) {
        (true, Some(value)) => format!("Pass `{value}.clone()`"),
        (true, None) => "Pass a `.clone()` of the value".to_string(),
        (false, _) => "Build the value with a new literal, because `.clone()` does not copy \
                       the containers inside an `Option`"
            .to_string(),
    };
    let writer = value.map_or("the original value".to_string(), |value| {
        format!("`{value}`")
    });
    LisetteDiagnostic::error(format!("Copy into a Go {slot_noun}"))
        .infer_code("go_container_copy")
        .label(&span, format!("`{slot}` gets a copy of this value"))
        .help(format!(
            "{fix}. `{slot}` stores `None` elements as Go `nil`, so it holds a converted \
             copy, and later writes to {writer} do not reach it"
        ))
}

pub fn writable_container_copy(
    source_element: (&str, &str),
    slot_element: (&str, &str),
    slot: &Type,
    receiver: Option<&str>,
    span: Span,
) -> LisetteDiagnostic {
    let (source_side, source_element) = source_element;
    let (slot_side, slot_element) = slot_element;
    let container = value_noun(slot);
    let (label, receives) = match receiver {
        Some(receiver) => (
            format!("`{receiver}` expects `{slot_element}` elements"),
            format!("`{receiver}` receives a new {container} of wrappers, and its writes"),
        ),
        None => (
            format!("expected `{slot_element}` elements"),
            format!(
                "this value is copied to a new {container} of wrappers, and writes to the new {container}"
            ),
        ),
    };
    LisetteDiagnostic::error("Writes would be lost")
        .infer_code("writable_container_copy")
        .label(&span, label)
        .help(format!(
            "Create the original {container} with `{slot_element}` elements. Each {source_side} \
             `{source_element}` must be wrapped to work as a {slot_side} `{slot_element}`, so \
             {receives} do not reach the original {container}"
        ))
}

fn value_noun(ty: &Type) -> &'static str {
    let mut ty = ty;
    while ty.is_option_or_result() {
        let Some(inner) = ty.get_type_params().and_then(<[Type]>::first) else {
            break;
        };
        ty = inner;
    }
    match ty.as_compound() {
        Some((CompoundKind::Ref, _)) => "pointer",
        Some((CompoundKind::Slice | CompoundKind::EnumeratedSlice, _)) => "slice",
        Some((CompoundKind::Map, _)) => "map",
        _ => "value",
    }
}
