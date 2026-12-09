//! The pulley bytecode for fast interpreters.

#![cfg_attr(pulley_tail_calls, allow(incomplete_features, unstable_features))]
#![deny(missing_docs)]



#[macro_use]
mod opcode_spec;

#[cfg(all(feature = "runtime", feature = "pulley"))]
pub mod decode;
#[cfg(all(feature = "runtime", feature = "pulley"))]
pub mod disas;
#[cfg(any(feature = "runtime", feature = "cranelift"))]
pub mod encode;
#[cfg(all(feature = "runtime", feature = "pulley"))]
pub mod interp;
#[cfg(all(feature = "runtime", feature = "pulley"))]
mod profile_disabled;
#[cfg(all(feature = "runtime", feature = "pulley"))]
use profile_disabled as profile;

pub mod regs;
pub use regs::*;

pub mod imms;
pub use imms::*;

pub mod op;
pub use op::*;

pub mod opcode;
pub use opcode::*;

#[cfg(all(feature = "runtime", feature = "pulley"))]
pub(crate) unsafe fn unreachable_unchecked() -> ! {
    #[cfg(debug_assertions)]
    unreachable!();

    #[cfg(not(debug_assertions))]
    unsafe {
        core::hint::unreachable_unchecked()
    }
}

#[allow(unused_imports)]
pub(crate) use crate::{for_each_extended_op, for_each_op};
