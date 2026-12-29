//! The C library and the Linux system calls `win32` stands on (x86-64 glibc; numbers and layouts of that ABI).
#![allow(dead_code)]

use core::ffi::{c_char, c_int, c_void};

pub(crate) const PROT_NONE: c_int = 0;
pub(crate) const PROT_READ: c_int = 1;
pub(crate) const PROT_WRITE: c_int = 2;
pub(crate) const PROT_EXEC: c_int = 4;
pub(crate) const MAP_PRIVATE: c_int = 0x02;
pub(crate) const MAP_FIXED_NOREPLACE: c_int = 0x10_0000;
pub(crate) const MAP_ANONYMOUS: c_int = 0x20;
pub(crate) const MAP_NORESERVE: c_int = 0x4000;
pub(crate) const MAP_FAILED: *mut c_void = usize::MAX as *mut c_void;

pub(crate) const O_RDONLY: c_int = 0;
pub(crate) const O_WRONLY: c_int = 1;
pub(crate) const O_RDWR: c_int = 2;
pub(crate) const O_CREAT: c_int = 0x40;
pub(crate) const O_EXCL: c_int = 0x80;
pub(crate) const O_TRUNC: c_int = 0x200;
pub(crate) const O_APPEND: c_int = 0x400;
pub(crate) const O_NONBLOCK: c_int = 0x800;
pub(crate) const O_DIRECTORY: c_int = 0x1_0000;
pub(crate) const O_CLOEXEC: c_int = 0x8_0000;
pub(crate) const F_GETFL: c_int = 3;
pub(crate) const F_SETFL: c_int = 4;
pub(crate) const FIONREAD: u64 = 0x541B;

pub(crate) const CLOCK_REALTIME: c_int = 0;
pub(crate) const CLOCK_MONOTONIC: c_int = 1;
pub(crate) const CLOCK_PROCESS_CPUTIME_ID: c_int = 2;
pub(crate) const CLOCK_THREAD_CPUTIME_ID: c_int = 3;

pub(crate) const SC_PAGESIZE: c_int = 30;
pub(crate) const SC_NPROCESSORS_ONLN: c_int = 84;
pub(crate) const SC_PHYS_PAGES: c_int = 85;
pub(crate) const SC_AVPHYS_PAGES: c_int = 86;

pub(crate) const MSG_TRUNC: c_int = 0x20;
pub(crate) const AT_FDCWD: c_int = -100;

pub(crate) const ESRCH: c_int = 3;
pub(crate) const EINTR: c_int = 4;
pub(crate) const EAGAIN: c_int = 11;
pub(crate) const ENOENT: c_int = 2;
pub(crate) const EACCES: c_int = 13;
pub(crate) const EEXIST: c_int = 17;
pub(crate) const ETIMEDOUT: c_int = 110;

pub(crate) const SIGBUS: c_int = 7;
pub(crate) const SIGSEGV: c_int = 11;
pub(crate) const SIGUSR2: c_int = 12;
pub(crate) const SA_SIGINFO: c_int = 0x4;
pub(crate) const SA_ONSTACK: c_int = 0x0800_0000;
pub(crate) const SA_RESTART: c_int = 0x1000_0000;
pub(crate) const SA_NODEFER: c_int = 0x4000_0000;
pub(crate) const SIG_DFL: usize = 0;
pub(crate) const SIG_IGN: usize = 1;
/// x86-64 glibc `offsetof(ucontext_t, uc_mcontext.gregs[REG_RIP])`.
pub(crate) const UC_MCONTEXT_RIP: usize = 168;
/// x86-64 glibc `offsetof(ucontext_t, uc_mcontext.gregs[REG_RSP])`.
pub(crate) const UC_MCONTEXT_RSP: usize = 160;
/// x86-64 glibc `offsetof(ucontext_t, uc_mcontext.fpregs)`.
pub(crate) const UC_MCONTEXT_FPREGS: usize = 224;

pub(crate) const SYS_FSTAT: i64 = 5;
pub(crate) const SYS_GETTID: i64 = 186;
pub(crate) const SYS_FUTEX: i64 = 202;
pub(crate) const SYS_GETDENTS64: i64 = 217;
pub(crate) const SYS_TGKILL: i64 = 234;
pub(crate) const SYS_NEWFSTATAT: i64 = 262;
pub(crate) const SYS_PROCESS_VM_READV: i64 = 310;
pub(crate) const SYS_GETRANDOM: i64 = 318;
pub(crate) const SYS_MEMBARRIER: i64 = 324;
pub(crate) const FUTEX_WAIT_PRIVATE: c_int = 128;
pub(crate) const FUTEX_WAKE_PRIVATE: c_int = 129;

/// `struct timespec`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct Timespec {
    pub(crate) seconds: i64,
    pub(crate) nanoseconds: i64,
}

/// `Dl_info` of dladdr.
#[repr(C)]
pub(crate) struct DlInfo {
    pub(crate) file: *const c_char,
    pub(crate) base: *mut c_void,
    pub(crate) symbol: *const c_char,
    pub(crate) address: *mut c_void,
}

