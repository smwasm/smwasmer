//! Rust module prelude for Wasmtime crates.
//!
//! Wasmtime crates that use `no_std` use `core::prelude::*` by default which
//! does not include `alloc`-related functionality such as `String` and `Vec`.
//! To have similar ergonomics to `std` and additionally group up some common
//! functionality this module is intended to be imported at the top of all
//! modules with:
//!
//! ```rust,ignore
//! use crate::wasmtime_environ::*;
//! ```
//!
//! Externally for crates that depend on `wasmtime-environ` they should have this
//! in the root of the crate:
//!
//! ```rust,ignore
//! use wasmtime_environ::prelude;
//! ```
//!
//! and then `use crate::wasmtime_environ::*` works as usual.

pub use crate::wasmtime_environ::collections::{
    TryBTreeMap, TryClone, TryCollect, TryExtend, TryFromIterator, TryHashMap,
    TryHashSet, TryIndexMap, TryNew, TryPrimaryMap, TrySecondaryMap, TryString, TryToOwned, TryVec,
    try_new, try_vec,
};
pub use crate::wasmtime_environ::error::{Context, Error, OutOfMemory, Result, bail, ensure, format_err};
pub use alloc::borrow::ToOwned;
pub use alloc::boxed::Box;
pub use alloc::format;
pub use alloc::string::{String, ToString};
pub use alloc::vec;
pub use alloc::vec::Vec;
#[cfg(feature = "component-model")]
pub use wasmparser::collections::IndexMap;
pub use wasmparser::collections::IndexSet;
