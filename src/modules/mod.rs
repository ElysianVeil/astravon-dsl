// astravon-dsl/
// ├── src/
// │   ├── modules/
// │   │   ├── mod.rs
// │   │   ├── resolver.rs
// │   │   ├── loader.rs
// │   │   ├── dependency.rs
// │   │   └── registry.rs
// │   ├── ast/
// │   ├── lexer/
// │   ├── parser/
// │   ├── semantics/
// │   ├── codegen/
// │   ├── bytecode/
// │   └── runtime/
// └── tests/a
//     └── module_tests.rs

pub mod dependency;
pub mod loader;
pub mod registry;
pub mod resolver;

pub use dependency::{DependencyError, DependencyGraph};
pub use loader::{LoadedModule, ModuleLoadError, ModuleLoader};
pub use registry::{ModuleRegistry, ModuleRegistryError};
pub use resolver::{ModuleResolutionError, ModuleResolver};
