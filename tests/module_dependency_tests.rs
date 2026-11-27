use astravon_dsl::ast::nodes::ModulePath;
use astravon_dsl::modules::{DependencyError, DependencyGraph};

fn path(segments: &[&str]) -> ModulePath {
    ModulePath::new(
        segments
            .iter()
            .map(|segment| (*segment).to_string())
            .collect(),
    )
}

#[test]
fn test_add_module() {
    let mut graph = DependencyGraph::new();

    let module = path(&["mathematics", "arithmetic"]);

    graph.add_module(&module);

    assert!(graph.contains_module(&module));
    assert_eq!(graph.len(), 1);
}

#[test]
fn test_add_dependency() {
    let mut graph = DependencyGraph::new();

    let main = path(&["main"]);
    let arithmetic = path(&["mathematics", "arithmetic"]);

    graph.add_dependency(&main, &arithmetic);

    assert_eq!(
        graph.get_dependencies(&main),
        vec!["mathematics.arithmetic".to_string()]
    );
}

#[test]
fn test_shared_dependency() {
    let mut graph = DependencyGraph::new();

    let arithmetic = path(&["mathematics", "arithmetic"]);
    let mechanics = path(&["physics", "mechanics"]);
    let constants = path(&["mathematics", "constants"]);

    graph.add_dependency(&arithmetic, &constants);
    graph.add_dependency(&mechanics, &constants);

    assert_eq!(graph.len(), 3);
    assert!(graph.detect_cycle().is_none());
}

#[test]
fn test_detect_circular_dependency() {
    let mut graph = DependencyGraph::new();

    let a = path(&["module_a"]);
    let b = path(&["module_b"]);
    let c = path(&["module_c"]);

    graph.add_dependency(&a, &b);
    graph.add_dependency(&b, &c);
    graph.add_dependency(&c, &a);

    let cycle = graph.detect_cycle().unwrap();

    assert_eq!(cycle.first(), cycle.last());

    assert_eq!(cycle.len(), 4);
}

#[test]
fn test_dependency_order() {
    let mut graph = DependencyGraph::new();

    let main = path(&["main"]);
    let arithmetic = path(&["mathematics", "arithmetic"]);
    let constants = path(&["mathematics", "constants"]);

    graph.add_dependency(&main, &arithmetic);
    graph.add_dependency(&arithmetic, &constants);

    let order = graph.dependency_order().unwrap();

    let constants_index = order
        .iter()
        .position(|item| item == "mathematics.constants")
        .unwrap();

    let arithmetic_index = order
        .iter()
        .position(|item| item == "mathematics.arithmetic")
        .unwrap();

    let main_index = order.iter().position(|item| item == "main").unwrap();

    assert!(constants_index < arithmetic_index);
    assert!(arithmetic_index < main_index);
}

#[test]
fn test_dependency_order_rejects_cycles() {
    let mut graph = DependencyGraph::new();

    let a = path(&["module_a"]);
    let b = path(&["module_b"]);

    graph.add_dependency(&a, &b);
    graph.add_dependency(&b, &a);

    assert!(matches!(
        graph.dependency_order(),
        Err(DependencyError::CircularDependency { .. })
    ));
}

#[test]
fn test_self_dependency_is_detected_as_cycle() {
    let mut graph = DependencyGraph::new();

    let module = path(&["app"]);

    graph.add_module(&module);
    graph.add_dependency(&module, &module);

    let cycle = graph.detect_cycle();

    assert!(
        cycle.is_some(),
        "A module depending on itself must be detected as a cycle"
    );
}

#[test]
fn test_duplicate_dependency_edges_are_deduplicated() {
    let mut graph = DependencyGraph::new();

    let app = path(&["app"]);
    let core = path(&["core"]);

    graph.add_module(&app);
    graph.add_module(&core);

    graph.add_dependency(&app, &core);
    graph.add_dependency(&app, &core);
    graph.add_dependency(&app, &core);

    let dependencies = graph.get_dependencies(&app);

    assert_eq!(
        dependencies.len(),
        1,
        "Adding the same dependency multiple times must not create duplicate edges"
    );
}

#[test]
fn test_dependency_order_is_deterministic() {
    let app = path(&["app"]);
    let database = path(&["database"]);
    let logging = path(&["logging"]);
    let shared = path(&["shared"]);

    let mut first_graph = DependencyGraph::new();

    for module in [&app, &database, &logging, &shared] {
        first_graph.add_module(module);
    }

    first_graph.add_dependency(&app, &logging);
    first_graph.add_dependency(&app, &database);
    first_graph.add_dependency(&database, &shared);
    first_graph.add_dependency(&logging, &shared);

    let mut second_graph = DependencyGraph::new();

    for module in [&shared, &logging, &database, &app] {
        second_graph.add_module(module);
    }

    second_graph.add_dependency(&logging, &shared);
    second_graph.add_dependency(&database, &shared);
    second_graph.add_dependency(&app, &database);
    second_graph.add_dependency(&app, &logging);

    let first_order = first_graph
        .dependency_order()
        .expect("First graph should have a valid dependency order");

    let second_order = second_graph
        .dependency_order()
        .expect("Second graph should have a valid dependency order");

    assert_eq!(
        first_order, second_order,
        "Equivalent dependency graphs must produce identical dependency ordering"
    );
}
