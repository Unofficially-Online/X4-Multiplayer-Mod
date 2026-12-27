//! The step watch's constants and records, in C's types (diagnostics/watches/step_watch/types.h).
use x4::thread::Handle;
use x4::{Address, Cell};

/// The watch thread's poll period (SWATCH_PERIOD_MS).
pub const PERIOD_MS: u32 = 250;
/// STEP_HANG lines a hang gets at most: at 1, 2, 4, 8, 16 and 32 times the threshold (SWATCH_SAMPLES).
pub const SAMPLES: u32 = 6;
/// Hangs a process writes at most; later ones are only counted (SWATCH_HANGS).
pub const HANGS: u64 = 64;
/// The mark of X4's frame function, the original (SWATCH_FRAME).
pub const WHERE_FRAME: i32 = 1;
/// The mark of X4's main loop between two of the gate's frames (SWATCH_LOOP).
pub const WHERE_LOOP: i32 = 2;
/// The mark of the gate's own code, not its relay wait (SWATCH_GATE).
pub const WHERE_GATE: i32 = 3;
/// A pass has yet to park between two steps.
pub const WHERE_PASS: i32 = 4;
/// The marks' names, by mark (swatch_names): 0 is the relay wait.
pub const WHERE_NAMES: [&str; 5] = ["wait", "frame", "loop", "gate", "pass"];

/// The busy notice starts this far into a stretch (SWATCH_BUSY_AFTER_MS).
pub const BUSY_AFTER_MS: u64 = 3000;
/// One busy notice at most this often (SWATCH_BUSY_EVERY_MS).
pub const BUSY_EVERY_MS: u64 = 1000;
/// No busy notice this far into a stretch or later (SWATCH_BUSY_MAX_MS).
pub const BUSY_MAX_MS: u64 = 120_000;

/// Threads one look holds at most (SWATCH_THREADS).
pub const THREADS: usize = 1024;
/// The busiest threads a sample names (SWATCH_TOP).
pub const TOP: usize = 3;
/// The threads with much kernel time a sample names besides (SWATCH_EXTRA).
pub const EXTRA: usize = 3;
/// "Much kernel time": this share of the interval, in percent (SWATCH_KERNEL_PCT).
pub const KERNEL_PCT: u64 = 10;
/// The threads in a STEP_HANG_THREADS line's cpu list (SWATCH_CPU_LIST).
pub const CPU_LIST: usize = 8;
/// X4's asset loader threads and its file thread, which the watch follows (SWATCH_LOADERS).
pub const LOADERS: usize = 3;
/// TEARDOWN_SAMPLE lines after a world teardown at most, one per poll: 20 s (SWATCH_TEARDOWN_SAMPLES).
pub const TEARDOWN_SAMPLES: u32 = 80;

/// The size of the hang line buffer (swatch_line) and of the thread line buffer (swatch_thread_line).
pub const LINE_BYTES: usize = 4096;
/// A chosen thread's stack text (lines.h's static stack).
pub const STACK_BYTES: usize = 2048;
/// One thread's stack text in a TEARDOWN_SAMPLE line (swatch_teardown_stacks).
pub const TEARDOWN_STACK_BYTES: usize = 1400;
/// The wall clock's text (C's char at[40]).
pub const WALL_BYTES: usize = 40;

/// One look at the process's figures (swatch_figures): the kept C part takes it.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Figures {
    /// Working set, bytes.
    pub ws: u64,
    /// Peak working set, bytes.
    pub peak_ws: u64,
    /// Committed (pagefile) bytes.
    pub commit: u64,
    /// Page faults so far.
    pub faults: u64,
    /// Free physical memory, bytes.
    pub avail_phys: u64,
    /// Memory load, percent.
    pub load: u64,
    /// Bytes read so far.
    pub io_read: u64,
    /// Bytes written so far.
    pub io_write: u64,
    /// Other I/O bytes so far.
    pub io_other: u64,
    /// Read operations so far.
    pub io_reads: u64,
    /// Write operations so far.
    pub io_writes: u64,
    /// The process's kernel time, 100 ns.
    pub kernel: u64,
    /// The process's user time, 100 ns.
    pub user: u64,
    /// The main thread's CPU time, 100 ns.
    pub main_cpu: u64,
    /// The UI (frame) thread's CPU time, 100 ns.
    pub frame_cpu: u64,
    /// When it was taken (performance counter).
    pub at: i64,
}

/// One thread in a look (swatch_tinfo).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct ThreadTimes {
    /// The thread id.
    pub id: u32,
    /// Context switches so far.
    pub switches: u32,
    /// Its ThreadState.
    pub state: u32,
    /// Its WaitReason.
    pub wait: u32,
    /// Kernel time so far, 100 ns.
    pub kernel: u64,
    /// User time so far, 100 ns.
    pub user: u64,
}

/// One look at every thread of the process (swatch_ttable): the kept C part fills it.
#[repr(C)]
pub struct ThreadTable {
    /// The threads, `n` of them.
    pub t: Cell<[ThreadTimes; THREADS]>,
    /// How many are in `t`.
    pub n: Cell<u32>,
    /// The process's hard faults so far.
    pub hard_faults: Cell<u64>,
    /// When it was taken (performance counter).
    pub at: Cell<i64>,
}
x4::cell_struct!(ThreadTable { t, n, hard_faults, at });

impl ThreadTable {
    /// An empty look (a static's zeros).
    pub const fn new() -> ThreadTable {
        ThreadTable {
            t: Cell::new(
                [ThreadTimes { id: 0, switches: 0, state: 0, wait: 0, kernel: 0, user: 0 }; THREADS],
            ),
            n: Cell::new(0),
            hard_faults: Cell::new(0),
            at: Cell::new(0),
        }
    }
}

/// A watched thread: its id, an open handle and its TEB (swatch_thread); the kept C part opens it.
#[repr(C)]
pub struct Watched {
    /// The thread id (0: none).
    pub id: Cell<u32>,
    /// The handle the watch opened (None: not open).
    pub handle: Cell<Option<Handle>>,
    /// Its thread environment block (NULL: unknown).
    pub teb: Cell<Address>,
}
x4::cell_struct!(Watched { id, handle, teb });

impl Watched {
    /// No thread (a static's zeros).
    pub const fn new() -> Watched {
        Watched { id: Cell::new(0), handle: Cell::new(None), teb: Cell::new(Address::NULL) }
    }
}

/// One thread's growth since the base look, as a sample chooses from (lines.h's static d[]).
#[derive(Clone, Copy, Default)]
pub struct Delta {
    /// The thread id.
    pub id: u32,
    /// Kernel time since the base, 100 ns.
    pub kernel: u64,
    /// User time since the base, 100 ns.
    pub user: u64,
    /// Context switches since the base.
    pub switches: u32,
    /// Its ThreadState now.
    pub state: u32,
    /// Its WaitReason now.
    pub wait: u32,
}
