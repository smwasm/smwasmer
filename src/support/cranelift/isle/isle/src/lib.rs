#![doc = include_str!("../README.md")]
#![deny(missing_docs)]

macro_rules! declare_id {
    ($(#[$attr:meta])* $name:ident, indexed) => {
        declare_id!($(#[$attr])* $name);
        impl $name {
            /// Get the index of this id.
            pub fn index(self) -> usize {
                self.0
            }
        }
    };
    (
        $(#[$attr:meta])*
            $name:ident
    ) => {
        $(#[$attr])*
            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub usize);
    };
}

pub mod ast;
pub mod codegen;
pub mod compile;
pub mod disjointsets;
pub mod error;
pub mod files;
pub mod lexer;
mod log;
pub mod overlap;
pub mod parser;
pub mod recursion;
pub mod sema;
pub mod serialize;
pub mod stablemapset;
pub mod trie_again;

#[allow(unused_imports)]
pub(crate) use crate::log;
