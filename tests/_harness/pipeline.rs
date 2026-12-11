use diagnostics::resolve;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::package_id::{is_go_import, strip_go_prefix};
use syntax::program::{CheckedBodies, GoMethodPolicy, PatternPositions};

use diagnostics::LisetteDiagnostic;
use semantics::Store;
use semantics::TaskState;
use semantics::{
    Declarer, GoPackageSources, GoTypedef, PackageSource, check_post_inference_bounds,
    infer_package,
};
use std::mem;
use stdlib::{Target, get_go_stdlib_typedef};
use syntax::{
    ast::{Expression, FunctionBody},
    lex::Lexer,
    parse::Parser,
    program::{Definition, EmitBindings, EqualityIndex, File, UnusedImports},
    types::Symbol,
};

use super::new_test_store;

use super::TEST_PACKAGE_ID;
use super::wrap::{TEST_WRAPPER_NAME, wrap};

pub(super) const TEST_FILE_ID: u32 = 0;

pub(super) struct InferredTestFile {
    pub(super) store: Store,
    pub(super) state: TaskState,
}

/// Runs a synthetic single-file package through the production registration and inference path.
pub(super) fn infer_test_file(
    source: &str,
    ast: Vec<Expression>,
    extra_go_typedefs: &[(String, String)],
) -> InferredTestFile {
    let mut store = new_test_store();
    store.add_package(TEST_PACKAGE_ID);

    let mut state = TaskState::for_package(TEST_PACKAGE_ID);
    let locator = deps::TypedefLocator::default();

    for (name, typedef) in extra_go_typedefs {
        Declarer::new(&mut state).parse_and_declare_go_package(
            &mut store,
            name,
            GoTypedef {
                source: typedef,
                cache_path: None,
            },
            None,
            &mut GoPackageSources::new(&locator),
        );
    }

    for item in &ast {
        let Expression::PackageImport {
            name, name_span, ..
        } = item
        else {
            continue;
        };
        let Some(go_pkg) = strip_go_prefix(name) else {
            continue;
        };
        if let Some(typedef) = get_go_stdlib_typedef(go_pkg, Target::host()) {
            Declarer::new(&mut state).parse_and_declare_go_package(
                &mut store,
                name,
                GoTypedef {
                    source: typedef,
                    cache_path: None,
                },
                None,
                &mut GoPackageSources::new(&locator),
            );
        } else if !extra_go_typedefs
            .iter()
            .any(|(typedef_name, _)| typedef_name == name)
        {
            state
                .sink
                .push(resolve::undeclared_go_import(go_pkg, *name_span));
        }
    }

    store.store_file(File {
        id: TEST_FILE_ID,
        package_id: TEST_PACKAGE_ID.to_string(),
        parse_status: syntax::FileParseStatus::Clean,
        name: "test.lis".to_string(),
        display_path: "test.lis".to_string(),
        source_path: None,
        source: source.to_string(),
        items: ast,
        file_comment: None,
    });

    let package = Declarer::new(&mut state).declare_package(
        &mut store,
        TEST_PACKAGE_ID,
        PackageSource::Lisette,
    );
    Declarer::new(&mut state).finalize_declarations(&mut store);
    infer_package(&mut state, &mut store, package);
    check_post_inference_bounds(&mut state, &store);

    InferredTestFile { store, state }
}

pub struct TestPipeline {
    source: String,
    raw_source: String,
    wrapped: bool,
    go_test_mode: bool,
    extra_go_typedefs: Vec<(String, String)>,
}

impl TestPipeline {
    pub fn new(source: &str) -> Self {
        Self {
            source: source.to_string(),
            raw_source: source.to_string(),
            wrapped: false,
            go_test_mode: false,
            extra_go_typedefs: Vec::new(),
        }
    }

    pub fn wrapped(mut self) -> Self {
        self.wrapped = true;
        self.source = wrap(&self.raw_source);
        self
    }

    /// Keep the `__test__` wrapper in the typed AST so it is emitted as a callable Go fn.
    #[expect(clippy::allow_attributes)]
    #[allow(dead_code)]
    pub fn go_test_mode(mut self) -> Self {
        self.go_test_mode = true;
        self
    }

    pub fn with_go_typedef(mut self, package_name: &str, typedef_source: &str) -> Self {
        self.extra_go_typedefs
            .push((package_name.to_string(), typedef_source.to_string()));
        self
    }

    pub fn compile(self) -> CompiledTest {
        let lex_result = Lexer::new(&self.source, TEST_FILE_ID).lex();
        if lex_result.failed() {
            panic!("Lexing failed in test: {:?}", lex_result.errors);
        }

        let parse_result = Parser::new(lex_result.tokens, &self.source).parse();
        if parse_result.has_errors() {
            panic!("Parsing failed in test: {:?}", parse_result.errors);
        }

        CompiledTest {
            ast: parse_result.ast,
            source: self.source,
            wrapped: self.wrapped,
            go_test_mode: self.go_test_mode,
            extra_go_typedefs: self.extra_go_typedefs,
        }
    }
}

pub struct CompiledTest {
    ast: Vec<Expression>,
    source: String,
    wrapped: bool,
    go_test_mode: bool,
    extra_go_typedefs: Vec<(String, String)>,
}

