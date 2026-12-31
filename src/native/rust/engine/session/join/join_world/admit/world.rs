//! Apply the session's world at boot phase three while movement and pathing are idle.
//! The admission order and the first strict refusal are part of the join protocol.
use core::ffi::CStr;

use x4::c::c_int;
use x4::{Address, image};

use super::super::agent_state::CONTROLLER;
use super::super::c_api::{self as c, Scratch, Tables, c_functions as f};
use super::super::events_capture::{JOBE_ENABLED, JOBE_GATE, JOBE_RUNNING, jobe_engine, jobe_read};
use super::super::health_read::{self, SHIELD_CHANGED, SHIELD_VALUE, ShieldRead};
use super::super::poses_restore::view_parent_set;
use super::super::radar_capture::{VIEW_SLOTS, view_index};
use super::super::records::{
    GRAVD_NONE, GRAVD_UNMAPPED, HEALTH_SHIELD, HealthRecord, JOBE_CURSOR, JobeRecord, PoseRecord,
};
use super::super::state;
use super::super::views_weapons::{VIEW_ATTENTION, VIEW_FLAGS};
use super::super::x4_needs::{
    ATTN_VIEW_STRIDE, BUPD_FIELD, HULL, JOB_CURSOR, JOB_ENABLED, JOB_LAST, JOB_RUNNING, pose_vectors,
};
use super::{add, runtime_of, views, world_row};

/// Class lookup failed, including when the vtable itself could only be read in part.
const UNKNOWN: u32 = 1 << 31;
/// Class bit required for hull access.
const DESTRUCTIBLE: u32 = 1;
/// Class bit required for a motion controller.
const MOVABLE: u32 = 2;

/// Resolve against the joiner's sorted IDs, including the lookup of runtime zero on a miss.
fn resolve(mine: Tables, portable: u64) -> Address {
    c::object(runtime_of(mine, portable))
}

/// Retain the partial vtable for the class diagnostic on a failed read.
fn classes(object: Address) -> (u32, usize) {
    let mut vt = 0;
    let read = health_read::read_in_place(c::reader(), object, &mut vt);
    (if read { c::attn_classes_c(vt) } else { UNKNOWN }, vt)
}

/// A bounded sample of the portable keys the joiner could not find.
fn missing(rows: &mut u32, section: &str, portable: u64, runtime: u64) {
    world_row(rows, |row| {
        row.append_text(section)
            .append_text(" side=session id=")
            .append_hex64(portable)
            .append_text(" why=missing runtime=")
            .append_hex_u64(runtime);
    });
}

/// Loaded shield fields, including the prefix returned by an unsuccessful read.
#[derive(Default)]
struct Shield {
    /// Null for an absent or unreadable group.
    group: Address,
    /// Raw charge bits.
    value: u64,
    /// Raw time of the last change.
    changed: u64,
    /// Charge limit checked before writing.
    maximum: u64,
    /// Number of shields sharing this group.
    count: u32,
}

impl Shield {
    /// Read raw value and change time without applying the recharge calculation.
    fn read(&mut self, object: Address) -> bool {
        let mut full = 0;
        let out = ShieldRead {
            group: &mut self.group,
            value: &mut self.value,
            changed: &mut self.changed,
            maximum: &mut self.maximum,
            count: &mut self.count,
            full: &mut full,
        };
        health_read::shield_read(object, out, None)
    }

    /// An absent group matches only a record without a shield.
    fn matches_shape(&self, h: &HealthRecord) -> bool {
        if self.group.is_null() {
            h.flags & HEALTH_SHIELD == 0
        } else {
            h.flags & HEALTH_SHIELD != 0 && self.maximum == h.maximum && self.count == h.count
        }
    }

    /// The session carries both fields as exact bit patterns.
    fn matches_charge(&self, h: &HealthRecord) -> bool {
        self.value == h.value && self.changed == h.changed
    }
}

