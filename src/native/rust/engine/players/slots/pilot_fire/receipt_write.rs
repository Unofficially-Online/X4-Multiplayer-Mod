//! The PFIRE_1 receipt of the guns' state after the tick's walk (slot 6), and the guns as the receipt reads
//! them.
use core::sync::atomic::Ordering;

use x4::data::{component, component_children, component_children_block, ship, weapon};
use x4::{Address, CText, Cell, Row, lockstep};

use super::c_api::{self, PILOT_SLOTS};
use super::controller_resolve::class;
use super::lease_apply::controller_of;
use super::object_find::{find, is_class, under};
use super::state::STATE;
use super::types::{DOMAIN, GROUP_ID_BYTES, MISSILE_DOMAIN_MIX};
use crate::perf::sector_owner::shots;
use crate::players::input::pilot_aim::ship_place_resolve;

/// Bytes of one weapon group (a vector of runtime IDs).
const GROUP_BYTES: usize = ship::proposed::WEAPON_GROUP_SIZE as usize;
/// Max weapon groups walked per ship when refilling inactive guns.
const MAX_GROUPS: usize = 16;
/// Max runtime IDs walked per weapon group when refilling inactive guns.
const MAX_GROUP_IDS: usize = 32;
/// Max child blocks per component table (matches room_find.rs KIDS_BLOCKS).
const KIDS_BLOCKS: usize = 256;
/// Max child pointers per block (matches room_find.rs KIDS_PER_BLOCK).
const KIDS_PER_BLOCK: usize = 4096;
/// Max component tree nodes visited per slot ship per tick.
const MAX_CHILD_VISITS: usize = 512;
/// Max distinct guns refilled / remembered per slot.
const SEEN_GUNS: usize = 32;

/// One previously-seen gun of a slot so standing up / unchecking / switching groups still refills it identically.
struct SeenGun {
    /// Its runtime ID.
    runtime: Cell<u64>,
    /// Where it is.
    object: Cell<Address>,
}

impl SeenGun {
    /// Nothing seen.
    const fn zero() -> Self {
        Self { runtime: Cell::new(0), object: Cell::new(Address::NULL) }
    }
}

/// Per-slot remembered guns (UI thread only: cleared at arming, read/updated in slot 6 receipt).
struct SeenSlot {
    /// Guns remembered.
    count: Cell<usize>,
    /// The next to be forgotten when all are taken.
    cursor: Cell<usize>,
    /// The guns.
    guns: [SeenGun; SEEN_GUNS],
}

impl SeenSlot {
    /// Nothing seen.
    const fn zero() -> Self {
        Self { count: Cell::new(0), cursor: Cell::new(0), guns: [const { SeenGun::zero() }; SEEN_GUNS] }
    }

    /// Forget all.
    fn clear(&self) {
        self.count.set(0);
        self.cursor.set(0);
        for g in &self.guns {
            g.runtime.set(0);
            g.object.set(Address::NULL);
        }
    }

    /// Remember one gun, or its new place.
    fn remember(&self, runtime: u64, object: Address) {
        if runtime == 0 || object.is_null() {
            return;
        }
        let n = self.count.get();
        for g in &self.guns[..n] {
            if g.runtime.get() == runtime {
                g.object.set(object);
                return;
            }
        }
        if n < SEEN_GUNS {
            self.guns[n].runtime.set(runtime);
            self.guns[n].object.set(object);
            self.count.set(n + 1);
        } else {
            let at = self.cursor.get() % SEEN_GUNS;
            self.guns[at].runtime.set(runtime);
            self.guns[at].object.set(object);
            self.cursor.set((at + 1) % SEEN_GUNS);
        }
    }
}

/// What each slot has seen.
static REFILL_SEEN: [SeenSlot; PILOT_SLOTS] = [const { SeenSlot::zero() }; PILOT_SLOTS];

/// Clears the per-slot remembered refill set at arming.
pub fn clear_seen() {
    for s in &REFILL_SEEN {
        s.clear();
    }
}

