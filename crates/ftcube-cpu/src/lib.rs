use std::fmt;

use ftcube_mem::{Memory, MemoryError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Continue,
    Branch,
    Syscall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CpuError {
    Memory(MemoryError),
    Unsupported { pc: u32, instruction: u32 },
}

impl fmt::Display for CpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Memory(error) => write!(f, "{error}"),
            Self::Unsupported { pc, instruction } => {
                write!(f, "unsupported instruction 0x{instruction:08X} at 0x{pc:08X}")
            }
        }
    }
}

impl std::error::Error for CpuError {}

impl From<MemoryError> for CpuError {
    fn from(error: MemoryError) -> Self {
        Self::Memory(error)
    }
}

#[derive(Clone, Debug)]
pub struct Registers {
    pub gpr: [u32; 32],
    pub fpr: [f64; 32],
    pub pc: u32,
    pub lr: u32,
    pub ctr: u32,
    pub cr: u32,
    pub xer: u32,
    pub fpscr: u32,
}

impl Default for Registers {
    fn default() -> Self {
        Self {
            gpr: [0; 32],
            fpr: [0.0; 32],
            pc: 0x8000_0000,
            lr: 0,
            ctr: 0,
            cr: 0,
            xer: 0,
            fpscr: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Cpu {
    pub regs: Registers,
}

impl Cpu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_pc(pc: u32) -> Self {
        let mut cpu = Self::default();
        cpu.regs.pc = pc;
        cpu
    }

    pub fn reset(&mut self, pc: u32) {
        self.regs = Registers::default();
        self.regs.pc = pc;
    }

    pub fn step(&mut self, memory: &mut Memory) -> Result<Step, CpuError> {
        let pc = self.regs.pc & !3;
        let instruction = memory.read_u32(pc)?;
        self.regs.pc = pc.wrapping_add(4);
        self.execute(pc, instruction, memory)
    }

    fn execute(
        &mut self,
        pc: u32,
        instruction: u32,
        memory: &mut Memory,
    ) -> Result<Step, CpuError> {
        let opcode = instruction >> 26;
        match opcode {
            0x07 => {
                let rd = rd(instruction);
                self.regs.gpr[rd] = self.regs.gpr[ra(instruction)]
                    .wrapping_mul(sign_extend(instruction & 0xFFFF, 16));
                Ok(Step::Continue)
            }
            0x08 => {
                let rd = rd(instruction);
                let value = !self.regs.gpr[ra(instruction)]
                    .wrapping_add(sign_extend(instruction & 0xFFFF, 16));
                self.regs.gpr[rd] = value;
                Ok(Step::Continue)
            }
            0x0A => self.compare_immediate(pc, instruction, false),
            0x0B => self.compare_immediate(pc, instruction, true),
            0x0E => {
                let rd = rd(instruction);
                let base = base_register(&self.regs, ra(instruction));
                self.regs.gpr[rd] = base.wrapping_add(sign_extend(instruction & 0xFFFF, 16));
                Ok(Step::Continue)
            }
            0x0F => {
                let rd = rd(instruction);
                let base = base_register(&self.regs, ra(instruction));
                let immediate = sign_extend(instruction & 0xFFFF, 16) << 16;
                self.regs.gpr[rd] = base.wrapping_add(immediate);
                Ok(Step::Continue)
            }
            0x10 => self.conditional_branch(pc, instruction),
            0x11 => Ok(Step::Syscall),
            0x12 => self.branch(pc, instruction),
            0x13 => self.branch_to_register(pc, instruction),
            0x18 => {
                let rd = rd(instruction);
                self.regs.gpr[rd] = self.regs.gpr[ra(instruction)] | (instruction & 0xFFFF);
                Ok(Step::Continue)
            }
            0x19 => {
                let rd = rd(instruction);
                let immediate = (instruction & 0xFFFF) << 16;
                self.regs.gpr[rd] = self.regs.gpr[ra(instruction)] | immediate;
                Ok(Step::Continue)
            }
            0x1A => {
                let rd = rd(instruction);
                self.regs.gpr[rd] = self.regs.gpr[ra(instruction)] ^ (instruction & 0xFFFF);
                Ok(Step::Continue)
            }
            0x1B => {
                let rd = rd(instruction);
                let immediate = (instruction & 0xFFFF) << 16;
                self.regs.gpr[rd] = self.regs.gpr[ra(instruction)] ^ immediate;
                Ok(Step::Continue)
            }
            0x1C => {
                let rd = rd(instruction);
                let result = self.regs.gpr[ra(instruction)] & (instruction & 0xFFFF);
                self.regs.gpr[rd] = result;
                self.set_cr0(result as i32);
                Ok(Step::Continue)
            }
            0x1D => {
                let rd = rd(instruction);
                let immediate = (instruction & 0xFFFF) << 16;
                let result = self.regs.gpr[ra(instruction)] & immediate;
                self.regs.gpr[rd] = result;
                self.set_cr0(result as i32);
                Ok(Step::Continue)
            }
            0x1F => self.extended(pc, instruction, memory),
            0x20 => self.load_word(pc, instruction, memory, false),
            0x21 => self.load_word(pc, instruction, memory, true),
            0x24 => self.store_word(pc, instruction, memory, false),
            0x25 => self.store_word(pc, instruction, memory, true),
            _ => Err(CpuError::Unsupported { pc, instruction }),
        }
    }

    fn compare_immediate(
        &mut self,
        pc: u32,
        instruction: u32,
        signed: bool,
    ) -> Result<Step, CpuError> {
        let field = ((instruction >> 23) & 0x7) as u32;
        let left = self.regs.gpr[ra(instruction)];
        let right = sign_extend(instruction & 0xFFFF, 16);
        let order = if signed {
            (left as i32).cmp(&(right as i32))
        } else {
            left.cmp(&right)
        };
        self.set_cr_field(field, order);
        let _ = pc;
        Ok(Step::Continue)
    }

    fn branch(&mut self, pc: u32, instruction: u32) -> Result<Step, CpuError> {
        let displacement = sign_extend(instruction & 0x03FF_FFFC, 26);
        let absolute = instruction & 0x2 != 0;
        let link = instruction & 0x1 != 0;

        if link {
            self.regs.lr = pc.wrapping_add(4);
        }

        let target = if absolute {
            displacement
        } else {
            pc.wrapping_add(displacement)
        };
        self.regs.pc = target & !3;
        Ok(Step::Branch)
    }

    fn conditional_branch(&mut self, pc: u32, instruction: u32) -> Result<Step, CpuError> {
        let bo = (instruction >> 21) & 0x1F;
        let bi = (instruction >> 16) & 0x1F;
        let condition = (self.regs.cr >> (31 - bi)) & 1 != 0;
        let take_branch = match bo {
            20 => true,
            12 => condition,
            4 => !condition,
            _ => {
                return Err(CpuError::Unsupported {
                    pc,
                    instruction,
                })
            }
        };

        if !take_branch {
            return Ok(Step::Continue);
        }

        let displacement = sign_extend(instruction & 0x0000_FFFC, 16);
        let absolute = instruction & 0x2 != 0;
        let link = instruction & 0x1 != 0;
        if link {
            self.regs.lr = pc.wrapping_add(4);
        }
        let target = if absolute {
            displacement
        } else {
            pc.wrapping_add(displacement)
        };
        self.regs.pc = target & !3;
        Ok(Step::Branch)
    }

    fn branch_to_register(&mut self, pc: u32, instruction: u32) -> Result<Step, CpuError> {
        let xo = (instruction >> 1) & 0x3FF;
        let link = instruction & 1 != 0;
        let target = match xo {
            16 => self.regs.lr,
            528 => self.regs.ctr,
            _ => {
                return Err(CpuError::Unsupported {
                    pc,
                    instruction,
                })
            }
        };

        if link {
            self.regs.lr = pc.wrapping_add(4);
        }
        self.regs.pc = target & !3;
        Ok(Step::Branch)
    }

    fn load_word(
        &mut self,
        pc: u32,
        instruction: u32,
        memory: &mut Memory,
        update: bool,
    ) -> Result<Step, CpuError> {
        let rd = rd(instruction);
        let ra = ra(instruction);
        let base = base_register(&self.regs, ra);
        let address = base.wrapping_add(sign_extend(instruction & 0xFFFF, 16));
        let value = memory.read_u32(address)?;
        self.regs.gpr[rd] = value;
        if update {
            if ra == 0 {
                return Err(CpuError::Unsupported { pc, instruction });
            }
            self.regs.gpr[ra] = address;
        }
        Ok(Step::Continue)
    }

    fn store_word(
        &mut self,
        pc: u32,
        instruction: u32,
        memory: &mut Memory,
        update: bool,
    ) -> Result<Step, CpuError> {
        let rs = rd(instruction);
        let ra = ra(instruction);
        let base = base_register(&self.regs, ra);
        let address = base.wrapping_add(sign_extend(instruction & 0xFFFF, 16));
        memory.write_u32(address, self.regs.gpr[rs])?;
        if update {
            if ra == 0 {
                return Err(CpuError::Unsupported { pc, instruction });
            }
            self.regs.gpr[ra] = address;
        }
        Ok(Step::Continue)
    }

    fn extended(
        &mut self,
        pc: u32,
        instruction: u32,
        _memory: &mut Memory,
    ) -> Result<Step, CpuError> {
        let xo = (instruction >> 1) & 0x3FF;
        let record = instruction & 1 != 0;
        let rd = rd(instruction);
        let ra = ra(instruction);
        let rb = rb(instruction);

        match xo {
            0 => {
                self.set_cr_field(
                    ((instruction >> 23) & 0x7) as u32,
                    (self.regs.gpr[ra] as i32).cmp(&(self.regs.gpr[rb] as i32)),
                );
                Ok(Step::Continue)
            }
            28 => {
                let result = self.regs.gpr[ra] & self.regs.gpr[rb];
                self.regs.gpr[rd] = result;
                if record {
                    self.set_cr0(result as i32);
                }
                Ok(Step::Continue)
            }
            32 => {
                self.set_cr_field(
                    ((instruction >> 23) & 0x7) as u32,
                    self.regs.gpr[ra].cmp(&self.regs.gpr[rb]),
                );
                Ok(Step::Continue)
            }
            40 => {
                let result = self.regs.gpr[rb].wrapping_sub(self.regs.gpr[ra]);
                self.regs.gpr[rd] = result;
                if record {
                    self.set_cr0(result as i32);
                }
                Ok(Step::Continue)
            }
            124 => {
                let result = !(self.regs.gpr[ra] | self.regs.gpr[rb]);
                self.regs.gpr[rd] = result;
                if record {
                    self.set_cr0(result as i32);
                }
                Ok(Step::Continue)
            }
            266 => {
                let result = self.regs.gpr[ra].wrapping_add(self.regs.gpr[rb]);
                self.regs.gpr[rd] = result;
                if record {
                    self.set_cr0(result as i32);
                }
                Ok(Step::Continue)
            }
            316 => {
                let result = self.regs.gpr[ra] ^ self.regs.gpr[rb];
                self.regs.gpr[rd] = result;
                if record {
                    self.set_cr0(result as i32);
                }
                Ok(Step::Continue)
            }
            339 => {
                let spr = ((instruction >> 16) & 0x1F) | ((instruction >> 6) & 0x3E0);
                let value = match spr {
                    1 => self.regs.xer,
                    8 => self.regs.lr,
                    9 => self.regs.ctr,
                    _ => {
                        return Err(CpuError::Unsupported {
                            pc,
                            instruction,
                        })
                    }
                };
                self.regs.gpr[rd] = value;
                Ok(Step::Continue)
            }
            444 => {
                let result = self.regs.gpr[ra] | self.regs.gpr[rb];
                self.regs.gpr[rd] = result;
                if record {
                    self.set_cr0(result as i32);
                }
                Ok(Step::Continue)
            }
            467 => {
                let spr = ((instruction >> 16) & 0x1F) | ((instruction >> 6) & 0x3E0);
                match spr {
                    1 => self.regs.xer = self.regs.gpr[rd],
                    8 => self.regs.lr = self.regs.gpr[rd],
                    9 => self.regs.ctr = self.regs.gpr[rd],
                    _ => {
                        return Err(CpuError::Unsupported {
                            pc,
                            instruction,
                        })
                    }
                }
                Ok(Step::Continue)
            }
            24 => {
                let shift = self.regs.gpr[rb] & 0x3F;
                let result = if shift >= 32 {
                    0
                } else {
                    self.regs.gpr[ra] << shift
                };
                self.regs.gpr[rd] = result;
                if record {
                    self.set_cr0(result as i32);
                }
                Ok(Step::Continue)
            }
            536 => {
                let shift = self.regs.gpr[rb] & 0x3F;
                let result = if shift >= 32 {
                    0
                } else {
                    self.regs.gpr[ra] >> shift
                };
                self.regs.gpr[rd] = result;
                if record {
                    self.set_cr0(result as i32);
                }
                Ok(Step::Continue)
            }
            824 => {
                let shift = (instruction >> 11) & 0x1F;
                let result = (self.regs.gpr[ra] as i32) >> shift;
                self.regs.gpr[rd] = result as u32;
                if record {
                    self.set_cr0(result);
                }
                Ok(Step::Continue)
            }
            _ => Err(CpuError::Unsupported { pc, instruction }),
        }
    }

    fn set_cr0(&mut self, value: i32) {
        self.set_cr_field(0, value.cmp(&0));
    }

    fn set_cr_field(&mut self, field: u32, order: std::cmp::Ordering) {
        let bits = match order {
            std::cmp::Ordering::Less => 0b1000,
            std::cmp::Ordering::Greater => 0b0100,
            std::cmp::Ordering::Equal => 0b0010,
        };
        let shift = (7 - (field & 0x7)) * 4;
        let mask = 0xF_u32 << shift;
        self.regs.cr = (self.regs.cr & !mask) | ((bits as u32) << shift);
    }
}

fn rd(instruction: u32) -> usize {
    ((instruction >> 21) & 0x1F) as usize
}

fn ra(instruction: u32) -> usize {
    ((instruction >> 16) & 0x1F) as usize
}

fn rb(instruction: u32) -> usize {
    ((instruction >> 11) & 0x1F) as usize
}

fn base_register(regs: &Registers, register: usize) -> u32 {
    if register == 0 {
        0
    } else {
        regs.gpr[register]
    }
}

fn sign_extend(value: u32, bits: u32) -> u32 {
    let shift = 32 - bits;
    (((value << shift) as i32) >> shift) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use ftcube_mem::MEM1_CACHED_BASE;

    #[test]
    fn executes_addi_and_add() {
        let mut memory = Memory::with_sizes(0x1000, 0x1000);
        let program = [
            0x3860_002A, // addi r3, r0, 42
            0x3880_0000, // addi r4, r0, 0
            0x7C64_1A14, // add r3, r4, r3
        ];
        for (index, instruction) in program.iter().enumerate() {
            memory
                .write_u32(
                    MEM1_CACHED_BASE + (index as u32 * 4),
                    *instruction,
                )
                .expect("program write should succeed");
        }

        let mut cpu = Cpu::new();
        for _ in 0..program.len() {
            cpu.step(&mut memory).expect("instruction should execute");
        }
        assert_eq!(cpu.regs.gpr[3], 42);
    }

    #[test]
    fn executes_load_and_store() {
        let mut memory = Memory::with_sizes(0x1000, 0x1000);
        let program = [
            0x3C60_8000, // addis r3, r0, 0x8000
            0x3863_0020, // addi r3, r3, 0x20
            0x3880_1234, // addi r4, r0, 0x1234
            0x9083_0000, // stw r4, 0(r3)
            0x80A3_0000, // lwz r5, 0(r3)
        ];
        for (index, instruction) in program.iter().enumerate() {
            memory
                .write_u32(
                    MEM1_CACHED_BASE + (index as u32 * 4),
                    *instruction,
                )
                .expect("program write should succeed");
        }

        let mut cpu = Cpu::new();
        for _ in 0..program.len() {
            cpu.step(&mut memory).expect("instruction should execute");
        }
        assert_eq!(cpu.regs.gpr[5], 0x1234);
        assert_eq!(
            memory
                .read_u32(MEM1_CACHED_BASE + 0x20)
                .expect("stored value should be readable"),
            0x1234
        );
    }

    #[test]
    fn executes_branch() {
        let mut memory = Memory::with_sizes(0x1000, 0x1000);
        let program = [
            0x4800_0008, // b +8
            0x3860_0001, // skipped: addi r3, r0, 1
            0x3860_002A, // addi r3, r0, 42
        ];
        for (index, instruction) in program.iter().enumerate() {
            memory
                .write_u32(
                    MEM1_CACHED_BASE + (index as u32 * 4),
                    *instruction,
                )
                .expect("program write should succeed");
        }

        let mut cpu = Cpu::new();
        cpu.step(&mut memory).expect("branch should execute");
        assert_eq!(cpu.regs.pc, MEM1_CACHED_BASE + 8);
        cpu.step(&mut memory).expect("addi should execute");
        assert_eq!(cpu.regs.gpr[3], 42);
    }

    #[test]
    fn rejects_unknown_instructions() {
        let mut memory = Memory::with_sizes(0x1000, 0x1000);
        memory
            .write_u32(MEM1_CACHED_BASE, 0xFFFF_FFFF)
            .expect("program write should succeed");
        let mut cpu = Cpu::new();
        assert!(matches!(
            cpu.step(&mut memory),
            Err(CpuError::Unsupported { .. })
        ));
    }
}