/// Write the hull and shield only once the entire shape matches.
fn place_health(mine: Tables, h: HealthRecord, rows: &mut u32) -> bool {
    let runtime = runtime_of(mine, h.portable);
    let object = c::object(runtime);
    if object.is_null() {
        c::count_health_missing_c();
        missing(rows, "health", h.portable, runtime);
        return false;
    }
    let (flags, vt) = classes(object);
    if flags & (UNKNOWN | DESTRUCTIBLE) != DESTRUCTIBLE {
        c::count_health_shape_c();
        world_row(rows, |row| {
            row.append_text("health side=joiner id=")
                .append_hex64(h.portable)
                .append_text(" why=class classes=")
                .append_hex(flags)
                .append_text(" vtable=")
                .append_hex_u64(if vt == 0 { 0 } else { image::rva900_of(Address::new(vt)) as u64 });
        });
        return false;
    }
    let mut shield = Shield::default();
    let hull = c::reader().read::<u64>(object.offset(HULL));
    if hull.is_none() || !shield.read(object) || !shield.matches_shape(&h) {
        c::count_health_shape_c();
        world_row(rows, |row| {
            row.append_text("health side=joiner id=")
                .append_hex64(h.portable)
                .append_text(" why=shape group=")
                .append_uint(u32::from(!shield.group.is_null()))
                .append_text("/")
                .append_uint(h.flags & HEALTH_SHIELD)
                .append_text(" max=")
                .append_hex64(shield.maximum)
                .append_text("/")
                .append_hex64(h.maximum)
                .append_text(" count=")
                .append_uint(shield.count)
                .append_text("/")
                .append_uint(h.count);
        });
        return false;
    }
    if hull != Some(h.hull) {
        object.offset(HULL).store_plain(h.hull);
        c::count_health_hull_fixed_c();
    }
    if !shield.group.is_null() && !shield.matches_charge(&h) {
        shield.group.offset(SHIELD_VALUE).store_plain(h.value);
        shield.group.offset(SHIELD_CHANGED).store_plain(h.changed);
        c::count_health_shield_fixed_c();
    }
    true
}

/// Several objects can share one group. Resolve the object again after all writes.
fn check_charge(mine: Tables, h: HealthRecord, rows: &mut u32) {
    let object = resolve(mine, h.portable);
    let mut shield = Shield::default();
    if object.is_null() || !shield.read(object) || shield.group.is_null() || !shield.matches_charge(&h) {
        c::count_health_conflict_c();
        world_row(rows, |row| {
            row.append_text("health side=joiner id=")
                .append_hex64(h.portable)
                .append_text(" why=conflict value=")
                .append_hex64(shield.value)
                .append_text("/")
                .append_hex64(h.value)
                .append_text(" changed=")
                .append_hex64(shield.changed)
                .append_text("/")
                .append_hex64(h.changed);
        });
    }
}

/// Remember successful placements only. Release the bitmap before the first POSE lookup.
fn health(s: Tables, mine: Tables) -> Option<()> {
    let mut rows = 0;
    let mut placed = Scratch::<u8>::zeroed(s.health_count() as usize)?;
    for i in 0..s.health_count() {
        if place_health(mine, s.health(i), &mut rows) {
            placed.put(i as usize, 1);
            c::count_health_applied_c();
        }
    }
    for i in 0..s.health_count() {
        if placed.entries()[i as usize] != 0 {
            let h = s.health(i);
            if h.flags & HEALTH_SHIELD != 0 {
                check_charge(mine, h, &mut rows);
            }
        }
    }
    Some(())
}

