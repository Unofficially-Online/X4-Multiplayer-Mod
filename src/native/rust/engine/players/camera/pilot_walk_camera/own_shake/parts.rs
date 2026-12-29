//! The parts of X4's shake maker, each taken from the place in its own code where it uses it: the maker is one piece,
//! so its places are the same in every build, and the addresses in it are this X4's.
use core::ffi::CStr;

use x4::{Address, image};

use super::Pose;

/// X4 turns an effect into shakes: the jolt, the shakes, the two rumbles, the push in the zone.
pub const MAKER: u32 = 0x00d7_a340;

/// A pose at an address X4's vector code reads and writes.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct Aligned(pub Pose);

/// Where a component stands seen from another: component, out, time, other, 0.
type Relative = extern "C" fn(usize, *mut Aligned, f64, usize, u8) -> usize;
/// An effect's own strength.
type Strength = extern "C" fn(usize) -> f32;
/// Memory of X4's: bytes, three words it does not read, alignment.
type Allocate = extern "C" fn(usize, usize, usize, usize, u32) -> usize;
/// A curve: its memory, a word it does not read, from, to, begin, a word it does not read, three times.
type Curve = extern "C" fn(usize, usize, f32, f32, f64, usize, f64, f64, f64) -> usize;
/// A link: its memory, pose, next link, time, 0.
type Link = extern "C" fn(usize, *const Aligned, usize, f64, u32) -> usize;
/// Up to four shaking links in front of a camera's chain: the camera, pose, four numbers for the swing.
type Swing = extern "C" fn(usize, *const Aligned, f32, f32, f32, f32) -> usize;
/// A rumble at the end of one of the controller's lists: the list, the rumble.
type Rumbles = extern "C" fn(usize, *const usize);

/// X4's functions and tables.
#[derive(Clone, Copy)]
pub struct Parts {
    /// See the types.
    pub relative: Relative,
    /// See the types.
    pub strength: Strength,
    /// See the types.
    pub allocate: Allocate,
    /// See the types.
    pub curve: Curve,
    /// See the types.
    pub link: Link,
    /// See the types.
    pub swing: Swing,
    /// See the types.
    pub rumbles: Rumbles,
    /// The base classes' tables a jolt's memory gets before `link`: at +0x10, +8 and +0xa8.
    pub bases: [usize; 3],
    /// The jolt's own two tables, behind it.
    pub jolt: [usize; 2],
    /// X4's pointer to the controller.
    pub controller: Address,
}

/// `named_by` for the instruction at `at` in the maker.
fn named(at: usize, code: &[u8]) -> Option<Address> {
    named_by(image::address(MAKER).offset(at), code)
}

/// The four bytes behind the instruction `code` at `from`, as the address they name; None: another one stands there.
pub fn named_by(from: Address, code: &[u8]) -> Option<Address> {
    let mut bytes = [0; 8];
    let end = code.len() + size_of::<i32>();
    if !from.read_into(&mut bytes[..end]) || bytes[..code.len()] != *code {
        return None;
    }
    let distance = i32::from_le_bytes(bytes[code.len()..end].try_into().ok()?);
    Some(Address::new(from.offset(end).value().wrapping_add_signed(distance as isize)))
}

/// `call`.
const CALL: [u8; 1] = [0xe8];
/// `lea rax, [rip + ...]`.
const TABLE: [u8; 3] = [0x48, 0x8d, 0x05];
/// `mov rax, [rip + ...]`.
const LOAD: [u8; 3] = [0x48, 0x8b, 0x05];

/// Instructions of the maker that say where a number stands (in the effect, its shake, a list's entry, a link, the
/// controller), as studied.
const FIELDS: [(usize, &[u8]); 13] = [
    (0x069, &[0x48, 0x8b, 0xb1, 0x98, 0x02, 0x00, 0x00]), // the effect's definition
    (0x084, &[0x48, 0x8b, 0xb6, 0xe8, 0x00, 0x00, 0x00]), // its shake
    (0x181, &[0xf3, 0x0f, 0x59, 0x4e, 0x04]),             // how fast it fades
    (0x1de, &[0x80, 0x7e, 0x28, 0x00]),                   // whether there is a jolt
    (0x207, &[0x0f, 0x59, 0x76, 0x30]),                   // its four strengths
    (0x20b, &[0xf3, 0x44, 0x0f, 0x10, 0x4e, 0x48]),       // its times
    (0x36f, &[0x4c, 0x89, 0xa3, 0x90, 0x00, 0x00, 0x00]), // a link's curve
    (0x37e, &[0x4c, 0x8b, 0x66, 0x08]),                   // the list of shakes
    (0x3d2, &[0x80, 0x7b, 0x50, 0x00]),                   // whether one is thrown
    (0x970, &[0x48, 0x83, 0xc3, 0x60]),                   // from one to the next
    (0x99f, &[0x4c, 0x8b, 0x6e, 0x10]),                   // the first rumble
    (0xa07, &[0x48, 0x81, 0xc1, 0x88, 0x91, 0x00, 0x00]), // its list in the controller
    (0xa82, &[0x48, 0x81, 0xc1, 0x78, 0x91, 0x00, 0x00]), // the second one's
];

impl Parts {
    /// All of them, or what is not as studied.
    pub fn find() -> Result<Self, &'static CStr> {
        if image::base().is_null() || !image::mapped(MAKER) {
            return Err(c"x4");
        }
        let is_there = |&(at, bytes): &(usize, &[u8])| {
            let mut held = [0; 8];
            image::address(MAKER).offset(at).read_into(&mut held[..bytes.len()])
                && held[..bytes.len()] == *bytes
        };
        if !FIELDS.iter().all(is_there) {
            return Err(c"fields");
        }
        Self::named().ok_or(c"calls")
    }

    /// The addresses out of the maker's own calls.
    fn named() -> Option<Self> {
        let table = |at| named(at, &TABLE).map(Address::value);
        Some(Self {
            relative: named(0x130, &CALL)?.as_c_fn()?,
            strength: named(0x098, &CALL)?.as_c_fn()?,
            allocate: named(0x22a, &CALL)?.as_c_fn()?,
            curve: named(0x2c7, &CALL)?.as_c_fn()?,
            link: named(0x33a, &CALL)?.as_c_fn()?,
            swing: named(0x96b, &CALL)?.as_c_fn()?,
            rumbles: named(0xa15, &CALL)?.as_c_fn()?,
            bases: [table(0x2d4)?, table(0x2df)?, table(0x2ea)?],
            jolt: [table(0x33f)?, table(0x351)?],
            controller: named(0x9a8, &LOAD)?,
        })
    }
}
