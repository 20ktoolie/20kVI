//! Read-ahead for DirectStorage sources (`read_ahead`): the Windows
//! counterpart of PengVIn's `posix_fadvise(POSIX_FADV_WILLNEED)`
//! (`crates/pengvin-hle/src/modules/dstorage.rs` `ReadAhead`, GPL-3.0).
//!
//! As a worker starts a read, the compressed source of a read further back
//! in the same lane is asked into the system file cache, so its own read
//! later finds it in memory instead of waiting on the disk while the CPU
//! sits idle. Windows has no hint for a file range; a view of the range
//! with `PrefetchVirtualMemory` is the nearest: it issues large reads of
//! the file's pages without copying them anywhere, and the pages stay in
//! the cache (standby) after the view is gone, where the worker's cached
//! `ReadFile` finds them.
//!
//! The prefetch runs on one low-priority thread with a short queue; a full
//! queue drops the hint, so a worker never waits on it.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, OnceLock};

/// The most read ahead at once, for one read.
pub(crate) const MAX: u64 = 8 << 20;
/// Smaller sources are not worth a view.
const MIN: u64 = 4096;
/// Hints waiting for the prefetch thread at most.
const QUEUE: usize = 8;

/// The part of a queued read's source worth reading ahead: a compressed
/// file source of a page or more, at most [`MAX`] and within the file.
/// `None` when the file's length is not known: a view must not run past it.
pub(crate) fn range(compressed: bool, offset: u64, size: u64, file_len: Option<u64>) -> Option<(u64, u64)> {
    let file_len = file_len?;
    if !compressed || size < MIN || offset >= file_len {
        return None;
    }
    let len = size.min(MAX).min(file_len - offset);
    (len >= MIN).then_some((offset, len))
}

/// A view for `len` bytes at `offset`: it starts at the allocation
/// granularity below; returns its start, its length and where `offset`
/// is in it.
pub(crate) fn view(offset: u64, len: u64, granularity: u64) -> (u64, usize, usize) {
    let start = offset - offset % granularity;
    let inner = (offset - start) as usize;
    (start, inner + len as usize, inner)
}

/// A read-only mapping of a whole file, kept for the file's lifetime so each
/// hint costs only a view (`dstorage` `File::mapping`).
#[cfg(windows)]
pub(crate) struct Mapping(windows_sys::Win32::Foundation::HANDLE);

// SAFETY: a section handle may be used from any thread.
#[cfg(windows)]
unsafe impl Send for Mapping {}
#[cfg(windows)]
unsafe impl Sync for Mapping {}

#[cfg(windows)]
impl Mapping {
    /// A mapping of `file`, or `None` when Windows refuses one (an empty
    /// file, a handle of one of our virtual drives).
    pub(crate) fn of(file: &std::fs::File) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Memory::{CreateFileMappingW, PAGE_READONLY};
        // SAFETY: a file handle we hold open; the mapping is closed on drop.
        let mapping =
            unsafe { CreateFileMappingW(file.as_raw_handle(), std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null()) };
        (!mapping.is_null()).then_some(Self(mapping))
    }

    /// Asks `len` bytes at `offset` into the system file cache; whether
    /// Windows took the request. The range must lie within the file.
    pub(crate) fn prefetch(&self, offset: u64, len: u64) -> bool {
        use windows_sys::Win32::System::Memory::{
            FILE_MAP_READ, MapViewOfFile, PrefetchVirtualMemory, UnmapViewOfFile, WIN32_MEMORY_RANGE_ENTRY,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        static GRANULARITY: OnceLock<u64> = OnceLock::new();
        let granularity = *GRANULARITY.get_or_init(|| {
            let mut info = windows_sys::Win32::System::SystemInformation::SYSTEM_INFO::default();
            // SAFETY: fills the struct.
            unsafe { windows_sys::Win32::System::SystemInformation::GetSystemInfo(&mut info) };
            u64::from(info.dwAllocationGranularity).max(4096)
        });
        let (start, view_len, inner) = view(offset, len, granularity);
        // SAFETY: a view of our mapping, unmapped here; the view lies within
        // the file (the caller), the range within the view.
        unsafe {
            let at = MapViewOfFile(self.0, FILE_MAP_READ, (start >> 32) as u32, start as u32, view_len);
            if at.Value.is_null() {
                return false;
            }
            let entry = WIN32_MEMORY_RANGE_ENTRY {
                VirtualAddress: at.Value.cast::<u8>().add(inner).cast(),
                NumberOfBytes: len as usize,
            };
            let taken = PrefetchVirtualMemory(GetCurrentProcess(), 1, &entry, 0) != 0;
            UnmapViewOfFile(at);
            taken
        }
    }
}

#[cfg(windows)]
impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: the handle `of` made.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// Elsewhere the read-ahead does nothing.
#[cfg(not(windows))]
pub(crate) fn prefetch(_: &std::fs::File, _: u64, _: u64) -> bool {
    false
}