/// Keep the sentinel form on class or controller failure and the returned kind even on a shape mismatch.
fn pose(mine: Tables, p: PoseRecord, rows: &mut u32) {
    let runtime = runtime_of(mine, p.portable);
    let object = c::object(runtime);
    if object.is_null() {
        c::count_pose_missing_c();
        missing(rows, "pose", p.portable, runtime);
        return;
    }
    let (flags, _) = classes(object);
    let mut controller = Address::NULL;
    let mut kind = 0;
    let form = if flags & (UNKNOWN | MOVABLE) == MOVABLE
        && health_read::read_in_place(c::reader(), object.offset(CONTROLLER), &mut controller)
        && !controller.is_null()
    {
        health_read::pose_form(controller, &mut kind)
    } else {
        -1
    };
    let mut xyz = [0; 12];
    if form != p.form as i32 || kind != p.kind || !health_read::pose_lanes(controller, p.form, &mut xyz) {
        c::count_pose_shape_c();
        world_row(rows, |row| {
            row.append_text("pose side=joiner id=")
                .append_hex64(p.portable)
                .append_text(" why=shape classes=")
                .append_hex(flags)
                .append_text(" kind=")
                .append_hex(kind)
                .append_text("/")
                .append_hex(p.kind)
                .append_text(" form=")
                .append_int(form)
                .append_text("/")
                .append_uint(p.form);
        });
        return;
    }
    if p.form == 3 && !health_read::pose_near(&xyz, &p.xyz) {
        c::count_pose_shape_c();
        world_row(rows, |row| {
            row.append_text("pose side=joiner id=")
                .append_hex64(p.portable)
                .append_text(" why=far kind=")
                .append_hex(kind)
                .append_text(" form=3");
        });
        return;
    }
    if xyz != p.xyz {
        let at = controller.offset(pose_vectors(p.form));
        for (i, v) in p.xyz.chunks_exact(3).enumerate() {
            at.offset(i * size_of::<[u32; 4]>()).store_plain([v[0], v[1], v[2]]);
        }
        c::count_pose_fixed_c();
    }
    c::count_pose_applied_c();
}

/// Own snap's narrow admission: the per-object sections in the joiner's order, the players' solvers last, nothing
/// global (join_world_narrow).
fn narrow(s: Tables, mine: Tables) {
    if s.version() >= 3 {
        s.admit(mine, f::join_admit_shield);
        s.admit(mine, f::join_admit_nav);
        s.admit(mine, f::join_admit_attn);
    }
    s.admit_since(5, mine, c::world_flight_c);
    s.admit_since(6, mine, c::world_agent_c);
    s.admit_since(7, mine, c::world_route_c);
    if s.version() >= 8 {
        s.admit(mine, c::world_param_c);
        s.admit(mine, c::world_dock_c);
    }
    s.admit_since(9, mine, c::world_steer_c);
    if s.undk_count() != 0 {
        s.admit_since(13, mine, c::world_undk_c);
    }
    s.admit_since(10, mine, c::world_solver_c);
    s.admit_since(13, mine, f::join_admit_agtt);
    s.admit_since(13, mine, c::world_pcsv_c);
    s.admit_since(13, mine, f::join_admit_pbnk); // own_snap/solvers_of.h: where a player's ship is, for its autopilot
    s.admit_since(12, mine, c::world_splm_c); // own_snap/bends_of.h: their models are empty
}

/// Restore motion before PATH can prime its worker. Undocking precedes the solver even on newer packages.
fn motion(s: Tables, mine: Tables) {
    if s.version() >= 3 {
        s.admit(mine, f::join_admit_shield);
        s.admit(mine, f::join_admit_nav);
        s.admit(mine, f::join_admit_attn);
        s.admit_session(f::join_admit_keys);
    }
    s.admit_since(5, mine, c::world_flight_c);
    s.admit_since(6, mine, c::world_agent_c);
    s.admit_since(7, mine, c::world_route_c);
    if s.version() >= 8 {
        s.admit(mine, c::world_param_c);
        s.admit(mine, c::world_dock_c);
    }
    s.admit_since(9, mine, c::world_steer_c);
    s.admit_since(13, mine, c::world_undk_c);
    s.admit_since(10, mine, c::world_solver_c);
    s.admit_since(11, mine, c::world_grav_c);
}

