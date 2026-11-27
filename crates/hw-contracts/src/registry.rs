// SPDX-License-Identifier: Apache-2.0

//! The template registry, keyed by template name.

use crate::template::Template;
use std::collections::BTreeMap;

#[derive(Clone, Default)]
pub struct Registry {
    templates: BTreeMap<&'static str, &'static dyn Template>,
}

impl Registry {
    pub fn new() -> Self {
        Registry {
            templates: BTreeMap::new(),
        }
    }

    /// Registers a template under its own name, replacing any earlier one.
    pub fn register(&mut self, template: &'static dyn Template) {
        self.templates.insert(template.name(), template);
    }

    pub fn get(&self, name: &str) -> Option<&'static dyn Template> {
        self.templates.get(name).copied()
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.templates.keys().copied().collect()
    }

    /// The built-in templates. Empty until P2-02 and P3-05 register theirs.
    pub fn builtin() -> Self {
        Registry::new()
    }
}
