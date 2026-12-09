//! Cranelift code generation library.
#![deny(missing_docs)]
// Display feature requirements in the documentation when building on docs.rs
// Various bits and pieces of this crate might only be used for one platform or
// another, but it's not really too useful to learn about that all the time. On
// CI we build at least one version of this crate with `--features all-arch`
// which means we'll always detect truly dead code, otherwise if this is only
// built for one platform we don't have to worry too much about trimming
// everything down.
#![cfg_attr(
    not(any()),
    allow(dead_code, reason = "see comment above")
)]



#[cfg(not(feature = "std"))]
use hashbrown::{HashMap, HashSet, hash_map};
#[cfg(feature = "std")]
use std::collections::{HashMap, HashSet, hash_map};

/// Type alias for a hash map that uses the Fx hashing algorithm.
pub type FxHashMap<K, V> = HashMap<K, V, rustc_hash::FxBuildHasher>;
/// Type alias for a hash set that uses the Fx hashing algorithm.
pub type FxHashSet<V> = HashSet<V, rustc_hash::FxBuildHasher>;

pub use crate::cranelift_codegen::context::Context;
pub use crate::cranelift_codegen::value_label::{LabelValueLoc, ValueLabelsRanges, ValueLocRange};

pub(crate) use crate::cranelift_bforest as bforest;
pub(crate) use crate::cranelift_bitset as bitset;
pub(crate) use crate::cranelift_entity as entity;

// Pull in generated the `isle_numerics_methods` macro.
include!(concat!(env!("ISLE_DIR"), "/isle_numerics.rs"));

#[macro_use]
mod machinst;

pub mod binemit;
pub mod cfg_printer;
pub mod cursor;
pub mod data_value;
pub mod dbg;
pub mod dominator_tree;
pub mod flowgraph;
pub mod inline;
pub mod ir;
pub mod isa;
pub mod loop_analysis;
pub mod post_dominator_tree;
pub mod print_errors;
pub mod settings;
pub mod timing;
pub mod traversals;
pub mod verifier;
pub mod write;

pub use crate::cranelift_codegen::entity::packed_option;
pub use crate::cranelift_codegen::machinst::buffer::{
    ExceptionContextLoc, MachCallSiteItem, MachExceptionHandler, MachReloc,
    MachSrcLoc, MachTextSectionBuilder, MachTrap, RelocTarget,
};
pub use crate::cranelift_codegen::machinst::{
    CompiledCode, MachBufferDebugTagList, MachBufferFinalized, MachBufferFrameLayout,
    MachDebugTagPos, MachInstEmitState, Reg, TextSectionBuilder, VCodeConstantData, Writable,
};

mod alias_analysis;
mod branch_to_trap;
mod constant_hash;
mod context;
mod ctxhash;
mod egraph;
mod inst_predicates;
mod isle_prelude;
mod nan_canonicalization;
mod opts;
mod ranges;
mod remove_constant_phis;
mod result;
mod scoped_hash_map;
mod take_and_replace;
mod unreachable_code;
mod value_label;


pub use crate::cranelift_codegen::result::{CodegenError, CodegenResult, CompileError};

#[cfg(all())]
pub mod incremental_cache;

/// Even when trace logging is disabled, the trace macro has a significant performance cost so we
/// disable it by default.
#[macro_export]
macro_rules! trace {
    ($($tt:tt)*) => {
        if cfg!(any(any(), debug_assertions)) {
            ::log::trace!($($tt)*);
        }
    };
}

/// Dynamic check for whether trace logging is enabled.
#[macro_export]
macro_rules! trace_log_enabled {
    () => {
        cfg!(any(any(), debug_assertions))
            && ::log::log_enabled!(::log::Level::Trace)
    };
}

include!(concat!(env!("OUT_DIR"), "/version.rs"));

#[allow(unused_imports)]
pub(crate) use crate::{isle_common_prelude_methods, isle_lower_prelude_methods, trace, trace_log_enabled};
