//! The Linux platform's self-test (`x4_linux_selftest`): every family of `win32` once, with Windows' answers.
//! A host (X4's Lua through `luaopen_x4lan_gate`'s selftest, or any program through dlopen) runs it and reads the
//! report: one line per check, "PASS name" or "FAIL name", and the number of failures as the answer.
#![allow(unsafe_op_in_unsafe_fn, clippy::undocumented_unsafe_blocks)]

use super::crt::{bsearch_s, qsort_s};
use super::sha256::Sha256;
use super::win32::*;
use crate::Address;
use core::ffi::{c_int, c_void};
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};

struct Report {
    out: *mut u8,
    capacity: usize,
    used: usize,
    failed: c_int,
}

impl Report {
    fn text(&mut self, text: &[u8]) {
        for &byte in text {
            if self.used + 1 < self.capacity {
                // SAFETY: inside the caller's buffer, one byte kept for the NUL.
                unsafe { *self.out.add(self.used) = byte };
                self.used += 1;
            }
        }
        if self.capacity != 0 {
            // SAFETY: as above.
            unsafe { *self.out.add(self.used) = 0 };
        }
    }

    fn check(&mut self, name: &str, passed: bool) {
        self.text(if passed { b"PASS " } else { b"FAIL " });
        self.text(name.as_bytes());
        self.text(b"\n");
        self.failed += c_int::from(!passed);
    }
}

fn wide<const N: usize>(text: &str) -> [u16; N] {
    let mut out = [0u16; N];
    for (slot, unit) in out.iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
    }
    out
}

static COUNTER: AtomicU32 = AtomicU32::new(0);
static FREEZE_TICKS: AtomicU64 = AtomicU64::new(0);
static FREEZE_STOP: AtomicU32 = AtomicU32::new(0);
static mut PLAIN: u64 = 0;
static mut SECTION: [u8; 40] = [0; 40];
static mut SRW: usize = 0;
static mut TLS_KEY: u32 = 0;

static LINUX_TL: crate::ThreadLocal<u64> = crate::ThreadLocal::new(0xCAFE_BABE);

extern "C" fn sysv_ra1_body(a: u64, ret: Address) -> u64 {
    if ret.value() == 0 { 0 } else { a ^ 0x1111 }
}
crate::return_address_hook!(x4_linux_selftest_ra1, sysv_ra1_body, 1);

extern "C" fn sysv_ra4_body(a: u64, b: u64, c: u64, d: u64, ret: Address) -> u64 {
    if ret.value() == 0 { 0 } else { a + b * 2 + c * 3 + d * 4 }
}
crate::return_address_hook!(x4_linux_selftest_ra4, sysv_ra4_body, 4);

extern "C" fn sysv_ra6_body(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, ret: Address) -> u64 {
    if ret.value() == 0 { 0 } else { a + b * 2 + c * 3 + d * 4 + e * 5 + f * 6 }
}
crate::return_address_hook!(x4_linux_selftest_ra6, sysv_ra6_body, 6);

#[allow(clippy::too_many_arguments)]
extern "C" fn sysv_ra8_body(
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    e: u64,
    f: u64,
    g: u64,
    h: u64,
    ret: Address,
) -> u64 {
    if ret.value() == 0 { 0 } else { a + b * 2 + c * 3 + d * 4 + e * 5 + f * 6 + g * 7 + h * 8 }
}
crate::return_address_hook!(x4_linux_selftest_ra8, sysv_ra8_body, 8);

extern "C" fn sysv_rbx0_body(a: u64, b: u64, c: u64, d: u64, rbx: &mut usize) -> u64 {
    let old = *rbx as u64;
    *rbx = (*rbx).wrapping_add(13);
    a + b + c + d + old
}
crate::rbx_entry!(x4_linux_selftest_rbx0, sysv_rbx0_body, 0);

extern "C" fn sysv_rbx2_body(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, rbx: &mut usize) -> u64 {
    let old = *rbx as u64;
    *rbx ^= 0x5A5A;
    a + b + c + d + e + f + old
}
crate::rbx_entry!(x4_linux_selftest_rbx2, sysv_rbx2_body, 2);

