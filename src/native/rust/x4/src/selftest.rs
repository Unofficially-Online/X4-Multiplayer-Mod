//! Entries the core's test program (src/native/engine/x4/tests/test_x4_rust.c) calls to compare this crate with
//! the C unit: status rows against the C builder byte for byte, the C runtime's sort and search, the Lua calls,
//! the math symbols. Small; linked into the DLL as dead code.
use core::cmp::Ordering;
use core::ffi::{c_char, c_int, c_void};

use crate::lua::Lua;
use crate::row::Row;
use crate::state::CText;

/// Row `kind` of the test's table built in `out`; the answer of status_length (the C test builds the same row with
/// the C builder and compares every byte of the buffer and the answer).
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_row(
    kind: c_int,
    out: *mut c_char,
    capacity: usize,
    a: u64,
    b: f64,
    c: c_int,
) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    match kind {
        0 => {
            row.uint("k", a as u32);
        }
        1 => {
            row.int("k", a as i32);
        }
        2 => {
            row.u64("k", a);
        }
        3 => {
            row.i64("k", a as i64);
        }
        4 => {
            row.hex("k", a as u32);
        }
        5 => {
            row.hex_u64("k", a);
        }
        6 => {
            row.hex_digits("k", a as u32, c);
        }
        7 => {
            row.hex_u64_digits("k", a, c);
        }
        8 => {
            row.hex64("k", a);
        }
        9 => {
            row.char("k", a as u8);
        }
        10 => {
            row.text("k", "word");
        }
        11 => {
            row.fixed("k", b, c);
        }
        12 => {
            row.general("k", b, c);
        }
        13 => {
            row.flag("k", a != 0);
        }
        14 => {
            row.ctext("k", CText::NULL);
        }
        15 => {
            row.key_indexed("slot", a as u32);
            row.append_u64(a);
        }
        16 => {
            row.key("turn");
            row.format_f64(c"%+.0f", b);
        }
        17 => {
            row.word("row");
            row.u64("a", a);
            row.separator(";");
            row.fixed("b", b, 3);
            let mark = row.mark();
            row.text("part", "abcdefghij");
            row.keep_whole(mark, 4);
            row.int("c", c);
            let mark = row.mark();
            row.text("tail", "0123456789");
            row.keep_whole_or_clear(mark, 2);
        }
        18 => {
            row.key_join("name", "_keyed");
            row.append_uint(a as u32);
            row.word_ctext(CText::of(c"end"));
        }
        _ => {}
    }
    row.length()
}

/// The ends of a row (C's status_end, status_end_or_negative, status_fits) after `x4_test_row`'s row 17.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_row_ends(out: *mut c_char, capacity: usize, a: u64, ends: *mut c_int) {
    let mut row = Row::begin_c(out, capacity);
    row.word("row");
    row.u64("a", a);
    let results = [row.end(), row.end_or_negative(), c_int::from(row.fits())];
    crate::ffi::slice_mut(ends, 3).copy_from_slice(&results);
}

/// Sort `count` pairs (key, tag) by key with UCRT's sort, as C's qsort with `(int)a->key - (int)b->key`.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_sort(items: *mut [u32; 2], count: usize) {
    let items = crate::ffi::slice_mut(items, count);
    crate::crt::sort(items, |a, b| (a[0] as i32).wrapping_sub(b[0] as i32));
}

/// The index bsearch finds for `key` among `count` sorted pairs; -1 none.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_search(items: *const [u32; 2], count: usize, key: u32) -> c_int {
    let items = crate::ffi::slice(items, count);
    match crate::crt::search(&key, items, |k, item| (*k as i32).wrapping_sub(item[0] as i32)) {
        Some(index) => index as c_int,
        None => -1,
    }
}

/// A Lua method through x4::lua: number(1), text(2), then pushes: the number doubled, a flag, nil, the text, and
/// a status row named "lua_test_status" built in a `capacity`-byte buffer (cut when small). Answers 5.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_lua(state: *mut c_void, capacity: usize) -> c_int {
    let mut lua = Lua::from_c(state);
    let number = lua.number(1);
    let mut text = [0u8; 32];
    let length = match lua.text(2) {
        Some(bytes) => {
            let n = bytes.len().min(text.len());
            text[..n].copy_from_slice(&bytes[..n]);
            n
        }
        None => 0,
    };
    lua.push_number(number * 2.0);
    lua.push_flag(number > 1.0);
    lua.push_nil();
    lua.push_text(&text[..length]);
    let mut out = [0u8; 256];
    let capacity = capacity.min(out.len());
    lua.push_status_row(c"lua_test_status", &mut out[..capacity], |row| {
        row.u64("number", crate::float::to_u64_c(number));
        row.chars("text", &text[..length]);
        row.end()
    });
    5
}

