use crate::ast::nodes::ModulePath;

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt;

/// Represents the dependency relationships between modules.
///
/// An edge A -> B means module A depends on module B.
#[derive(Debug, Default)]
pub struct DependencyGraph {
    dependencies: HashMap<String, HashSet<String>>,
}

impl DependencyGraph {
    /// Creates an empty dependency graph.
    pub fn new() -> Self {
        Self {
            dependencies: HashMap::new(),
        }
    }

    /// Adds a module to the graph.
    ///
    /// A module can exist in the graph without having dependencies.
    pub fn add_module(&mut self, module: &ModulePath) {
        self.dependencies.entry(module.as_string()).or_default();
    }

    /// Adds a dependency relationship between two modules.
    ///
    /// `module` depends on `dependency`.
    pub fn add_dependency(&mut self, module: &ModulePath, dependency: &ModulePath) {
        let module_name = module.as_string();
        let dependency_name = dependency.as_string();

        self.dependencies
            .entry(dependency_name.clone())
            .or_default();

        self.dependencies
            .entry(module_name)
            .or_default()
            .insert(dependency_name);
    }

    /// Returns the direct dependencies of a module.
    pub fn get_dependencies(&self, module: &ModulePath) -> Vec<String> {
        let mut dependencies = self
            .dependencies
            .get(&module.as_string())
            .map(|items| items.iter().cloned().collect::<Vec<_>>())
            .unwrap_or_default();

        dependencies.sort();

        dependencies
    }

    /// Checks whether a module exists in the graph.
    pub fn contains_module(&self, module: &ModulePath) -> bool {
        self.dependencies.contains_key(&module.as_string())
    }

    /// Returns the number of modules in the graph.
    pub fn len(&self) -> usize {
        self.dependencies.len()
    }

    /// Checks whether the graph is empty.
    pub fn is_empty(&self) -> bool {
        self.dependencies.is_empty()
    }

    /// Detects a circular dependency in the graph.
    ///
    /// Returns a cycle path if one exists.
    ///
    /// Example:
    /// ["a", "b", "c", "a"]
    pub fn detect_cycle(&self) -> Option<Vec<String>> {
        let mut visited = HashSet::new();
        let mut active = HashSet::new();
        let mut stack = Vec::new();

        let mut modules: Vec<&String> = self.dependencies.keys().collect();

        modules.sort();

        for module in modules {
            if !visited.contains(module) {
                if let Some(cycle) =
                    self.detect_cycle_from(module, &mut visited, &mut active, &mut stack)
                {
                    return Some(cycle);
                }
            }
        }

        None
    }

    /// Recursive depth-first cycle detection.
    fn detect_cycle_from(
        &self,
        module: &str,
        visited: &mut HashSet<String>,
        active: &mut HashSet<String>,
        stack: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        visited.insert(module.to_string());
        active.insert(module.to_string());
        stack.push(module.to_string());

        let mut dependencies = self
            .dependencies
            .get(module)
            .map(|items| items.iter().cloned().collect::<Vec<_>>())
            .unwrap_or_default();

        dependencies.sort();

        for dependency in dependencies {
            if active.contains(&dependency) {
                let cycle_start = stack.iter().position(|item| item == &dependency)?;

                let mut cycle = stack[cycle_start..].to_vec();
                cycle.push(dependency);

                return Some(cycle);
            }

            if !visited.contains(&dependency) {
                if let Some(cycle) = self.detect_cycle_from(&dependency, visited, active, stack) {
                    return Some(cycle);
                }
            }
        }

        stack.pop();
        active.remove(module);

        None
    }

    /// Produces a dependency-first processing order.
    ///
    /// Dependencies appear before the modules that depend on them.
    ///
    /// Returns an error if a circular dependency exists.
    pub fn dependency_order(&self) -> Result<Vec<String>, DependencyError> {
        if let Some(cycle) = self.detect_cycle() {
            return Err(DependencyError::CircularDependency { cycle });
        }

        let mut visited = HashSet::new();
        let mut order = Vec::new();

        let mut modules: Vec<&String> = self.dependencies.keys().collect();

        modules.sort();

        for module in modules {
            self.visit_for_order(module, &mut visited, &mut order);
        }

        Ok(order)
    }

    /// Visits dependencies before adding the current module.
    fn visit_for_order(
        &self,
        module: &str,
        visited: &mut HashSet<String>,
        order: &mut Vec<String>,
    ) {
        if !visited.insert(module.to_string()) {
            return;
        }

        let mut dependencies = self
            .dependencies
            .get(module)
            .map(|items| items.iter().cloned().collect::<Vec<_>>())
            .unwrap_or_default();

        dependencies.sort();

        for dependency in dependencies {
            self.visit_for_order(&dependency, visited, order);
        }

        order.push(module.to_string());
    }
}

/// Errors produced by dependency analysis.
#[derive(Debug)]
pub enum DependencyError {
    CircularDependency { cycle: Vec<String> },
}

impl fmt::Display for DependencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CircularDependency { cycle } => {
                write!(
                    f,
                    "Circular module dependency detected: {}",
                    cycle.join(" -> ")
                )
            }
        }
    }
}

impl Error for DependencyError {}
