use astravon_dsl::compile_module_file;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn create_test_project() -> PathBuf {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);

    let project_dir = std::env::temp_dir().join(format!(
        "astravon_shared_dependency_test_{}_{}",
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
fn compiles_shared_dependency_imported_by_multiple_branches() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.left as left;
            import services.right as right;

            let left_result = left.calculate_left();
            let right_result = right.calculate_right();
            let total = left_result + right_result;
        "#,
    );

    write_module(
        &project_dir,
        "services/left.avon",
        r#"
            module services.left;

            import shared.utilities as utilities;

            pub fn calculate_left() -> Int {
                return utilities.double(10);
            }
        "#,
    );

    write_module(
        &project_dir,
        "services/right.avon",
        r#"
            module services.right;

            import shared.utilities as utilities;

            pub fn calculate_right() -> Int {
                return utilities.triple(10);
            }
        "#,
    );

    write_module(
        &project_dir,
        "shared/utilities.avon",
        r#"
            module shared.utilities;

            pub fn double(value: Int) -> Int {
                return value * 2;
            }

            pub fn triple(value: Int) -> Int {
                return value * 3;
            }
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_ok(),
        "A shared dependency imported through multiple branches must compile: {:?}",
        result.err()
    );

    let bytecode = result.unwrap();

    assert!(
        !bytecode.is_empty(),
        "Compilation should produce nonempty AVM bytecode"
    );

    fs::remove_dir_all(&project_dir).expect("Temporary project directory should be removed");
}

#[test]
fn compiles_shared_transitive_dependency() {
    let project_dir = create_test_project();

    write_module(
        &project_dir,
        "app.avon",
        r#"
            module app;

            import services.left as left;
            import services.right as right;

            let first = left.calculate();
            let second = right.calculate();
        "#,
    );

    write_module(
        &project_dir,
        "services/left.avon",
        r#"
            module services.left;

            import shared.calculations as calculations;

            pub fn calculate() -> Int {
                return calculations.add_ten(5);
            }
        "#,
    );

    write_module(
        &project_dir,
        "services/right.avon",
        r#"
            module services.right;

            import shared.calculations as calculations;

            pub fn calculate() -> Int {
                return calculations.add_ten(15);
            }
        "#,
    );

    write_module(
        &project_dir,
        "shared/calculations.avon",
        r#"
            module shared.calculations;

            import shared.constants as constants;

            pub fn add_ten(value: Int) -> Int {
                return value + constants.ten();
            }
        "#,
    );

    write_module(
        &project_dir,
        "shared/constants.avon",
        r#"
            module shared.constants;

            pub fn ten() -> Int {
                return 10;
            }
        "#,
    );

    let result = compile_module_file(project_dir.join("app.avon"));

    assert!(
        result.is_ok(),
        "A dependency shared through multiple transitive branches must compile: {:?}",
        result.err()
    );

    let bytecode = result.unwrap();

    assert!(
        !bytecode.is_empty(),
        "Compilation should produce nonempty AVM bytecode"
    );

    fs::remove_dir_all(&project_dir).expect("Temporary project directory should be removed");
}
