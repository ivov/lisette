use diagnostics::LocalSink;
use stdlib::{LIS_PRELUDE_SOURCE, LIS_TEST_PRELUDE_SOURCE};
use syntax::package_id::PRELUDE_PACKAGE_ID;
use syntax::program::File;

use crate::declare::{Declarer, PackageSource};
use crate::model::store::{PRELUDE_FILE_ID, Store, TEST_PRELUDE_PACKAGE_ID};
use crate::task::{FileContext, TaskState};

pub fn parse_and_declare_prelude(store: &mut Store, sink: &LocalSink) {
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
    file.source_path = deps::prelude_typedef_path();
    file.file_comment = None;
    store.store_file(file);

    let mut state = TaskState::for_package(PRELUDE_PACKAGE_ID);
    let _typedef = Declarer::new(&mut state).declare_package(
        store,
        PRELUDE_PACKAGE_ID,
        PackageSource::Prelude,
    );
    state.with_file_context_mut(store, FileContext::Prelude, |state, store| {
        Declarer::new(state).finalize_declarations(store)
    });
    sink.extend(state.sink.into_diagnostics());
}

pub fn parse_and_declare_test_prelude(store: &mut Store, sink: &LocalSink) {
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
    file.file_comment = None;
    store.add_package(TEST_PRELUDE_PACKAGE_ID);
    store.store_file(file);

    let mut state = TaskState::for_package(TEST_PRELUDE_PACKAGE_ID);
    let _typedef = Declarer::new(&mut state).declare_package(
        store,
        TEST_PRELUDE_PACKAGE_ID,
        PackageSource::TestPrelude,
    );
    state.with_file_context_mut(
        store,
        FileContext::TestPrelude { file_id },
        |state, store| Declarer::new(state).finalize_declarations(store),
    );
    sink.extend(state.sink.into_diagnostics());
}
