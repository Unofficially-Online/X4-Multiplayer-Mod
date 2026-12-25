//! The functions behind the stubs: X4's exports first, then the Lua C functions in the order X4 registers them. A
//! stub's number is its place here. Filled on the UI thread; read by every call.
use core::sync::atomic::{
    AtomicU16, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

/// Exports kept at most.
pub(super) const EXPORTS: usize = 3072;
/// Lua C functions kept at most.
const LUA: usize = 1024;
/// Every place.
pub(super) const ALL: usize = EXPORTS + LUA;

/// One function.
pub(super) struct Function {
    /// X4's function.
    pub(super) target: AtomicUsize,
    /// Its name (X4's own text), 0 while unknown.
    pub(super) name: AtomicUsize,
    /// Calls by X4's Lua during the UI move.
    pub(super) calls: AtomicU64,
    /// Steps with such a call.
    pub(super) steps: AtomicU64,
    /// The last such step.
    pub(super) step: AtomicU32,
    /// Calls by our probe during the UI move.
    pub(super) probe: AtomicU64,
    /// Calls outside the UI move.
    pub(super) outside: AtomicU64,
    /// What the wall does with it: `WAIT`, `LOCAL` or its place in `ASKS` + `ASK`.
    pub(super) class: AtomicU16,
    /// Answers ready when it was asked.
    pub(super) ready: AtomicU64,
    /// Verify: ready answers that differ from X4's own.
    pub(super) differ: AtomicU64,
    /// Verify: the first and the last step with such an answer (0 none).
    pub(super) differ_steps: [AtomicU32; 2],
    /// Helper: calls that had to wait for the main thread.
    pub(super) waits: AtomicU64,
}

/// Not known to be harmless: a helper waits for the main thread before it runs.
pub(super) const WAIT: u16 = 0;
/// Reaches nothing of the world: runs on the helper.
pub(super) const LOCAL: u16 = 1;
/// Gives nothing back and sets a value only the picture reads: a helper leaves it for the main thread.
pub(super) const LATER: u16 = 2;
/// The first of the exports answered ahead.
pub(super) const ASK: u16 = 3;

/// An empty place.
const fn none() -> Function {
    Function {
        target: AtomicUsize::new(0),
        name: AtomicUsize::new(0),
        calls: AtomicU64::new(0),
        steps: AtomicU64::new(0),
        step: AtomicU32::new(u32::MAX),
        probe: AtomicU64::new(0),
        outside: AtomicU64::new(0),
        class: AtomicU16::new(WAIT),
        ready: AtomicU64::new(0),
        differ: AtomicU64::new(0),
        differ_steps: [const { AtomicU32::new(0) }; 2],
        waits: AtomicU64::new(0),
    }
}
/// The functions by stub number.
pub(super) static FUNCTIONS: [Function; ALL] = [const { none() }; ALL];
/// Exports in use.
static N_EXPORTS: AtomicU32 = AtomicU32::new(0);
/// Lua C functions in use.
static N_LUA: AtomicU32 = AtomicU32::new(0);
/// Room of the address index (a power of two, twice the functions).
const INDEX: usize = 2 * LUA;
/// Lua C function address -> place + 1, open addressing.
static BY_ADDRESS: [AtomicU32; INDEX] = [const { AtomicU32::new(0) }; INDEX];

impl Function {
    /// An answer made ahead differs from X4's own in step `tick`.
    pub(super) fn differs(&self, tick: u64) {
        let [first, last] = &self.differ_steps;
        if self.differ.fetch_add(1, Relaxed) == 0 {
            first.store(tick as u32, Relaxed);
        }
        last.store(tick as u32, Relaxed);
    }
}

/// Exports in use.
pub(super) fn exports() -> u32 {
    N_EXPORTS.load(Acquire)
}

/// Lua C functions in use.
pub(super) fn lua_functions() -> u32 {
    N_LUA.load(Acquire)
}

/// Every place in use, exports first.
pub(super) fn used() -> impl Iterator<Item = usize> {
    (0..exports() as usize).chain(EXPORTS..EXPORTS + lua_functions() as usize)
}

/// Keep one more export; its number, None when full.
pub(super) fn add_export(target: usize, name: usize) -> Option<u32> {
    let n = N_EXPORTS.load(Relaxed);
    let place = FUNCTIONS.get(n as usize).filter(|_| (n as usize) < EXPORTS)?;
    place.target.store(target, Relaxed);
    place.name.store(name, Relaxed);
    N_EXPORTS.store(n + 1, Release);
    Some(n)
}

/// Where the search for `target` starts.
fn slot(target: usize) -> usize {
    (target >> 4).wrapping_mul(0x9e37_79b1) % INDEX
}

/// The number of the Lua C function `target`, kept now when it is new; None when full.
pub(super) fn lua_number(target: usize) -> Option<u32> {
    let mut at = slot(target);
    loop {
        match BY_ADDRESS[at].load(Acquire) {
            0 => break,
            found if FUNCTIONS[found as usize - 1].target.load(Relaxed) == target => return Some(found - 1),
            _ => at = (at + 1) % INDEX,
        }
    }
    let n = N_LUA.load(Relaxed);
    if n as usize >= LUA {
        return None;
    }
    let number = EXPORTS + n as usize;
    FUNCTIONS[number].target.store(target, Relaxed);
    N_LUA.store(n + 1, Release);
    BY_ADDRESS[at].store(number as u32 + 1, Release);
    Some(number as u32)
}

/// The name X4 gives function `number`, the first one it gets, and the class that goes with it.
pub(super) fn set_name(number: u32, name: usize, class: u16) {
    if let Some(function) = FUNCTIONS.get(number as usize)
        && function.name.compare_exchange(0, name, Relaxed, Relaxed).is_ok()
    {
        function.class.store(class, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same function keeps its number, another gets the next one, a name is given once.
    #[test]
    fn a_function_has_one_number() {
        let first = lua_number(0x1000).expect("room");
        assert_eq!(lua_number(0x1000), Some(first));
        assert_eq!(lua_number(0x1000 + 16 * INDEX), Some(first + 1));
        assert_eq!(lua_number(0x1000 + 16 * INDEX), Some(first + 1));
        set_name(first, 7, LOCAL);
        set_name(first, 8, ASK);
        let function = &FUNCTIONS[first as usize];
        assert_eq!((function.name.load(Relaxed), function.class.load(Relaxed)), (7, LOCAL));
        assert!(used().any(|n| n == first as usize));
    }
}