extern "C" fn sysv_rbx3_body(
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    e: u64,
    f: u64,
    g: u64,
    rbx: &mut usize,
) -> u64 {
    let old = *rbx as u64;
    *rbx = 0xBEEF;
    a + b + c + d + e + f + g + old
}
crate::rbx_entry!(x4_linux_selftest_rbx3, sysv_rbx3_body, 3);

#[repr(C)]
struct LinuxRouterState {
    controller: usize,
    hits: [u64; 2],
    ours: [usize; 2],
    orig: [usize; 2],
}

static mut LINUX_ROUTER_STATE: LinuxRouterState =
    LinuxRouterState { controller: 0, hits: [0; 2], ours: [0; 2], orig: [0; 2] };

extern "C" fn router_ours(obj: usize, x: u64) -> u64 {
    (obj as u64) + x + 100
}

extern "C" fn router_orig(obj: usize, x: u64) -> u64 {
    (obj as u64) + x + 1
}

crate::vtable_router!(
    x4_linux_selftest_router,
    LINUX_ROUTER_STATE,
    LinuxRouterState,
    controller: controller,
    hits: hits[1],
    ours: ours[1],
    original: orig[1]
);

extern "system" fn freeze_spinner(_argument: Address) -> u32 {
    while FREEZE_STOP.load(SeqCst) == 0 {
        FREEZE_TICKS.fetch_add(1, SeqCst);
        core::hint::spin_loop();
    }
    0
}

extern "system" fn add_entry(argument: Address) -> u32 {
    COUNTER.fetch_add(argument.value() as u32, SeqCst);
    7
}

extern "system" fn section_entry(_argument: Address) -> u32 {
    for _ in 0..50_000 {
        // SAFETY: the static section initialised before the threads start; PLAIN only under it.
        unsafe {
            EnterCriticalSection((&raw mut SECTION).cast());
            EnterCriticalSection((&raw mut SECTION).cast());
            PLAIN += 1;
            LeaveCriticalSection((&raw mut SECTION).cast());
            LeaveCriticalSection((&raw mut SECTION).cast());
        }
    }
    0
}

extern "system" fn srw_entry(_argument: Address) -> u32 {
    for _ in 0..50_000 {
        // SAFETY: PLAIN only under the exclusive lock.
        unsafe {
            AcquireSRWLockExclusive((&raw mut SRW).cast());
            PLAIN += 1;
            ReleaseSRWLockExclusive((&raw mut SRW).cast());
        }
    }
    0
}

extern "system" fn tls_entry(_argument: Address) -> u32 {
    // SAFETY: the key TlsAlloc gave before the thread started.
    unsafe {
        let fresh = TlsGetValue(TLS_KEY).is_null();
        TlsSetValue(TLS_KEY, 9 as *mut c_void);
        let kept = u32::from(fresh && TlsGetValue(TLS_KEY) as usize == 9);
        COUNTER.store(kept, SeqCst);
        kept
    }
}

unsafe fn run_threads(entry: crate::thread::Entry, count: usize) -> bool {
    let mut handles = [null_mut::<c_void>(); 8];
    for handle in handles.iter_mut().take(count) {
        *handle = CreateThread(null_mut(), 0, entry, Address::new(0), 0, null_mut());
        if handle.is_null() {
            return false;
        }
    }
    let waited = WaitForMultipleObjects(count as u32, handles.as_ptr(), 1, 30_000) == 0;
    for &handle in handles.iter().take(count) {
        CloseHandle(handle);
    }
    waited
}

extern "C" fn compare_key(_context: *mut c_void, a: *const c_void, b: *const c_void) -> c_int {
    // SAFETY: qsort_s / bsearch_s pass elements of the [u32; 2] array (or the key).
    let (a, b) = unsafe { (*(a as *const [u32; 2]), *(b as *const [u32; 2])) };
    (a[0] > b[0]) as c_int - (a[0] < b[0]) as c_int
}

