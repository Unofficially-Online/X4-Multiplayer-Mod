//! The shared records and bounds of the stack sampler.
use x4::{CText, Cell};

/// Maximum number of mapped modules retained at arming.
pub const MODULES: usize = 512;
/// Maximum number of frames per sample.
pub const DEPTH: usize = 48;
/// Linear probing slots per table.
pub const BUCKETS: usize = 4096;
/// Largest entries retained from each table for the UI.
pub const TOP: usize = 64;
/// Number of named functions in the reference build.
pub const MARKS: usize = 48;
/// A call site or non-leaf gate frame uses the high bit.
pub const SITE: u32 = 1 << 31;
/// The sentinel for a PC outside the mapped modules.
pub const UNKNOWN: u32 = u32::MAX;
/// Maximum number of samples stored for one pass.
pub const SAMPLES: usize = 8192;
/// Single-producer ring capacity.
pub const RING: usize = 128;
/// Maximum stack depth stored with the most frequent key.
pub const FRAMES: usize = 24;
/// Depth displayed for the other two keys.
pub const MORE: usize = 12;
/// The special module code for an address outside the mapped images.
pub const NO_MODULE: u32 = u16::MAX as u32;
/// The special module code for a reference build offset.
pub const GAME: u32 = NO_MODULE - 1;

/// Basic thread information returned when a pass changes thread.
#[repr(C)]
#[derive(Default)]
pub struct ThreadInfo {
    /// Thread termination status.
    pub exit_status: i32,
    /// Thread environment block.
    pub teb: usize,
    /// Process identifier.
    pub process: usize,
    /// Thread identifier.
    pub thread: usize,
    /// Processor affinity mask.
    pub affinity: usize,
    /// Current priority.
    pub priority: i32,
    /// Base priority.
    pub base_priority: i32,
}

/// One mapped image and its optional array of Windows runtime functions.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Module {
    /// First mapped byte.
    pub base: usize,
    /// First byte after the image.
    pub end: usize,
    /// Runtime function directory, or zero.
    pub table: usize,
    /// Number of complete runtime function entries.
    pub count: u32,
}

impl Module {
    /// An unused slot before the UI has inventoried the process.
    pub const EMPTY: Self = Self { base: 0, end: 0, table: 0, count: 0 };

    /// Whether an instruction belongs to this image.
    pub fn contains(self, pc: usize) -> bool {
        (self.base..self.end).contains(&pc)
    }
}

/// Inclusive sample totals for a named reference function.
#[repr(C)]
pub struct Mark {
    /// Reference function offset.
    pub rva: Cell<u32>,
    /// Name used in rows.
    pub label: Cell<CText>,
    /// Stacks that contained this function.
    pub count: Cell<u64>,
    /// Stacks inside the chosen pass that contained this function.
    pub step: Cell<u64>,
}
x4::cell_struct!(Mark { rva, label, count, step });

impl Mark {
    /// Initialise an empty counter for a named function.
    pub const fn new(rva: u32, label: &'static core::ffi::CStr) -> Self {
        Self {
            rva: Cell::new(rva),
            label: Cell::new(CText::of(label)),
            count: Cell::new(0),
            step: Cell::new(0),
        }
    }
}

/// A counting slot. Its writer updates single fields while the UI can read the table.
#[repr(C)]
pub struct Bucket {
    /// Offset or caller pair.
    pub key: Cell<u32>,
    /// Total observations.
    pub count: Cell<u64>,
    /// Observations in the selected pass.
    pub step: Cell<u64>,
}
x4::cell_struct!(Bucket { key, count, step });

impl Bucket {
    /// A fresh slot for static storage.
    pub const fn new() -> Self {
        Self { key: Cell::new(0), count: Cell::new(0), step: Cell::new(0) }
    }

    /// Clear the previous session before the worker starts.
    pub fn clear(&self) {
        self.key.set(0);
        self.count.set(0);
        self.step.set(0);
    }

    /// A private copy for ranking on the UI thread.
    pub fn snapshot(&self) -> Count {
        Count { key: self.key.get(), count: self.count.get(), step: self.step.get() }
    }
}

/// A key in a top list.
#[derive(Clone, Copy, Default)]
pub struct Count {
    /// Offset or caller pair.
    pub key: u32,
    /// Total at snapshot time.
    pub count: u64,
    /// Pass total at snapshot time.
    pub step: u64,
}

impl Count {
    /// An unoccupied bucket.
    pub const EMPTY: Self = Self { key: 0, count: 0, step: 0 };
}

/// Frequency and first sample of a nonzero inner key.
#[derive(Clone, Copy)]
pub struct Peak {
    /// Inner function or site.
    pub key: u32,
    /// Occurrences in the window.
    pub count: u32,
    /// Valid frames in the first stack.
    pub depth: u8,
    /// Encoded first stack for this key.
    pub stack: [u64; FRAMES],
}

impl Peak {
    /// A rank with no observations.
    pub const EMPTY: Self = Self { key: 0, count: 0, depth: 0, stack: [0; FRAMES] };
}

/// The worker publishes complete rows before advancing the ring head.
#[derive(Clone, Copy)]
pub struct Spike {
    /// Tick at the first sample.
    pub tick: u64,
    /// Duration including the final sampling period.
    pub us: u64,
    /// Number of retained samples.
    pub samples: u32,
    /// Samples beyond capacity.
    pub lost: u32,
    /// Inclusive hits per mark.
    pub marks: [u32; MARKS],
    /// Three most common nonzero keys.
    pub peaks: [Peak; 3],
}

impl Spike {
    /// A row with no samples.
    pub const EMPTY: Self =
        Self { tick: 0, us: 0, samples: 0, lost: 0, marks: [0; MARKS], peaks: [Peak::EMPTY; 3] };
}
