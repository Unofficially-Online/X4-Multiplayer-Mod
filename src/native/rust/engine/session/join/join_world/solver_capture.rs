//! SOLVER, PCSV and BULLET (session/join/join_world/solver.h): an Agent's or a PlayerController's motion solver
//! block with its pointers made relative and this process's addresses marked, the ship's PlayerController, and the
//! census of the bullets in flight walked through X4's component registry. Every X4 read goes through the join's
//! reader. Kept C, reached by import: the scratch records (join_watch reads join_solver_scratch by name; a SOLVER
//! record is ~100 KB, never on the Rust stack), the memory query and replaceable callbacks (join_mapped /
//! join_mapped_low and set join_low_heap), the dormant count, the test registry and its block
//! size, and every counter and capacity.

use x4::Address;
use x4::c::*;
use x4::{image, os};

use super::agent_state::{AGENT_SOLVER, CONTROLLER, PSLOT_VTABLE, SPLINE_VTABLE};
use super::c_api::{self, Tables};
use super::records::*;
use super::route_capture;
use super::shapes_flight::STEER_VTABLE;

/// A solver qword that was an address of the session's own memory (C's JOIN_SOLVER_HEAP, version 12).
pub const SOLVER_HEAP: u64 = 0x8000_0000_0000_0007;
/// SOLVER: an active (steering or spline) model's solver (C's JOIN_SOLVER_ACTIVE).
pub const SOLVER_ACTIVE: u32 = 1;
/// The dormant (linear model) solvers one capture takes at most (C's JOIN_SOLVER_DORMANT).
pub const SOLVER_DORMANT: u32 = 256;
/// A PlayerController's own motion solver block (C's JOIN_PCSV_AT).
pub const PCSV_AT: usize = 0x3b0;
/// BULLET: a zone without a portable ID, keyed by its runtime ID (C's JOIN_BULLET_ZONE_RUNTIME).
pub const BULLET_ZONE_RUNTIME: u64 = 1 << 63;
/// U::Bullet's vtable (C's JOIN_BULLET_VTABLE).
pub const BULLET_VTABLE: u32 = x4::data::bullet::global::VTABLE.rva;
/// A bullet's shooter (C's JOIN_BULLET_SHOOTER).
pub const BULLET_SHOOTER: usize = 0x2a0;
/// A bullet's linear movement controller's vtable: its 0xb0 bytes are read, of another kind the first 0x60 (C's
/// JOIN_BULLET_LINEAR).
pub const BULLET_LINEAR: u32 = x4::data::linear_velocity_controller::global::VTABLE.rva;
/// The controller of a shot that stands still (C's JOIN_BULLET_STATIC).
pub const BULLET_STATIC: u32 = x4::data::static_movement_controller::global::VTABLE.rva;
/// A beam's: the length that grows, around the beam's own controller (C's JOIN_BULLET_SCALE).
pub const BULLET_SCALE: u32 = 0x2c3_f258;
/// The beam's own: it turns the beam over its life (C's JOIN_BULLET_SWEEP).
pub const BULLET_SWEEP: u32 = 0x2ab_0ea0;
/// The controller another stands around (C's JOIN_BULLET_INNER).
pub const BULLET_INNER: usize = 0x80;
/// The bytes read of a static or beam movement controller.
const MOTION_SHORT: usize = 0x60;
/// U::Macro's vtable; its name an MSVC string (C's JOIN_MACRO_VTABLE).
pub const MACRO_VTABLE: u32 = x4::data::r#macro::global::VTABLE.rva;
/// A component's macro.
const COMPONENT_MACRO: usize = 0x60;
/// The macro's name: the MSVC string's inline bytes, or its pointer from capacity 16 on.
const MACRO_NAME: usize = 0x20;
/// The name's length.
const MACRO_LENGTH: usize = 0x30;
/// The name's capacity.
const MACRO_CAPACITY: usize = 0x38;
/// A component's parent (C's JOIN_PARENT).
pub const PARENT: usize = 0x70;
/// X4's component registry (C's JOIN_REGISTRY).
pub const REGISTRY: u32 = x4::data::universe_id::global::MAP.rva;
/// The registry's 32 block pointers (C's JOIN_REGISTRY_BLOCKS).
pub const REGISTRY_BLOCKS: usize = 0x58;
/// The slots of one registry block.
const BLOCK_SLOTS: u32 = 1 << 20;
/// One registry bucket: three object pointers and a flags word.
const BUCKET: usize = 32;
/// The bucket's flags word: a nibble per slot from bit 16 (5 in it: live).
const BUCKET_FLAGS: usize = 0x1c;
/// The end of the image's span the solver's and a bullet's image pointers lie below (C's JOIN_FLIGHT_IMAGE).
const FLIGHT_IMAGE: u32 = image::IMAGE_SPAN;