/// Rebuild the live world before comparing the joiner's scheduled events.
fn schedules(s: Tables, mine: Tables) {
    s.admit_since(13, mine, f::join_admit_gravb);
    s.admit_since(13, mine, f::join_admit_viewl);
    s.admit_since(13, mine, f::join_admit_ikv);
    s.admit_since(13, mine, f::join_admit_anis);
    if s.version() >= 10 {
        s.admit_session(f::join_admit_bullets);
    }
    s.admit_since(13, mine, f::join_admit_ecos);
    s.admit_since(13, mine, f::join_admit_shpw);
    s.admit_since(13, mine, f::join_admit_stnw);
    s.admit_since(13, mine, f::join_admit_trdn);
    s.admit_since(13, mine, f::join_admit_npca);
    if s.version() >= 13 {
        s.admit_session(f::join_admit_code);
    }
    s.admit_since(13, mine, f::join_admit_engr);
    s.admit_since(13, mine, f::join_admit_turt);
    s.admit_since(13, mine, f::join_admit_bayf);
    s.admit_since(13, mine, f::join_admit_smov);
    s.admit_since(13, mine, f::join_admit_shgr);
    s.admit_since(13, mine, f::join_admit_bnds);
    s.admit_since(13, mine, f::join_admit_resv);
    s.admit_since(13, mine, f::join_admit_zref);
    s.admit_since(13, mine, c::world_pcsv_c);
    s.admit_since(13, mine, f::join_admit_conn);
    s.admit_since(13, mine, f::join_admit_warp);
    s.admit_since(13, mine, f::join_admit_omgs);
    s.admit_since(12, mine, c::world_splm_c);
    s.admit_since(13, mine, c::world_evqt_c);
    if c::world_has_anit_c() != 0 {
        s.admit_since(13, mine, f::join_admit_anit);
        if s.version() >= 13 {
            s.admit_session(f::join_evqt_diff_note);
        }
    }
}

/// Locate a bank relative to the current published view.
fn bank(object: Address, current: u32, relative: u32) -> Address {
    object.offset(VIEW_SLOTS + (current ^ relative) as usize * ATTN_VIEW_STRIDE)
}

/// Restore the counted parent reference in each requested bank before either view pass.
fn parents(s: Tables, mine: Tables) {
    let current = view_index();
    for i in 0..s.gravd_count() {
        let r = s.gravd()[i as usize];
        let object = resolve(mine, r.portable);
        if object.is_null() {
            c::count_gravd_missing_c();
            continue;
        }
        if r.flags & GRAVD_UNMAPPED != 0 {
            c::count_gravd_unmapped_c();
            continue;
        }
        let mut want = Address::NULL;
        if r.flags & GRAVD_NONE == 0 {
            want = resolve(mine, r.parent);
            if want.is_null() {
                c::count_gravd_missing_c();
                continue;
            }
        }
        let slot = bank(object, current, r.rel);
        let Some(have) = c::reader().read::<Address>(slot) else {
            c::count_gravd_missing_c();
            continue;
        };
        if have == want {
            c::count_gravd_equal_c();
        } else if view_parent_set(slot, want) {
            c::count_gravd_fixed_c();
        }
    }
}

/// Re-resolve the watched keys before both dumps so each side sees its own view of the world.
fn watch(s: Tables, mine: Tables, side: u8) {
    let mut i = 0;
    while i < c::world_watch_n_c() {
        s.watch_runtime(mine, i);
        i += 1;
    }
    c::world_watch_dump_c(side.into(), s.stamp_tick());
}

/// Write attention first. The histogram records every attempted flag change, even a failed poke.
fn publish(s: Tables, i: u32, rel: usize, slot: Address) {
    let at = slot.offset(VIEW_FLAGS);
    let Some(have) = c::reader().read::<u32>(at) else {
        c::count_viewf_missing_c();
        return;
    };
    let attention = slot.offset(VIEW_ATTENTION);
    if c::viewf_write.get() != 0
        && let Some(att) = c::reader().read::<u32>(attention)
        && att != s.viewf()[i as usize].attention[rel]
        && s.publish_attention(attention, i, rel)
    {
        c::count_viewf_attention_c();
    }
    let want = if c::viewf_write.get() != 0 {
        s.viewf()[i as usize].flags[rel]
    } else {
        (have & !c::viewf_bits.get()) | (s.viewf()[i as usize].flags[rel] & c::viewf_bits.get())
    };
    if have == want {
        c::count_viewf_equal_c();
    } else {
        views::hist_add(rel as u32, have, want);
        if c::poke(at, &want.to_ne_bytes()) != 0 {
            c::count_viewf_written_c();
        }
    }
}

