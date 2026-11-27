use astravon_dsl::compile_module_file;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn create_test_project() -> PathBuf {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);

    let project_dir = std::env::temp_dir().join(format!(
        "astravon_nested_module_test_{}_{}",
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
fn compiles_import_from_nested_module_directory() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.math as math;

            let result = math.add(10, 20);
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
        "A module in a nested directory should compile successfully: {:?}",
        result.err()
    );

    fs::remove_dir_all(&project_dir).expect("Temporary project directory should be removed");
}

#[test]
fn compiles_imports_from_sibling_nested_modules() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.math as math;
            import services.geometry as geometry;

            let sum = math.add(10, 20);
            let area = geometry.rectangle_area(5, 4);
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

    write_module(
        &project_dir,
        "services/geometry.avon",
        r#"
            module services.geometry;

            pub fn rectangle_area(width: Int, height: Int) -> Int {
                return width * height;
            }
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_ok(),
        "Sibling nested modules should both resolve and compile: {:?}",
        result.err()
    );

    fs::remove_dir_all(&project_dir).expect("Temporary project directory should be removed");
}

#[test]
fn compiles_transitive_nested_module_dependencies() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.math as math;

            let result = math.calculate();
        "#,
    );

    write_module(
        &project_dir,
        "services/math.avon",
        r#"
            module services.math;

            import shared.constants as constants;

            pub fn calculate() -> Int {
                return constants.get_value();
            }
        "#,
    );

    write_module(
        &project_dir,
        "shared/constants.avon",
        r#"
            module shared.constants;

            pub fn get_value() -> Int {
                return 42;
            }
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_ok(),
        "Transitive nested module dependencies should compile: {:?}",
        result.err()
    );

    fs::remove_dir_all(&project_dir).expect("Temporary project directory should be removed");
}

#[test]
fn rejects_missing_module_inside_nested_directory() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.missing as missing;

            let result = 42;
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_err(),
        "Compilation must reject missing nested modules"
    );

    let error = result.unwrap_err();

    assert!(
        error.contains("services.missing"),
        "The diagnostic should identify the complete nested module path. Actual error: {error}"
    );

    fs::remove_dir_all(&project_dir).expect("Temporary project directory should be removed");
}

#[test]
fn rejects_circular_dependencies_between_nested_modules() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.math as math;

            let result = math.get_value();
        "#,
    );

    write_module(
        &project_dir,
        "services/math.avon",
        r#"
            module services.math;

            import services.geometry as geometry;

            pub fn get_value() -> Int {
                return geometry.get_value();
            }
        "#,
    );

    write_module(
        &project_dir,
        "services/geometry.avon",
        r#"
            module services.geometry;

            import services.math as math;

            pub fn get_value() -> Int {
                return 42;
            }
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_err(),
        "Circular dependencies between nested modules must be rejected"
    );

    let error = result.unwrap_err();

    assert!(
        error.contains("Circular module dependency"),
        "The diagnostic should identify the circular dependency. Actual error: {error}"
    );

    fs::remove_dir_all(&project_dir).expect("Temporary project directory should be removed");
}

#[cfg(unix)]
#[test]
fn rejects_nested_module_symlink_escaping_project_root() {
    use std::os::unix::fs::symlink;

    let project_dir = create_test_project();

    let outside_dir = std::env::temp_dir().join(format!(
        "astravon_external_module_test_{}_{}",
        std::process::id(),
        TEST_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    fs::create_dir_all(&outside_dir).expect("External module directory should be created");

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.secret as secret;

            let result = secret.get_value();
        "#,
    );

    let external_services = outside_dir.join("services");

    fs::create_dir_all(&external_services).expect("External services directory should be created");

    fs::write(
        external_services.join("secret.avon"),
        r#"
            module services.secret;

            pub fn get_value() -> Int {
                return 42;
            }
        "#,
    )
    .expect("External module should be written");

    symlink(&external_services, project_dir.join("services")).expect("Symlink should be created");

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_err(),
        "The resolver must reject modules accessed through symlinks outside the project root"
    );

    fs::remove_dir_all(&project_dir).expect("Temporary project directory should be removed");

    fs::remove_dir_all(&outside_dir).expect("External module directory should be removed");
}
