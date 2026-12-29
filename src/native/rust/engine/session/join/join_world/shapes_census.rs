//! The package's shape checks of the census sections (C's join_solver_shape, join_bullet_shape, join_grav_shape,
//! join_gravn_shape, join_gravp_shape, join_gravq_shape, join_jobe_shape, join_evqt_shape, join_gravd_shape,
//! join_viewk_shape and join_hwcf_shape) and the record orders they test (C's join_bullet_cmp, join_gravn_cmp,
//! join_gravp_cmp, join_gravd_cmp, join_evqt_cmp, which the captures sort by too). Every comparison is C's, in
//! C's order; u32 arithmetic wraps where C's does.
use core::cmp::Ordering;

use x4::c::c_char;

use super::records::*;
use super::solver_capture::BULLET_SCALE;

/// An Agent's flight memory ends below the image's end (C's JOIN_FLIGHT_IMAGE, the image span).
const FLIGHT_IMAGE: u64 = x4::image::IMAGE_SPAN as u64;
/// The active Gravidar unit's vtable (C's JOIN_GRAV_ACTIVE_VT).
pub const GRAV_ACTIVE_VT: u32 = x4::data::active_gravidar_unit::global::VTABLE.rva;
/// The passive Gravidar unit's vtable (C's JOIN_GRAV_PASSIVE_VT).
pub const GRAV_PASSIVE_VT: u32 = x4::data::gravidar_unit::global::VTABLE.rva;

