#![no_main]

use libfuzzer_sys::fuzz_target;
use lisette_semantics::{
    Declarer, ObligationReport, PackageSource, Store, TaskState, check_post_inference_bounds,
    infer_package, parse_and_declare_prelude, report_obligations_and_split_facts,
};
use lisette_syntax::program::File;
use std::sync::OnceLock;

const PACKAGE_ID: &str = "fuzz";
const FILE_ID: u32 = 0;

fn prelude_store() -> Store {
    static TEMPLATE: OnceLock<Store> = OnceLock::new();
    TEMPLATE
        .get_or_init(|| {
            let mut store = Store::new();
            let sink = lisette_diagnostics::LocalSink::new();
            parse_and_declare_prelude(&mut store, &sink);
            store
        })
        .clone()
}

fuzz_target!(|data: &[u8]| {
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };

    let ast_result = lisette_syntax::build_ast(source, FILE_ID);
    if ast_result.has_errors() {
        return;
    }

    let mut store = prelude_store();
    let (file, _) = File::from_parse(
        FILE_ID,
        PACKAGE_ID,
        "fuzz.lis".to_string(),
        "fuzz.lis".to_string(),
        source.to_string(),
        ast_result,
    );
    store.store_package(PACKAGE_ID, vec![file]);

    let mut checker = TaskState::for_package(PACKAGE_ID);
    checker.put_prelude_in_scope(&store);
    let package =
        Declarer::new(&mut checker).declare_package(&mut store, PACKAGE_ID, PackageSource::Lisette);
    Declarer::new(&mut checker).finalize_declarations(&mut store);
    infer_package(&mut checker, &mut store, package);
    check_post_inference_bounds(&mut checker, &store);
    report_obligations_and_split_facts(
        checker.facts,
        &store,
        &checker.sink,
        ObligationReport::Report,
    );
});