/// `struct dl_phdr_info` (the fields up to the program headers).
#[repr(C)]
pub(crate) struct PhdrInfo {
    pub(crate) bias: usize,
    pub(crate) name: *const c_char,
    pub(crate) headers: *const ProgramHeader,
    pub(crate) count: u16,
}

/// `Elf64_Phdr`.
#[repr(C)]
pub(crate) struct ProgramHeader {
    pub(crate) kind: u32,
    pub(crate) flags: u32,
    pub(crate) offset: u64,
    pub(crate) virtual_address: u64,
    pub(crate) physical_address: u64,
    pub(crate) file_size: u64,
    pub(crate) memory_size: u64,
    pub(crate) align: u64,
}

/// `struct iovec`.
#[repr(C)]
pub(crate) struct IoVec {
    pub(crate) base: *mut c_void,
    pub(crate) length: usize,
}

/// x86-64 glibc `struct sigaction` (152 bytes: handler/sa_sigaction, 128-byte sigset_t mask, flags, restorer).
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct SigAction {
    pub(crate) handler: usize,
    pub(crate) mask: [u64; 16],
    pub(crate) flags: c_int,
    pub(crate) restorer: usize,
}

impl SigAction {
    pub(crate) const ZERO: Self = Self { handler: 0, mask: [0; 16], flags: 0, restorer: 0 };
}

const _: () = assert!(size_of::<SigAction>() == 152);

pub(crate) type PhdrCallback = unsafe extern "C" fn(*mut PhdrInfo, usize, *mut c_void) -> c_int;
pub(crate) type ThreadStart = extern "C" fn(*mut c_void) -> *mut c_void;

#[link(name = "c")]
unsafe extern "C" {
    pub(crate) fn mmap(
        address: *mut c_void,
        length: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        offset: i64,
    ) -> *mut c_void;
    pub(crate) fn munmap(address: *mut c_void, length: usize) -> c_int;
    pub(crate) fn mprotect(address: *mut c_void, length: usize, prot: c_int) -> c_int;
    pub(crate) fn malloc(size: usize) -> *mut c_void;
    pub(crate) fn calloc(count: usize, size: usize) -> *mut c_void;
    pub(crate) fn realloc(memory: *mut c_void, size: usize) -> *mut c_void;
    pub(crate) fn free(memory: *mut c_void);
    pub(crate) fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    pub(crate) fn close(fd: c_int) -> c_int;
    pub(crate) fn read(fd: c_int, buffer: *mut c_void, length: usize) -> isize;
    pub(crate) fn write(fd: c_int, data: *const c_void, length: usize) -> isize;
    pub(crate) fn pwrite(fd: c_int, data: *const c_void, length: usize, offset: i64) -> isize;
    pub(crate) fn lseek(fd: c_int, offset: i64, whence: c_int) -> i64;
    pub(crate) fn fsync(fd: c_int) -> c_int;
    pub(crate) fn rename(from: *const c_char, to: *const c_char) -> c_int;
    pub(crate) fn unlink(path: *const c_char) -> c_int;
    pub(crate) fn mkdir(path: *const c_char, mode: u32) -> c_int;
    pub(crate) fn statvfs(path: *const c_char, out: *mut [u64; 14]) -> c_int;
    pub(crate) fn readlink(path: *const c_char, out: *mut c_char, size: usize) -> isize;
    pub(crate) fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
    pub(crate) fn ioctl(fd: c_int, request: u64, ...) -> c_int;
    pub(crate) fn clock_gettime(clock: c_int, out: *mut Timespec) -> c_int;
    pub(crate) fn nanosleep(request: *const Timespec, remaining: *mut Timespec) -> c_int;
    pub(crate) fn sched_yield() -> c_int;
    pub(crate) fn sched_getaffinity(pid: c_int, size: usize, mask: *mut u64) -> c_int;
    pub(crate) fn sched_setaffinity(pid: c_int, size: usize, mask: *const u64) -> c_int;
    pub(crate) fn sysconf(name: c_int) -> i64;
    pub(crate) fn getpid() -> c_int;
    pub(crate) fn kill(pid: c_int, signal: c_int) -> c_int;
    pub(crate) fn raise(signal: c_int) -> c_int;
    pub(crate) fn sigaction(signal: c_int, act: *const SigAction, oldact: *mut SigAction) -> c_int;
    pub(crate) fn getenv(name: *const c_char) -> *const c_char;
    pub(crate) fn setenv(name: *const c_char, value: *const c_char, overwrite: c_int) -> c_int;
    pub(crate) fn unsetenv(name: *const c_char) -> c_int;
    pub(crate) fn abort() -> !;
    pub(crate) fn syscall(number: i64, ...) -> i64;
    pub(crate) fn __errno_location() -> *mut c_int;
    pub(crate) fn socket(family: c_int, kind: c_int, protocol: c_int) -> c_int;
    pub(crate) fn bind(fd: c_int, address: *const c_void, length: u32) -> c_int;
    pub(crate) fn connect(fd: c_int, address: *const c_void, length: u32) -> c_int;
    pub(crate) fn setsockopt(
        fd: c_int,
        level: c_int,
        name: c_int,
        value: *const c_void,
        length: u32,
    ) -> c_int;
    pub(crate) fn getpeername(fd: c_int, address: *mut c_void, length: *mut u32) -> c_int;
    pub(crate) fn getsockname(fd: c_int, address: *mut c_void, length: *mut u32) -> c_int;
    pub(crate) fn send(fd: c_int, data: *const c_void, length: usize, flags: c_int) -> isize;
    pub(crate) fn recv(fd: c_int, buffer: *mut c_void, length: usize, flags: c_int) -> isize;
    pub(crate) fn sendto(
        fd: c_int,
        data: *const c_void,
        length: usize,
        flags: c_int,
        to: *const c_void,
        size: u32,
    ) -> isize;
    pub(crate) fn recvfrom(
        fd: c_int,
        buffer: *mut c_void,
        length: usize,
        flags: c_int,
        from: *mut c_void,
        size: *mut u32,
    ) -> isize;
    pub(crate) fn select(
        top: c_int,
        readable: *mut [u64; 16],
        writable: *mut [u64; 16],
        failed: *mut [u64; 16],
        wait: *mut Timespec,
    ) -> c_int;
    pub(crate) fn dl_iterate_phdr(callback: PhdrCallback, data: *mut c_void) -> c_int;
}