unsafe fn run(report: &mut Report) {
    // SHA-256 ("abc", FIPS 180-2 B.1), through the BCrypt names the pins use.
    let mut hash = null_mut();
    let mut algorithm = null_mut();
    BCryptOpenAlgorithmProvider(&mut algorithm, null(), null(), 0);
    BCryptCreateHash(algorithm, &mut hash, null_mut(), 0, null_mut(), 0, 0);
    BCryptHashData(hash, b"abc".as_ptr(), 3, 0);
    let mut digest = [0u8; 32];
    BCryptFinishHash(hash, digest.as_mut_ptr(), 32, 0);
    BCryptDestroyHash(hash);
    report.check(
        "sha256 abc",
        digest[..4] == [0xba, 0x78, 0x16, 0xbf] && digest[28..] == [0xf2, 0x00, 0x15, 0xad],
    );
    let mut long = Sha256::new();
    long.update(&[b'a'; 1000]);
    let first = long.finish();
    long.update(&[b'a'; 1000]);
    report.check("sha256 reusable", first == long.finish());

    // Threads: argument, exit, START_SUSPENDED + ResumeThread, the waits.
    COUNTER.store(0, SeqCst);
    let mut id = 0u32;
    let thread = CreateThread(null_mut(), 0, add_entry, Address::new(5), 4, &mut id);
    let waited_early = WaitForSingleObject(thread, 50);
    let resumed = ResumeThread(thread);
    let waited = WaitForSingleObject(thread, 10_000);
    report.check("thread suspended start", waited_early == 0x102 && resumed == 1 && id != 0);
    report.check("thread runs and ends", waited == 0 && COUNTER.load(SeqCst) == 5);
    CloseHandle(thread);

    // Events, semaphores, timers.
    let event = CreateEventW(null_mut(), 0, 0, null());
    SetEvent(event);
    let once = WaitForSingleObject(event, 0);
    let twice = WaitForSingleObject(event, 0);
    report.check("auto-reset event", once == 0 && twice == 0x102);
    CloseHandle(event);
    let semaphore = CreateSemaphoreW(null_mut(), 2, 4, null());
    let taken = [
        WaitForSingleObject(semaphore, 0),
        WaitForSingleObject(semaphore, 0),
        WaitForSingleObject(semaphore, 0),
    ];
    let mut previous = -1;
    let released = ReleaseSemaphore(semaphore, 1, &mut previous);
    report.check("semaphore counts", taken == [0, 0, 0x102] && released == 1 && previous == 0);
    CloseHandle(semaphore);
    let timer = CreateWaitableTimerExW(null_mut(), null(), 0, 0);
    let due: i64 = -200_000; // 20 ms
    let start = GetTickCount64();
    SetWaitableTimer(timer, &due, 0, null_mut(), null_mut(), 0);
    let fired = WaitForSingleObject(timer, 2000);
    let elapsed = GetTickCount64() - start;
    report.check("waitable timer", fired == 0 && (15..1000).contains(&elapsed));
    CloseHandle(timer);

    // Locks under contention: 4 threads x 50,000 increments of a plain word.
    InitializeCriticalSection((&raw mut SECTION).cast());
    PLAIN = 0;
    let ran = run_threads(section_entry, 4);
    report.check("critical section (recursive)", ran && PLAIN == 200_000);
    PLAIN = 0;
    let ran = run_threads(srw_entry, 4);
    report.check("SRW exclusive", ran && PLAIN == 200_000);

    // TLS: a value per thread.
    COUNTER.store(0, SeqCst);
    TLS_KEY = TlsAlloc();
    TlsSetValue(TLS_KEY, 5 as *mut c_void);
    let thread = CreateThread(null_mut(), 0, tls_entry, Address::new(0), 0, null_mut());
    WaitForSingleObject(thread, 10_000);
    CloseHandle(thread);
    report.check("TLS per thread", TlsGetValue(TLS_KEY) as usize == 5 && COUNTER.load(SeqCst) == 1);

    // Files.
    let path = wide::<64>("/tmp/x4-linux-selftest.bin");
    let file = CreateFileW(path.as_ptr(), 0xC000_0000, 0, null_mut(), 2, 0x80, null_mut());
    let mut done = 0u32;
    let wrote = WriteFile(file, b"0123456789".as_ptr(), 10, &mut done, null_mut());
    let mut size = 0i64;
    GetFileSizeEx(file, &mut size);
    SetFilePointerEx(file, 2, null_mut(), 0);
    let mut back = [0u8; 4];
    ReadFile(file, back.as_mut_ptr(), 4, &mut done, null_mut());
    CloseHandle(file);
    let attributes = GetFileAttributesW(path.as_ptr());
    let deleted = DeleteFileW(path.as_ptr());
    let after = GetFileAttributesW(path.as_ptr());
    report.check("files", wrote == 1 && size == 10 && &back == b"2345" && attributes == 0x80 && deleted == 1);
    report.check("missing file", after == u32::MAX && GetLastError() == 2);

    // Memory: reserve + commit, protect, query, guarded copy, write into read-only code-like pages.
    let pages = VirtualAlloc(null_mut(), 0x2000, 0x3000, 0x04) as *mut u8;
    *pages = 0x11;
    let mut old = 0u32;
    let protected = VirtualProtect(pages.add(0x1000).cast(), 0x1000, 0x01, &mut old);
    let mut info = [0usize; 6];
    let queried = VirtualQuery(pages.add(0x1000).cast(), &mut info, 48);
    let state_protect = info[4];
    report.check(
        "virtual alloc/protect/query",
        protected == 1
            && old == 0x04
            && queried == 48
            && state_protect & 0xFFFF_FFFF == 0x1000
            && state_protect >> 32 == 0x01,
    );
    let mut copy = [0u8; 1];
    let readable = crate::guard::copy(&mut copy, pages);
    let unreadable = crate::guard::copy(&mut copy, pages.add(0x1000));
    report.check("guarded copy", readable && copy[0] == 0x11 && !unreadable);
    VirtualProtect(pages.cast(), 0x1000, 0x20, &mut old);
    let byte = 0x22u8;
    let mut written = 0usize;
    let put =
        WriteProcessMemory(GetCurrentProcess(), pages.cast(), (&byte as *const u8).cast(), 1, &mut written);
    report.check("write into read-only page", put == 1 && written == 1 && *pages == 0x22);
    report.check("virtual free", VirtualFree(pages.cast(), 0, 0x8000) == 1);

    // Microsoft's qsort_s / bsearch_s.
    let mut items = [[0u32; 2]; 40];
    for (i, item) in items.iter_mut().enumerate() {
        *item = [(i as u32 * 7) % 5, i as u32];
    }
    qsort_s(items.as_mut_ptr().cast(), items.len(), 8, compare_key, null_mut());
    let sorted = items.windows(2).all(|pair| pair[0][0] <= pair[1][0]);
    let key = [3u32, 0];
    let found = bsearch_s(
        (&key as *const [u32; 2]).cast(),
        items.as_ptr().cast(),
        items.len(),
        8,
        compare_key,
        null_mut(),
    );
    report.check("qsort_s / bsearch_s", sorted && !found.is_null() && (*(found as *const [u32; 2]))[0] == 3);
    let mut order = 0u64;
    for item in items {
        order = order.wrapping_mul(31).wrapping_add(u64::from(item[1]));
    }
    let mut row = [0u8; 20];
    let mut at = 20;
    let mut value = order;
    loop {
        at -= 1;
        row[at] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    report.text(b"INFO qsort_s tie order hash ");
    report.text(&row[at..]);
    report.text(b"\n");

    // Time.
    let mut a = 0i64;
    let mut b = 0i64;
    QueryPerformanceCounter(&mut a);
    Sleep(2);
    QueryPerformanceCounter(&mut b);
    let mut epoch = [0u16; 8];
    FileTimeToSystemTime(&116_444_736_000_000_000u64, &mut epoch);
    report.check("time", b - a >= 15_000 && epoch[..4] == [1970, 1, 4, 1]);

    // Modules and the system DLLs' functions.
    let kernel = GetModuleHandleW(wide::<16>("kernel32.dll").as_ptr());
    let protect = GetProcAddress(kernel, c"VirtualProtect".as_ptr());
    let mut name = [0u16; 512];
    let named = GetModuleFileNameW(0usize, name.as_mut_ptr(), 512);
    report.check(
        "modules",
        !kernel.is_null() && !protect.is_null() && !GetModuleHandleW(null()).is_null() && named > 1,
    );
    let mut converted = [0u16; 8];
    let units = MultiByteToWideChar(65001, 0, "h\u{e9}llo\0".as_ptr(), -1, converted.as_mut_ptr(), 8);
    report.check("utf-8 to utf-16", units == 6 && converted[1] == 0xe9);

    // Winsock on BSD sockets: UDP to ourselves, select, a cut datagram, an empty non-blocking read.
    let udp = socket(2, 2, 17);
    let mut address = [0u8; 16];
    address[0] = 2;
    address[4..8].copy_from_slice(&[127, 0, 0, 1]);
    let bound = bind(udp, address.as_ptr(), 16);
    let mut length = 16i32;
    getsockname(udp, address.as_mut_ptr(), &mut length);
    let sent = sendto(udp, b"hello".as_ptr(), 5, 0, address.as_ptr(), 16);
    let mut set = [0usize; 65];
    set[0] = 1;
    set[1] = udp;
    let wait = [1i32, 0];
    let ready = select(0, &mut set as *mut [usize; 65], null_mut(), null_mut(), &wait as *const [i32; 2]);
    let mut small = [0u8; 2];
    let cut = recvfrom(udp, small.as_mut_ptr(), 2, 0, null_mut::<[u8; 16]>(), null_mut());
    let cut_error = WSAGetLastError();
    let mut on = 1u32;
    ioctlsocket(udp, 0x8004_667Eu32 as i32, &mut on);
    let empty = recv(udp, small.as_mut_ptr(), 2, 0);
    let empty_error = WSAGetLastError();
    closesocket(udp);
    report
        .check("udp send/select", udp != usize::MAX && bound == 0 && sent == 5 && ready == 1 && set[0] == 1);
    report.check(
        "udp WSAEMSGSIZE / WSAEWOULDBLOCK",
        cut == -1 && cut_error == 10040 && empty == -1 && empty_error == 10035,
    );

    // Native ELF64 mprotect trampoline write + execute.
    let tramp = VirtualAlloc(null_mut(), 0x1000, 0x3000, 0x04) as *mut u8;
    let mut tramp_ok = false;
    if !tramp.is_null() {
        // mov eax, 0x1337; ret
        let code: [u8; 6] = [0xb8, 0x37, 0x13, 0x00, 0x00, 0xc3];
        if crate::hook::protect_code_pages(tramp, code.len(), true, false) {
            core::ptr::copy_nonoverlapping(code.as_ptr(), tramp, code.len());
            if crate::hook::protect_code_pages(tramp, code.len(), false, true) {
                let f: extern "C" fn() -> u32 = core::mem::transmute(tramp);
                tramp_ok = f() == 0x1337;
            }
        }
        VirtualFree(tramp.cast(), 0, 0x8000);
    }
    report.check("mprotect code trampoline", tramp_ok);

    // SysV return_address_hook! (N=1 naked, N=4 tail r8, N=6 CFI frame, N=8 CFI frame).
    let ra1: extern "C" fn(u64) -> u64 = core::mem::transmute(x4_linux_selftest_ra1 as unsafe extern "C" fn());
    let ra4: extern "C" fn(u64, u64, u64, u64) -> u64 =
        core::mem::transmute(x4_linux_selftest_ra4 as unsafe extern "C" fn());
    let ra6: extern "C" fn(u64, u64, u64, u64, u64, u64) -> u64 =
        core::mem::transmute(x4_linux_selftest_ra6 as unsafe extern "C" fn());
    let ra8: extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64) -> u64 =
        core::mem::transmute(x4_linux_selftest_ra8 as unsafe extern "C" fn());
    let ra_ok = ra1(0x2222) == (0x2222 ^ 0x1111)
        && ra4(1, 2, 3, 4) == 30
        && ra6(1, 2, 3, 4, 5, 6) == 91
        && ra8(1, 2, 3, 4, 5, 6, 7, 8) == 204;
    report.check("sysv return_address_hook (1,4,6,8)", ra_ok);

    // SysV rbx_entry! (K=0, K=2, K=3): verify arguments + rbx in/out mutation.
    let rbx0_out: usize;
    let rbx0_res: u64;
    core::arch::asm!(
        "push rbx",
        "sub rsp, 8",
        "mov rbx, {init}",
        "call {entry}",
        "mov r10, rbx",
        "add rsp, 8",
        "pop rbx",
        init = in(reg) 100usize,
        entry = sym x4_linux_selftest_rbx0,
        lateout("r10") rbx0_out,
        in("rdi") 1u64,
        in("rsi") 2u64,
        in("rdx") 3u64,
        in("rcx") 4u64,
        lateout("rax") rbx0_res,
        clobber_abi("C"),
    );
    let rbx2_out: usize;
    let rbx2_res: u64;
    core::arch::asm!(
        "push rbx",
        "sub rsp, 8",
        "mov rbx, {init}",
        "call {entry}",
        "mov r10, rbx",
        "add rsp, 8",
        "pop rbx",
        init = in(reg) 0x1000usize,
        entry = sym x4_linux_selftest_rbx2,
        lateout("r10") rbx2_out,
        in("rdi") 1u64,
        in("rsi") 2u64,
        in("rdx") 3u64,
        in("rcx") 4u64,
        in("r8") 5u64,
        in("r9") 6u64,
        lateout("rax") rbx2_res,
        clobber_abi("C"),
    );
    let rbx3_out: usize;
    let rbx3_res: u64;
    core::arch::asm!(
        "push rbx",
        "sub rsp, 0x18",
        "mov qword ptr [rsp], 7",
        "mov rbx, {init}",
        "call {entry}",
        "mov r10, rbx",
        "add rsp, 0x18",
        "pop rbx",
        init = in(reg) 200usize,
        entry = sym x4_linux_selftest_rbx3,
        lateout("r10") rbx3_out,
        in("rdi") 1u64,
        in("rsi") 2u64,
        in("rdx") 3u64,
        in("rcx") 4u64,
        in("r8") 5u64,
        in("r9") 6u64,
        lateout("rax") rbx3_res,
        clobber_abi("C"),
    );
    report.check(
        "sysv rbx_entry (0,2,3)",
        rbx0_res == 110
            && rbx0_out == 113
            && rbx2_res == 0x1000 + 21
            && rbx2_out == (0x1000 ^ 0x5A5A)
            && rbx3_res == 228
            && rbx3_out == 0xBEEF,
    );

    // SysV vtable_router! (rdi match vs mismatch).
    LINUX_ROUTER_STATE.controller = 0x4242;
    LINUX_ROUTER_STATE.hits = [0, 0];
    LINUX_ROUTER_STATE.ours[1] = router_ours as *const () as usize;
    LINUX_ROUTER_STATE.orig[1] = router_orig as *const () as usize;
    let router: extern "C" fn(usize, u64) -> u64 =
        core::mem::transmute(x4_linux_selftest_router as unsafe extern "C" fn());
    let routed_hit = router(0x4242, 5);
    let routed_miss = router(0x1111, 5);
    report.check(
        "sysv vtable_router",
        routed_hit == 0x4242 + 105 && routed_miss == 0x1111 + 6 && LINUX_ROUTER_STATE.hits[1] == 1,
    );

    // Linux TLS: fs:[0] thread pointer, static offsets, ThreadLocal<u64>.
    let tp = crate::tls::thread_pointer();
    let rng_at = crate::tls::random_word_address();
    let tl_init = LINUX_TL.get();
    LINUX_TL.set(0xDEAD_BEEF);
    let tl_after = LINUX_TL.get();
    LINUX_TL.set(0xCAFE_BABE);
    report.check(
        "linux tls fs:[0] & ThreadLocal",
        !tp.is_null()
            && crate::tls::static_block() == tp
            && crate::tls::slot_array().is_null()
            && rng_at.value() == tp.value().wrapping_add_signed(crate::tls::LINUX_RNG_OFFSET)
            && tl_init == 0xCAFE_BABE
            && tl_after == 0xDEAD_BEEF,
    );

    // POSIX patch::freeze() / thaw() via tgkill(SIGUSR2) + futex.
    FREEZE_STOP.store(0, SeqCst);
    FREEZE_TICKS.store(0, SeqCst);
    let w1 = CreateThread(null_mut(), 0, freeze_spinner, Address::new(0), 0, null_mut());
    let w2 = CreateThread(null_mut(), 0, freeze_spinner, Address::new(0), 0, null_mut());
    // Wait until workers have actually started ticking.
    let mut waited_start = 0;
    while FREEZE_TICKS.load(SeqCst) < 10 && waited_start < 100 {
        Sleep(1);
        waited_start += 1;
    }
    let mut freeze_ok = false;
    if let Some(frozen) = crate::patch::freeze() {
        let count = frozen.count();
        let before = FREEZE_TICKS.load(SeqCst);
        Sleep(5);
        let after = FREEZE_TICKS.load(SeqCst);
        drop(frozen);
        Sleep(5);
        let resumed = FREEZE_TICKS.load(SeqCst);
        freeze_ok = count >= 2 && before == after && resumed > after;
    }
    FREEZE_STOP.store(1, SeqCst);
    WaitForSingleObject(w1, 5_000);
    WaitForSingleObject(w2, 5_000);
    CloseHandle(w1);
    CloseHandle(w2);
    report.check("posix patch::freeze / thaw", freeze_ok);
}