/// Publish both banks unless this object is covered by an in-flight publication.
fn flags(s: Tables, mine: Tables) {
    let current = view_index();
    for i in 0..s.viewf_count() {
        let object = resolve(mine, s.viewf()[i as usize].portable);
        if object.is_null() {
            c::count_viewf_missing_c();
        } else if views::kept(object) {
            c::count_viewf_inflight_c();
        } else {
            for rel in 0..2 {
                publish(s, i, rel, bank(object, current, rel as u32));
            }
        }
    }
}

/// The histogram is still reported when writes were skipped by the view mask.
fn reporting_flags(s: Tables) -> bool {
    s.version() >= 13 && s.viewf_count() != 0 && (c::viewf_write.get() != 0 || c::viewf_bits.get() != 0)
}

/// Bracket view restoration with the two watch snapshots. Every world package gets the event census.
fn restore_views(s: Tables, mine: Tables) {
    if s.version() >= 13 && s.gravd_count() != 0 && c::view_skip.get() & 8 == 0 {
        parents(s, mine);
    }
    watch(s, mine, b'k');
    if s.version() >= 13 && s.viewk_count() != 0 && c::view_skip.get() & 2 == 0 {
        s.admit(mine, f::join_admit_viewk);
    }
    if s.version() >= 13 && s.viewf_count() != 0 {
        c::viewf_hist_n.set(0);
        s.admit(mine, f::join_viewf_keep_build);
    }
    if reporting_flags(s) && c::view_skip.get() & 1 == 0 {
        flags(s, mine);
    }
    c::world_census_c(f64::from_bits(s.game()));
    if reporting_flags(s) {
        views::hist_note();
    }
    if s.version() >= 13 {
        f::join_gravp_settled_parents();
    }
    s.admit_since(13, mine, c::world_motion_keep_c); // the published motion to put back with those poses
    s.admit_since(13, mine, f::join_gravd_keep_build);
    watch(s, mine, b'j');
}

/// Save the old schedule before writing. A failed cursor assignment leaves the preceding writes in place.
fn jobs(s: Tables) {
    let engine = jobe_engine();
    let mut own = JobeRecord { last: 0, flags: 0, len: 0, cursor: [0; JOBE_CURSOR] };
    if engine.is_null() || !jobe_read(engine, &mut own) {
        c::count_jobe_missing_c();
        return;
    }
    let r = s.jobe();
    c::world_job_last_c(own.last);
    c::world_job_len_c(own.len);
    engine.offset(JOB_LAST).store_plain(r.last);
    engine.offset(JOB_ENABLED).store_plain(u8::from(r.flags & JOBE_ENABLED != 0));
    engine.offset(JOB_RUNNING).store_plain(u8::from(r.flags & JOBE_RUNNING != 0));
    c::jobe_switch().store_plain(u8::from(r.flags & JOBE_GATE != 0));
    if s.assign_cursor(engine.offset(JOB_CURSOR)) {
        c::count_jobe_applied_c();
    } else {
        c::count_jobe_missing_c();
    }
}

/// Apply each build parent's last update only after the bodies are in their admitted state.
fn build_updates(s: Tables, mine: Tables) {
    for i in 0..s.bupd_count() {
        let r = s.bupd(i);
        let object = resolve(mine, r.portable);
        if object.is_null() {
            add(&c::bupd_missing);
            continue;
        }
        let at = object.offset(BUPD_FIELD);
        let own = c::reader()
            .read::<usize>(object)
            .filter(|&vt| c::build_parent(vt))
            .and_then(|_| c::reader().read::<u64>(at));
        match own {
            None => add(&c::bupd_shape),
            Some(last) if last == r.last => add(&c::bupd_equal),
            Some(_) => {
                at.store_plain(r.last);
                add(&c::bupd_written);
            }
        }
    }
}