/// One math function of x4::math by number, for the bit comparison with the C unit's call.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_math(kind: c_int, x: f64, y: f64) -> f64 {
    use crate::math;
    match kind {
        0 => math::sin(x),
        1 => math::cos(x),
        2 => math::exp(x),
        3 => math::log(x),
        4 => math::pow(x, y),
        5 => math::atan2(x, y),
        6 => math::fmod(x, y),
        7 => math::floor(x),
        8 => math::sqrt(x),
        9 => math::acos(x),
        10 => math::fabs(x),
        11 => f64::from(math::sinf(x as f32)),
        12 => f64::from(math::sqrtf(x as f32)),
        _ => match x.partial_cmp(&y) {
            Some(Ordering::Less) => -1.0,
            _ => 0.0,
        },
    }
}

/// x4's occupied container of a stand-in entity (test_x4_rust.c compares it with x4/player.h's on the same objects).
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_occupied(entity: usize) -> usize {
    let found = crate::Address::new(entity).component().and_then(|object| object.occupied_container());
    found.map_or(0, |container| container.ptr() as usize)
}

/// Address's plain and interlocked word access on the test's word (5 at the start): the answers in bytes, from the
/// top: the plain load after a plain store of 7, two compare-exchanges' previous values, the SeqCst load.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_words(word: *mut u64) -> u64 {
    let at = crate::Address::new(word as usize);
    let first = at.load_plain::<u64>();
    at.store_plain::<u64>(7);
    let stored = at.load_plain::<u64>();
    let swapped = at.compare_exchange_u64(7, 9);
    let refused = at.compare_exchange_u64(7, 11);
    let last = at.load_seqcst_u64();
    (first << 32) | (stored << 24) | (swapped << 16) | (refused << 8) | last
}

/// Component::is_class_live on a stand-in object inside an access-violation guard: 1 or 0 its answer, 2 None (no
/// object, unreadable or NULL vtable), 3 the guard took an access violation, 4 another exception.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_is_class_live(object: usize, class_id: c_int) -> c_int {
    let answer = crate::guard::catch(crate::guard::Filter::AccessViolation, || {
        crate::Address::new(object).component().and_then(|component| component.is_class_live(class_id))
    });
    match answer {
        Ok(Some(is)) => c_int::from(is),
        Ok(None) => 2,
        Err(fault) if fault.code == 0xc000_0005 => 3,
        Err(_) => 4,
    }
}

/// image::text_is (base 0) or image::text_is_in(base) of a C string at a 9.00 RVA: 1 the bytes are there, else 0.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_text_is(base: usize, rva900: u32, text: *const c_char) -> c_int {
    // SAFETY: the C test passes a NUL-terminated string literal.
    let text = unsafe { core::ffi::CStr::from_ptr(text) };
    let is = if base == 0 {
        crate::image::text_is(rva900, text)
    } else {
        crate::image::text_is_in(crate::Address::new(base), rva900, text)
    };
    c_int::from(is)
}

/// The function at `entry` called through Address::as_c_fn with six arguments of UI guard shapes (an integer, two
/// strings, two f32, an f64: the last two on the stack); u64::MAX for a NULL entry.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_call_at(
    entry: usize,
    id: u64,
    first: *const c_char,
    second: *const c_char,
    x: f32,
    y: f32,
    z: f64,
) -> u64 {
    type Shape = extern "C" fn(u64, *const c_char, *const c_char, f32, f32, f64) -> u64;
    crate::Address::new(entry).as_c_fn::<Shape>().map_or(u64::MAX, |call| call(id, first, second, x, y, z))
}

/// Component::is_class_fn (live 0) or is_class_fn_live (live 1) of a stand-in object, called with the class: 1 or 0
/// its byte answer, 2 None (no object, unreadable or NULL vtable, NULL entry).
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_is_class_fn(object: usize, live: c_int, class_id: c_int) -> c_int {
    let entry = crate::Address::new(object).component().and_then(|component| {
        let found = if live != 0 { component.is_class_fn_live() } else { component.is_class_fn() };
        found.map(|is_class| (component, is_class))
    });
    entry.map_or(2, |(component, is_class)| c_int::from(is_class(component.ptr().cast(), class_id) != 0))
}

