use diagnostics::LocalSink;
use stdlib::{LIS_PRELUDE_SOURCE, LIS_TEST_PRELUDE_SOURCE};
use syntax::program::{File, PRELUDE_PACKAGE_ID, Visibility};

use crate::declare::Declarer;
use crate::driver::run::finalize_registration;
use crate::model::store::{PRELUDE_FILE_ID, Store, TEST_PRELUDE_PACKAGE_ID};
use crate::task::{FileContext, TaskState};

pub fn parse_and_register_prelude(store: &mut Store, sink: &LocalSink) {
    let result = syntax::build_ast(LIS_PRELUDE_SOURCE, PRELUDE_FILE_ID);

    let (mut file, errors) = File::from_parse(
        PRELUDE_FILE_ID,
        PRELUDE_PACKAGE_ID,
        "prelude.d.lis".to_string(),
        "prelude.d.lis".to_string(),
        LIS_PRELUDE_SOURCE.to_string(),
        result,
    );
    sink.extend_parse_errors(errors);
    let mut items = file.items.clone();
    file.source_path = deps::prelude_typedef_path();
    file.file_comment = None;
    store.store_file(file);

    let mut checker = TaskState::for_package(PRELUDE_PACKAGE_ID);
    checker.with_file_context_mut(store, FileContext::Prelude, |checker, store| {
        Declarer::new(checker).register_types_and_values(store, &mut items, &Visibility::Public);
        finalize_registration(checker, store);
    });
    sink.extend(checker.sink.into_diagnostics());
}

/// Registers the test-only prelude package (`TestContext`). Scopes the main prelude during
/// registration so the signatures resolve, so it must run after the prelude.
pub fn parse_and_register_test_prelude(store: &mut Store, sink: &LocalSink) {
    let file_id = store.new_file_id();
    let result = syntax::build_ast(LIS_TEST_PRELUDE_SOURCE, file_id);

    let (mut file, errors) = File::from_parse(
        file_id,
        TEST_PRELUDE_PACKAGE_ID,
        "test_prelude.d.lis".to_string(),
        "test_prelude.d.lis".to_string(),
        LIS_TEST_PRELUDE_SOURCE.to_string(),
        result,
    );
    sink.extend_parse_errors(errors);
    let mut items = file.items.clone();
    file.file_comment = None;
    store.add_package(TEST_PRELUDE_PACKAGE_ID);
    store.store_file(file);

    let mut checker = TaskState::for_package(TEST_PRELUDE_PACKAGE_ID);
    checker.with_file_context_mut(
        store,
        FileContext::TestPrelude { file_id },
        |checker, store| {
            Declarer::new(checker).register_types_and_values(
                store,
                &mut items,
                &Visibility::Public,
            );
            finalize_registration(checker, store);
        },
    );
    sink.extend(checker.sink.into_diagnostics());
}
