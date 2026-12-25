//! A slot's missile launchers at its soft target while its secondary trigger is held (the UI replay's missile
//! family): each launcher of the secondary group gets the controller the AI's <shoot_at> installs. With both triggers
//! the launchers of either active group by theirs, and a missile that is not guided straight ahead, target or not.
use x4::Address;
use x4::data::{missile_launcher, player, ship, weapon};

use super::c_api;
use super::guns_read::{collect_both, collect_in};
use super::lease_apply::{controller_of, firing, is_mindless};
use super::object_find::find;
use super::state::STATE;
use super::trigger_compute::group_wants;
use super::types::{AHEAD, AT_TARGET, MissileSlot, NO_GROUP, PRIMARY, SCANNING, SECONDARY};

/// Stops whatever of the slot's launchers shoots (the window is over or the session stops) (pfire_missiles_stop).
fn stop(m: &MissileSlot) {
    let mut l = 0;
    while l < m.count.get() as usize {
        let launcher = &m.launchers[l];
        if find(launcher.runtime.get()) == launcher.object.get() {
            c_api::stop_shooting(launcher.object.get());
        }
        l += 1;
    }
    m.shooting.set(0);
    m.count.set(0);
    STATE.counts.missile_stops.bump();
}

/// The runtime ID of slot `slot`'s (1-based) soft target, 0 for none (pfire_slot_target).
pub fn slot_target(slot: u32) -> u64 {
    let player = c_api::replay_slot_player(slot);
    if player.is_null() {
        return 0;
    }
    player.offset(player::proposed::SOFT_TARGET).read::<u64>().unwrap_or(0)
}

/// Slot `slot`'s (1-based) missiles at tick `tick` (`end`: after the window) (pfire_missiles_tick).
pub fn tick(slot_record: Address, slot: u32, tick: u64, end: bool) {
    let m = &STATE.missiles[slot as usize - 1];
    // In the long-range scan mode the secondary trigger charges the scan (scan_long.h), as in stock.
    let want = !end
        && c_api::stock_fire_tick(slot - 1) == tick
        && c_api::stock_fire2_on(slot - 1)
        && !c_api::scan_long_on(slot);
    let target = if want { slot_target(slot) } else { 0 };
    let object = if target != 0 { find(target) } else { Address::NULL };
    let group = c_api::slot_object(slot_record)
        .offset(ship::proposed::SECONDARY_ACTIVE_GROUP)
        .read::<i32>()
        .unwrap_or(NO_GROUP);
    if want && object.is_null() {
        STATE.counts.missile_no_target.bump();
    }
    if m.shooting.get() != 0
        && (!want || object.is_null() || target != m.target.get() || group != m.group.get())
    {
        stop(m);
    }
    if !want || object.is_null() || m.shooting.get() != 0 {
        return;
    }
    let found = collect_in(
        c_api::slot_object(slot_record),
        ship::proposed::SECONDARY_WEAPON_GROUPS,
        ship::proposed::SECONDARY_ACTIVE_GROUP,
        missile_launcher::global::VTABLE.rva,
    );
    for (launcher, value) in m.launchers.iter().zip(&found.guns[..found.count]) {
        launcher.store(*value);
    }
    m.count.set(found.count as u32);
    if found.count == 0 {
        STATE.counts.missile_empty.bump();
        return;
    }
    let mut l = 0;
    while l < m.count.get() as usize {
        // no further targets: one target, a basic controller
        c_api::shoot_at(m.launchers[l].object.get(), object);
        l += 1;
    }
    m.shooting.set(1);
    m.target.set(target);
    m.group.set(group);
    STATE.counts.missile_starts.bump();
}

/// A missile that is not guided: X4's Mindless controller with its trigger set, as the guns have it; another controller
/// on the launcher (a script's) goes first, as at the lease (pfire_launch_ahead).
fn launch_ahead(launcher: Address) {
    if controller_of(launcher).is_some_and(|c| !c.is_null() && !is_mindless(c)) {
        c_api::stop_shooting(launcher);
    }
    c_api::start_shooting(launcher);
}

/// Slot `slot`'s (1-based) launchers with this step's `triggers` (0: after the window): the ones whose trigger, group or
/// target is gone stop, and one that flies straight when a guided missile is loaded now (the player chose another kind,
/// or X4 took the next one); the ones now wanted start. Record, groups, target and macro are the simulation's: the same on
/// every client (pfire_launchers_tick).
pub fn launchers_tick(slot_record: Address, slot: u32, triggers: u8) {
    let m = &STATE.missiles[slot as usize - 1];
    let counts = &STATE.second[slot as usize - 1];
    let mut found = None;
    if triggers & (PRIMARY | SECONDARY) != 0 {
        found = Some(collect_both(c_api::slot_object(slot_record), missile_launcher::global::VTABLE.rva));
    }
    let wanted = found.as_ref().map_or(&[][..], |f| &f.guns[..f.count]);
    let target = if wanted.is_empty() { 0 } else { slot_target(slot) };
    let object = if target != 0 { find(target) } else { Address::NULL };
    let aimed = if object.is_null() { 0 } else { target };
    let (mut stopped, mut started, mut waits) = (false, false, false);
    let mut l = 0;
    while l < m.count.get() as usize {
        let launcher = &m.launchers[l];
        let there = find(launcher.runtime.get()) == launcher.object.get();
        let keeps = there
            && wanted
                .iter()
                .find(|x| x.runtime == launcher.runtime.get())
                .is_some_and(|x| group_wants(x.groups, triggers) != 0)
            && if launcher.flag.get() == AHEAD {
                c_api::unguided(launcher.object.get())
            } else {
                aimed == m.target.get()
            };
        if keeps {
            if firing(launcher.object.get()).is_some_and(|shot| shot != 0) {
                counts.launching.bump();
            }
            l += 1;
            continue;
        }
        if there {
            c_api::stop_shooting(launcher.object.get());
        }
        m.remove(l);
        stopped = true;
    }
    m.target.set(aimed);
    for launcher in wanted {
        let count = m.count.get() as usize;
        if count >= m.launchers.len() {
            break;
        }
        if group_wants(launcher.groups, triggers) == 0
            || m.launchers[..count].iter().any(|x| x.runtime.get() == launcher.runtime)
        {
            continue;
        }
        let ahead = c_api::unguided(launcher.object);
        if !ahead && object.is_null() {
            waits = true;
            continue;
        }
        if ahead {
            launch_ahead(launcher.object);
        } else {
            c_api::shoot_at(launcher.object, object);
        }
        let mut value = *launcher;
        value.flag = if ahead { AHEAD } else { AT_TARGET };
        m.launchers[count].store(value);
        m.count.set(count as u32 + 1);
        counts.started.bump();
        started = true;
    }
    m.shooting.set(u32::from(m.count.get() != 0));
    if started {
        STATE.counts.missile_starts.bump();
    }
    if stopped {
        STATE.counts.missile_stops.bump();
    }
    if waits {
        STATE.counts.missile_no_target.bump();
        counts.no_target.bump();
    }
    if triggers & SECONDARY != 0 && triggers & SCANNING == 0 {
        let mut second = 0;
        for launcher in wanted {
            second |= launcher.groups;
        }
        if second & SECONDARY == 0 {
            let guns = collect_both(c_api::slot_object(slot_record), weapon::global::VTABLE.rva);
            for gun in &guns.guns[..guns.count] {
                second |= gun.groups;
            }
        }
        counts.held.bump();
        if second & SECONDARY == 0 {
            counts.none.bump();
            STATE.counts.missile_empty.bump();
        }
    }
}