/// The test thread's entry: writes 41 into the record's first word, sets its event, releases its semaphore.
extern "system" fn test_thread_entry(record: crate::Address) -> u32 {
    use crate::thread::Handle;
    record.store_plain::<u64>(41);
    let event = Handle::from_raw(record.offset(8).load_plain::<usize>() as *mut c_void);
    let semaphore = Handle::from_raw(record.offset(16).load_plain::<usize>() as *mut c_void);
    let set = event.is_some_and(Handle::set);
    let released = semaphore.is_some_and(|handle| handle.release(1));
    u32::from(set) | (u32::from(released) << 1)
}

/// x4::thread on a C record of three words (answer, event, semaphore): one bit per step that answered as Windows
/// documents it, from bit 0: event, semaphore, suspended start with a 4 MB reservation, priority, resume, event
/// signalled, semaphore signalled, thread ended, reset event times out, all handles closed.
#[unsafe(no_mangle)]
pub extern "C" fn x4_test_threads(record: *mut u64) -> u64 {
    use crate::thread::{self, WAIT_FOREVER, WAIT_SIGNALLED, WAIT_TIMED_OUT};
    let at = crate::Address::new(record as usize);
    let event = thread::event_create(true, false);
    let semaphore = thread::semaphore_create(0, 2);
    at.offset(8).store_plain::<usize>(event.map_or(0, |handle| handle.raw() as usize));
    at.offset(16).store_plain::<usize>(semaphore.map_or(0, |handle| handle.raw() as usize));
    let flags = thread::STACK_RESERVATION | thread::START_SUSPENDED;
    let worker = thread::start(4 << 20, test_thread_entry, at, flags);
    let mut bits = u64::from(event.is_some()) | (u64::from(semaphore.is_some()) << 1);
    bits |= u64::from(worker.is_some()) << 2;
    let (Some(event), Some(semaphore), Some(worker)) = (event, semaphore, worker) else { return bits };
    bits |= u64::from(worker.set_priority(-1)) << 3;
    bits |= u64::from(worker.resume() == 1) << 4;
    bits |= u64::from(event.wait(WAIT_FOREVER) == WAIT_SIGNALLED) << 5;
    bits |= u64::from(semaphore.wait(WAIT_FOREVER) == WAIT_SIGNALLED) << 6;
    bits |= u64::from(worker.wait(WAIT_FOREVER) == WAIT_SIGNALLED) << 7;
    bits |= u64::from(event.reset() && event.wait(0) == WAIT_TIMED_OUT) << 8;
    thread::sleep(0);
    bits |= u64::from(event.close() && semaphore.close() && worker.close()) << 9;
    bits
}

/// Core B3i's two c_api forms, read back by test_x4_rust.c: a `constants` entry whose Rust const carries the C
/// name (FAQ S30: the getter must answer the value, not its own address) and a needs list in `state`; two entries
/// carry the #[c_define] marker (rust_shell.py's shell #define; the macro takes and ignores it).
mod threads;

/// Batch R2 part 2's calls (return-address entries, vtable entries, wide C calls, exports, near_in).
mod calls;

/// Batch R3's Windows calls (wait_any, heap, reserve/commit, UTF-16, files, SHA-256, status text).
mod os;

/// Batch R4's run-time-sized code regions, export table entries and C-heap blocks.
mod regions;

/// Batch R6's four-argument return-address entries, c_api return-address functions, scoped pool, heap, locks.
mod r6;

/// Batch R8's file calls (read, private write, flush, replacing move) and the one-stream SHA-256 hash.
mod files;

/// Batch R9's return-address entries of five to eight arguments.
mod r9;

mod views;

/// The thunks of `heap_search` with X4's registers (the engine's unit test asks).
pub mod heap;

mod b3i {
    use crate::facts::Function;
    use crate::module::Needs;

    /// A constant named exactly like the C side's name for it.
    const X4_TEST_S30: i64 = 0x5330;
    /// A double constant (compared by its bits).
    const X4_TEST_F64: f64 = 0.004;
    /// A float constant (compared by its bits).
    const X4_TEST_F32: f32 = -1.5;
    /// First stand-in X4 function of the test needs list.
    static TEST_FIRST: Function = Function::new(0x1000, 8, c"", c"test.first");
    /// Second stand-in X4 function of the test needs list.
    static TEST_SECOND: Function = Function::new(0x2000, 16, c"", c"test.second");
    /// The needs list C reads as `const x4_function *const [2]`.
    static TEST_NEEDS: Needs<2> = Needs([&TEST_FIRST, &TEST_SECOND]);

