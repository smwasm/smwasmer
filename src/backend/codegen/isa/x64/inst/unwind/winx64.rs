//! Unwind information for Windows x64 ABI.

use crate::cranelift_codegen::machinst::{Reg, RegClass};

pub(crate) struct RegisterMapper;

impl crate::cranelift_codegen::isa::unwind::winx64::RegisterMapper<Reg> for RegisterMapper {
    fn map(reg: Reg) -> crate::cranelift_codegen::isa::unwind::winx64::MappedRegister {
        use crate::cranelift_codegen::isa::unwind::winx64::MappedRegister;
        match reg.class() {
            RegClass::Int => MappedRegister::Int(reg.to_real_reg().unwrap().hw_enc()),
            RegClass::Float => MappedRegister::Xmm(reg.to_real_reg().unwrap().hw_enc()),
            RegClass::Vector => unreachable!(),
        }
    }
}
