//! Preserve in-flight views, restore unpublished children and hold navigation stamps through the next tick.
//! Compare the joiner's freshly captured bullets with the session's census for the admission diagnostics.
//! C owns the pointer lists, child scratch arrays, histogram and counters shared with the hook and status row.
use x4::c::{CVar, c_int};
use x4::{Address, CText, Row, image};

use super::super::agent_state::CONTROLLER;
use super::super::c_api::{self as c, Scratch, Tables};
use super::super::health_read::NAV_VTABLE;
use super::super::poses_restore::ref_give;
use super::super::radar_capture::{VIEW_SLOTS, grav_vector, view_index};
use super::super::records::{
    BULLET_BEAM, BULLET_BYTES, BULLET_MOTION, BULLET_NO_MOTION, BulletRecord, VIEWF_INFLIGHT, ViewkRecord,
};
use super::super::solver_capture::{
    BULLET_INNER, BULLET_LINEAR, BULLET_SCALE, BULLET_STATIC, PARENT, capture_bullets,
};
use super::super::views_weapons::{VIEW_CHILDREN, VIEW_FLAGS};
use super::super::x4_needs::*;

/// Number of distinct view rewrites retained in the histogram.
pub const HIST: u32 = 32;
/// Maximum number of controllers held for the next step.
pub const KS_MAX: u32 = 1024;
/// Maximum number of bullet comparisons written to the crash note.
pub const BULLET_LINES: u32 = 48;
/// The most first places in the list of the joiner's shots.
const PLACES_MAX: usize = 1 << 20;

/// Increment a C-owned counter.
fn add(counter: &CVar<u64>) {
    counter.set(counter.get().wrapping_add(1));
}

/// Order the two pointer lists by address for C's qsort.
pub fn pointer_order(a: &usize, b: &usize) -> c_int {
    a.cmp(b) as c_int
}

/// Keep each in-flight object and up to eleven live ancestors, including duplicates.
/// A failed push leaves the partial list unsorted.
pub fn build_keep(s: Tables, mine: Tables) {
    c::viewf_free_c();
    c::viewf_clear_c();
    c::viewf_keep_cap.set(0);
    c::viewf_nkeep.set(0);
    for record in s.viewf() {
        if record.attention[1] & VIEWF_INFLIGHT == 0 {
            continue;
        }
        let mut at = c::object(c::runtime_of(mine, record.portable));
        for _ in 0..12 {
            if at.is_null() {
                break;
            }
            if c::viewf_push_c(at) == 0 {
                return;
            }
            let Some(parent) = c::reader().read::<usize>(at.offset(WATCH_PARENT)) else {
                break;
            };
            at = c::watch_live_c(Address::new(parent));
        }
    }
    if c::viewf_nkeep.get() > 1 {
        c::viewf_sort_c();
    }
}

