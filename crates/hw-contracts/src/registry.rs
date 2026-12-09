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

    /// The built-in templates (`Iou`, `Treasury`, `Proposal`, `Swap`).
    pub fn builtin() -> Self {
        let mut r = Registry::new();
        r.register(&crate::iou::IOU);
        r.register(&crate::treasury::TREASURY);
        r.register(&crate::proposal::PROPOSAL);
        r.register(&crate::swap::SWAP);
        r
    }
}