/// Calls X4's lazy magazine refill at most once per gun per tick and remembers live guns for the slot.
fn refill_once(
    slot_idx: usize,
    runtime: u64,
    gun: Address,
    now: f64,
    refilled: &mut [Address; SEEN_GUNS],
    refilled_count: &mut usize,
) {
    if gun.is_null() {
        return;
    }
    if refilled[..*refilled_count].contains(&gun) {
        return;
    }
    if *refilled_count < SEEN_GUNS {
        refilled[*refilled_count] = gun;
        *refilled_count += 1;
    }
    if slot_idx < PILOT_SLOTS {
        REFILL_SEEN[slot_idx].remember(runtime, gun);
    }
    let last_shot = || gun.offset(weapon::LAST_SHOT_TIME).read::<u64>();
    let before = last_shot();
    c_api::refill_magazine(gun, now);
    if before.is_some() && last_shot().is_some_and(|after| Some(after) != before) {
        STATE.counts.filled.bump(); // a fill writes the last shot; the same count on every PC
        STATE.counts.filled_tick.set(c_api::issued());
    }
}

/// Refills every U::Weapon listed in any primary weapon group of `ship` (including inactive groups).
fn refill_ship_groups(
    slot_idx: usize,
    ship: Address,
    now: f64,
    refilled: &mut [Address; SEEN_GUNS],
    refilled_count: &mut usize,
) {
    let mut groups = [0usize; 2];
    if !ship.offset(ship::proposed::PRIMARY_WEAPON_GROUPS).read_slice(&mut groups) {
        return;
    }
    if groups[0] == 0 || groups[1] < groups[0] || (groups[1] - groups[0]) % GROUP_BYTES != 0 {
        return;
    }
    let count = ((groups[1] - groups[0]) / GROUP_BYTES).min(MAX_GROUPS);
    for g in 0..count {
        let mut ids = [0usize; 2];
        if !Address::new(groups[0]).offset(g * GROUP_BYTES).read_slice(&mut ids) {
            continue;
        }
        if ids[0] == 0 || ids[1] < ids[0] || (ids[1] - ids[0]) % GROUP_ID_BYTES != 0 {
            continue;
        }
        let n = ((ids[1] - ids[0]) / GROUP_ID_BYTES).min(MAX_GROUP_IDS);
        for k in 0..n {
            let Some(runtime) = Address::new(ids[0]).offset(k * GROUP_ID_BYTES).read::<u64>() else {
                continue;
            };
            let gun = find(runtime);
            if gun.is_null() || !is_class(gun, weapon::global::VTABLE.rva) || !under(gun, ship) {
                continue;
            }
            refill_once(slot_idx, runtime, gun, now, refilled, refilled_count);
        }
    }
}

/// Walks `parent`'s Component::children up to `depth` levels (0 = direct children) and refills every mounted U::Weapon,
/// catching weapons unchecked from all weapon groups.
fn refill_children(
    slot_idx: usize,
    parent: Address,
    depth: u32,
    visits: &mut usize,
    now: f64,
    refilled: &mut [Address; SEEN_GUNS],
    refilled_count: &mut usize,
) {
    if parent.is_null() || *visits >= MAX_CHILD_VISITS {
        return;
    }
    let block_size = component_children::proposed::BLOCK_SIZE as usize;
    let word = size_of::<Address>();
    let Some(table) = parent.offset(component::CHILDREN).read::<Address>().filter(|t| !t.is_null()) else {
        return;
    };
    let (Some(begin), Some(end)) = (
        table.offset(component_children::proposed::BLOCKS_BEGIN.offset).read::<Address>(),
        table.offset(component_children::proposed::BLOCKS_END.offset).read::<Address>(),
    ) else {
        return;
    };
    if begin.is_null() || end < begin {
        return;
    }
    let bytes = end.value() - begin.value();
    if bytes % block_size != 0 || bytes / block_size > KIDS_BLOCKS {
        return;
    }
    for b in 0..bytes / block_size {
        if *visits >= MAX_CHILD_VISITS {
            return;
        }
        let block = begin.offset(b * block_size);
        let (Some(at), Some(last)) = (
            block.offset(component_children_block::proposed::BEGIN.offset).read::<Address>(),
            block.offset(component_children_block::proposed::END.offset).read::<Address>(),
        ) else {
            continue;
        };
        if at.is_null() || last < at {
            continue;
        }
        let span = last.value() - at.value();
        if span % word != 0 || span / word > KIDS_PER_BLOCK {
            continue;
        }
        for i in 0..span / word {
            if *visits >= MAX_CHILD_VISITS {
                return;
            }
            *visits += 1;
            let Some(kid) = at.offset(i * word).read::<Address>().filter(|k| !k.is_null()) else { continue };
            if is_class(kid, weapon::global::VTABLE.rva) {
                if let Some(runtime) = kid.offset(component::RUNTIME_ID.offset).read::<u64>()
                    && find(runtime) == kid
                {
                    refill_once(slot_idx, runtime, kid, now, refilled, refilled_count);
                }
            } else if depth > 0 {
                refill_children(slot_idx, kid, depth - 1, visits, now, refilled, refilled_count);
            }
        }
    }
}