#[link(name = "pthread")]
unsafe extern "C" {
    pub(crate) fn pthread_create(
        thread: *mut u64,
        attributes: *const [u64; 7],
        start: ThreadStart,
        argument: *mut c_void,
    ) -> c_int;
    pub(crate) fn pthread_detach(thread: u64) -> c_int;
    pub(crate) fn pthread_attr_init(attributes: *mut [u64; 7]) -> c_int;
    pub(crate) fn pthread_attr_setstacksize(attributes: *mut [u64; 7], size: usize) -> c_int;
    pub(crate) fn pthread_attr_destroy(attributes: *mut [u64; 7]) -> c_int;
    pub(crate) fn pthread_key_create(
        key: *mut u32,
        destructor: Option<unsafe extern "C" fn(*mut c_void)>,
    ) -> c_int;
    pub(crate) fn pthread_getspecific(key: u32) -> *mut c_void;
    pub(crate) fn pthread_setspecific(key: u32, value: *const c_void) -> c_int;
}

#[link(name = "dl")]
unsafe extern "C" {
    pub(crate) fn dlopen(path: *const c_char, flags: c_int) -> *mut c_void;
    pub(crate) fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    pub(crate) fn dladdr(address: *const c_void, info: *mut DlInfo) -> c_int;
}

/// errno of the calling thread.
pub(crate) fn errno() -> c_int {
    // SAFETY: glibc's per-thread errno cell, valid for the thread's life.
    unsafe { *__errno_location() }
}

/// Set errno of the calling thread (Win32's last error lives there too: `win32::SetLastError`).
pub(crate) fn set_errno(value: c_int) {
    // SAFETY: as errno().
    unsafe { *__errno_location() = value }
}

/// The calling thread's kernel id (gettid).
pub(crate) fn gettid() -> u32 {
    // SAFETY: a system call without arguments.
    unsafe { syscall(SYS_GETTID) as u32 }
}

/// Deliver `signal` to thread `tid` of process `pid` via `tgkill(2)`. Returns 0 on success, -1 with errno set on error.
pub(crate) fn tgkill(pid: c_int, tid: u32, signal: c_int) -> c_int {
    // SAFETY: direct Linux tgkill syscall; invalid tid fails cleanly with -1 / ESRCH.
    unsafe { syscall(SYS_TGKILL, pid, tid as c_int, signal) as c_int }
}

/// A clock in nanoseconds.
pub(crate) fn clock_ns(clock: c_int) -> u64 {
    let mut now = Timespec::default();
    // SAFETY: a writable timespec.
    unsafe { clock_gettime(clock, &mut now) };
    (now.seconds as u64).wrapping_mul(1_000_000_000).wrapping_add(now.nanoseconds as u64)
}

/// Sleep on a 32-bit word while it holds `expected` (or until `timeout_ns`, when given, passes).
pub(crate) fn futex_wait(word: *const u32, expected: u32, timeout_ns: Option<u64>) {
    let limit = timeout_ns.map(|ns| Timespec {
        seconds: (ns / 1_000_000_000) as i64,
        nanoseconds: (ns % 1_000_000_000) as i64,
    });
    let pointer = limit.as_ref().map_or(core::ptr::null(), |t| t as *const Timespec);
    // SAFETY: an aligned word of this process; the kernel only compares and sleeps.
    unsafe { syscall(SYS_FUTEX, word, FUTEX_WAIT_PRIVATE, expected, pointer, 0usize, 0u32) };
}

/// Wake every thread sleeping on `word`.
pub(crate) fn futex_wake(word: *const u32) {
    // SAFETY: as futex_wait.
    unsafe { syscall(SYS_FUTEX, word, FUTEX_WAKE_PRIVATE, i32::MAX, 0usize, 0usize, 0u32) };
}
