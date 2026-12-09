//! Internal dependency of the `wasmtime` crate.
//!
//! This crate is responsible for defining types and basic runtime structures
//! used by the `wasmtime` crate. This additionally defines primitives of
//! compilation and what compilers are expected to emit.
//!
//! If you don't already know what this crate is you probably want to use
//! `wasmtime`, not this crate.

#![deny(missing_docs)]
#![warn(clippy::cast_sign_loss)]

pub mod collections;
pub mod graphs;
pub mod prelude;

mod address_map;
mod frame_table;
#[macro_use]
mod builtin;
pub mod bytes;
mod demangling;
mod ext;
mod gc;
mod hostcall;
mod key;
mod module;
mod module_artifacts;
mod module_types;
pub mod obj;
mod ref_bits;
#[cfg(feature = "component-model")]
mod scopevec;
mod stack_map;
mod stack_switching;
mod string_pool;
mod trap_encoding;
mod tunables;
mod types;
#[cfg(all(feature = "cranelift", feature = "cranelift"))]
#[cfg(feature = "component-model")]
mod union_find;
#[macro_use]
mod vmctxtypes;
#[macro_use]
mod vmtypes;
mod vmoffsets;
mod wasm_error;

pub use self::ext::*;
pub use crate::wasmtime_environ::address_map::*;
pub use crate::wasmtime_environ::builtin::*;
pub use crate::wasmtime_environ::demangling::*;
pub use crate::wasmtime_environ::frame_table::*;
pub use crate::wasmtime_environ::gc::*;
pub use crate::wasmtime_environ::hostcall::*;
pub use crate::wasmtime_environ::key::*;
pub use crate::wasmtime_environ::module::*;
pub use crate::wasmtime_environ::module_artifacts::*;
pub use crate::wasmtime_environ::module_types::*;
pub use crate::wasmtime_environ::ref_bits::*;
#[cfg(feature = "component-model")]
pub use crate::wasmtime_environ::scopevec::ScopeVec;
pub use crate::wasmtime_environ::stack_map::*;
pub use crate::wasmtime_environ::stack_switching::*;
pub use crate::wasmtime_environ::string_pool::{Atom, StringPool};
pub use crate::wasmtime_environ::trap_encoding::*;
pub use crate::wasmtime_environ::tunables::*;
pub use crate::wasmtime_environ::types::*;
pub use crate::wasmtime_environ::vmctxtypes::{ArrayOffsets, VmctxArrayIndex};
pub use crate::wasmtime_environ::vmoffsets::*;
pub use crate::wasmtime_environ::wasm_error::*;


#[cfg(feature = "cranelift")]
mod compile;
#[cfg(feature = "cranelift")]
pub use crate::wasmtime_environ::compile::*;

#[cfg(feature = "cranelift")]
pub mod component;
#[cfg(all(feature = "cranelift", feature = "component-model"))]
pub mod fact;

// Reexport all of these type-level since they're quite commonly used and it's
// much easier to refer to everything through one crate rather than importing
// one of three and making sure you're using the right one.
pub use crate::cranelift_entity::*;

// Reexport the error module for convenience.
pub use self::error::ToWasmtimeResult;
#[doc(inline)]
pub use crate::wasmtime_core::error;

pub use crate::wasmtime_core::{alloc::PanicOnOom, non_max, undo::Undo};

// Only for use with `bindgen!`-generated code.
#[doc(hidden)]
#[cfg(feature = "anyhow")]
pub use anyhow;



#[allow(unused_imports)]
pub(crate) use crate::{for_each_vm_type, for_each_vmctx_type, foreach_builtin_function, gc_assert, wasm_unsupported};
