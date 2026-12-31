//! A vtable's class bitmap, read from its pure IsRealClass stub without calling it (C: world_class_words,
//! world_class_has, world_class_flags).
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use x4::data::{class_id, component, image as image_facts};
use x4::{Address, Cell, image, mem};

use super::c_api::reader;
use super::state::STATE;
use super::types::{
    CLASS_CACHE, CLASS_DESTRUCTIBLE, CLASS_OBJECT, CLASS_POSITIONAL, CLASS_UNKNOWN, ClassCache,
};

/// Slots in the direct-mapped index hint cache into `STATE.classes.cache` (power of two).
const CLASS_HINT_SLOTS: usize = 1024;
/// Fibonacci multiplier used to spread vtable addresses across `CLASS_HINT` slots.
const CLASS_HINT_MIX: u64 = 0x9e37_79b9_7f4a_7c15;
/// Direct-mapped index hints into `STATE.classes.cache`; always validated against `STATE.classes`.
static CLASS_HINT: Cell<[u16; CLASS_HINT_SLOTS]> = Cell::new([0; CLASS_HINT_SLOTS]);

/// A thread is adding to `STATE.classes`: the census may run beside the frame thread (perf/pipe_checks), whose join
/// capture asks for classes too. The other one leaves its entry out; the flags are the same either way.
static ADDING: AtomicBool = AtomicBool::new(false);

/// Class tables whose bitmaps are kept: more than X4 has classes of objects.
const KNOWN_MAX: usize = 2048;
/// So many places in a row are looked at for one of them.
const KNOWN_TRIES: usize = 8;
/// A place nothing is kept in,
const FREE: usize = 0;
/// and one that is being written.
const WRITING: usize = 1;

/// A class table whose bitmap was read. X4 changes neither while it runs, and sector owners ask for the class of each object
/// they look at: the stub's sum, taken anew each time, was more than a third of their work (MEASURED, s89-save).
struct Known {
    /// Its address, `FREE` or `WRITING`.
    vtable: AtomicUsize,
    /// Its IsRealClass entry then.
    stub: AtomicUsize,
    /// The bitmap.
    words: [AtomicU32; 8],
}

/// Written once each, by any thread.
static KNOWN: [Known; KNOWN_MAX] = [const {
    Known {
        vtable: AtomicUsize::new(FREE),
        stub: AtomicUsize::new(0),
        words: [const { AtomicU32::new(0) }; 8],
    }
}; KNOWN_MAX];

/// The places of `known` for `vtable`, the first one first.
fn places(known: &[Known; KNOWN_MAX], vtable: usize) -> impl Iterator<Item = &Known> {
    let first = ((vtable as u64).wrapping_mul(CLASS_HINT_MIX) >> 53) as usize;
    (0..KNOWN_TRIES).map(move |i| &known[(first + i) % KNOWN_MAX])
}

/// The bitmap kept of `vtable` with this `stub`.
fn kept(known: &[Known; KNOWN_MAX], vtable: usize, stub: usize) -> Option<[u32; 8]> {
    let is = |own: &&Known| {
        own.vtable.load(Ordering::Acquire) == vtable && own.stub.load(Ordering::Relaxed) == stub
    };
    let own = places(known, vtable).find(is)?;
    Some(core::array::from_fn(|i| own.words[i].load(Ordering::Relaxed)))
}

/// Keep the bitmap `words` of `vtable` with this `stub`; with no place free it is read anew each time.
fn keep(known: &[Known; KNOWN_MAX], vtable: usize, stub: usize, words: &[u32; 8]) {
    let is_mine = |own: &&Known| {
        own.vtable.compare_exchange(FREE, WRITING, Ordering::Acquire, Ordering::Relaxed).is_ok()
    };
    let Some(own) = places(known, vtable).find(is_mine) else {
        return;
    };
    own.stub.store(stub, Ordering::Relaxed);
    for (to, &word) in own.words.iter().zip(words) {
        to.store(word, Ordering::Relaxed);
    }
    own.vtable.store(vtable, Ordering::Release);
}

/// Bytes of the stub body the pin covers.
const STUB_BYTES: usize = component::proposed::IS_REAL_CLASS_STUB_SIZE as usize;
/// The normalized stub body every verified pure IsRealClass stub shares (its rel32 zeroed).
const STUB_SHA: &core::ffi::CStr = c"95552e650460a140f624748f17306613061330a17be9794f9e1e1d21abfb2fa0";

/// One past the image's last byte, as an address value.
fn image_end() -> usize {
    image::address(image_facts::rva::END).value()
}

/// The image's first byte, as an address value (C: `image`).
pub fn image_start() -> usize {
    image::address(0).value()
}