/// The map's answer for a place it does not know (C's X4_NO_RVA).
const NO_PLACE: u64 = 0xffff_fff0;

/// The little-endian qword of `bytes` at `at`.
fn qword(bytes: &[u8], at: usize) -> usize {
    usize::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or_default())
}

/// The little-endian dword of `bytes` at `at`.
fn dword(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or_default())
}

/// The count of `data`'s qwords into itself made offsets, into the image 9.00 RVAs (C's join_relative): X4 of another
/// shop lays the same table at another place, so the sender's own RVA is one of its own only. Listed as
/// (offset / 8) << 1 | image when asked: cap + 1 when they do not fit, cap + 2 at a place the map does not know (the rest
/// raw). Without a list an unknown place is `NO_PLACE`.
fn relative(data: &mut [u8], self_at: u64, mut list: Option<&mut [u32]>, cap: u32) -> u32 {
    let n = data.len() as u64;
    let base = image::base() as u64;
    let end = image::p(FLIGHT_IMAGE) as u64;
    let mut count = 0u32;
    let mut at = 0usize;
    while at + 8 <= data.len() {
        let mut q = qword(data, at) as u64;
        let in_image = if q >= self_at && q < self_at.wrapping_add(n) {
            q -= self_at;
            0
        } else if q >= base && q < end {
            q = image::rva900_of(Address::new(q as usize)) as u64;
            if q == NO_PLACE && list.is_some() {
                return cap + 2;
            }
            1
        } else {
            at += 8;
            continue;
        };
        if let Some(list) = list.as_deref_mut() {
            if count == cap {
                return cap + 1;
            }
            list[count as usize] = (((at / 8) as u32) << 1) | in_image;
        }
        count += 1;
        data[at..at + 8].copy_from_slice(&q.to_le_bytes());
        at += 8;
    }
    count
}

/// SOLVER's order: by portable ID (C's join_solver_cmp).
pub fn solver_order(a: &SolverRecord, b: &SolverRecord) -> i32 {
    a.portable.cmp(&b.portable) as i32
}

/// C's JOIN_HEAPISH: an address of the 64-bit user space, 8-aligned, above 4 GiB.
fn heapish(q: u64) -> bool {
    (0x1_0000_0000..0x8000_0000_0000).contains(&q) && q & 7 == 0
}

/// A low qword that can be a heap block's address: 8-aligned, 64 KiB .. 4 GiB, not 64 KiB-aligned (a block lies
/// behind its segment's or heap's header) and not packed flags (every byte 0 or 1) (C's join_low_heapish).
fn low_heapish(q: u64) -> bool {
    if !(0x1_0000..0x1_0000_0000).contains(&q) || q & 7 != 0 || q & 0xffff == 0 {
        return false;
    }
    q.to_le_bytes().iter().any(|&b| b > 1)
}

/// The first list of the first axis of each switched controller in a solver, and how many axes that has: X4 builds the same
/// motion of three axes at +0x6a00, +0xb800 and +0x12cd0, and four of one axis at +0x3e0, +0x42e8, +0x105e0 and +0x17ad0.
const LISTS_AT: [(usize, usize); 7] =
    [(0x81c8, 3), (0xcfc8, 3), (0x14498, 3), (0xe28, 1), (0x4d30, 1), (0x11028, 1), (0x18518, 1)];

