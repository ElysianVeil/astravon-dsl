use crate::ast::nodes::ModulePath;

use super::loader::LoadedModule;

use std::collections::HashMap;
use std::error::Error;
use std::fmt;

/// Stores modules that have already been loaded.
///
/// Each logical module path is registered only once.
#[derive(Default)]
pub struct ModuleRegistry {
    modules: HashMap<String, LoadedModule>,
}

impl ModuleRegistry {
    /// Creates an empty module registry.
    pub fn new() -> Self {
        Self {
            modules: HashMap::new(),
        }
    }

    /// Registers a successfully loaded module.
    ///
    /// Duplicate module registrations are rejected.
    pub fn register(&mut self, module: LoadedModule) -> Result<(), ModuleRegistryError> {
        let module_name = module.path.as_string();

        if self.modules.contains_key(&module_name) {
            return Err(ModuleRegistryError::DuplicateModule {
                module: module_name,
            });
        }

        self.modules.insert(module_name, module);

        Ok(())
    }

    /// Retrieves a module by its logical module path.
    pub fn get(&self, path: &ModulePath) -> Option<&LoadedModule> {
        self.modules.get(&path.as_string())
    }

    /// Checks whether a module is already registered.
    pub fn contains(&self, path: &ModulePath) -> bool {
        self.modules.contains_key(&path.as_string())
    }

    /// Removes a module from the registry.
    pub fn remove(&mut self, path: &ModulePath) -> Option<LoadedModule> {
        self.modules.remove(&path.as_string())
    }

    /// Returns the number of registered modules.
    pub fn len(&self) -> usize {
        self.modules.len()
    }

    /// Checks whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// Iterates over registered modules.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &LoadedModule)> {
        self.modules
            .iter()
            .map(|(path, module)| (path.as_str(), module))
    }
}

/// Errors produced by the module registry.
#[derive(Debug)]
pub enum ModuleRegistryError {
    DuplicateModule { module: String },
}

impl fmt::Display for ModuleRegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateModule { module } => {
                write!(f, "Module '{}' is already registered", module)
            }
        }
    }
}

impl Error for ModuleRegistryError {}
