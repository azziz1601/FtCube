use std::fmt;

pub const MEM1_SIZE: usize = 24 * 1024 * 1024;
pub const ARAM_SIZE: usize = 16 * 1024 * 1024;

/// Cached address window used by GameCube software.
pub const MEM1_CACHED_BASE: u32 = 0x8000_0000;
/// Direct physical address window for MEM1.
pub const MEM1_PHYSICAL_BASE: u32 = 0x0000_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryError {
    Unmapped(u32),
    OutOfBounds { address: u32, len: usize },
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unmapped(address) => write!(f, "unmapped memory access at 0x{address:08X}"),
            Self::OutOfBounds { address, len } => {
                write!(f, "out-of-bounds memory access at 0x{address:08X} (len {len})")
            }
        }
    }
}

impl std::error::Error for MemoryError {}

pub struct Memory {
    mem1: Box<[u8]>,
    aram: Box<[u8]>,
}

impl Default for Memory {
    fn default() -> Self {
        Self::new()
    }
}

impl Memory {
    pub fn new() -> Self {
        Self::with_sizes(MEM1_SIZE, ARAM_SIZE)
    }

    pub fn with_sizes(mem1_size: usize, aram_size: usize) -> Self {
        Self {
            mem1: vec![0u8; mem1_size].into_boxed_slice(),
            aram: vec![0u8; aram_size].into_boxed_slice(),
        }
    }

    pub fn mem1(&self) -> &[u8] {
        &self.mem1
    }

    pub fn mem1_mut(&mut self) -> &mut [u8] {
        &mut self.mem1
    }

    pub fn aram(&self) -> &[u8] {
        &self.aram
    }

    pub fn aram_mut(&mut self) -> &mut [u8] {
        &mut self.aram
    }

    pub fn translate(addr: u32) -> Option<usize> {
        let mem1_cached_end = MEM1_CACHED_BASE + MEM1_SIZE as u32;
        let mem1_physical_end = MEM1_PHYSICAL_BASE + MEM1_SIZE as u32;

        if (MEM1_CACHED_BASE..mem1_cached_end).contains(&addr) {
            Some((addr - MEM1_CACHED_BASE) as usize)
        } else if (MEM1_PHYSICAL_BASE..mem1_physical_end).contains(&addr) {
            Some((addr - MEM1_PHYSICAL_BASE) as usize)
        } else {
            None
        }
    }

    fn range(&self, addr: u32, len: usize) -> Result<std::ops::Range<usize>, MemoryError> {
        let offset = Self::translate(addr).ok_or(MemoryError::Unmapped(addr))?;
        let end = offset
            .checked_add(len)
            .ok_or(MemoryError::OutOfBounds { address: addr, len })?;
        if end > self.mem1.len() {
            return Err(MemoryError::OutOfBounds { address: addr, len });
        }
        Ok(offset..end)
    }

    pub fn read_u8(&self, addr: u32) -> Result<u8, MemoryError> {
        let offset = Self::translate(addr).ok_or(MemoryError::Unmapped(addr))?;
        self.mem1
            .get(offset)
            .copied()
            .ok_or(MemoryError::OutOfBounds { address: addr, len: 1 })
    }

    pub fn read_u16(&self, addr: u32) -> Result<u16, MemoryError> {
        let range = self.range(addr, 2)?;
        let bytes = &self.mem1[range];
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    pub fn read_u32(&self, addr: u32) -> Result<u32, MemoryError> {
        let range = self.range(addr, 4)?;
        let bytes = &self.mem1[range];
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn write_u8(&mut self, addr: u32, value: u8) -> Result<(), MemoryError> {
        let offset = Self::translate(addr).ok_or(MemoryError::Unmapped(addr))?;
        if offset >= self.mem1.len() {
            return Err(MemoryError::OutOfBounds { address: addr, len: 1 });
        }
        self.mem1[offset] = value;
        Ok(())
    }

    pub fn write_u16(&mut self, addr: u32, value: u16) -> Result<(), MemoryError> {
        let range = self.range(addr, 2)?;
        self.mem1[range].copy_from_slice(&value.to_be_bytes());
        Ok(())
    }

    pub fn write_u32(&mut self, addr: u32, value: u32) -> Result<(), MemoryError> {
        let range = self.range(addr, 4)?;
        self.mem1[range].copy_from_slice(&value.to_be_bytes());
        Ok(())
    }

    pub fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Result<(), MemoryError> {
        let range = self.range(addr, bytes.len())?;
        self.mem1[range].copy_from_slice(bytes);
        Ok(())
    }

    pub fn read_bytes(&self, addr: u32, len: usize) -> Result<&[u8], MemoryError> {
        let range = self.mem1_range(addr, len)?;
        Ok(&self.mem1[range])
    }

    fn mem1_range(&self, addr: u32, len: usize) -> Result<std::ops::Range<usize>, MemoryError> {
        self.range(addr, len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_is_big_endian() {
        let mut memory = Memory::with_sizes(0x1000, 0x1000);
        memory
            .write_u32(MEM1_CACHED_BASE, 0x1234_5678)
            .expect("write should work");
        assert_eq!(
            &memory.mem1()[..4],
            &[0x12, 0x34, 0x56, 0x78],
            "PowerPC is big-endian"
        );
        assert_eq!(
            memory.read_u32(MEM1_CACHED_BASE).expect("read should work"),
            0x1234_5678
        );
    }

    #[test]
    fn cached_and_physical_windows_alias_mem1() {
        let mut memory = Memory::with_sizes(0x1000, 0x1000);
        memory
            .write_u32(MEM1_CACHED_BASE + 0x20, 0xDEAD_BEEF)
            .expect("write should work");
        assert_eq!(
            memory
                .read_u32(MEM1_PHYSICAL_BASE + 0x20)
                .expect("read should work"),
            0xDEAD_BEEF
        );
    }

    #[test]
    fn rejects_unmapped_addresses() {
        let memory = Memory::with_sizes(0x1000, 0x1000);
        assert!(matches!(
            memory.read_u32(0x2000_0000),
            Err(MemoryError::Unmapped(0x2000_0000))
        ));
    }

    #[test]
    fn writes_and_reads_bytes() {
        let mut memory = Memory::with_sizes(0x1000, 0x1000);
        memory
            .write_bytes(MEM1_CACHED_BASE, b"FtCube")
            .expect("write should work");
        assert_eq!(
            memory
                .read_bytes(MEM1_CACHED_BASE, 6)
                .expect("read should work"),
            b"FtCube"
        );
    }
}