/// The solver block's only addresses of other memory: the lists {begin, end, capacity} of its controllers (`LISTS_AT`), two an
/// axis (C's join_solver_list_word). X4 keeps the roots of a curve there and empties the list before each search (READING,
/// 0xaf0e0): no state, and each PC's own. So all three words are marked, whatever they are. Marked only where they looked like
/// an address of ours, a capacity at the end of a page, or a round one, went to the joiner as it was: with no list there the
/// joiner's X4 then wrote a root to the address 0.
fn list_word(at: usize) -> bool {
    let mut axes =
        LISTS_AT.into_iter().flat_map(|(first, axes)| (0..axes).map(move |axis| first + axis * 0x4f0));
    axes.any(|list| at.wrapping_sub(list) < 24 || at.wrapping_sub(list + 0x1b0) < 24)
}

/// Two small numbers (each below 64 Ki: a pair of turn counters) or packed flags (every byte 0 or 1) that read as
/// an address above 4 GiB: (0, 1) is 0x100000000, and memory may lie there. Such a word outside the lists is the
/// ship's state and rides as it is; marked, the joiner kept its own counters (C's join_solver_number).
fn number(q: u64) -> bool {
    (q & 0xffff_0000 == 0 && q >> 48 == 0) || q & 0xfefe_fefe_fefe_fefe == 0
}

/// A solver block into `r` (C's join_solver_fill): own / image pointers relative and listed, own addresses
/// SOLVER_HEAP (Wine: below 4 GiB too); SOLVER_OVERFLOW, bytes raw past the list; SOLVER_UNKNOWN at a place of X4 the map
/// does not know. False: unreadable.
pub fn solver_fill(r: &mut SolverRecord, solver: Address) -> bool {
    let reader = c_api::reader();
    if !reader.read_into(solver, &mut r.data) {
        return false;
    }
    let self_at = solver.value() as u64;
    let count = relative(&mut r.data, self_at, Some(&mut r.pointer[..]), SOLVER_POINTERS as u32);
    if count as usize > SOLVER_POINTERS {
        if count as usize > SOLVER_POINTERS + 1 {
            r.flags |= SOLVER_UNKNOWN;
            c_api::count_solver_unknown();
        } else {
            r.flags |= SOLVER_OVERFLOW;
        }
        r.pointer.fill(0);
        // the raw bytes again; C does not ask whether they came
        let _ = reader.read_into(solver, &mut r.data);
        return true;
    }
    r.pointers = count;
    c_api::mapped_reset();
    let low = low_heap_on() != 0;
    let mut k = 0u32;
    let mut at = 0usize;
    while at + 8 <= SOLVER_BYTES {
        if k < count && (r.pointer[k as usize] >> 1).wrapping_mul(8) as usize == at {
            // a listed qword: an offset or an RVA now, not an address
            k += 1;
            at += 8;
            continue;
        }
        let q = qword(&r.data, at) as u64;
        let is_own = (heapish(q) && c_api::mapped(q)) || (low && low_heapish(q) && c_api::mapped_low(q));
        let is_listed = list_word(at);
        if is_listed || is_own && !(heapish(q) && number(q)) {
            r.data[at..at + 8].copy_from_slice(&SOLVER_HEAP.to_le_bytes());
            if is_own {
                c_api::count_solver_mapped();
            }
        }
        at += 8;
    }
    true
}

/// C's scratch SOLVER record set to zero, then borrowed.
fn solver_scratch() -> &'static mut SolverRecord {
    let at = c_api::solver_scratch();
    slice_mut(at.cast::<u8>(), core::mem::size_of::<SolverRecord>()).fill(0);
    &mut slice_mut(at, 1)[0]
}

