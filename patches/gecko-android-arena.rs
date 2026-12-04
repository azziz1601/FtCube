// Android-compatible JIT arena for Gecko.
//
// Upstream Gecko reserves a single RWX mapping and never changes its
// protection. Android 10+ denies RWX mappings to apps targeting API 29+, so
// this replacement:
//
//   1. tries the upstream RWX mapping first (fast path on older devices),
//   2. otherwise maps the arena RW and flips only the pages that were just
//      compiled from RW to RX, and back to RW before they are rewritten.
//
// The flip is page-granular because mprotect works on pages. The JIT compiles
// and executes on the same thread, so a page that is made writable during
// compilation is never executing at that moment.
//
// This file is a drop-in replacement for
// third_party/gecko/crates/gecko/src/jit/arena.rs at the pinned Gecko commit.
// Gecko is GPL-3.0-or-later; see the repository LICENSE.

use std::io;
use std::sync::{Arc, Mutex};

use cranelift_jit::{BranchProtection, JITMemoryKind, JITMemoryProvider};
use cranelift_module::ModuleResult;

#[derive(Clone)]
pub struct DenseArena {
    inner: Arc<Mutex<Inner>>,
}

struct Inner {
    alloc: region::Allocation,
    offset: usize,
    floor: usize,
    /// Byte offset up to which pages are currently RX. Only meaningful when
    /// `rwx` is false; page aligned.
    exec_end: usize,
    /// First byte written since the last finalize.
    dirty_start: usize,
    /// The arena was mapped writable+executable and needs no protection flips.
    rwx: bool,

    #[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
    clean: usize,
}

unsafe impl Send for Inner {}

impl DenseArena {
    pub fn new(reserved: usize) -> io::Result<Self> {
        // Fast path: some Android versions / target SDK levels still permit
        // an RWX mapping, and it avoids two mprotect calls per compiled block.
        #[cfg(not(target_vendor = "apple"))]
        let (alloc, rwx) = match region::alloc(reserved, region::Protection::READ_WRITE_EXECUTE) {
            Ok(alloc) => (alloc, true),
            Err(_) => (
                region::alloc(reserved, region::Protection::READ_WRITE)
                    .map_err(io::Error::other)?,
                false,
            ),
        };

        // Apple hardened runtimes require MAP_JIT plus per-thread write
        // protection; region handles the mapping flags and the code below
        // toggles pthread_jit_write_protect_np.
        #[cfg(target_vendor = "apple")]
        let (alloc, rwx) = (
            region::alloc(reserved, region::Protection::READ_WRITE_EXECUTE)
                .map_err(io::Error::other)?,
            true,
        );

        #[cfg(target_os = "linux")]
        unsafe {
            libc::madvise(
                alloc.as_ptr::<u8>() as *mut libc::c_void,
                alloc.len(),
                libc::MADV_HUGEPAGE,
            );
        }

        let inner = Inner {
            alloc,
            offset: 0,
            floor: 0,
            exec_end: 0,
            dirty_start: 0,
            rwx,

            #[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
            clean: 0,
        };

        Ok(DenseArena {
            inner: Arc::new(Mutex::new(inner)),
        })
    }

    pub fn set_floor(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.floor = inner.offset;
    }

    pub fn reset(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.offset = inner.floor;
        inner.dirty_start = inner.offset;
        // Do not unprotect anything here: reset may be followed immediately by
        // execution. allocate() makes just the pages it writes writable and
        // finalize() protects them again before the code is entered.

        #[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
        {
            inner.clean = inner.floor;
        }
    }
}