    crate::c_api! {
        module "x4/selftest" prefix x4_test_b3i;
        state { test_needs: Needs<2> = TEST_NEEDS; }
        constants {
            #[c_define] X4_TEST_S30 = X4_TEST_S30;
            #[c_define = "0.004"] X4_TEST_F64 = X4_TEST_F64;
            X4_TEST_F32 = X4_TEST_F32;
        }
    }
}

/// The hot-path core (CORE-REQUESTS "Hot-path cost"), read back by test_x4_rust.c: a `c_vars` entry over a C test
/// variable, the gate's own variables in place, thread-locals on the TEB's slots, the inline seed mix.
mod hot {
    use crate::ThreadLocal;
    use crate::c::{SRWLOCK, c_int};

    /// A thread-local allocated by the first test call (before the C test fills the first 64 Windows slots).
    static TEST_LOW: ThreadLocal<u64> = ThreadLocal::new(0x1234_5678_9abc_def0);
    /// A thread-local allocated after the C test filled the first 64 slots: an expansion slot.
    static TEST_HIGH: ThreadLocal<u32> = ThreadLocal::new(7);

    crate::c_api! {
        module "x4/selftest" prefix x4_test_hot;
        c_vars {
            test_word: u64 = "x4c_test_word";
            #[thread] test_thread_word: u64 = "x4c_test_thread_word";
            #[thread_own] test_records: [TestRecord; 19] = "x4c_test_records";
            test_lock: SRWLOCK = "x4c_test_lock";
        }
    }

    unsafe extern "C" {
        /// The address function c_vars links to (named here too, so rust_standalone.h traps it).
        safe fn x4_test_hot_c_test_word_at() -> *mut u64;
        /// The offset function the #[thread] entry links to (named here for rust_standalone.h too).
        safe fn x4_test_hot_c_test_thread_word_at() -> usize;
        /// The offset function of the #[thread_own] records (named here for rust_standalone.h too).
        safe fn x4_test_hot_c_test_records_at() -> usize;
        /// The address function of the C lock's entry (named here for rust_standalone.h too).
        safe fn x4_test_hot_c_test_lock_at() -> *mut crate::c::SRWLOCK;
    }