/// Read the class bitmap (eight words, two bits per class ID) of `vtable`; false unless its IsRealClass entry
/// is a verified pure stub and every read succeeds.
pub fn words(vtable: usize, words: &mut [u32; 8]) -> bool {
    let reader = reader();
    let slot = component::slot::IS_REAL_CLASS.offset();
    if !(vtable >= image_start() && vtable <= image_end().wrapping_sub(slot + 8)) {
        return false;
    }
    let Some(function) = reader.read::<usize>(Address::new(vtable + slot)) else {
        return false;
    };
    if let Some(known) = kept(&KNOWN, vtable, function) {
        *words = known;
        return true;
    }
    let mut code = [0u8; STUB_BYTES];
    if !(function >= image_start()
        && function <= image_end().wrapping_sub(STUB_BYTES)
        && reader.read_into(Address::new(function), &mut code))
    {
        return false;
    }
    let at = component::proposed::IS_REAL_CLASS_STUB_DISPLACEMENT;
    let relative = i32::from_le_bytes([code[at], code[at + 1], code[at + 2], code[at + 3]]);
    code[at..at + 4].fill(0);
    let bitmap = function
        .wrapping_add(component::proposed::IS_REAL_CLASS_STUB_LEA_END as usize)
        .wrapping_add(relative as isize as usize);
    if mem::hash_ok(&code, STUB_SHA) && bitmap >= image_start() && bitmap <= image_end().wrapping_sub(32) {
        let mut bytes = [0u8; 32];
        if !reader.read_into(Address::new(bitmap), &mut bytes) {
            return false;
        }
        for (i, word) in words.iter_mut().enumerate() {
            *word = u32::from_le_bytes([bytes[4 * i], bytes[4 * i + 1], bytes[4 * i + 2], bytes[4 * i + 3]]);
        }
        keep(&KNOWN, vtable, function, words);
        return true;
    }
    false
}

/// Whether the bitmap marks class `klass` (C: world_class_has).
pub fn has(words: &[u32; 8], klass: u32) -> bool {
    klass < 128 && ((words[(klass / 16) as usize] >> (2 * (klass % 16))) & 3) != 0
}

/// The census's class flags of `vtable` (destructible, positional, object; CLASS_UNKNOWN when the bitmap does
/// not read), cached per vtable with an O(1) validated direct-mapped index hint.
pub fn flags(vtable: usize) -> u32 {
    let count = STATE.classes.count.get() as usize;
    let slot = ((vtable as u64).wrapping_mul(CLASS_HINT_MIX) >> 54) as usize & (CLASS_HINT_SLOTS - 1);
    let hint = usize::from(CLASS_HINT.at(slot));
    if hint < count {
        let cached = STATE.classes.cache.at(hint);
        if cached.vtable == vtable {
            return cached.flags;
        }
    }
    for i in 0..count {
        let cached = STATE.classes.cache.at(i);
        if cached.vtable == vtable {
            CLASS_HINT.set_at(slot, i as u16);
            return cached.flags;
        }
    }
    let mut flags = CLASS_UNKNOWN;
    let mut bitmap = [0u32; 8];
    if words(vtable, &mut bitmap) {
        let classes = [
            (component::proposed::CLASS_DESTRUCTIBLE, CLASS_DESTRUCTIBLE),
            (component::proposed::CLASS_POSITIONAL, CLASS_POSITIONAL),
            (class_id::proposed::OBJECT, CLASS_OBJECT),
        ];
        flags = 0;
        for (klass, flag) in classes {
            if has(&bitmap, klass) {
                flags |= flag;
            }
        }
    }
    if !ADDING.swap(true, Ordering::Acquire) {
        // The count may have grown since the search: an entry twice is harmless, one written over is not.
        let count = STATE.classes.count.get() as usize;
        if count < CLASS_CACHE {
            STATE.classes.cache.set_at(count, ClassCache { vtable, flags });
            STATE.classes.count.set(count as u32 + 1);
            CLASS_HINT.set_at(slot, count as u16);
        }
        ADDING.store(false, Ordering::Release);
    }
    flags
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::boxed::Box;

    use super::*;

    fn none() -> Box<[Known; KNOWN_MAX]> {
        let place = || Known {
            vtable: AtomicUsize::new(FREE),
            stub: AtomicUsize::new(0),
            words: [const { AtomicU32::new(0) }; 8],
        };
        let all: std::vec::Vec<Known> = (0..KNOWN_MAX).map(|_| place()).collect();
        all.into_boxed_slice().try_into().ok().expect("as many")
    }

    #[test]
    fn a_bitmap_is_kept_with_its_table_and_its_stub() {
        let known = none();
        let tables = || (1..=700).map(|i: usize| (0x1_4290_0000 + i * 0x1238, i * 16, [i as u32; 8]));
        assert!(tables().all(|(vtable, stub, _)| kept(&known, vtable, stub).is_none()));
        tables().for_each(|(vtable, stub, words)| keep(&known, vtable, stub, &words));
        let right =
            tables().filter(|&(vtable, stub, words)| kept(&known, vtable, stub) == Some(words)).count();
        assert!(right > 690, "{right}");
        // Another stub in the same table is another one's.
        assert!(tables().all(|(vtable, stub, _)| kept(&known, vtable, stub + 1).is_none()));
    }

    #[test]
    fn with_no_place_free_nothing_is_written_over() {
        let known = none();
        let vtable = 0x1_4290_0000;
        (0..KNOWN_TRIES).for_each(|stub| keep(&known, vtable, stub, &[stub as u32; 8]));
        keep(&known, vtable, 99, &[99; 8]);
        assert_eq!(kept(&known, vtable, 99), None);
        assert_eq!(kept(&known, vtable, 3), Some([3; 8]));
    }
}