impl JITMemoryProvider for DenseArena {
    fn allocate(&mut self, size: usize, align: u64, _kind: JITMemoryKind) -> io::Result<*mut u8> {
        let mut inner = self.inner.lock().unwrap();

        if size == 0 {
            return Ok(unsafe { inner.alloc.as_mut_ptr::<u8>().add(inner.offset) });
        }

        let align = (align as usize).max(1);
        let start = (inner.offset + align - 1) & !(align - 1);
        let end = start
            .checked_add(size)
            .ok_or_else(|| io::Error::new(io::ErrorKind::OutOfMemory, "JIT arena overflow"))?;
        if end > inner.alloc.len() {
            return Err(io::Error::new(
                io::ErrorKind::OutOfMemory,
                "JIT code arena exhausted",
            ));
        }

        if !inner.rwx {
            // Make the pages touched by this allocation writable. Cranelift
            // calls allocate() before writing, on the same thread that later
            // executes the code, so there is no other thread executing these
            // pages while they are briefly writable.
            let page = region::page::size();
            let page_start = start & !(page - 1);
            if page_start < inner.exec_end {
                let base = unsafe { inner.alloc.as_ptr::<u8>() };
                unsafe {
                    region::protect(
                        base.add(page_start),
                        inner.exec_end - page_start,
                        region::Protection::READ_WRITE,
                    )
                    .map_err(io::Error::other)?;
                }
                inner.exec_end = page_start;
            }
        }

        #[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
        apple::set_writable();

        if inner.dirty_start == inner.offset || inner.dirty_start > start {
            inner.dirty_start = start;
        }
        inner.offset = end;
        Ok(unsafe { inner.alloc.as_mut_ptr::<u8>().add(start) })
    }

    unsafe fn free_memory(&mut self) {}

    fn finalize(&mut self, _branch_protection: BranchProtection) -> ModuleResult<()> {
        let mut inner = self.inner.lock().unwrap();

        let dirty_start = inner.dirty_start.min(inner.offset);
        let dirty_end = inner.offset;

        if !inner.rwx {
            if inner.offset > inner.exec_end {
                let page = region::page::size();
                let protect_end = (inner.offset + page - 1) & !(page - 1);
                let base = unsafe { inner.alloc.as_ptr::<u8>() };
                unsafe {
                    region::protect(
                        base.add(inner.exec_end),
                        protect_end - inner.exec_end,
                        region::Protection::READ_EXECUTE,
                    )
                    .unwrap_or_else(|error| panic!("mprotect JIT arena RX failed: {error}"));
                }
                inner.exec_end = protect_end;
            }
        }

        if dirty_end > dirty_start {
            #[cfg(target_arch = "aarch64")]
            unsafe {
                flush_icache(
                    unsafe { inner.alloc.as_ptr::<u8>().add(dirty_start) },
                    dirty_end - dirty_start,
                );
            }
        }

        #[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
        {
            let dirty = unsafe { inner.alloc.as_ptr::<u8>().add(inner.clean) };
            let len = inner.offset.saturating_sub(inner.clean);

            apple::set_executable();
            if len != 0 {
                apple::flush_icache(dirty, len);
            }

            inner.clean = inner.offset;
        }

        inner.dirty_start = inner.offset;
        Ok(())
    }
}

#[cfg(target_arch = "aarch64")]
unsafe fn flush_icache(start: *mut u8, len: usize) {
    use core::arch::asm;

    // 64-byte lines cover the ARM64 Android cores we target; flushing extra
    // lines is harmless.
    const LINE: usize = 64;
    let begin = start as usize;
    let end = begin + len;

    let mut addr = begin & !(LINE - 1);
    while addr < end {
        unsafe { asm!("dc cvau, {}", in(reg) addr) };
        addr += LINE;
    }
    unsafe { asm!("dsb ish") };

    let mut addr = begin & !(LINE - 1);
    while addr < end {
        unsafe { asm!("ic ivau, {}", in(reg) addr) };
        addr += LINE;
    }
    unsafe { asm!("dsb ish", "isb") };
}

#[cfg(all(target_vendor = "apple", target_arch = "aarch64"))]
mod apple {
    use core::ffi::c_void;

    unsafe extern "C" {
        fn sys_icache_invalidate(start: *const c_void, len: usize);
    }

    #[inline]
    pub fn set_writable() {
        unsafe { libc::pthread_jit_write_protect_np(0) };
    }

    #[inline]
    pub fn set_executable() {
        unsafe { libc::pthread_jit_write_protect_np(1) };
    }

    #[inline]
    pub fn flush_icache(start: *const u8, len: usize) {
        if len != 0 {
            unsafe { sys_icache_invalidate(start as *const c_void, len) };
        }
    }
}
