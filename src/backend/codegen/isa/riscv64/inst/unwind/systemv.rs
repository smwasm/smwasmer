//! Unwind information for System V ABI (Riscv64).

use crate::cranelift_codegen::isa::riscv64::inst::regs;
use crate::cranelift_codegen::isa::unwind::systemv::RegisterMappingError;
use crate::cranelift_codegen::machinst::Reg;
use gimli::{Encoding, Format, Register, write::CommonInformationEntry};
use regalloc2::RegClass;

/// Creates a new riscv64 common information entry (CIE).
pub fn create_cie() -> CommonInformationEntry {
    use gimli::write::CallFrameInstruction;

    let mut entry = CommonInformationEntry::new(
        Encoding {
            address_size: 8,
            format: Format::Dwarf32,
            version: 1,
        },
        2,  // Code alignment factor
        -8, // Data alignment factor
        Register(regs::link_reg().to_real_reg().unwrap().hw_enc() as u16),
    );

    // Every frame will start with the call frame address (CFA) at SP
    let sp = Register(regs::stack_reg().to_real_reg().unwrap().hw_enc().into());
    entry.add_instruction(CallFrameInstruction::Cfa(sp, 0));

    entry
}

/// Map Cranelift registers to their corresponding Gimli registers.
pub fn map_reg(reg: Reg) -> Result<Register, RegisterMappingError> {
    let reg_offset = match reg.class() {
        RegClass::Int => 0,
        RegClass::Float => 32,
        RegClass::Vector => 64,
    };

    let reg = reg.to_real_reg().unwrap().hw_enc() as u16;
    Ok(Register(reg_offset + reg))
}

pub(crate) struct RegisterMapper;

impl crate::cranelift_codegen::isa::unwind::systemv::RegisterMapper<Reg> for RegisterMapper {
    fn map(&self, reg: Reg) -> Result<u16, RegisterMappingError> {
        Ok(map_reg(reg)?.0)
    }
    fn fp(&self) -> Option<u16> {
        Some(regs::fp_reg().to_real_reg().unwrap().hw_enc() as u16)
    }
    fn lr(&self) -> Option<u16> {
        Some(regs::link_reg().to_real_reg().unwrap().hw_enc() as u16)
    }
    fn lr_offset(&self) -> Option<u32> {
        Some(8)
    }
}

