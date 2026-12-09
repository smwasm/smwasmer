//! Support for configurable wasm translation.

#[macro_use]
mod spec;

pub use crate::cranelift_backend::translate::environ::spec::{StructFieldsVec, TargetEnvironment};