/// Refills any previously-seen gun of `slot_idx` that is still live (even after switching groups or standing up).
fn refill_slot_seen(
    slot_idx: usize,
    now: f64,
    refilled: &mut [Address; SEEN_GUNS],
    refilled_count: &mut usize,
) {
    if slot_idx >= PILOT_SLOTS {
        return;
    }
    let seen = &REFILL_SEEN[slot_idx];
    let mut k = 0;
    while k < seen.count.get() {
        let runtime = seen.guns[k].runtime.get();
        let object = seen.guns[k].object.get();
        if runtime != 0 && find(runtime) == object && is_class(object, weapon::global::VTABLE.rva) {
            refill_once(slot_idx, runtime, object, now, refilled, refilled_count);
            k += 1;
        } else {
            let last = seen.count.get() - 1;
            seen.guns[k].runtime.set(seen.guns[last].runtime.get());
            seen.guns[k].object.set(seen.guns[last].object.get());
            seen.guns[last].runtime.set(0);
            seen.guns[last].object.set(Address::NULL);
            seen.count.set(last);
        }
    }
}

/// A gun's firing byte, last shot time (its bits) and magazine, read in that order; None when one is unreadable.
fn gun_state(gun: Address) -> Option<(u8, u64, u32)> {
    let active = gun.offset(weapon::IS_FIRING).read::<u8>()?;
    let last_bits = gun.offset(weapon::LAST_SHOT_TIME).read::<u64>()?;
    let magazine = gun.offset(weapon::MAGAZINE).read::<u32>()?;
    Some((active, last_bits, magazine))
}

/// The guns and launchers of slot `i` (0-based) are compared in this step: not while one PC works its place out for all.
fn compared(i: usize) -> bool {
    let s = c_api::slot_at(i as u32);
    !c_api::slot_resolved(s) || shots::guns_compared(c_api::slot_object(s))
}

/// The leased guns' fold and firing count; None when a gun could not be read (the receipt fails).
fn guns_fold(now: Option<f64>) -> Option<(u64, u32)> {
    let mut fold = 0u64;
    let mut firing = 0u32;
    let mut i = 0;
    while i < c_api::slot_count() as usize {
        let f = &STATE.slots[i];
        let compared = compared(i);
        ship_place_resolve::note(i, c_api::issued(), compared);
        if !compared {
            shots::guns_left_out();
        }
        let mut refilled = [Address::NULL; SEEN_GUNS];
        let mut refilled_count = 0usize;
        let mut g = 0;
        while f.leased.get() != 0 && g < f.count.get() as usize {
            let gun = &f.guns[g];
            g += 1;
            let runtime = gun.runtime.get();
            let object = gun.object.get();
            if find(runtime) != object {
                continue; // destroyed in this tick's walk
            }
            if let Some(now) = now {
                refill_once(i, runtime, object, now, &mut refilled, &mut refilled_count);
            }
            if !compared {
                continue;
            }
            let Some((active, last_bits, magazine)) = gun_state(object) else {
                STATE.stage.set(CText::of(c"receipt"));
                STATE.failures.fetch_add(1, Ordering::SeqCst);
                return None;
            };
            firing += u32::from(active != 0);
            let detail = (u64::from(active) << 32) | u64::from(magazine);
            let seed = lockstep::seed(
                DOMAIN,
                c_api::issued(),
                c_api::slot_saved(i as u32),
                (g - 1) as u64,
                last_bits,
                detail,
            );
            fold = fold.wrapping_add(seed);
        }
        // Keep every primary weapon on the slot's ship (inactive groups, unchecked guns, or recently-used guns
        // after switching groups/standing up) refilled at the same tick on every client, matching the local HUD.
        if let Some(now) = now {
            let s = c_api::slot_at(i as u32);
            if c_api::slot_resolved(s) {
                let ship = c_api::slot_object(s);
                if !ship.is_null() {
                    refill_ship_groups(i, ship, now, &mut refilled, &mut refilled_count);
                    let mut visits = 0usize;
                    refill_children(i, ship, 1, &mut visits, now, &mut refilled, &mut refilled_count);
                }
            }
            refill_slot_seen(i, now, &mut refilled, &mut refilled_count);
        }
        i += 1;
    }
    Some((fold, firing))
}