/// Run the Linux platform's self-test: the report into `out` (NUL-terminated), the number of failures as the answer.
#[unsafe(no_mangle)]
pub extern "C" fn x4_linux_selftest(out: *mut u8, capacity: usize) -> c_int {
    let mut report = Report { out, capacity, used: 0, failed: 0 };
    // SAFETY: the checks use only their own memory, threads, files under /tmp and a loopback socket.
    unsafe { run(&mut report) };
    report.failed
}

type LuaFunction = unsafe extern "C" fn(*mut c_void) -> c_int;

/// A Lua C API function by name, from whatever program loaded us (X4's executable, or a LuaJIT).
unsafe fn lua_api(name: &core::ffi::CStr) -> usize {
    super::libc::dlsym(null_mut(), name.as_ptr()) as usize
}

/// gate.selftest(): the failures and the report (the Linux platform's self-test, from Lua).
unsafe extern "C" fn lua_selftest(state: *mut c_void) -> c_int {
    let mut report = [0u8; 8192];
    let failed = x4_linux_selftest(report.as_mut_ptr(), report.len());
    let length = report.iter().position(|&b| b == 0).unwrap_or(0);
    let number = lua_api(c"lua_pushnumber");
    let text = lua_api(c"lua_pushlstring");
    if number == 0 || text == 0 {
        return 0;
    }
    let number: unsafe extern "C" fn(*mut c_void, f64) = core::mem::transmute(number);
    let text: unsafe extern "C" fn(*mut c_void, *const u8, usize) = core::mem::transmute(text);
    number(state, f64::from(failed));
    text(state, report.as_ptr(), length);
    2
}

/// Lua method `gate.selftest()` exported for `gate_linux.c`'s `luaopen_x4lan_gate`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn x4_linux_lua_selftest(state: *mut c_void) -> c_int {
    lua_selftest(state)
}

/// Standalone Lua entry opening only `selftest` (when linked without `gate_linux.c`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn x4_linux_luaopen_selftest(state: *mut c_void) -> c_int {
    let (create, closure, set) =
        (lua_api(c"lua_createtable"), lua_api(c"lua_pushcclosure"), lua_api(c"lua_setfield"));
    if create == 0 || closure == 0 || set == 0 {
        return 0;
    }
    let create: unsafe extern "C" fn(*mut c_void, c_int, c_int) = core::mem::transmute(create);
    let closure: unsafe extern "C" fn(*mut c_void, LuaFunction, c_int) = core::mem::transmute(closure);
    let set: unsafe extern "C" fn(*mut c_void, c_int, *const core::ffi::c_char) = core::mem::transmute(set);
    create(state, 0, 1);
    closure(state, lua_selftest, 0);
    set(state, -2, c"selftest".as_ptr());
    1
}
