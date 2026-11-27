mod context;
mod error;
mod manifest;
mod registry;

pub use context::ModuleContext;
pub use error::ModuleError;
pub use manifest::{Capability, Category, Manifest};
pub use registry::{ModuleState, Registry};

// [MDL-01]
pub trait Module: Send {
    fn manifest(&self) -> &Manifest;
    fn load(&mut self, ctx: &ModuleContext) -> Result<(), ModuleError>;
    fn unload(&mut self) -> Result<(), ModuleError>;
    fn apply_settings(&mut self, settings: &serde_json::Value) -> Result<(), ModuleError>;
}
