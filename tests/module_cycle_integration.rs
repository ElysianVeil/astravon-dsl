use astravon_dsl::compile_module_file;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn create_test_project() -> PathBuf {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);

    let project_dir =
        std::env::temp_dir().join(format!("astravon_cycle_test_{}_{}", std::process::id(), id));

    fs::create_dir_all(&project_dir).expect("Temporary project directory should be created");

    project_dir
}

#[test]
fn rejects_circular_imports_during_module_compilation() {
    let project_dir = create_test_project();

    let module_a = r#"
        module module_a;

        import module_b as b;

        pub fn get_value() -> Int {
            return 10;
        }
    "#;

    let module_b = r#"
        module module_b;

        import module_a as a;

        pub fn get_value() -> Int {
            return 20;
        }
    "#;

    fs::write(project_dir.join("module_a.avon"), module_a).expect("Module A should be written");

    fs::write(project_dir.join("module_b.avon"), module_b).expect("Module B should be written");

    let entry_file = project_dir.join("module_a.avon");

    let result = compile_module_file(&entry_file);

    assert!(
        result.is_err(),
        "Compilation must reject circular module imports"
    );

    let error = result.unwrap_err();

    println!("Circular dependency correctly rejected: {error}");

    fs::remove_dir_all(&project_dir).expect("Temporary project directory should be removed");
}

#[test]
fn rejects_import_of_missing_module() {
    let project_dir = create_test_project();

    let app = r#"
        module app;

        import missing_module as missing;

        let result = 42;
    "#;

    fs::write(project_dir.join("app.avon"), app).expect("Application module should be written");

    let entry_file = project_dir.join("app.avon");

    let result = compile_module_file(&entry_file);

    assert!(
        result.is_err(),
        "Compilation must reject imports of nonexistent modules"
    );

    let error = result.unwrap_err();

    assert!(
        error.contains("missing_module"),
        "The diagnostic should identify the missing module. Actual error: {error}"
    );

    println!("Missing module correctly rejected: {error}");

    fs::remove_dir_all(&project_dir).expect("Temporary project directory should be removed");
}