impl CompiledTest {
    pub fn run_inference(self) -> InferenceResult {
        let Self {
            ast,
            source,
            wrapped,
            go_test_mode,
            extra_go_typedefs,
        } = self;
        let InferredTestFile { mut store, state } =
            infer_test_file(&source, ast, &extra_go_typedefs);

        let (
            typed_ast,
            errors,
            definitions,
            bindings,
            checked_bodies,
            equality_index,
            go_package_names,
            go_package_ids,
            typedef_files,
            files_with_unspellable_types,
            pattern_positions,
            go_method_policy,
            exposed_private_types,
        ) = {
            let mut typed_ast = store
                .get_file(TEST_FILE_ID)
                .expect("inferred test file must remain in the store")
                .items
                .clone();
            let facts = semantics::report_obligations_and_split_facts(
                state.facts,
                &store,
                &state.sink,
                semantics::ObligationReport::Report,
            );
            semantics::run_inspection(&store, &facts, &state.sink, semantics::LintMode::Skip);

            if wrapped && !go_test_mode {
                let has_hoisted = typed_ast.len() > 1
                    && typed_ast.iter().any(|expr| {
                        matches!(expr, Expression::Function { name, .. } if name == TEST_WRAPPER_NAME)
                    });

                if has_hoisted {
                    typed_ast = typed_ast
                        .into_iter()
                        .filter_map(unwrap_hoisted_test_wrapper)
                        .collect();
                } else {
                    typed_ast = typed_ast
                        .into_iter()
                        .filter_map(unwrap_test_wrapper)
                        .collect();
                }
            }

            let definitions: FxHashMap<Symbol, Definition> = store
                .packages()
                .values()
                .flat_map(|m| m.definitions.iter())
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();

            let bindings = facts.emit_bindings();
            let retained = facts.into_retained();
            let files_with_unspellable_types = retained.files_with_unspellable_types;
            let pattern_positions = retained.pattern_positions;
            let checked_bodies = retained.checked_bodies;

            let equality_index = mem::take(&mut store.equality_index);
            let go_package_names = store.go_package_names.clone();
            let go_package_ids: FxHashSet<String> = store
                .packages()
                .keys()
                .filter(|id| is_go_import(id))
                .cloned()
                .collect();

            let typedef_files: FxHashMap<u32, File> = store
                .packages()
                .values()
                .flat_map(|package| package.files.iter())
                .filter(|(_, file)| file.is_d_lis())
                .map(|(id, file)| (*id, file.clone()))
                .collect();

            let errors = state.sink.into_diagnostics();
            let go_method_policy = store.go_method_policy().clone();
            let exposed_private_types = semantics::exposed_private_types(&store);

            (
                typed_ast,
                errors,
                definitions,
                bindings,
                checked_bodies,
                equality_index,
                go_package_names,
                go_package_ids,
                typedef_files,
                files_with_unspellable_types,
                pattern_positions,
                go_method_policy,
                exposed_private_types,
            )
        };

        InferenceResult {
            ast: typed_ast,
            errors,
            definitions,
            package_id: TEST_PACKAGE_ID.to_string(),
            unused_imports: UnusedImports::default(),
            bindings,
            checked_bodies,
            equality_index,
            go_package_names,
            go_package_ids,
            typedef_files,
            files_with_unspellable_types,
            pattern_positions,
            go_method_policy,
            exposed_private_types,
        }
    }
}

pub struct InferenceResult {
    pub ast: Vec<Expression>,
    pub errors: Vec<LisetteDiagnostic>,
    pub definitions: FxHashMap<Symbol, Definition>,
    pub package_id: String,
    pub unused_imports: UnusedImports,
    pub bindings: EmitBindings,
    pub checked_bodies: CheckedBodies,
    pub equality_index: EqualityIndex,
    pub go_package_names: FxHashMap<String, String>,
    pub go_package_ids: FxHashSet<String>,
    pub typedef_files: FxHashMap<u32, File>,
    pub files_with_unspellable_types: FxHashSet<u32>,
    pub pattern_positions: PatternPositions,
    pub go_method_policy: GoMethodPolicy,
    pub exposed_private_types: FxHashSet<Symbol>,
}

fn unwrap_hoisted_test_wrapper(expression: Expression) -> Option<Expression> {
    if let Expression::Function { ref name, .. } = expression
        && name == TEST_WRAPPER_NAME
    {
        return unwrap_test_wrapper(expression);
    }
    None
}

fn unwrap_test_wrapper(expression: Expression) -> Option<Expression> {
    let Expression::Function { name, .. } = &expression else {
        return Some(expression);
    };

    if name != TEST_WRAPPER_NAME {
        return Some(expression);
    }

    let Expression::Function { body, .. } = expression else {
        unreachable!()
    };

    let FunctionBody::Definition(body) = body else {
        panic!("Expected definition for {TEST_WRAPPER_NAME} wrapper function");
    };
    let Expression::Block { items, .. } = *body else {
        panic!(
            "Expected Block as body of {} wrapper function",
            TEST_WRAPPER_NAME
        );
    };

    items.into_iter().next_back()
}

#[cfg(test)]
mod tests {
    use super::TestPipeline;

    #[test]
    fn production_file_checks_reject_definitions_that_shadow_imports() {
        let result = TestPipeline::new(
            r#"
import "go:fmt"

fn fmt() {}
"#,
        )
        .compile()
        .run_inference();

        assert!(
            result
                .errors
                .iter()
                .any(|error| error.code_str() == Some("resolve.name_shadows_import")),
            "expected name_shadows_import, got: {:?}",
            result.errors
        );
    }

    #[test]
    fn production_file_checks_reject_reference_aliasing_between_siblings() {
        let result = TestPipeline::new(
            r#"
fn bump(value: mut Ref<int>) -> int {
  value.* = value.* + 1
  value.*
}

fn main() {
  let mut value = 1
  let pair = (bump(&value), value)
  let _ = pair
}
"#,
        )
        .compile()
        .run_inference();

        assert!(
            result
                .errors
                .iter()
                .any(|error| error.code_str() == Some("infer.reference_aliases_sibling")),
            "expected reference_aliases_sibling, got: {:?}",
            result.errors
        );
    }
}