/// C's `x < y ? -1 : x > y` as -1, 0, 1.
fn sign<T: Ord>(x: T, y: T) -> i32 {
    match x.cmp(&y) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// join_bullet_cmp: by zone, then position.
pub fn bullet_order(x: &BulletRecord, y: &BulletRecord) -> i32 {
    if x.zone != y.zone { sign(x.zone, y.zone) } else { sign(x.position, y.position) }
}

/// join_gravn_cmp: by sector, zone, neighbour.
pub fn gravn_order(x: &GravnRecord, y: &GravnRecord) -> i32 {
    if x.sector != y.sector {
        sign(x.sector, y.sector)
    } else if x.zone != y.zone {
        sign(x.zone, y.zone)
    } else {
        sign(x.neighbour, y.neighbour)
    }
}

/// join_gravp_cmp: by portable ID, then view.
pub fn gravp_order(x: &GravpRecord, y: &GravpRecord) -> i32 {
    if x.portable != y.portable { sign(x.portable, y.portable) } else { sign(x.rel, y.rel) }
}

/// join_gravd_cmp: by ship, then view.
pub fn gravd_order(x: &GravdRecord, y: &GravdRecord) -> i32 {
    if x.portable != y.portable { sign(x.portable, y.portable) } else { sign(x.rel, y.rel) }
}

/// join_evqt_cmp: by portable ID, class, time (as doubles; unordered or equal values by their bits), place.
pub fn evqt_order(x: &EvqtRecord, y: &EvqtRecord) -> i32 {
    if x.portable != y.portable {
        return sign(x.portable, y.portable);
    }
    if x.cls != y.cls {
        return sign(x.cls, y.cls);
    }
    if x.time != y.time {
        let (p, q) = (f64::from_bits(x.time), f64::from_bits(y.time));
        return if p < q {
            -1
        } else if p > q {
            1
        } else if x.time < y.time {
            -1
        } else {
            1
        };
    }
    sign(x.index, y.index)
}

/// join_solver_shape: SOLVER by portable ID; known flags, its pointer list in offset order with each value in
/// range, the rest of the list 0.
pub fn solver(s: &[SolverRecord]) -> bool {
    for (i, r) in s.iter().enumerate() {
        if r.portable == 0
            || (i > 0 && r.portable <= s[i - 1].portable)
            || (r.flags & !7) != 0
            || r.reserved != 0
            || r.pointers as usize > SOLVER_POINTERS
            || ((r.flags & (SOLVER_OVERFLOW | SOLVER_UNKNOWN)) != 0 && r.pointers != 0)
        {
            return false;
        }
        for (k, &e) in r.pointer.iter().enumerate() {
            if k >= r.pointers as usize {
                if e != 0 {
                    return false;
                }
                continue;
            }
            // C's uint32_t at = (e >> 1) * 8u, wrapping, and its at + 8u.
            let offset = (e >> 1).wrapping_mul(8);
            if offset.wrapping_add(8) as usize > SOLVER_BYTES
                || (k > 0 && (e >> 1) <= (r.pointer[k - 1] >> 1))
            {
                return false;
            }
            // Declared: an offset of 0xfffffff8 passes C's wrapped test and C reads 8 bytes 4 GiB past the
            // record (undefined); Rust refuses it.
            let at = offset as usize;
            let Some(bytes) = r.data.get(at..at + 8) else { return false };
            let q = u64::from_ne_bytes(bytes.try_into().expect("8 bytes"));
            if q >= (if (e & 1) != 0 { FLIGHT_IMAGE } else { SOLVER_BYTES as u64 }) {
                return false;
            }
        }
    }
    true
}

/// A macro name's character is printable and not a space (C's signed char test 33..126: the bytes above 127 are
/// negative there, so the same set as these unsigned bytes).
fn macro_char_ok(c: c_char) -> bool {
    (33..=126).contains(&(c as u8))
}

/// join_bullet_shape: BULLET by (zone, position), index counting each zone's bullets; known flags; a shooter
/// only without its bit; a macro name of printable characters, 0 behind it, none with its bit.
pub fn bullet(s: &[BulletRecord]) -> bool {
    for (i, r) in s.iter().enumerate() {
        let same = i > 0 && r.zone == s[i - 1].zone;
        if r.zone == 0
            || (i > 0 && bullet_order(&s[i - 1], r) >= 0)
            || r.index != (if same { s[i - 1].index.wrapping_add(1) } else { 0 })
            || (r.flags & !15) != 0
            || ((r.flags & BULLET_NO_SHOOTER) != 0 && r.shooter != 0)
            || ((r.flags & BULLET_NO_MOTION) != 0 && r.motion_kind != 0)
            || ((r.flags & BULLET_BEAM) != 0 && r.motion_kind != BULLET_SCALE)
        {
            return false;
        }
        let mut length = 0;
        while length < BULLET_MACRO && r.macro_name[length] != 0 {
            if !macro_char_ok(r.macro_name[length]) {
                return false;
            }
            length += 1;
        }
        if length == BULLET_MACRO || (length == 0) != ((r.flags & BULLET_NO_MACRO) != 0) {
            return false;
        }
        if r.macro_name[length..].iter().any(|&c| c != 0) {
            return false;
        }
    }
    true
}

/// join_grav_shape: GRAV by portable ID with known kinds and flags, GRAVC exactly each unit's counted contacts,
/// GRAVS by kind then index with the cursor once, last.
pub fn grav(g: &[GravRecord], c: &[GravcRecord], s: &[GravsRecord]) -> bool {
    // A passive or uncarried unit has no contacts; a contact 0 only with its flag. GRAVS: sources counted from 0,
    // known flags, SEEN and a value only on sectors, portable 0 only with its flag.
    let mut at = 0usize;
    for (i, r) in g.iter().enumerate() {
        let active = r.kind == GRAV_ACTIVE_VT;
        if r.portable == 0
            || (i > 0 && r.portable <= g[i - 1].portable)
            || (!active && r.kind != GRAV_PASSIVE_VT)
            || (r.flags & !3) != 0
            || ((r.flags & GRAV_ACTIVE) != 0) != active
        {
            return false;
        }
        for (l, &count) in (0u32..).zip(r.count.iter()) {
            if (!active || (r.flags & GRAV_UNCARRIED) != 0) && count != 0 {
                return false;
            }
            for k in 0..count {
                let Some(x) = c.get(at) else { return false };
                if x.portable != r.portable
                    || x.list != l
                    || x.index != k
                    || (x.flags & !3) != 0
                    || x.flags == 3
                    || x.reserved != 0
                    || (x.contact == 0) != ((x.flags & GRAVC_UNMAPPED) != 0)
                {
                    return false;
                }
                at += 1;
            }
        }
    }
    if at != c.len() {
        return false;
    }
    for (i, r) in s.iter().enumerate() {
        if r.kind == GRAVS_LISTED {
            // Behind the cursor, counted from 0, in the order of their keys.
            let Some(b) = i.checked_sub(1).map(|b| &s[b]) else { return false };
            let index = if b.kind == GRAVS_LISTED { b.index.wrapping_add(1) } else { 0 };
            if b.kind < GRAVS_CURSOR
                || r.portable == 0
                || r.value != 0
                || r.flags != 0
                || r.reserved != 0
                || r.index != index
                || (r.index != 0 && r.portable < b.portable)
            {
                return false;
            }
            continue;
        }
        if r.kind == GRAVS_CURSOR {
            if r.portable != 0
                || r.flags != 0
                || r.reserved != 0
                || r.index == 0
                || r.value >= u64::from(r.index)
                || s.get(i + 1).is_some_and(|b| b.kind != GRAVS_LISTED)
            {
                return false;
            }
            if i > 0 && s[i - 1].kind >= GRAVS_CURSOR {
                return false;
            }
            continue;
        }
        if r.kind > GRAVS_SECTOR
            || (r.flags & !3) != 0
            || r.reserved != 0
            || (r.portable == 0) != ((r.flags & GRAVS_UNMAPPED) != 0)
            || ((r.flags & GRAVS_SEEN) != 0 && r.kind != GRAVS_SECTOR)
            || ((r.kind != GRAVS_SECTOR || r.portable == 0) && r.value != 0)
        {
            return false;
        }
        if i > 0 && (r.kind < s[i - 1].kind || (r.kind == s[i - 1].kind && r.index <= s[i - 1].index)) {
            return false;
        }
        if r.kind != GRAVS_SECTOR
            && r.index != (if i > 0 && s[i - 1].kind == r.kind { s[i - 1].index.wrapping_add(1) } else { 0 })
        {
            return false;
        }
    }
    true
}

/// join_gravn_shape: sorted strictly by (sector, zone, neighbour), a sector and a zone, NONE alone for its zone
/// with neighbour 0, else a neighbour.
pub fn gravn(g: &[GravnRecord]) -> bool {
    for (i, r) in g.iter().enumerate() {
        if r.sector == 0
            || r.zone == 0
            || r.reserved != 0
            || (r.flags & !GRAVN_NONE) != 0
            || (r.neighbour == 0) != ((r.flags & GRAVN_NONE) != 0)
        {
            return false;
        }
        if i > 0 && gravn_order(&g[i - 1], r) >= 0 {
            return false;
        }
        let same_zone = |o: &GravnRecord| o.sector == r.sector && o.zone == r.zone;
        if (r.flags & GRAVN_NONE) != 0
            && ((i > 0 && same_zone(&g[i - 1])) || g.get(i + 1).is_some_and(same_zone))
        {
            return false;
        }
    }
    true
}

/// join_gravp_shape: GRAVP by (portable, rel), each once; rel 0 or 1, known flags, no bytes without a pose.
pub fn gravp(g: &[GravpRecord]) -> bool {
    g.iter().enumerate().all(|(i, r)| {
        r.portable != 0
            && r.rel <= 1
            && (r.flags & !GRAVP_PRESENT) == 0
            && !(i > 0 && gravp_order(&g[i - 1], r) >= 0)
            && ((r.flags & GRAVP_PRESENT) != 0 || r.pose.iter().all(|&b| b == 0))
    })
}

/// join_gravq_shape: by index from 0, known flags, a source without a portable ID only with UNMAPPED.
pub fn gravq(g: &[GravqRecord]) -> bool {
    g.iter().zip(0u32..).all(|(r, i)| {
        r.index == i && (r.flags & !3) == 0 && (r.portable == 0) == ((r.flags & GRAVQ_UNMAPPED) != 0)
    })
}

/// join_jobe_shape: at most one, known flags, a printable cursor shorter than the field, zero behind it.
pub fn jobe(j: &[JobeRecord]) -> bool {
    j.len() <= 1
        && j.iter().all(|r| {
            (r.flags & !7) == 0
                && (r.len as usize) < JOBE_CURSOR
                && r.cursor.iter().enumerate().all(|(k, &c)| {
                    let c = c as u8;
                    if k < r.len as usize { (33..=126).contains(&c) } else { c == 0 }
                })
        })
}

/// join_evqt_shape: sorted by (portable, class, time, place), known flags, a portable source exactly without
/// UNMAPPED, PAYLOAD never UNMAPPED.
pub fn evqt(v: &[EvqtRecord]) -> bool {
    v.iter().enumerate().all(|(i, r)| {
        (r.flags & !(EVQT_UNMAPPED | EVQT_RUNTIME | EVQT_PAYLOAD)) == 0
            && !((r.flags & EVQT_UNMAPPED) != 0 && (r.flags & (EVQT_RUNTIME | EVQT_PAYLOAD)) != 0)
            && (r.portable == 0) == ((r.flags & EVQT_UNMAPPED) != 0)
            && !(i > 0 && evqt_order(&v[i - 1], r) > 0)
    })
}

/// join_gravd_shape: by (ship, view) each once, view 0 or 1, known flags, a parent exactly without NONE or
/// UNMAPPED.
pub fn gravd(g: &[GravdRecord]) -> bool {
    g.iter().enumerate().all(|(i, r)| {
        r.portable != 0
            && r.rel <= 1
            && (r.flags & !3) == 0
            && r.flags != 3
            && (r.parent == 0) == (r.flags != 0)
            && !(i > 0 && gravd_order(&g[i - 1], r) >= 0)
    })
}

/// join_viewk_shape: by (component, view) each once, view 0 or 1, known flags, UNREAD without children; VIEWKC
/// exactly each record's children in order, a child 0 exactly under UNMAPPED.
pub fn viewk(k: &[ViewkRecord], c: &[ViewkcRecord]) -> bool {
    let mut j = 0usize;
    for (i, r) in k.iter().enumerate() {
        if r.portable == 0
            || r.rel > 1
            || (r.flags & !3) != 0
            || r.count > VIEWK_CHILDREN
            || ((r.flags & VIEWK_UNREAD) != 0 && r.count != 0)
            || (i > 0
                && (k[i - 1].portable > r.portable
                    || (k[i - 1].portable == r.portable && k[i - 1].rel >= r.rel)))
        {
            return false;
        }
        let mut unmapped = false;
        for x in 0..r.count {
            let Some(child) = c.get(j) else { return false };
            if child.portable != r.portable || child.rel != r.rel || child.index != x {
                return false;
            }
            unmapped |= child.child == 0;
            j += 1;
        }
        if unmapped != ((r.flags & VIEWK_UNMAPPED) != 0) {
            return false;
        }
    }
    j == c.len()
}

/// join_hwcf_shape: by highway, each once, count records (at most JOIN_HWCF_MAX) indexed from 0 with the same
/// count; a highway with none is one record.
pub fn hwcf(r: &[HwcfRecord]) -> bool {
    let n = r.len();
    let mut i = 0usize;
    while i < n {
        let head = &r[i];
        let span = if head.count != 0 { usize::from(head.count) } else { 1 };
        if head.portable == 0
            || head.count > HWCF_MAX
            || span > n - i
            || (i > 0 && r[i - 1].portable >= head.portable)
        {
            return false;
        }
        for (k, x) in (0u16..).zip(&r[i..i + span]) {
            if x.portable != head.portable
                || x.index != k
                || x.count != head.count
                || (head.count == 0 && x.frac != 0)
            {
                return false;
            }
        }
        i += span;
    }
    true
}