/// Restore the sections that depend on created objects, ending with drift, bodies, build times and reference counts.
fn after_creation(s: Tables, mine: Tables) {
    s.admit_since(13, mine, c::world_noct_c);
    s.admit_since(13, mine, f::join_admit_agtt);
    s.admit_since(13, mine, f::join_admit_ares);
    s.admit_since(13, mine, f::join_admit_fobj);
    s.admit_since(13, mine, f::join_admit_pmod);
    s.admit_since(13, mine, f::join_admit_need);
    s.admit_since(13, mine, f::join_admit_acct);
    s.admit_since(13, mine, f::join_admit_kids);
    s.admit_since(13, mine, f::join_admit_door);
    s.admit_since(13, mine, f::join_admit_dkey);
    s.admit_since(13, mine, f::join_admit_defr);
    if s.version() >= 13 {
        s.admit_session(f::join_admit_bclk);
    }
    s.admit_since(13, mine, f::join_admit_dron);
    s.admit_since(13, mine, f::join_admit_refp);
    s.admit_since(13, mine, f::join_admit_spwn);
    s.admit_since(13, mine, f::join_admit_srcs);
    s.admit_since(13, mine, f::join_admit_lstn);
    s.admit_since(13, mine, f::join_admit_agcb);
    s.admit_since(13, mine, f::join_admit_pbnk);
    s.admit_since(13, mine, f::join_admit_pend);
    s.admit_since(13, mine, f::join_admit_keep_stamps);
    s.admit_since(13, mine, c::world_body_place_c); // first: a refresh makes a body's box where the body stands
    if s.version() >= 13 {
        s.admit_session(c::world_shape_hold_c);
    }
    s.admit_since(13, mine, f::join_admit_ldc);
    s.admit_since(13, mine, c::world_body_c);
    if s.version() >= 13 {
        build_updates(s, mine);
    }
    // behind every part that takes or gives a reference: GRAVD's parents and VIEWK's children, too, would take a
    // count below the session's that is lowered before
    s.admit_since(13, mine, f::join_admit_rcnt);
}