/// First index whose key is at least the target, using the admission's midpoint and access order.
fn lower_bound(n: u32, mut below: impl FnMut(u32) -> bool) -> u32 {
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if below(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Whether this object retains the joiner's view words.
pub fn kept(object: Address) -> bool {
    let i = lower_bound(c::viewf_nkeep.get(), |i| c::viewf_at_c(i) < object);
    i < c::viewf_nkeep.get() && c::viewf_at_c(i) == object
}

/// Count matching rewrites even after the first 32 distinct triples have filled the histogram.
pub fn hist_add(rel: u32, have: u32, want: u32) {
    let n = c::viewf_hist_n.get();
    for i in 0..n {
        if c::hist_rel_c(i) == rel && c::hist_have_c(i) == have && c::hist_want_c(i) == want {
            c::hist_add_c(i);
            return;
        }
    }
    if n < HIST {
        c::hist_set_rel_c(n, rel);
        c::hist_set_have_c(n, have);
        c::hist_set_want_c(n, want);
        c::hist_first_c();
    } else {
        add(&c::viewf_hist_other);
    }
}

/// Emit the rewrite histogram in first-seen order.
pub fn hist_note() {
    let mut out = [0; 4096];
    let mut row = Row::begin(&mut out);
    row.append_text("[X4LAN] NATIVE_GATE JOIN_VIEWF_HIST other=").append_u64(c::viewf_hist_other.get());
    for i in 0..c::viewf_hist_n.get() {
        if row.len() + 64 >= 4096 {
            break;
        }
        row.append_text(" ")
            .append_uint(c::hist_rel_c(i))
            .append_text(":")
            .append_hex(c::hist_have_c(i))
            .append_text(">")
            .append_hex(c::hist_want_c(i))
            .append_text("*")
            .append_u64(c::hist_n_c(i));
    }
    let n = row.append_text("\r\n").finish();
    c::admission_note(&out[..n]);
}

/// Read the vector, the whole child list if present, then the view flags.
fn read_view(block: Address) -> Option<(usize, usize, u32)> {
    let (begin, count) = grav_vector(block.offset(VIEW_CHILDREN))?;
    let n = count as usize;
    if n != 0 && !c::read_view_children(begin, n) {
        return None;
    }
    let flags = c::reader().read::<u32>(block.offset(VIEW_FLAGS))?;
    Some((begin, n, flags))
}

/// Resolve children in order. None means a requested child was absent, otherwise report exact equality.
fn children(s: Tables, mine: Tables, start: u32, count: u32, n: usize) -> Option<bool> {
    let mut equal = n == count as usize;
    for i in 0..count {
        let key = s.view_child(start as usize + i as usize);
        let want = c::object(c::runtime_of(mine, key));
        if want.is_null() || !(0..n).any(|j| c::view_child_at_c(j) == want.value() as u64) {
            return None;
        }
        c::view_want_c(i, want.value());
        if equal && c::view_child_at_c(i as usize) != want.value() as u64 {
            equal = false;
        }
    }
    Some(equal)
}

/// A view's pointer to a child is a counted reference: every child cut out of the view gives one back. Else one from
/// the save, which RCNT does not carry, would never be deleted here (C37).
fn give_back(s: Tables, mine: Tables, start: u32, count: u32, n: usize) {
    for j in 0..n {
        let child = c::view_child_at_c(j);
        let stays = (0..count).any(|i| {
            let key = s.view_child(start as usize + i as usize);
            c::object(c::runtime_of(mine, key)).value() as u64 == child
        });
        if stays || child == 0 {
            continue;
        }
        let counter = if ref_give(Address::new(child as usize)) == Some(true) {
            &c::viewk_given
        } else {
            &c::viewk_last
        };
        counter.set(counter.get().wrapping_add(1));
    }
}

/// Only after every child resolves, restore the pointers, vector end and flags in that order.
fn apply_view(s: Tables, mine: Tables, r: ViewkRecord, start: u32, cur: u32) {
    let object = c::object(c::runtime_of(mine, r.portable));
    if object.is_null() {
        c::count_viewk_missing_c();
        return;
    }
    if r.flags != 0 {
        c::count_viewk_unmapped_c();
        return;
    }
    let block = object.offset(VIEW_SLOTS + (cur ^ r.rel) as usize * ATTN_VIEW_STRIDE);
    let Some((begin, n, flags)) = read_view(block) else {
        c::count_viewk_missing_c();
        return;
    };
    let Some(equal) = children(s, mine, start, r.count, n) else {
        c::count_viewk_superset_c();
        return;
    };
    if equal && flags == r.vflags {
        c::count_viewk_equal_c();
        return;
    }
    if !equal {
        let word = size_of::<usize>();
        for i in 0..r.count {
            c::view_poke_c(begin.wrapping_add(i as usize * word), i);
        }
        let end = begin.wrapping_add(r.count as usize * word);
        c::poke(block.offset(VIEW_CHILDREN + word), &end.to_ne_bytes());
        c::count_viewk_children_c();
        give_back(s, mine, start, r.count, n);
    }
    if flags != r.vflags {
        c::poke(block.offset(VIEW_FLAGS), &r.vflags.to_ne_bytes());
        c::count_viewk_flags_c();
    }
}

/// Restore unpublished views, consuming their child records even when the parent is missing or unmapped.
pub fn admit_viewk(s: Tables, mine: Tables) {
    c::viewk_given.set(0);
    c::viewk_last.set(0);
    let cur = view_index();
    let mut next = 0u32;
    for &r in s.viewk() {
        let start = next;
        next = next.wrapping_add(r.count);
        apply_view(s, mine, r, start, cur);
    }
}

/// Whether the first pending record for this key requests publication.
pub fn pending(s: Tables, key: u64) -> bool {
    let list = s.pend();
    let i = lower_bound(list.len() as u32, |i| list[i as usize].portable < key);
    list.get(i as usize).is_some_and(|r| r.portable == key && r.word != 0)
}

/// First specification for the key, or the count if no specification matches.
pub fn first_spec(s: Tables, key: u64) -> u32 {
    let list = s.spec();
    let n = list.len() as u32;
    let i = lower_bound(n, |i| list[i as usize].portable < key);
    if i < n && list[i as usize].portable == key { i } else { n }
}

/// Whether a due specification reaches the child. An unreadable class answer does not stop propagation.
fn reaches(s: Tables, key: u64, up: &[Address], time: f64) -> bool {
    let mut i = first_spec(s, key) as usize;
    while let Some(&r) = s.spec().get(i) {
        if r.portable != key {
            break;
        }
        if r.flags != 0 && time >= f64::from_bits(r.last) + f64::from_bits(r.interval) {
            // Start at the grandparent and include the ancestor supplying this entry.
            if r.klass == KS_ANY || !up.iter().skip(1).any(|&o| c::ks_isa_c(o, r.klass) == 1) {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Collect the parent chain before querying any runtime IDs or cache specifications.
pub fn under_spec(s: Tables, object: Address, time: f64) -> bool {
    let mut up = [Address::NULL; 24];
    let mut n = 0;
    let mut at = object;
    for slot in &mut up {
        let Some(parent) = c::reader().read::<usize>(at.offset(PARENT)).filter(|&p| p != 0) else {
            break;
        };
        at = Address::new(parent);
        *slot = at;
        n += 1;
    }
    for (k, &ancestor) in up[..n].iter().enumerate() {
        let Some(id) = c::reader().read::<u64>(ancestor.offset(COMPONENT_ID)).filter(|&id| id != 0) else {
            continue;
        };
        let key = c::portable_key(id);
        if key != 0 && reaches(s, key, &up[..=k], time) {
            return true;
        }
    }
    false
}

/// Resolve a navigation controller and verify its vtable before walking the component's parents.
fn controller(object: Address) -> Option<Address> {
    if object.is_null() {
        return None;
    }
    let at = c::reader().read::<usize>(object.offset(CONTROLLER)).filter(|&p| p != 0)?;
    let controller = Address::new(at);
    let vt = c::reader().read::<usize>(controller)?;
    (vt == image::address(NAV_VTABLE).value()).then_some(controller)
}

/// Hold stamps through the next tick for controllers the session will leave alone.
pub fn keep_stamps(s: Tables, mine: Tables) {
    c::ks_n.set(0);
    c::ks_over.set(0);
    c::ks_missing.set(0);
    c::ks_spec.set(0);
    c::ks_pending.set(0);
    c::ks_listed.set(0);
    c::ks_tick_c(0);
    c::ks_reset_seen_c();
    c::ks_reset_kept_c();
    if c::ks_on.get() == 0 || s.version() < 13 {
        return;
    }
    let time = f64::from_bits(s.game());
    let hz = s.stamp_hz();
    let step = time + 1.0 / f64::from(if hz == 0 { 60 } else { hz });
    for i in 0..s.nav_count() {
        let r = s.nav(i);
        if r.relation != 0 {
            continue;
        }
        add(&c::ks_listed);
        if pending(s, r.portable) {
            add(&c::ks_pending);
            continue;
        }
        let object = c::object(c::runtime_of(mine, r.portable));
        let Some(controller) = controller(object) else {
            add(&c::ks_missing);
            continue;
        };
        if under_spec(s, object, step) {
            add(&c::ks_spec);
        } else if c::ks_n.get() >= KS_MAX {
            add(&c::ks_over);
        } else {
            c::ks_append_c(controller);
        }
    }
    if c::ks_n.get() > 1 {
        c::ks_sort_c();
    }
    if c::ks_n.get() != 0 && c::ks_install_c() != 0 {
        c::ks_tick_c(s.stamp_tick().wrapping_add(1) as i64);
    } else {
        c::ks_n.set(0);
    }
}

/// One captured word, without interpreting floating point or pointer bits.
fn word(r: &BulletRecord, at: usize) -> u64 {
    u64::from_le_bytes(r.bullet[at..at + 8].try_into().expect("bullet word"))
}

/// Emit a bounded diagnostic, including up to 40 macro bytes and optional detail.
pub fn bullet_line(lines: &mut u32, side: CText, why: CText, r: &BulletRecord, more: Option<&[u8]>) {
    if *lines >= BULLET_LINES {
        return;
    }
    *lines += 1;
    let id = word(r, COMPONENT_ID);
    let start = word(r, BULLET_START);
    let last = word(r, BULLET_LAST);
    let next = word(r, BULLET_NEXT);
    let view = word(r, BULLET_VIEW);
    let xyz = &r.bullet[BULLET_POSITION..BULLET_POSITION + 12];
    let name: [u8; 40] = core::array::from_fn(|i| r.macro_name[i] as u8);
    let mut out = [0; 640];
    let mut row = Row::begin(&mut out);
    row.append_text("[X4LAN] NATIVE_GATE JOIN_BULLET side=")
        .append_ctext(side)
        .append_text(" why=")
        .append_ctext(why)
        .append_text(" id=")
        .append_hex_u64(id)
        .append_text(" macro=")
        .append_chars(&name)
        .append_text(" start=")
        .append_hex64(start)
        .append_text(" last=")
        .append_hex64(last)
        .append_text(" next=")
        .append_hex64(next)
        .append_text(" zone=")
        .append_hex64(r.zone)
        .append_text(" shooter=")
        .append_hex64(r.shooter)
        .append_text(" slot=")
        .append_uint(r.position)
        .append_text(" flags=")
        .append_hex(r.flags)
        .append_text(" w118=")
        .append_hex64(view)
        .append_text(" at=");
    for (i, lane) in xyz.chunks_exact(4).enumerate() {
        if i != 0 {
            row.append_text(":");
        }
        row.append_hex_digits(u32::from_le_bytes(lane.try_into().expect("position word")), 8);
    }
    if let Some(more) = more {
        row.append_text(" ").append_chars(more);
    }
    let n = row.append_text("\r\n").length();
    if n > 0 {
        c::admission_note(&out[..(n as usize).min(out.len() - 1)]);
    }
}

/// Compare all macro bytes and the exact start bits, optionally requiring the same shooter.
pub fn same(a: &BulletRecord, b: &BulletRecord, shooter: bool) -> bool {
    word(a, BULLET_START) == word(b, BULLET_START)
        && a.macro_name == b.macro_name
        && (!shooter || a.shooter == b.shooter)
}

/// A shot's first place in the list, by its start time. `size` is a power of two.
fn place(a: &BulletRecord, size: usize) -> usize {
    (word(a, BULLET_START).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as usize & (size - 1)
}

/// The joiner's shots by their start time: `size` first places, then one next place per shot; a place is a shot's
/// index + 1, 0 none. Lower indexes come first. None: no memory.
fn places(own: &[BulletRecord]) -> Option<(Scratch<u32>, usize)> {
    let size = own.len().next_power_of_two().min(PLACES_MAX);
    let mut list = Scratch::<u32>::zeroed(size + own.len())?;
    let entries = list.entries();
    for (i, shot) in own.iter().enumerate().rev() {
        let first = place(shot, size);
        entries[size + i] = entries[first];
        entries[first] = i as u32 + 1;
    }
    Some((list, size))
}

/// The first unused match, preferring the same shooter before falling back to any shooter.
fn partner(a: &BulletRecord, own: &[BulletRecord], used: &[u8], list: &[u32], size: usize) -> Option<usize> {
    for shooter in [true, false] {
        let mut at = list[place(a, size)] as usize;
        while at != 0 {
            if used[at - 1] == 0 && same(a, &own[at - 1], shooter) {
                return Some(at - 1);
            }
            at = list[size + at - 1] as usize;
        }
    }
    None
}

/// Two words of a shot that say the same: equal, or both an address of their own process.
fn word_same(x: u64, y: u64) -> bool {
    let heap = (1u64 << 32)..(1u64 << 47);
    x == y || (heap.contains(&x) && heap.contains(&y))
}

/// Report flight words first. Ignore the runtime ID and pairs of likely heap pointers.
fn differences(a: &BulletRecord, b: &BulletRecord, text: &mut [u8; 360]) -> bool {
    let mut row = Row::begin(text);
    row.append_text("words=");
    let mut words = 0;
    for at in (BULLET_FLIGHT..BULLET_BYTES).chain(0..BULLET_FLIGHT).step_by(8) {
        let (x, y) = (word(a, at), word(b, at));
        if at == COMPONENT_ID || word_same(x, y) {
            continue;
        }
        words += 1;
        if words <= 8 && row.len() + 48 < 360 {
            if words > 1 {
                row.append_text(",");
            }
            row.append_text("+")
                .append_hex(at as u32)
                .append_text(":")
                .append_hex_u64(x)
                .append_text("/")
                .append_hex_u64(y);
        }
    }
    if a.shooter != b.shooter || a.zone != b.zone {
        words += 1;
        if row.len() + 60 < 360 {
            row.append_text(",owner:").append_hex_u64(b.zone).append_text("/").append_hex_u64(b.shooter);
        }
    }
    words != 0
}

/// Give a burning shot of the joiner the session's damage clock. X4's save leaves it out and loads -1, "hurt now", so
/// each beam burning at T hurt its target in the joiner's first step.
fn restore_clock(session: &BulletRecord, own: &BulletRecord) {
    let bits = word(session, BULLET_CLOCK);
    let clock = f64::from_bits(bits);
    if !clock.is_finite() || clock <= -0.9999 {
        return; // no tick yet, on both sides
    }
    let object = c::object(word(own, COMPONENT_ID));
    if object.is_null() {
        add(&c::bul_clock_missing);
    } else if c::poke(object.offset(BULLET_CLOCK), &bits.to_le_bytes()) != 0 {
        add(&c::bul_clock);
    }
}

/// What a joiner's shot takes of the session's flight, by its controller's kind: place and bytes.
const FLIGHT_PARTS: [(u32, usize, usize); 5] = [
    (BULLET_LINEAR, 0x20, 0x48),
    (BULLET_LINEAR, 0x80, 0x20),
    (BULLET_STATIC, 0x10, 0x40),
    (BULLET_SCALE, 0x60, 8),
    (BULLET_SCALE, 0x80, 12),
];

/// The controller the joiner's shot has, and the one inside a growing shot's.
fn flight_controllers(own: &BulletRecord) -> Option<(Address, Option<Address>)> {
    let object = c::object(word(own, COMPONENT_ID));
    if object.is_null() {
        return None;
    }
    let at = |from: Address| c::reader().read::<usize>(from).filter(|&m| m != 0).map(Address::new);
    let outer = at(object.offset(CONTROLLER))?;
    let inner = if own.motion_kind == BULLET_SCALE { at(outer.offset(BULLET_INNER)) } else { None };
    Some((outer, inner))
}

/// A shot that grows out of its barrel, a railgun's or a beam. As the growth's start X4's save writes the start of the
/// controller inside, which is 0 for a shot that stands still: the load makes it as long as it can get, and in the
/// joiner's first step it hit what the session's reached later (a test of 27 December). The joiner's takes the
/// session's start, and of a shot that stands still the place and turn too.
fn restore_growth(
    session: &BulletRecord,
    own: &mut BulletRecord,
    outer: Address,
    inner: Option<Address>,
) -> bool {
    let start = &session.motion[0x90..0x98];
    let mut wrote = false;
    if f64::from_le_bytes(start.try_into().expect("a growth's start")) > 0.0 {
        wrote = c::poke(outer.offset(0x60), start) != 0;
        own.motion[0x90..0x98].copy_from_slice(start);
    }
    let place = &session.motion[0x60..0x90];
    let stands = |at: &Address| c::reader().read::<usize>(*at) == Some(image::address(BULLET_STATIC).value());
    let Some(inner) = inner.filter(stands) else {
        return wrote;
    };
    if session.flags & BULLET_BEAM != 0 || place[0x24..].iter().all(|&byte| byte == 0) {
        return wrote; // the place is not in the package
    }
    for (i, vector) in place.chunks_exact(12).enumerate() {
        wrote |= c::poke(inner.offset(0x10 + 16 * i), vector) != 0;
    }
    own.motion[0x60..0x90].copy_from_slice(place);
    wrote
}

/// X4's save keeps a shot's turn as angles, which come back with other last bits, and of a beam's sweep only the start,
/// in name: the load starts the sweep now and without an angle, so a beam burning at T pointed elsewhere for the rest
/// of its life. The joiner's shot takes the session's place, turn, start and speeds, a beam its sweep. `own` takes what
/// is written too.
fn restore_flight(session: &BulletRecord, own: &mut BulletRecord) {
    if session.flags & own.flags & BULLET_NO_MOTION != 0 {
        return; // neither has one
    }
    let alike = session.motion_kind == own.motion_kind
        && (session.flags ^ own.flags) & (BULLET_NO_MOTION | BULLET_BEAM) == 0;
    let grows = session.motion_kind == BULLET_SCALE;
    let beam = session.flags & BULLET_BEAM != 0;
    let found = flight_controllers(own).filter(|(_, inner)| alike && (!beam || inner.is_some()));
    let Some((outer, inner)) = found else {
        add(&c::bul_flight_missing);
        return;
    };
    let mut wrote = grows && restore_growth(session, own, outer, inner);
    let motion = inner.unwrap_or(outer);
    let parts = FLIGHT_PARTS.into_iter().filter(|part| part.0 == session.motion_kind && (!grows || beam));
    for (_, at, bytes) in parts {
        let words = &session.motion[at..at + bytes];
        wrote |= c::poke(motion.offset(at), words) != 0;
        own.motion[at..at + bytes].copy_from_slice(words);
    }
    if wrote {
        add(&c::bul_flight);
    }
}

/// A beam's sweep on both sides, before the joiner takes the session's.
fn sweep_line(lines: &mut u32, a: &BulletRecord, b: &BulletRecord) {
    let start = |r: &BulletRecord| u64::from_le_bytes(r.motion[0x60..0x68].try_into().expect("sweep start"));
    let part = |r: &BulletRecord, at: usize| {
        u32::from_le_bytes(r.motion[at..at + 4].try_into().expect("sweep word"))
    };
    let mut text = [0; 200];
    let mut row = Row::begin(&mut text);
    row.append_text("start=").append_hex64(start(a)).append_text("/").append_hex64(start(b));
    for (name, at) in [(" wobble=", 0x80), (" sweep=", 0x84), (" life=", 0x88)] {
        row.append_text(name).append_hex_digits(part(a, at), 8);
        row.append_text("/").append_hex_digits(part(b, at), 8);
    }
    bullet_line(lines, CText::of(c"both"), CText::of(c"beam"), a, Some(&text));
}

/// The words of a shot's record: its motion's, then the bullet's.
const SHOT_WORDS: usize = (BULLET_MOTION + BULLET_BYTES) / 8;

/// Count each word in which two paired shots still differ.
fn tally(a: &BulletRecord, b: &BulletRecord, count: &mut [u32; SHOT_WORDS]) {
    let of = |r: &BulletRecord, at: usize| {
        if at < BULLET_MOTION {
            u64::from_le_bytes(r.motion[at..at + 8].try_into().expect("motion word"))
        } else {
            word(r, at - BULLET_MOTION)
        }
    };
    for (i, n) in count.iter_mut().enumerate() {
        let at = 8 * i;
        *n += u32::from(at != BULLET_MOTION + COMPONENT_ID && !word_same(of(a, at), of(b, at)));
    }
}

/// A shot whose controller is none of the kinds the joiner writes.
fn other_controller(r: &BulletRecord) -> bool {
    r.flags & BULLET_NO_MOTION == 0 && ![BULLET_LINEAR, BULLET_STATIC, BULLET_SCALE].contains(&r.motion_kind)
}

/// One line for the whole admission: the shots written, those of no known controller with the last one's, and every
/// word that still differs, with its count.
fn shots_line(count: &[u32; SHOT_WORDS], beams: u32, others: u32, kind: u32) {
    let mut out = [0; 2400];
    let mut row = Row::begin(&mut out);
    row.append_text("[X4LAN] NATIVE_GATE JOIN_SHOTS paired=").append_u64(c::bul_paired.get());
    row.append_text(" flight=").append_u64(c::bul_flight.get());
    row.append_text(":").append_u64(c::bul_flight_missing.get());
    row.append_text(" beams=").append_uint(beams).append_text(" other=").append_uint(others);
    row.append_text(":").append_hex(kind).append_text(" words=");
    for (i, &n) in count.iter().enumerate() {
        let at = 8 * i;
        if n != 0 && row.len() + 24 < 2400 {
            let (name, at) = if at < BULLET_MOTION { ("m", at) } else { ("b", at - BULLET_MOTION) };
            row.append_text(name).append_hex(at as u32).append_text(":").append_uint(n).append_text(",");
        }
    }
    let n = row.append_text("\r\n").length();
    if n > 0 {
        c::admission_note(&out[..(n as usize).min(out.len() - 1)]);
    }
}

/// Pair records without reusing a joiner entry, then report leftovers in registry order.
fn compare(session: &[BulletRecord], own: &mut [BulletRecord], used: &mut [u8], list: &[u32], size: usize) {
    let (mut lines, mut beam_lines, mut beams, mut others, mut kind) = (0, 0, 0, 0, 0);
    let mut count = [0; SHOT_WORDS];
    for a in session {
        let Some(i) = partner(a, own, used, list, size) else {
            add(&c::bul_missing);
            bullet_line(&mut lines, CText::of(c"session"), CText::of(c"missing"), a, None);
            continue;
        };
        used[i] = 1;
        add(&c::bul_paired);
        restore_clock(a, &own[i]);
        if a.flags & BULLET_BEAM != 0 {
            beams += 1;
            sweep_line(&mut beam_lines, a, &own[i]);
        } else if other_controller(a) {
            others += 1;
            kind = a.motion_kind;
        }
        restore_flight(a, &mut own[i]);
        tally(a, &own[i], &mut count);
        let mut text = [0; 360];
        if differences(a, &own[i], &mut text) {
            add(&c::bul_apart);
            bullet_line(&mut lines, CText::of(c"both"), CText::of(c"apart"), a, Some(&text));
        }
    }
    for (i, b) in own.iter().enumerate() {
        if used[i] == 0 {
            add(&c::bul_extra);
            bullet_line(&mut lines, CText::of(c"joiner"), CText::of(c"extra"), b, None);
        }
    }
    shots_line(&count, beams, others, kind);
}

/// Capture locally before allocating the match flags and the list. Without memory for them every shot counts as
/// missing. Only the damage clocks and the flights are written.
pub fn admit_bullets(s: Tables, own: Tables) {
    c::bul_session.set(u64::from(s.bullet_count()));
    c::bul_apart.set(0);
    c::bul_clock.set(0);
    c::bul_clock_missing.set(0);
    c::bul_flight.set(0);
    c::bul_flight_missing.set(0);
    c::bul_extra.set(0);
    c::bul_missing.set(0);
    c::bul_paired.set(0);
    c::bul_own.set(0);
    let mut cap = 0;
    capture_bullets(own, &mut cap);
    let n = own.bullet_count();
    c::bul_own.set(u64::from(n));
    let used = Scratch::<u8>::zeroed(n as usize);
    if let (Some(mut used), Some((mut list, size))) = (used, places(own.bullets())) {
        compare(s.bullets(), own.bullets_mut(), used.entries(), list.entries(), size);
    } else {
        c::bul_missing.set(u64::from(s.bullet_count()));
        c::free_unused_c();
    }
    own.free_bullets();
}
