use super::*;

#[test]
fn clone_has_an_independent_file_id_counter() {
    let mut store = Store::new();
    let mut cloned = store.clone();

    assert_eq!(store.new_file_id(), cloned.new_file_id());
}

#[test]
fn clone_detaches_a_package_before_mutation() {
    let mut store = Store::new();
    store.add_package("m");
    let mut cloned = store.clone();

    cloned.store_file(File::new_cached("m", "cloned.lis", "", "", 42));

    assert!(store.get_file(42).is_none());
    assert!(!store.file_packages.contains_key(&42));
    assert_eq!(cloned.file_packages[&42], "m");
}

#[test]
fn stored_files_are_indexed_without_a_package_threshold_or_dense_ids() {
    let mut store = Store::new();
    store.add_package("m");

    for file_id in [42, u32::MAX] {
        store.store_file(File::new_cached("m", "sample.lis", "", "", file_id));

        assert_eq!(store.file_packages[&file_id], "m");
        assert_eq!(store.get_file(file_id).unwrap().id, file_id);
        assert_eq!(store.get_file_mut(file_id).unwrap().id, file_id);
    }
    assert_eq!(store.file_packages.len(), 2);
}

#[test]
fn registration_view_has_independent_file_ownership() {
    let mut store = Store::new();
    store.add_package("m");
    store.store_file(File::new_cached("m", "original.lis", "", "", 42));
    let mut view = store.registration_view();

    view.store_file(File::new_cached("m", "worker.lis", "", "", 43));

    assert_eq!(view.file_packages[&42], "m");
    assert_eq!(view.file_packages[&43], "m");
    assert_eq!(view.get_file(42).unwrap().name, "original.lis");
    assert_eq!(view.get_file(43).unwrap().name, "worker.lis");
    assert!(!store.file_packages.contains_key(&43));
    assert!(store.get_file(43).is_none());
}

#[test]
fn prebuilt_package_files_are_available_by_id() {
    let mut store = Store::new();
    let mut package = Package::new("cached");
    package
        .files
        .insert(42, File::new_cached("cached", "cached.lis", "", "", 42));

    store.insert_prebuilt_package(package);

    assert_eq!(store.file_packages[&42], "cached");
    assert_eq!(
        store.get_file(42).map(|file| file.name.as_str()),
        Some("cached.lis")
    );
}

#[test]
fn qualified_go_name_uses_longest_registered_package_prefix() {
    let mut store = Store::new();
    store.add_package("go:gopkg.in/yaml");
    store.add_package("go:gopkg.in/yaml.v3");

    assert_eq!(
        store.package_for_qualified_name("go:gopkg.in/yaml.v3.Node"),
        Some("go:gopkg.in/yaml.v3"),
    );
}

#[test]
fn inserted_files_are_indexed() {
    let mut store = Store::new();
    store.add_package("large");

    store.store_file(File::new_cached("large", "large.lis", "", "", 42));

    assert_eq!(
        store.get_file(42).map(|file| file.name.as_str()),
        Some("large.lis")
    );
    assert_eq!(store.get_file_mut(42).unwrap().name, "large.lis");
}

#[test]
fn moving_a_file_updates_both_owners() {
    let mut store = Store::new();
    store.add_package("before");
    store.add_package("after");
    store.store_file(File::new_cached("before", "before.lis", "", "", 42));

    store.store_file(File::new_cached("after", "after.lis", "", "", 42));
    assert!(store.get_package("before").unwrap().files.is_empty());

    assert_eq!(store.get_file(42).unwrap().package_id, "after");
    assert_eq!(store.get_file_mut(42).unwrap().package_id, "after");
}

#[test]
fn mutating_a_file_detaches_only_its_package() {
    let mut store = Store::new();
    store.add_package("large");
    store.store_file(File::new_cached("large", "before.lis", "", "", 42));
    let cloned = store.clone();

    store.get_file_mut(42).unwrap().name = "after.lis".to_string();

    assert_eq!(
        store.get_file(42).map(|file| file.name.as_str()),
        Some("after.lis")
    );
    assert_eq!(cloned.get_file(42).unwrap().name, "before.lis");
    assert!(Arc::ptr_eq(
        &store.packages[PRELUDE_PACKAGE_ID],
        &cloned.packages[PRELUDE_PACKAGE_ID]
    ));
}

#[test]
fn replacing_a_package_replaces_its_file_ownership() {
    let mut store = Store::new();
    store.add_package("cached");
    store.store_file(File::new_cached("cached", "before.lis", "", "", 42));
    let mut replacement = Package::new("cached");
    replacement
        .files
        .insert(43, File::new_cached("cached", "after.lis", "", "", 43));

    store.insert_prebuilt_package(replacement);

    assert!(!store.file_packages.contains_key(&42));
    assert_eq!(store.file_packages[&43], "cached");
    assert!(store.get_file(42).is_none());
    assert!(store.get_file_mut(42).is_none());
    assert_eq!(store.get_file(43).unwrap().name, "after.lis");
}