type Work = Box<dyn FnOnce() + Send>;

/// A short queue of hints: [`Queue::offer`] never waits.
pub(crate) struct Queue {
    items: Mutex<VecDeque<Work>>,
    ready: Condvar,
    capacity: usize,
}

impl Queue {
    pub(crate) fn new(capacity: usize) -> Self {
        Self { items: Mutex::new(VecDeque::with_capacity(capacity)), ready: Condvar::new(), capacity }
    }

    /// Queues `work`; when the queue is full it is dropped at once.
    pub(crate) fn offer(&self, work: Work) -> bool {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        if items.len() >= self.capacity {
            drop(items);
            drop(work);
            return false;
        }
        items.push_back(work);
        self.ready.notify_one();
        true
    }

    /// Waits for a hint and runs it.
    pub(crate) fn run_one(&self) {
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        let work = loop {
            if let Some(w) = items.pop_front() {
                break w;
            }
            items = self.ready.wait(items).unwrap_or_else(|e| e.into_inner());
        };
        drop(items);
        work();
    }
}

/// Hands `work` (a [`prefetch`] and the release of what it holds) to the
/// prefetch thread, started on first use; dropped when the queue is full.
pub(crate) fn offer(work: Work) -> bool {
    static QUEUE_ONCE: OnceLock<&'static Queue> = OnceLock::new();
    let queue = QUEUE_ONCE.get_or_init(|| {
        let queue: &'static Queue = Box::leak(Box::new(Queue::new(QUEUE)));
        let started = std::thread::Builder::new().name("larp-readahead".into()).spawn(move || {
            #[cfg(windows)]
            // SAFETY: the current thread's pseudo handle.
            unsafe {
                use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
                SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
            }
            loop {
                queue.run_one();
            }
        });
        if let Err(error) = started {
            tracing::warn!(%error, "dstorage: the read-ahead thread did not start");
        }
        queue
    });
    queue.offer(work)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_compressed_file_sources_of_a_page_or_more_are_read_ahead() {
        let len = Some(100 << 20);
        assert_eq!(range(true, 4096, 65536, len), Some((4096, 65536)));
        assert_eq!(range(false, 4096, 65536, len), None, "stored data goes straight to its destination");
        assert_eq!(range(true, 4096, 4095, len), None, "under a page");
        assert_eq!(range(true, 0, 64 << 20, len), Some((0, MAX)), "clamped to MAX");
        assert_eq!(range(true, (100 << 20) - 8192, 65536, len), Some(((100 << 20) - 8192, 8192)), "clamped to the file");
        assert_eq!(range(true, 100 << 20, 65536, len), None, "past the end");
        assert_eq!(range(true, 0, 65536, None), None, "length unknown: a view could run past the end");
    }

    #[test]
    fn a_view_starts_on_the_allocation_granularity() {
        assert_eq!(view(0x1_0000, 0x2000, 0x1_0000), (0x1_0000, 0x2000, 0));
        assert_eq!(view(0x1_2345, 0x2000, 0x1_0000), (0x1_0000, 0x4345, 0x2345));
        assert_eq!(view(0x1_0000_0123, 10, 0x1_0000), (0x1_0000_0000, 0x12d, 0x123));
    }

    #[cfg(windows)]
    #[test]
    fn a_range_of_a_real_file_is_prefetched() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("larp-readahead-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("source.bin");
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(&vec![0x5a; 3 << 20]).unwrap();
        drop(f);
        let file = std::fs::File::open(&path).unwrap();
        assert!(Mapping::of(&file).expect("a mapping").prefetch((1 << 20) + 123, 1 << 20));
        drop(file);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn one_mapping_serves_every_prefetch_of_its_file() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("larp-readahead-map-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("source.bin");
        std::fs::File::create(&path).unwrap().write_all(&vec![0xa5; 2 << 20]).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let mapping = Mapping::of(&file).expect("a mapping of a real file");
        assert!(mapping.prefetch(0, 65536));
        assert!(mapping.prefetch((1 << 20) + 4096, (1 << 20) - 4096), "up to the file's end");
        drop(mapping);
        drop(file);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_full_queue_drops_the_work_and_never_blocks() {
        let queue = Queue::new(1);
        let (a, b) = (std::sync::Arc::new(()), std::sync::Arc::new(()));
        let (ka, kb) = (a.clone(), b.clone());
        assert!(queue.offer(Box::new(move || drop(ka))));
        assert!(!queue.offer(Box::new(move || drop(kb))), "full: refused");
        assert_eq!(std::sync::Arc::strong_count(&b), 1, "the refused work was dropped at once");
        queue.run_one();
        assert_eq!(std::sync::Arc::strong_count(&a), 1, "the queued work ran");
    }
}