/// The Agent's solver at T into SOLVER (none: nothing); a dormant one (a linear model's) only up to the cap. False
/// with C's note (C's join_capture_solver).
pub fn capture_solver(
    t: Tables,
    agent: Address,
    runtime: u64,
    portable: u64,
    kind: u32,
    cap: &mut u32,
) -> bool {
    let Some(solver) = c_api::reader().read::<usize>(agent.offset(AGENT_SOLVER)) else {
        return c_api::note_solver(portable, c"agent");
    };
    if solver == 0 {
        return true;
    }
    let active = kind == STEER_VTABLE || kind == SPLINE_VTABLE;
    if !active && c_api::solver_dormant() >= SOLVER_DORMANT {
        c_api::count_solver_over();
        return true;
    }
    let r = solver_scratch();
    r.portable = portable;
    r.kind = kind;
    r.flags = if active { SOLVER_ACTIVE } else { 0 };
    if !solver_fill(r, Address::new(solver)) {
        return c_api::note_solver(portable, c"data");
    }
    if !t.push_solver(cap, r) {
        return c_api::note_text(c"memory");
    }
    if active {
        c_api::t1x_add(runtime, portable);
    } else {
        c_api::solver_dormant_add();
    }
    true
}

/// PCSV: a PlayerController's own motion solver into the table by the ship's portable ID (C's join_capture_pcsv).
pub fn capture_pcsv(t: Tables, controller: Address, portable: u64) -> bool {
    let r = solver_scratch();
    r.portable = portable;
    r.kind = PSLOT_VTABLE;
    if !solver_fill(r, controller.offset(PCSV_AT)) {
        return c_api::note_pcsv_data(portable);
    }
    t.push_pcsv(r) || c_api::note_text(c"memory")
}

/// The ship's PlayerController (X4's or a slot's vtable copy), NULL for any other controller (C's
/// join_pcsv_controller).
pub fn pcsv_controller(object: Address) -> Address {
    let reader = c_api::reader();
    if object.is_null() {
        return Address::NULL;
    }
    let Some(controller) = reader.read::<usize>(object.offset(CONTROLLER)).filter(|&c| c != 0) else {
        return Address::NULL;
    };
    let Some(vtable) = reader.read::<usize>(Address::new(controller)) else {
        return Address::NULL;
    };
    if c_api::canonical_vtable(vtable) == image::address(PSLOT_VTABLE).value() {
        Address::new(controller)
    } else {
        Address::NULL
    }
}

/// A bullet's macro name into `out` (BULLET_MACRO bytes; on a refused name all zero, else only the name's bytes
/// written): false when it cannot be read or holds a byte outside 33..126 (C's join_bullet_macro).
pub fn bullet_macro(bullet: Address, out: &mut [u8]) -> bool {
    let reader = c_api::reader();
    let Some(name) = reader.read::<usize>(bullet.offset(COMPONENT_MACRO)).filter(|&m| m != 0) else {
        return false;
    };
    let name = Address::new(name);
    if reader.read::<usize>(name) != Some(image::address(MACRO_VTABLE).value()) {
        return false;
    }
    let length = reader.read::<u64>(name.offset(MACRO_LENGTH)).unwrap_or(0);
    if length == 0 || length >= BULLET_MACRO as u64 {
        return false;
    }
    let capacity = reader.read::<u64>(name.offset(MACRO_CAPACITY)).unwrap_or(0);
    if capacity < length {
        return false;
    }
    let mut data = name.offset(MACRO_NAME);
    if capacity >= 16 {
        match reader.read::<usize>(data) {
            Some(d) if d != 0 => data = Address::new(d),
            _ => return false,
        }
    }
    let length = length as usize;
    let name_bytes = &mut out[..length];
    if !reader.read_into(data, name_bytes) || name_bytes.iter().any(|&b| !(33..=126).contains(&b)) {
        out[..BULLET_MACRO].fill(0);
        return false;
    }
    true
}

