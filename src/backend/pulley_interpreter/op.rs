//! Operand types used by Pulley instruction encoders.

use crate::pulley_interpreter::imms::*;
use crate::pulley_interpreter::regs::*;

macro_rules! define_op_structs {
    (
        $(
            $( #[$attr:meta] )*
            $snake_name:ident = $name:ident $( { $( $field:ident : $field_ty:ty ),* } )? ;
        )*
    ) => {
        $(
            $( #[$attr] )*
            #[allow(dead_code, reason = "only some op types are needed for instruction widths")]
            pub struct $name { $(
                $(
                    #[doc = concat!("The ", stringify!($field), " operand.")]
                    pub $field: $field_ty,
                )*
            )? }
        )*
    };
}

#[cfg(all(feature = "runtime", feature = "pulley", pulley_disable_interp_simd))]
macro_rules! define_extended_op_aliases {
    (
        $(
            $( #[$attr:meta] )*
            $snake_name:ident = $name:ident $( { $( $field:ident : $field_ty:ty ),* } )? ;
        )*
    ) => {
        $(
            #[doc(hidden)]
            #[allow(dead_code, reason = "only SIMD instructions use these aliases")]
            #[expect(non_camel_case_types, reason = "matches the interpreter method name")]
            pub type $snake_name = $name;
        )*
    };
}

for_each_op!(define_op_structs);
for_each_extended_op!(define_op_structs);
#[cfg(all(feature = "runtime", feature = "pulley", pulley_disable_interp_simd))]
for_each_extended_op!(define_extended_op_aliases);
