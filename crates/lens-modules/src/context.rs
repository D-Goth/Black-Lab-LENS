use std::collections::BTreeSet;

use crate::{Capability, ModuleError};

// [MDL-06]
#[derive(Debug, Clone)]
pub struct ModuleContext {
    module: String,
    granted: BTreeSet<Capability>,
}

impl ModuleContext {
    pub(crate) fn new(module: &str, granted: impl IntoIterator<Item = Capability>) -> Self {
        Self {
            module: module.to_owned(),
            granted: granted.into_iter().collect(),
        }
    }

    pub fn has(&self, capability: Capability) -> bool {
        self.granted.contains(&capability)
    }

    // [MDL-07]
    pub fn require(&self, capability: Capability) -> Result<(), ModuleError> {
        if self.has(capability) {
            Ok(())
        } else {
            Err(ModuleError::CapabilityDenied {
                module: self.module.clone(),
                capability,
            })
        }
    }
}