/// A growing shot's motion behind its first 0x60 bytes: from +0x90 the length's start, value, growth and end, below
/// them the controller inside. A beam's own one at its own offsets (+0x60 the sweep's start, +0x80 the wobble, the
/// sweep's angle and its life), and the flag; of a shot that stands still (a railgun's) the place and turn, three
/// floats of each vector.
fn beam(motion: Address, out: &mut [u8; BULLET_MOTION]) -> u32 {
    let reader = c_api::reader();
    for (from, to) in [(0x60, 0x90), (0x98, 0x98), (0xa8, 0xa0), (0xb8, 0xa8)] {
        if !reader.read_into(motion.offset(from), &mut out[to..to + 8]) {
            return 0;
        }
    }
    let inner = reader.read::<usize>(motion.offset(BULLET_INNER)).unwrap_or(0);
    if inner == 0 {
        return 0;
    }
    let inner = Address::new(inner);
    let vtable = reader.read::<usize>(inner);
    if vtable == Some(image::address(BULLET_STATIC).value()) {
        for (i, vector) in out[0x60..0x90].chunks_exact_mut(12).enumerate() {
            reader.read_into(inner.offset(0x10 + 16 * i), vector);
        }
    }
    if vtable != Some(image::address(BULLET_SWEEP).value()) {
        return 0;
    }
    if !reader.read_into(inner.offset(0x60), &mut out[0x60..0x68])
        || !reader.read_into(inner.offset(0x80), &mut out[0x80..0x8c])
    {
        return 0;
    }
    BULLET_BEAM
}

/// One bullet into BULLET (C's join_capture_bullet); the unreadable counted in bullet_fault, not failing the save.
/// zone: its parent's key; position: its registry slot (ID order, as on every client); index: set after the sort.
fn capture_bullet(t: Tables, child: Address, slot: u32, cap: &mut u32) {
    let reader = c_api::reader();
    let at = c_api::bullet_scratch();
    slice_mut(at.cast::<u8>(), core::mem::size_of::<BulletRecord>()).fill(0);
    let r = &mut slice_mut(at, 1)[0];
    if !reader.read_into(child, &mut r.bullet) {
        c_api::count_bullet_fault();
        return;
    }
    let parent = qword(&r.bullet, PARENT);
    let zone = if parent != 0 { reader.read::<u64>(Address::new(parent).offset(8)).unwrap_or(0) } else { 0 };
    if zone == 0 {
        c_api::count_bullet_fault();
        return;
    }
    r.zone = c_api::portable_key(zone);
    if r.zone == 0 {
        r.zone = zone | BULLET_ZONE_RUNTIME;
        c_api::count_bullet_unkeyed();
    }
    r.position = slot;
    let shooter = qword(&r.bullet, BULLET_SHOOTER);
    if shooter != 0 {
        if let Some(id) = reader.read::<u64>(Address::new(shooter.wrapping_add(8))) {
            r.shooter = route_capture::route_portable(id, &mut r.flags, 0);
        }
    } else {
        r.flags |= BULLET_NO_SHOOTER;
    }
    if !bullet_macro(child, slice_mut(r.macro_name.as_mut_ptr().cast::<u8>(), BULLET_MACRO)) {
        r.flags |= BULLET_NO_MACRO;
    }
    let motion = qword(&r.bullet, CONTROLLER);
    let base = image::base() as usize;
    let vtable = if motion != 0 { reader.read::<usize>(Address::new(motion)) } else { None };
    match vtable {
        Some(v) if v >= base && v < image::p(FLIGHT_IMAGE) as usize => {
            let bytes = if v == image::address(BULLET_LINEAR).value() { BULLET_MOTION } else { MOTION_SHORT };
            r.motion_kind = image::rva900_of(Address::new(v)) as u32;
            if reader.read_into(Address::new(motion), &mut r.motion[..bytes]) {
                relative(&mut r.motion[..bytes], motion as u64, None, 0);
                if r.motion_kind == BULLET_SCALE {
                    r.flags |= beam(Address::new(motion), &mut r.motion);
                }
            } else {
                r.motion.fill(0);
            }
        }
        _ => r.flags |= BULLET_NO_MOTION,
    }
    relative(&mut r.bullet, child.value() as u64, None, 0);
    if !t.push_bullet(cap, r) {
        c_api::count_bullet_fault();
    }
}

