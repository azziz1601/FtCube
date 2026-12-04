pub use ftcube_cpu::{Cpu, CpuError, Registers, Step};
pub use ftcube_disc::{DiscError, DiscHeader};
pub use ftcube_mem::{Memory, MemoryError, ARAM_SIZE, MEM1_SIZE};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn version_string() -> String {
    format!(
        "FtCube core {} (Rust, {})",
        VERSION,
        std::env::consts::ARCH
    )
}

pub struct Emulator {
    pub cpu: Cpu,
    pub memory: Memory,
}

impl Default for Emulator {
    fn default() -> Self {
        Self::new()
    }
}

impl Emulator {
    pub fn new() -> Self {
        Self {
            cpu: Cpu::new(),
            memory: Memory::new(),
        }
    }

    pub fn reset(&mut self) {
        self.cpu.reset(0x8000_0000);
        self.memory.mem1_mut().fill(0);
        self.memory.aram_mut().fill(0);
    }

    pub fn step(&mut self) -> Result<Step, CpuError> {
        self.cpu.step(&mut self.memory)
    }
}

/// Small deterministic smoke test used by the Android shell and CI.
pub fn run_self_test() -> Result<String, String> {
    let mut memory = Memory::with_sizes(0x1000, 0x1000);
    let program = [
        0x3860_002A, // addi r3, r0, 42
        0x3880_0000, // addi r4, r0, 0
        0x7C64_1A14, // add r3, r4, r3
    ];

    for (index, instruction) in program.iter().enumerate() {
        memory
            .write_u32(0x8000_0000 + (index as u32 * 4), *instruction)
            .map_err(|error| error.to_string())?;
    }

    let mut cpu = Cpu::new();
    for _ in 0..program.len() {
        cpu.step(&mut memory).map_err(|error| error.to_string())?;
    }

    if cpu.regs.gpr[3] != 42 {
        return Err(format!(
            "CPU self-test expected r3=42, got {}",
            cpu.regs.gpr[3]
        ));
    }

    memory
        .write_u32(0x8000_0020, 0xDEAD_BEEF)
        .map_err(|error| error.to_string())?;
    if memory
        .read_u8(0x8000_0020)
        .map_err(|error| error.to_string())?
        != 0xDE
    {
        return Err("MEM1 endian self-test failed".to_string());
    }

    let mut header = [0u8; ftcube_disc::HEADER_LEN];
    header[..6].copy_from_slice(b"GFTE01");
    header[0x20..0x29].copy_from_slice(b"FtCube OK");
    let disc = DiscHeader::parse(&header).map_err(|error| error.to_string())?;
    if disc.id_string() != "GFTE01" {
        return Err(format!("disc parser self-test returned {}", disc.id_string()));
    }

    Ok(format!(
        "Self-test OK\n\nCPU:    addi/add result 42\nMemory: MEM1 big-endian OK\nDisc:   {} \"{}\"\nCore:   {}",
        disc.id_string(),
        disc.title,
        version_string()
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn self_test_passes() {
        let report = super::run_self_test().expect("self-test should pass");
        assert!(report.contains("Self-test OK"));
        assert!(report.contains("result 42"));
    }
}