/// Each counter is read only when its predecessors are clear.
type Refusal = (extern "C" fn() -> u64, &'static CStr);

/// Strict mode reports the first mismatch in protocol order, independent of the package version.
const REFUSALS: &[Refusal] = &[
    (c::rx_health_missing, c"world:health_missing"),
    (c::rx_health_shape, c"world:health_shape"),
    (c::rx_health_conflict, c"world:health_conflict"),
    (c::rx_pose_missing, c"world:pose_missing"),
    (c::rx_pose_shape, c"world:pose_shape"),
    (c::rx_shield_missing, c"world:shield_missing"),
    (c::rx_shield_shape, c"world:shield_shape"),
    (c::rx_shield_conflict, c"world:shield_conflict"),
    (c::rx_shield_mods, c"world:shield_mods"),
    (c::rx_nav_missing, c"world:nav_missing"),
    (c::rx_nav_shape, c"world:nav_shape"),
    (c::rx_nav_unmapped, c"world:nav_unmapped"),
    (c::rx_attn_missing, c"world:attn_missing"),
    (c::rx_attn_shape, c"world:attn_shape"),
    (c::rx_keys_unarmed, c"world:keys_unarmed"),
    (c::rx_keys_actor, c"world:keys_actor"),
    (c::rx_keys_full, c"world:keys_full"),
    (c::rx_created_extra, c"world:created_extra"),
    (c::rx_region_missing, c"world:region_missing"),
    (c::rx_region_shape, c"world:region_shape"),
    (c::rx_path_missing, c"world:path_missing"),
    (c::rx_path_local, c"world:path_local"),
    (c::rx_path_extra, c"world:path_extra"),
    (c::rx_path_shape, c"world:path_shape"),
    (c::rx_flight_missing, c"world:flight_missing"),
    (c::rx_flight_kind, c"world:flight_kind"),
    (c::rx_flight_other, c"world:flight_other"),
    (c::rx_flight_shape, c"world:flight_shape"),
    (c::rx_flight_alloc, c"world:flight_alloc"),
    (c::rx_flight_word, c"world:flight_word"),
    (c::rx_agent_missing, c"world:agent_missing"),
    (c::rx_agent_shape, c"world:agent_shape"),
    (c::rx_agent_state, c"world:agent_state"),
    (c::rx_route_missing, c"world:route_missing"),
    (c::rx_route_other, c"world:route_other"),
    (c::rx_route_unmapped, c"world:route_unmapped"),
    (c::rx_route_shape, c"world:route_shape"),
    (c::rx_param_missing, c"world:param_missing"),
    (c::rx_param_shape, c"world:param_shape"),
    (c::rx_param_unmapped, c"world:param_unmapped"),
    (c::rx_dock_missing, c"world:dock_missing"),
    (c::rx_dock_kind, c"world:dock_kind"),
    (c::rx_dock_shape, c"world:dock_shape"),
    (c::rx_steer_missing, c"world:steer_missing"),
    (c::rx_steer_kind, c"world:steer_kind"),
    (c::rx_steer_shape, c"world:steer_shape"),
    (c::rx_steer_unmapped, c"world:steer_unmapped"),
    (c::rx_steer_other, c"world:steer_other"),
    (c::rx_steer_job, c"world:steer_job"),
    (c::rx_solver_missing, c"world:solver_missing"),
    (c::rx_solver_shape, c"world:solver_shape"),
    (c::rx_solver_kind, c"world:solver_kind"),
    (c::rx_grav_missing, c"world:grav_missing"),
    (c::rx_grav_kind, c"world:grav_kind"),
    (c::rx_grav_shape, c"world:grav_shape"),
    (c::rx_gravs_missing, c"world:gravs_missing"),
    (c::rx_splm_missing, c"world:splm_missing"),
    (c::rx_splm_kind, c"world:splm_kind"),
    (c::rx_splm_shape, c"world:splm_shape"),
    (c::rx_splm_alloc, c"world:splm_alloc"),
    (c::rx_splm_other, c"world:splm_other"),
    (c::rx_gravq_busy, c"world:gravq_busy"),
    (c::rx_gravq_alloc, c"world:gravq_alloc"),
    (c::rx_gravq_unmapped, c"world:gravq_unmapped"),
    (c::rx_gravq_other, c"world:gravq_other"),
];

/// Restore sections on the captured ID table. CREATED reports its own failure and stops admission.
pub fn apply(s: Tables, mine: Tables, strict: bool) -> c_int {
    if !mine.world_ids() {
        mine.free();
        return c::world_ids_failed_c();
    }
    if mine.id_count() != 0 {
        mine.sort_ids();
    }
    if health(s, mine).is_none() {
        mine.free();
        return c::fail_memory_c();
    }
    let mut rows = 0;
    for i in 0..s.pose_count() {
        pose(mine, s.pose(i), &mut rows);
    }
    if state::JOIN_WORLD_NARROW.get() != 0 {
        narrow(s, mine);
        mine.free();
        return 1;
    }
    motion(s, mine);
    schedules(s, mine);
    restore_views(s, mine);
    if s.version() >= 13 && s.has_jobe() {
        jobs(s);
    }
    if s.version() >= 4 {
        s.admit(mine, f::join_admit_region);
        s.admit_path(strict);
    }
    if s.admit(mine, f::join_admit_created) == 0 {
        mine.free();
        return 0;
    }
    after_creation(s, mine);
    if s.version() >= 13 {
        mine.dock_queues_start(s.stamp_tick());
    }
    if s.version() >= 9 {
        super::super::avoidance_refresh::admit(s.stamp_tick());
    }
    mine.free();
    if strict {
        for &(count, detail) in REFUSALS {
            if count() != 0 {
                return c::world_mismatch(detail);
            }
        }
    }
    1
}

/// Sample strict mode once. Version one has no world table and needs no temporary storage.
pub fn admit(s: Tables) -> c_int {
    let strict = c::world_strict_c() != 0;
    if s.version() < 2 { 1 } else { s.with_world_ids(strict) }
}