/// Every live U::Bullet of X4's component registry (a test's when set): bullets are in no zone's children. By slot,
/// so in runtime ID order, the same on every client (C's join_capture_bullets).
pub fn capture_bullets(t: Tables, cap: &mut u32) {
    let reader = c_api::reader();
    let mut registry = c_api::bullet_registry();
    if registry == 0 {
        registry = reader.read::<usize>(image::address(REGISTRY)).unwrap_or(0);
        if registry == 0 {
            c_api::count_bullet_fault();
            return;
        }
    }
    let slots = c_api::bullet_block_slots();
    let bullet_vtable = image::address(BULLET_VTABLE).value();
    for b in 0..32u32 {
        let at = Address::new(registry.wrapping_add(REGISTRY_BLOCKS + 8 * b as usize));
        let Some(block) = reader.read::<usize>(at) else {
            c_api::count_bullet_fault();
            return;
        };
        if block == 0 {
            continue;
        }
        c_api::count_bullet_blocks();
        let buckets = slots.wrapping_add(2) / 3;
        for k in 0..buckets {
            let mut bucket = [0u8; BUCKET];
            if !reader.read_into(Address::new(block.wrapping_add(k as usize * BUCKET)), &mut bucket) {
                c_api::count_bullet_fault();
                break;
            }
            let flags = dword(&bucket, BUCKET_FLAGS);
            for e in 0..3u32 {
                if k * 3 + e >= slots {
                    break;
                }
                let nibble = flags >> (16 + 4 * e) & 15;
                if nibble & 5 != 5 {
                    continue;
                }
                let object = qword(&bucket, 8 * e as usize);
                if object == 0 {
                    continue;
                }
                c_api::count_bullet_live();
                let Some(vtable) = reader.read::<usize>(Address::new(object)) else {
                    c_api::count_bullet_fault();
                    continue;
                };
                if vtable == bullet_vtable {
                    capture_bullet(t, Address::new(object), b * BLOCK_SLOTS + k * 3 + e, cap);
                }
            }
        }
    }
}

/// Windows committed pages.
pub const COMMITTED: u32 = 0x1000;
/// A private allocation, excluding image and mapped file views.
pub const PRIVATE: u32 = 0x20000;
/// Pages without read access.
pub const NO_ACCESS: u32 = 1;
/// A read would trip a guard page.
pub const GUARD: u32 = 0x100;

/// Cache the Wine export check once and preserve explicit settings supplied by the C tests.
pub fn low_heap_on() -> c_int {
    if c_api::low_heap.get() < 0 {
        let module = (*b"ntdll.dll\0").map(u16::from);
        c_api::low_heap.set(flag(os::export(&module, c"wine_get_version").is_some()));
    }
    c_api::low_heap.get()
}

/// The normal and private lookups cache separate half-open regions until the next solver capture.
pub fn mapped(q: u64, private: bool) -> bool {
    let (lo, hi) = if private {
        (&c_api::private_lo, &c_api::private_hi)
    } else {
        (&c_api::mapped_lo, &c_api::mapped_hi)
    };
    if q >= lo.get() && q < hi.get() {
        return true;
    }
    let (mut base, mut size, mut state, mut kind, mut protect) = (0, 0, 0, 0, 0);
    if c_api::query_region_c(q, &mut base, &mut size, &mut state, &mut kind, &mut protect) == 0
        || state != COMMITTED
        || (private && kind != PRIVATE)
        || protect == 0
        || protect & (NO_ACCESS | GUARD) != 0
    {
        return false;
    }
    lo.set(base as u64);
    hi.set(lo.get().wrapping_add(size as u64));
    true
}