    /// C's lock through `c_vars` (CVar<SRWLOCK>): taken shared (`shared` nonzero) or exclusive around a call of C's
    /// `probe`, which answers what it could take of the same lock meanwhile; u64::MAX when the address is not C's.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_c_lock(shared: c_int, probe: extern "C" fn() -> u64) -> u64 {
        if test_lock.as_ptr() != x4_test_hot_c_test_lock_at() {
            return u64::MAX;
        }
        if shared != 0 { test_lock.with_shared(|| probe()) } else { test_lock.with_exclusive(|| probe()) }
    }

    /// Thread-local check `kind` (0: the low one, 1: the high one) on this thread: the value `before`, a set and
    /// get, Windows' own TlsGetValue reading the same slot; answers the Windows index, or u32::MAX on a difference.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_tls(kind: c_int, before: u64, value: u64) -> u32 {
        if kind == 0 {
            let index = TEST_LOW.windows_index();
            let fresh = TEST_LOW.get() == before;
            TEST_LOW.set(value);
            let same = TEST_LOW.get() == value
                && crate::tls::slot_by_windows(index) == value ^ 0x1234_5678_9abc_def0;
            if fresh && same { index } else { u32::MAX }
        } else {
            let index = TEST_HIGH.windows_index();
            let fresh = u64::from(TEST_HIGH.get()) == before;
            TEST_HIGH.set(value as u32);
            let same = TEST_HIGH.get() == value as u32
                && crate::tls::slot_by_windows(index) == u64::from(value as u32 ^ 7);
            if fresh && same { index } else { u32::MAX }
        }
    }

    /// `rounds` get-and-set steps of a thread-local (the cost C's `_Thread_local` step is compared with).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_tls_bench(rounds: u64) -> u64 {
        for _ in 0..rounds {
            TEST_LOW.set(TEST_LOW.get().wrapping_add(1));
        }
        TEST_LOW.get()
    }

    /// The C test variable through `c_vars`: adds `add` in place, answers the value read back.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_c_var(add: u64) -> u64 {
        assert!(test_word.as_ptr() == x4_test_hot_c_test_word_at(), "c_vars: another address");
        test_word.set(test_word.get().wrapping_add(add));
        test_word.get()
    }

    /// The C thread-local through a `#[thread]` c_vars entry on this thread: adds `add` in place, answers the value
    /// read back (u64::MAX when its address is not C's offset in this thread's block).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_c_thread_var(add: u64) -> u64 {
        let expected = crate::tls::static_block().offset(x4_test_hot_c_test_thread_word_at());
        if test_thread_word.as_ptr() != expected.as_c().cast::<u64>() {
            return u64::MAX;
        }
        test_thread_word.set(test_thread_word.get().wrapping_add(add));
        test_thread_word.get()
    }

    /// A per-thread record of the self-test (C's `x4c_test_record`): more than a TLS slot's 8 bytes.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct TestRecord {
        object: u64,
        company: u32,
        seq: u32,
    }
    crate::plain_struct!(TestRecord { object, company, seq });

    /// The module-owned thread-local records (`#[thread_own]`) on this thread: record `i` gets `add` on its object
    /// and one more seq in place, record 0 one more company through `modify`; answers record i's object (u64::MAX
    /// past the end or when the address is not C's offset in this thread's block).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_thread_records(i: usize, add: u64) -> u64 {
        let expected = crate::tls::static_block().offset(x4_test_hot_c_test_records_at());
        if test_records.as_ptr().cast::<u8>() != expected.as_c()
            || test_records.set_at(19, TestRecord::default())
        {
            return u64::MAX;
        }
        let Some(mut record) = test_records.at(i) else { return u64::MAX };
        record.object = record.object.wrapping_add(add);
        record.seq += 1;
        test_records.set_at(i, record);
        test_records.modify(|all| all[0].company += 1);
        test_records.at(i).map_or(u64::MAX, |r| r.object)
    }

    /// `rounds` get-and-set steps of the C thread-local through `#[thread]` c_vars (the cost compared with C's).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_c_thread_var_bench(rounds: u64) -> u64 {
        for _ in 0..rounds {
            test_thread_word.set(test_thread_word.get().wrapping_add(1));
        }
        test_thread_word.get()
    }

    /// The gate's variables as x4::gate reads them: tick, active, boot mode, boot phase, frame thread, in order.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_gate_vars(out: *mut u64) {
        let at = crate::Address::new(out as usize);
        at.store_plain::<u64>(crate::gate::tick());
        at.offset(8).store_plain::<u64>(u64::from(crate::gate::active()));
        at.offset(16).store_plain::<u64>(crate::gate::boot_mode() as u64);
        at.offset(24).store_plain::<u64>(crate::gate::boot_phase() as u64);
        at.offset(32).store_plain::<u64>(u64::from(crate::gate::frame_thread()));
    }

    /// guard::catch_copy of 8 bytes at `source` beside catch_scope's copy: bit 0 catch_copy copied, bit 1
    /// catch_scope copied, bit 2 both copied the same bytes.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_catch_copy(source: usize) -> u32 {
        use crate::guard::{self, Filter};
        let at = crate::Address::new(source);
        let mut one = [0u8; 8];
        let mut two = [0u8; 8];
        let a = guard::catch_copy(&mut one, at);
        let b = guard::catch_scope(Filter::AccessViolation, |scope| scope.copy(&mut two, at)).is_ok();
        u32::from(a) | (u32::from(b) << 1) | (u32::from(a && b && one == two) << 2)
    }

    /// image::load_value_in at `base` for a global at the 9.00 RVA `rva` (C's X4B: relocated per build); with
    /// `store` nonzero, image::store_value_in of `value` first.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_value_in(base: usize, rva: u32, store: c_int, value: u64) -> u64 {
        let global = crate::facts::Global { rva };
        if store != 0 {
            crate::image::store_value_in::<u64>(crate::Address::new(base), &global, value);
        }
        crate::image::load_value_in::<u64>(crate::Address::new(base), &global)
    }

    /// Plain accesses at `at` (any alignment, as C's `*(volatile uint64_t *)p`): stores `value` with
    /// Address::store_plain, answers Address::load_plain beside guard::Scope::read (u64::MAX when they differ).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_unaligned(at: usize, value: u64) -> u64 {
        let at = crate::Address::new(at);
        at.store_plain::<u64>(value);
        let plain = at.load_plain::<u64>();
        let scoped =
            crate::guard::catch_scope(crate::guard::Filter::AccessViolation, |scope| scope.read::<u64>(at));
        if matches!(scoped, Ok(read) if read == plain) { plain } else { u64::MAX }
    }

    /// image::expect_bytes(rva900, bytes[length]): the address of the bytes it answers.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_expect(rva900: u32, bytes: *const u8, length: usize) -> usize {
        crate::image::expect_bytes(rva900, crate::ffi::slice(bytes, length)).as_ptr() as usize
    }

    /// Address::compare_exchange_i32 then increment_i32 on the LONG at `at`: the CAS's previous value, the
    /// increment's new value in the high half.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_long(at: usize, expected: i32, new: i32) -> u64 {
        let at = crate::Address::new(at);
        let previous = at.compare_exchange_i32(expected, new);
        let next = at.increment_i32();
        (u64::from(next as u32) << 32) | u64::from(previous as u32)
    }

    /// Batch R11: Address::exchange_u64(value) then exchange_address(back) on the word at `at`: the first
    /// exchange's previous value (the second's is `value`, checked here: u64::MAX when it is not).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_exchange(at: usize, value: u64, back: usize) -> u64 {
        let at = crate::Address::new(at);
        let previous = at.exchange_u64(value);
        let second = at.exchange_address(crate::Address::new(back));
        if second.value() as u64 == value { previous } else { u64::MAX }
    }

    /// Batch R12: os::processors() (GetSystemInfo's dwNumberOfProcessors).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_processors() -> u32 {
        crate::os::processors()
    }

    /// Batch R13: guard::FrameWalk::from_c(context) then `steps` step_by_table: out[0..3] = rip, rsp, rbx; -1 when
    /// the CONTEXT is unreadable, else the steps taken.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_frame_walk_from_c(context: crate::Address, steps: i32, out: *mut u64) -> i32 {
        let Some(mut walk) = crate::guard::FrameWalk::from_c(context) else {
            return -1;
        };
        let mut taken = 0;
        while taken < steps && walk.step_by_table() {
            taken += 1;
        }
        let out = crate::ffi::slice_mut(out, 3);
        if out.len() == 3 {
            out.copy_from_slice(&[walk.rip(), walk.rsp(), walk.register(crate::Register::Rbx)]);
        }
        taken
    }

    /// stack::capture_rvas_below(0, window, end900, out[capacity]): the count.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_frames_below(
        window: usize,
        end900: u32,
        out: *mut u32,
        capacity: usize,
    ) -> usize {
        crate::stack::capture_rvas_below(0, window, end900, crate::ffi::slice_mut(out, capacity))
    }

    /// image::rva900_in(pointer, end900): the RVA, or u64::MAX for None.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_rva900_in(pointer: u64, end900: u32) -> u64 {
        crate::image::rva900_in(pointer, end900).map_or(u64::MAX, u64::from)
    }

    /// Rust's `lockstep_mix` (x4::lockstep::mix).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_mix(x: u64) -> u64 {
        crate::lockstep::mix(x)
    }

    /// Rust's `lockstep_seed` (x4::lockstep::seed).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_seed(
        domain: u64,
        tick: u64,
        actor: u64,
        stream: u64,
        ordinal: u64,
        detail: u64,
    ) -> u64 {
        crate::lockstep::seed(domain, tick, actor, stream, ordinal, detail)
    }
}

