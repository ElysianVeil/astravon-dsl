use astravon_dsl::compile_module_file;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn create_test_project() -> PathBuf {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);

    let project_dir = std::env::temp_dir().join(format!(
        "astravon_visibility_test_{}_{}",
        std::process::id(),
        id
    ));

    fs::create_dir_all(&project_dir).expect("Temporary project directory should be created");

    project_dir
}

fn write_module(project_dir: &PathBuf, relative_path: &str, source: &str) {
    let file_path = project_dir.join(relative_path);

    if let Some(parent) = file_path.parent() {
        fs::create_dir_all(parent).expect("Module directory should be created");
    }

    fs::write(file_path, source).expect("Module source should be written");
}

#[test]
fn rejects_private_function_import_during_compilation() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.math::{internal_add};

            let result = internal_add(10, 20);
        "#,
    );

    write_module(
        &project_dir,
        "services/math.avon",
        r#"
            module services.math;

            fn internal_add(a: Int, b: Int) -> Int {
                return a + b;
            }
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_err(),
        "Private functions must not be imported across modules"
    );

    let error = result.unwrap_err();

    assert!(
        error.contains("internal_add"),
        "The error should identify the private function: {error}"
    );

    fs::remove_dir_all(&project_dir).unwrap();
}

#[test]
fn rejects_private_struct_import_during_compilation() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import models.user::{User};

            let user = User { age: 20 };
        "#,
    );

    write_module(
        &project_dir,
        "models/user.avon",
        r#"
            module models.user;

            struct User {
                age: Int
            }
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_err(),
        "Private structs must not be imported across modules"
    );

    let error = result.unwrap_err();

    assert!(
        error.contains("User"),
        "The error should identify the private struct: {error}"
    );

    fs::remove_dir_all(&project_dir).unwrap();
}

#[test]
fn rejects_private_enum_import_during_compilation() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import models.status::{Status};

            let status = Status.Active;
        "#,
    );

    write_module(
        &project_dir,
        "models/status.avon",
        r#"
            module models.status;

            enum Status {
                Active,
                Inactive
            }
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_err(),
        "Private enums must not be imported across modules"
    );

    let error = result.unwrap_err();

    assert!(
        error.contains("Status"),
        "The error should identify the private enum: {error}"
    );

    fs::remove_dir_all(&project_dir).unwrap();
}

#[test]
fn permits_public_declarations_from_nested_modules() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.math::{add};

            let result = add(10, 20);
        "#,
    );

    write_module(
        &project_dir,
        "services/math.avon",
        r#"
            module services.math;

            pub fn add(a: Int, b: Int) -> Int {
                return a + b;
            }
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_ok(),
        "Public declarations should remain accessible: {:?}",
        result.err()
    );

    fs::remove_dir_all(&project_dir).unwrap();
}

#[test]
fn rejects_private_function_access_through_transitive_dependency() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.left as left;

            let result = left.calculate();
        "#,
    );

    write_module(
        &project_dir,
        "services/left.avon",
        r#"
            module services.left;

            import shared.utilities as utilities;

            pub fn calculate() -> Int {
                return utilities.internal_value();
            }
        "#,
    );

    write_module(
        &project_dir,
        "shared/utilities.avon",
        r#"
            module shared.utilities;

            fn internal_value() -> Int {
                return 42;
            }
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_err(),
        "A transitive dependency must not expose private functions"
    );

    let error = result.unwrap_err();

    assert!(
        error.contains("internal_value"),
        "The error should identify the inaccessible function: {error}"
    );

    fs::remove_dir_all(&project_dir).unwrap();
}
