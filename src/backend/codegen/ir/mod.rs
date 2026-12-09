//! Representation of Cranelift IR functions.

mod atomic_rmw_op;
mod builder;
pub mod condcodes;
pub mod constant;
mod debug_tags;
pub mod dfg;
pub mod dynamic_type;
pub mod entities;
mod exception_table;
mod extfunc;
mod extname;
pub mod function;
mod globalvalue;
pub mod immediates;
pub mod instructions;
pub mod jumptable;
pub(crate) mod known_symbol;
pub mod layout;
pub(crate) mod libcall;
mod memflags;
mod progpoint;
mod sourceloc;
pub mod stackslot;
mod trapcode;
pub mod types;
mod user_stack_maps;

#[cfg(all())]
use serde_derive::{Deserialize, Serialize};

pub use crate::cranelift_codegen::ir::atomic_rmw_op::AtomicRmwOp;
pub use crate::cranelift_codegen::ir::builder::{
    InsertBuilder, InstBuilder, InstBuilderBase, InstInserterBase, ReplaceBuilder,
};
pub use crate::cranelift_codegen::ir::constant::{ConstantData, ConstantPool};
pub use crate::cranelift_codegen::ir::debug_tags::{DebugTag, DebugTags};
pub use crate::cranelift_codegen::ir::dfg::{DataFlowGraph, ValueDef};
pub use crate::cranelift_codegen::ir::dynamic_type::{DynamicTypeData, dynamic_to_fixed};
pub use crate::cranelift_codegen::ir::entities::{
    Block, Constant, DynamicStackSlot, DynamicType, ExceptionTable, ExceptionTag, FuncRef,
    GlobalValue, Immediate, Inst, JumpTable, SigRef, StackSlot, UserExternalNameRef, Value,
};
pub use crate::cranelift_codegen::ir::exception_table::{ExceptionTableData, ExceptionTableItem};
pub use crate::cranelift_codegen::ir::extfunc::{
    AbiParam, ArgumentExtension, ArgumentPurpose, ExtFuncData, Signature,
};
pub use crate::cranelift_codegen::ir::extname::{ExternalName, UserExternalName, UserFuncName};
pub use crate::cranelift_codegen::ir::function::Function;
pub use crate::cranelift_codegen::ir::globalvalue::GlobalValueData;
pub use crate::cranelift_codegen::ir::instructions::{
    BlockArg, BlockCall, InstructionData, Opcode, ValueList, ValueListPool,
};
pub use crate::cranelift_codegen::ir::jumptable::JumpTableData;
pub use crate::cranelift_codegen::ir::known_symbol::KnownSymbol;
pub use crate::cranelift_codegen::ir::layout::Layout;
pub use crate::cranelift_codegen::ir::libcall::LibCall;
#[cfg(clif_s390x)]
pub use crate::cranelift_codegen::ir::memflags::MachMemFlags;
pub use crate::cranelift_codegen::ir::memflags::{
    AliasRegion, AliasRegionData, AliasRegionSet, Endianness, MemFlags, MemFlagsData,
    MemFlagsSet,
};
pub use crate::cranelift_codegen::ir::progpoint::ProgramPoint;
pub use crate::cranelift_codegen::ir::sourceloc::MaybeRelSourceLoc;
pub use crate::cranelift_codegen::ir::sourceloc::RelSourceLoc;
pub use crate::cranelift_codegen::ir::sourceloc::SourceLoc;
pub use crate::cranelift_codegen::ir::stackslot::{
    DynamicStackSlotData, DynamicStackSlots, StackSlotData, StackSlotKey, StackSlotKind, StackSlots,
};
pub use crate::cranelift_codegen::ir::trapcode::TrapCode;
pub use crate::cranelift_codegen::ir::types::Type;
pub(crate) use crate::cranelift_codegen::ir::user_stack_maps::UserStackMapEntryVec;
pub use crate::cranelift_codegen::ir::user_stack_maps::{UserStackMap, UserStackMapEntry};

use crate::cranelift_codegen::entity::{PrimaryMap, SecondaryMap, entity_impl};

/// Map of jump tables.
pub type JumpTables = PrimaryMap<JumpTable, JumpTableData>;

/// Map of exception tables.
pub type ExceptionTables = PrimaryMap<ExceptionTable, ExceptionTableData>;

/// Source locations for instructions.
pub(crate) type SourceLocs = SecondaryMap<Inst, RelSourceLoc>;

/// Marked with a label value.
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(all(), derive(Serialize, Deserialize))]
pub struct ValueLabel(u32);
entity_impl!(ValueLabel, "VL");

/// A label of a Value.
#[derive(Debug, Clone, PartialEq, Hash)]
#[cfg_attr(all(), derive(Serialize, Deserialize))]
pub struct ValueLabelStart {
    /// Source location when it is in effect
    pub from: RelSourceLoc,

    /// The label index.
    pub label: ValueLabel,
}

/// Value label assignments: label starts or value aliases.
#[derive(Debug, Clone, PartialEq, Hash)]
#[cfg_attr(all(), derive(Serialize, Deserialize))]
pub enum ValueLabelAssignments {
    /// Original value labels assigned at transform.
    Starts(alloc::vec::Vec<ValueLabelStart>),

    /// A value alias to original value.
    Alias {
        /// Source location when it is in effect
        from: RelSourceLoc,

        /// The label index.
        value: Value,
    },
}