/// State entries spelled as C pointers over Addresses (CORE-REQUESTS "uint64_t * state entry", pilot_foot's
/// `const void *[3]`): C reads them through the state getters as `uint64_t *` and `const void *[3]`.
mod pointer_state {
    use core::ffi::c_void;

    use crate::Address;
    use crate::global::Cell;

    /// The test state: a word pointer and three handler pointers, both as Addresses.
    pub struct State {
        /// C's `uint64_t *` (test_x4_rust.c stores `&vt[1]` and reads it back).
        pub shadow: Cell<Address>,
        /// C's `const void *[3]`.
        pub handlers: Cell<[Address; 3]>,
    }

    /// The one test state.
    pub static STATE: State =
        State { shadow: Cell::new(Address::NULL), handlers: Cell::new([Address::NULL; 3]) };

    crate::c_api! {
        module "x4/selftest" prefix x4_test_ptrs;
        state { test_shadow: *mut u64 = STATE.shadow; test_handlers: [*const c_void; 3] = STATE.handlers; }
    }

    /// The Addresses Rust holds: `which` 0 the shadow pointer, 1..=3 a handler.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4_test_ptrs_read(which: u32) -> usize {
        match which {
            0 => STATE.shadow.get().value(),
            n => STATE.handlers.get()[(n - 1) as usize].value(),
        }
    }
}
