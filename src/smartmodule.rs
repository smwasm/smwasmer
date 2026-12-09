//! Wasm file helpers for SmartModule.

use std::path::Path;

use crate::{Engine, Module, Result};

const LEGACY_WASM_HEADER: &[u8] = b"SMWASM\x01\x00";

/// Compiles a Wasm file or an older SmartModule file containing raw Wasm.
pub fn load_wasm(path: impl AsRef<Path>) -> Result<Module> {
    let bytes = std::fs::read(path)?;
    let engine = Engine::default();
    match bytes.strip_prefix(LEGACY_WASM_HEADER) {
        Some(wasm) => Module::from_binary(&engine, wasm),
        None => Module::new(&engine, &bytes),
    }
}

/// Loads a Wasmtime artifact or an older artifact containing raw Wasm.
///
/// # Safety
///
/// Native artifacts must come from a trusted Wasmtime compiler and must be unmodified.
pub unsafe fn load_precompiled_wasm(engine: &Engine, path: impl AsRef<Path>) -> Result<Module> {
    let bytes = std::fs::read(path)?;
    match bytes.strip_prefix(LEGACY_WASM_HEADER) {
        Some(wasm) => Module::from_binary(engine, wasm),
        // SAFETY: The caller vouches for the provenance of the native bytes.
        None => unsafe { Module::deserialize(engine, &bytes) },
    }
}

/// Precompiles a Wasm file and writes a native Wasmtime artifact.
pub fn compile_wasm(input: impl AsRef<Path>, output: impl AsRef<Path>) -> Result<()> {
    let bytes = std::fs::read(input)?;
    let artifact = Engine::default().precompile_module(&bytes)?;
    std::fs::write(output, artifact)?;
    Ok(())
}