/// The missiles' part of the fold: per slot shooting, target, launchers. Nothing for a slot that is not compared: which
/// missile its launchers hold, and whether the target is there, only the owner of its place knows.
fn missiles_fold() -> u64 {
    let mut fold = 0u64;
    let mut i = 0;
    while c_api::replay_missiles() && i < c_api::slot_count() as usize {
        let m = &STATE.missiles[i];
        if !compared(i) {
            i += 1;
            continue;
        }
        let shooting = m.shooting.get();
        let target = if shooting != 0 { m.target.get() } else { 0 };
        let seed = lockstep::seed(
            DOMAIN ^ MISSILE_DOMAIN_MIX,
            c_api::issued(),
            c_api::slot_saved(i as u32),
            u64::from(shooting),
            target,
            u64::from(m.count.get()),
        );
        fold = fold.wrapping_add(seed);
        i += 1;
    }
    fold
}

/// Slot 6: "PFIRE_1:<tick>:<firing>:<fold>" and per slot ":M<shooting>.<launchers>" with the missile family;
/// false when a gun could not be read (pfire_frame_text).
pub fn frame_text(row: &mut Row) -> bool {
    let mut now = 0.0f64;
    let timed = c_api::now_into(&mut now);
    if !timed {
        STATE.counts.reload_skips.bump();
    }
    let Some((guns, firing)) = guns_fold(timed.then_some(now)) else { return false };
    let mut fold = guns.wrapping_add(missiles_fold());
    // every leased gun's aims since the last receipt (pilot_aim.h): the gimbals were the first to part
    fold = fold.wrapping_add(c_api::aim_receipt_take());
    STATE.counts.receipt_tick.set(c_api::issued());
    STATE.counts.receipt.set(fold);
    STATE.frame_firing.set(firing);
    row.append_text("PFIRE_1:").append_u64(c_api::issued()).append_text(":").append_uint(firing);
    row.append_text(":").append_hex64(fold);
    // Missiles: per slot shooting.launchers after the fold; the target is in the fold (runtime IDs agree on every
    // client).
    let mut i = 0;
    while !row.is_empty() && row.fits() && c_api::replay_missiles() && i < c_api::slot_count() as usize {
        row.append_text(if i > 0 { "/" } else { ":M" });
        let m = &STATE.missiles[i];
        let [shooting, count] = if compared(i) { [m.shooting.get(), m.count.get()] } else { [0; 2] };
        row.append_uint(shooting).append_text(".").append_uint(count);
        i += 1;
    }
    true
}

/// The guns as the receipt reads them, "slot:gun:active:last shot bits:magazine:controller class" joined by ",";
/// a gun that does not fit ends the text (pfire_guns_text).
pub fn guns_text(row: &mut Row) {
    let mut i = 0;
    while i < c_api::slot_count() as usize {
        let f = &STATE.slots[i];
        let mut g = 0;
        while f.leased.get() != 0 && g < f.count.get() as usize {
            let gun = &f.guns[g];
            let index = g as u32;
            g += 1;
            if find(gun.runtime.get()) != gun.object.get() {
                continue;
            }
            let Some((active, last_bits, magazine)) = gun_state(gun.object.get()) else { continue };
            let Some(controller) = controller_of(gun.object.get()) else { continue };
            let mark = row.mark();
            if !row.is_empty() {
                row.append_text(",");
            }
            row.append_uint(i as u32 + 1).append_text(":").append_uint(index).append_text(":");
            row.append_uint(u32::from(active)).append_text(":").append_hex64(last_bits).append_text(":");
            row.append_uint(magazine).append_text(":").append_ctext(class(controller));
            if !row.keep_whole(mark, 0) {
                return;
            }
        }
        i += 1;
    }
}
