//! The records' order and shapes, version by version, once the package's read has every section in the tables
//! (C's join_package_shapes and its sixteen join_shapes_* parts, in their order): each section sorted by its key,
//! each key once, every field within what the capture writes. A refusal names its reason as C's `why` texts do; a
//! world table out of order without a reason of its own refuses as "world_order". The structure checks of
//! session/join/join_world and admit (join_path_shape ..) stay kept C, called in C's order.
use x4::CText;
use x4::data::{return_unit_event, trade_cargo_arrived_event};

use super::c_api::{KeptShape, TablesOut, actor_capacity, bclk_entries};
use super::records::{
    AGTT_WAY, AnisRecord, AresRecord, AttkRecord, BodyRecord, DEFR_TRADE, DEFR_UNIT, DefrRecord, GRAVB_ROLES,
    GUN_BARRELS, IKV_GROUPS, IKV_JOINTS, KEYS_ATTENTION_ACTOR, KEYS_TABLES, KidsRecord, LDC_ACCEL,
    LIVEF_BITS, NeedRecord, RefpRecord, ShootRecord, SpwnRecord, SrcsRecord, ViewlRecord,
};

/// A check's outcome: Err with the refusal's reason.
type Shaped = Result<(), CText>;

/// The reason of a world table out of order (C's first `why`, which the order checks leave standing).
const WORLD_ORDER: CText = CText::of(c"world_order");

/// The package version that brought PATH and REGION.
const VERSION_PATH: u32 = 4;

/// The package version that brought AGENT.
const VERSION_AGENT: u32 = 6;

/// The package version that brought ROUTE.
const VERSION_ROUTE: u32 = 7;

/// The package version that brought PARAM and DOCK.
const VERSION_PARAM: u32 = 8;

/// The package version that brought STEER and STEERPT.
const VERSION_STEER: u32 = 9;

/// The package version that brought SOLVER and BULLET.
const VERSION_SOLVER: u32 = 10;

/// The package version that brought GRAV, GRAVC and GRAVS.
const VERSION_GRAV: u32 = 11;

/// The package version that brought SPLM, GRAVN, GRAVP and GRAVQ.
const VERSION_SPLM: u32 = 12;

/// The package version that brought JOBE .. BAYF (every later check).
const VERSION_ALL: u32 = 13;

/// The most an object code counter may stand at (C's 0x1000000u in the CODE check).
const CODE_COUNTER_MAX: u32 = 0x0100_0000;

/// The most a code seed may be: 24 bits (C's 0xffffffu in the CODE check).
const CODE_SEED_MAX: u32 = 0x00ff_ffff;

/// The flag bits a PBNK record may carry (C's ~63u).
const PBNK_FLAGS: u32 = 63;

/// The drone and transport modes a DRON record may name: below 0x40.
const DRON_MODES: u32 = 0x40;

/// The class buckets a KIDS record may name: below 128.
const KIDS_BUCKETS: u32 = 128;

/// The most stages an ANIS record may hold.
const ANIS_STAGES_MAX: u16 = 64;

/// A BCLK record's slot without its top bit (the top bit: an observed note, session/join/join_world).
const BCLK_SLOT: u32 = 0x7fff_ffff;

/// The records' order and shapes for a package of `version`: None when they hold, else the reason (C's
/// join_package_shapes: 0 with *why set).
pub fn shapes(t: TablesOut, version: u32) -> Option<CText> {
    world_region(t)
        .and_then(|()| path_solver(t, version))
        .and_then(|()| bullet_viewf(t, version))
        .and_then(|()| viewp_spec(t, version))
        .and_then(|()| navc_bupd(t, version))
        .and_then(|()| ldc_agtt(t, version))
        .and_then(|()| agcb_viewl(t, version))
        .and_then(|()| ikv_trdn(t, version))
        .and_then(|()| npca_bnds(t, version))
        .and_then(|()| omgs_warp(t, version))
        .and_then(|()| ares_srcs(t, version))
        .and_then(|()| cuei_smov(t, version))
        .and_then(|()| bayf_spwn(t, version))
        .and_then(|()| refp_kids(t, version))
        .and_then(|()| acct_sref(t, version))
        .and_then(|()| zref_fobj(t, version))
        .err()
}

/// Err(`reason`) when `ok` fails.
fn require(ok: bool, reason: &'static core::ffi::CStr) -> Shaped {
    if ok { Ok(()) } else { Err(CText::of(reason)) }
}

/// Whether every record holds `ok`, given the record before it (None for the first; C's loops over i and i - 1).
fn each<T>(records: &[T], ok: impl Fn(Option<&T>, &T) -> bool) -> bool {
    records.iter().enumerate().all(|(i, record)| ok(i.checked_sub(1).map(|before| &records[before]), record))
}

/// Whether the records' keys rise strictly (each once, sorted; a key may be 0).
fn rising<T>(records: &[T], key: impl Fn(&T) -> u64) -> bool {
    records.windows(2).all(|pair| key(&pair[0]) < key(&pair[1]))
}

/// Whether every key is set and the keys rise strictly (C's `!r->portable || (i && prev >= r->portable)`).
fn keyed<T>(records: &[T], key: impl Fn(&T) -> u64) -> bool {
    each(records, |before, record| key(record) != 0 && before.is_none_or(|p| key(p) < key(record)))
}

/// Whether all `bytes` are 0.
fn zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|&byte| byte == 0)
}

/// HEALTH .. ATTN by portable key, KEYS by (table, key), REGION by (region, field): each once, KEYS of a known table
/// with an actor only in the actor tables, REGION with a region and no flags (C's join_shapes_world_region).
fn world_region(t: TablesOut) -> Shaped {
    let sorted = rising(t.health_records(), |r| r.portable)
        && rising(t.pose_records(), |r| r.portable)
        && rising(t.shield_records(), |r| r.portable)
        && rising(t.nav_records(), |r| r.portable)
        && rising(t.attn_records(), |r| r.portable);
    if !sorted {
        return Err(WORLD_ORDER);
    }
    let actors = actor_capacity();
    let keys = t.keys_records();
    for (i, k) in keys.iter().enumerate() {
        let actor_table = k.table >= KEYS_ATTENTION_ACTOR;
        let actor_ok = if actor_table { k.actor != 0 && k.actor <= actors } else { k.actor == 0 };
        require(k.key != 0 && k.table != 0 && k.table < KEYS_TABLES && actor_ok, c"keys_shape")?;
        if i > 0 && (keys[i - 1].table, keys[i - 1].key) >= (k.table, k.key) {
            return Err(WORLD_ORDER);
        }
    }
    let regions = t.region_records();
    for (i, g) in regions.iter().enumerate() {
        require(g.region != 0 && g.flags == 0, c"region_shape")?;
        if i > 0 && (regions[i - 1].region, regions[i - 1].field) >= (g.region, g.field) {
            return Err(WORLD_ORDER);
        }
    }
    Ok(())
}

/// PATH (version 4), FLIGHT by portable key and its SPLINE, AGENT (6), ROUTE (7), PARAM (8), DOCK by portable key
/// and its shape, STEER (9), SOLVER (10) by their kept checks (C's join_shapes_path_solver).
fn path_solver(t: TablesOut, version: u32) -> Shaped {
    require(version < VERSION_PATH || t.kept_shape(KeptShape::Path), c"path_shape")?;
    if !rising(t.flight_records(), |r| r.portable) {
        return Err(WORLD_ORDER);
    }
    require(t.kept_shape(KeptShape::Flight), c"flight_shape")?;
    require(version < VERSION_AGENT || t.kept_shape(KeptShape::Agent), c"agent_shape")?;
    require(version < VERSION_ROUTE || t.kept_shape(KeptShape::Route), c"route_shape")?;
    require(version < VERSION_PARAM || t.kept_shape(KeptShape::Param), c"param_shape")?;
    if !rising(t.dock_records(), |r| r.portable) {
        return Err(WORLD_ORDER);
    }
    require(t.kept_shape(KeptShape::Dock), c"dock_shape")?;
    require(version < VERSION_STEER || t.kept_shape(KeptShape::Steer), c"steer_shape")?;
    require(version < VERSION_SOLVER || t.kept_shape(KeptShape::Solver), c"solver_shape")
}

/// BULLET (10), GRAV (11), SPLM, GRAVN, GRAVP, GRAVQ (12), JOBE, EVQT, GRAVD, VIEWK (13) by their kept checks, VIEWF
/// keyed (C's join_shapes_bullet_viewf).
fn bullet_viewf(t: TablesOut, version: u32) -> Shaped {
    let since = |first: u32, shape: KeptShape| version < first || t.kept_shape(shape);
    require(since(VERSION_SOLVER, KeptShape::Bullet), c"bullet_shape")?;
    require(since(VERSION_GRAV, KeptShape::Grav), c"grav_shape")?;
    require(since(VERSION_SPLM, KeptShape::Splm), c"splm_shape")?;
    require(since(VERSION_SPLM, KeptShape::Gravn), c"gravn_shape")?;
    require(since(VERSION_SPLM, KeptShape::Gravp), c"gravp_shape")?;
    require(since(VERSION_SPLM, KeptShape::Gravq), c"gravq_shape")?;
    require(since(VERSION_ALL, KeptShape::Jobe), c"jobe_shape")?;
    require(since(VERSION_ALL, KeptShape::Evqt), c"evqt_shape")?;
    require(since(VERSION_ALL, KeptShape::Gravd), c"gravd_shape")?;
    require(since(VERSION_ALL, KeptShape::Viewk), c"viewk_shape")?;
    require(version < VERSION_ALL || keyed(t.viewf_records(), |r| r.portable), c"viewf_shape")
}

/// Whether a SHOOT record holds: its flags 0 or 1, the controller's class set exactly with one, no aim cone without.
fn shoot_ok(r: &ShootRecord) -> bool {
    r.has_ctl <= 1
        && (r.ctl_vt == 0) == (r.has_ctl == 0)
        && r.wflags.iter().all(|&flag| flag <= 1)
        && r.cflags.iter().all(|&flag| flag <= 1)
        && zero(&r.pad)
        && (r.has_ctl != 0 || r.tol == 0)
}

/// Whether an ATTK record holds, by (portable, kind): attack times (kind 0), a ship's evasion (kind 1: a time, a
/// float, no attacker), a gun's chosen target (kind 2: at most a target), its aim point (kind 3: four floats), a
/// shooter in a player's list (kind 4: the player and a time; of this kind one for each player) or a gun's barrels
/// and whether it aims and turns back (kind 5: two numbers below GUN_BARRELS and two flags, not all 0).
fn attk_ok(before: Option<&AttkRecord>, r: &AttkRecord) -> bool {
    let kind_ok = match r.pad {
        0 => (r.times[0] | r.times[1] | r.times[2]) != 0,
        1 => {
            r.times[0] != 0
                && r.times[1] <= u64::from(u32::MAX)
                && r.times[2] == 0
                && r.attacker == 0
                && r.method == 0
        }
        2 => (r.times[0] | r.times[1] | r.times[2]) == 0 && r.method == 0,
        3 => r.times[2] == 0 && r.attacker == 0 && r.method == 0,
        4 => r.attacker != 0 && r.times[0] != 0 && (r.times[1] | r.times[2]) == 0 && r.method == 0,
        5 => {
            r.times != [0; 3]
                && r.times[0] < GUN_BARRELS
                && r.times[1] < GUN_BARRELS
                && r.times[2] <= 3
                && r.attacker == 0
                && r.method == 0
        }
        _ => false,
    };
    let place = |x: &AttkRecord| (x.portable, x.pad, if r.pad == 4 { x.attacker } else { 0 });
    kind_ok && r.portable != 0 && before.is_none_or(|p| place(p) < place(r))
}

/// VIEWP keyed; SHOOT, LIVEF keyed with their own fields; ATTK by (portable, kind); SPEC by (portable, kind)
/// (version 13; C's join_shapes_viewp_spec).
fn viewp_spec(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    require(keyed(t.viewp_records(), |r| r.portable), c"viewp_shape")?;
    let shoot = t.shoot_records();
    require(keyed(shoot, |r| r.portable) && shoot.iter().all(shoot_ok), c"shoot_shape")?;
    require(each(t.attk_records(), attk_ok), c"attk_shape")?;
    let livef = t.livef_records();
    let livef_ok = livef.iter().all(|r| {
        let bits = r.set | r.clear;
        r.set & r.clear == 0 && bits & !LIVEF_BITS == 0 && bits != 0
    });
    require(keyed(livef, |r| r.portable) && livef_ok, c"livef_shape")?;
    let spec = each(t.spec_records(), |before, r| {
        r.portable != 0 && before.is_none_or(|p| (p.portable, p.kind) < (r.portable, r.kind))
    });
    require(spec, c"spec_shape")
}

/// Whether a BODY record holds: which body 0 or 1, its moving mark 0 or 1, by (portable, which).
fn body_ok(before: Option<&BodyRecord>, r: &BodyRecord) -> bool {
    r.portable != 0
        && r.which <= 2
        && r.pad <= 1
        && before.is_none_or(|p| (p.portable, p.which) < (r.portable, r.which))
}

/// NAVC keyed, JOBS by place with a hash each, GONE keyed, BODY by (portable, which), BUPD keyed (version 13; C's
/// join_shapes_navc_bupd).
fn navc_bupd(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    require(keyed(t.navc_records(), |r| r.portable), c"navc_shape")?;
    let jobs = each(t.jobs_records(), |before, r| r.hash != 0 && before.is_none_or(|p| p.index < r.index));
    require(jobs, c"jobs_shape")?;
    require(keyed(t.gone_records(), |r| r.portable), c"gone_shape")?;
    require(each(t.body_records(), body_ok), c"body_shape")?;
    require(keyed(t.bupd_records(), |r| r.portable), c"bupd_shape")
}

/// LDC keyed with zero padding, NAVT keyed, NMESH not of one word and rising from its third, NOCT's kept check, AGTT
/// one per AGENT record with its key (version 13; C's join_shapes_ldc_agtt).
fn ldc_agtt(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    let ldc = t.ldc_records();
    require(
        keyed(ldc, |r| r.portable) && ldc.iter().all(|r| r.kind <= LDC_ACCEL && zero(&r.pad)),
        c"ldc_shape",
    )?;
    require(keyed(t.navt_records(), |r| r.portable), c"navt_shape")?;
    let nmesh = t.nmesh_records();
    let words = nmesh.get(2..).unwrap_or_default();
    require(nmesh.len() != 1 && rising(words, |r| r.v), c"nmesh_shape")?;
    require(t.noct_count() == 0 || t.kept_shape(KeptShape::Noct), c"noct_shape")?;
    let agtt = t.agtt_records();
    if !agtt.is_empty() {
        let agent = t.agent_records();
        let same = agtt.len() == agent.len()
            && agtt.iter().zip(agent).all(|(r, a)| r.portable == a.portable && zero(&r.flag[AGTT_WAY..]));
        require(same, c"agtt_shape")?;
    }
    Ok(())
}

/// Whether a VIEWL record holds: no padding, its view flags 0 or 1 and not both 0.
fn viewl_ok(r: &ViewlRecord) -> bool {
    zero(&r.pad) && r.live <= 1 && r.player <= 1 && (r.live | r.player) != 0
}

/// AGCB keyed; PBNK, PEND keyed with their own fields; GRAVB by (portable, role); VIEWL keyed with a view flag (version
/// 13; C's join_shapes_agcb_viewl).
fn agcb_viewl(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    require(keyed(t.agcb_records(), |r| r.portable), c"agcb_shape")?;
    let pbnk = t.pbnk_records();
    let pbnk_ok = pbnk.iter().all(|r| r.pad == 0 && r.flags & !PBNK_FLAGS == 0);
    require(keyed(pbnk, |r| r.portable) && pbnk_ok, c"pbnk_shape")?;
    let pend = t.pend_records();
    require(keyed(pend, |r| r.portable) && pend.iter().all(|r| r.word != 0 && r.pad == 0), c"pend_shape")?;
    let gravb = each(t.gravb_records(), |before, r| {
        r.portable != 0
            && r.role < GRAVB_ROLES
            && before.is_none_or(|p| (p.portable, p.role) < (r.portable, r.role))
    });
    require(gravb, c"gravb_shape")?;
    let viewl = t.viewl_records();
    require(keyed(viewl, |r| r.portable) && viewl.iter().all(viewl_ok), c"viewl_shape")
}

/// IKV by (portable, group, joint) within the skeleton's bounds, RCNT by created keys with a count, ECOS, SHPW, TRDN
/// keyed (version 13; C's join_shapes_ikv_trdn).
fn ikv_trdn(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    let ikv = each(t.ikv_records(), |before, r| {
        r.portable != 0
            && r.pad == 0
            && r.group < IKV_GROUPS
            && r.joint < IKV_JOINTS
            && before.is_none_or(|p| (p.portable, p.group, p.joint) < (r.portable, r.group, r.joint))
    });
    require(ikv, c"ikv_shape")?;
    let rcnt = each(t.rcnt_records(), |before, r| {
        r.portable >> 63 != 0 && r.pad == 0 && r.count != 0 && before.is_none_or(|p| p.portable < r.portable)
    });
    require(rcnt, c"rcnt_shape")?;
    require(keyed(t.ecos_records(), |r| r.portable), c"ecos_shape")?;
    require(keyed(t.shpw_records(), |r| r.portable), c"shpw_shape")?;
    require(keyed(t.trdn_records(), |r| r.portable), c"trdn_shape")
}

/// NPCA keyed with flags 1 .. 3, JOBG by hash, at most one CODE within its bounds, ENGR keyed, SHGR by (container,
/// ship, key), BNDS keyed (version 13; C's join_shapes_npca_bnds).
fn npca_bnds(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    let npca = t.npca_records();
    require(keyed(npca, |r| r.portable) && npca.iter().all(|r| r.flags != 0 && r.flags <= 4), c"npca_shape")?;
    require(keyed(t.jobg_records(), |r| r.hash), c"jobg_shape")?;
    let code = match t.code_records() {
        [] => true,
        [only] => only.counter <= CODE_COUNTER_MAX && only.seed <= CODE_SEED_MAX,
        _ => false,
    };
    require(code, c"code_shape")?;
    let engr = t.engr_records();
    require(keyed(engr, |r| r.portable) && engr.iter().all(|r| r.pad == 0), c"engr_shape")?;
    let shgr = each(t.shgr_records(), |before, a| {
        a.container != 0
            && a.ship != 0
            && a.pad & 255 <= 1
            && before.is_none_or(|p| (p.container, p.ship, p.key) < (a.container, a.ship, a.key))
    });
    require(shgr, c"shgr_shape")?;
    let bnds = t.bnds_records();
    require(keyed(bnds, |r| r.portable) && bnds.iter().all(|r| r.pad == 0), c"bnds_shape")
}

/// OMGS by (portable, which), RESV by (zone, owner, index), PCSV's kept check, CONN by (owner, id) with keyed ends,
/// WARP by (portable, index) without flags (version 13; C's join_shapes_omgs_warp).
fn omgs_warp(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    let omgs = each(t.omgs_records(), |before, o| {
        o.portable != 0
            && o.which <= 1
            && o.pad == 0
            && before.is_none_or(|p| (p.portable, p.which) < (o.portable, o.which))
    });
    require(omgs, c"omgs_shape")?;
    let resv = each(t.resv_records(), |before, a| {
        a.zone != 0
            && a.owner != 0
            && before.is_none_or(|p| (p.zone, p.owner, p.index) < (a.zone, a.owner, a.index))
    });
    require(resv, c"resv_shape")?;
    require(t.kept_shape(KeptShape::Pcsv), c"pcsv_shape")?;
    let conn = each(t.conn_records(), |before, a| {
        a.owner != 0
            && a.id != 0
            && a.peer_owner != 0
            && a.peer_id != 0
            && before.is_none_or(|p| (p.owner, p.id) < (a.owner, a.id))
    });
    require(conn, c"conn_shape")?;
    let warp = each(t.warp_records(), |before, a| {
        a.portable != 0
            && a.flags == 0
            && before.is_none_or(|p| (p.portable, p.index) < (a.portable, a.index))
    });
    require(warp, c"warp_shape")
}

/// Whether an ARES record holds: known flags, no ID left in either bank's first word.
fn ares_ok(a: &AresRecord) -> bool {
    a.flags & !3 == 0 && a.reserved == 0 && zero(&a.bank[0][..8]) && zero(&a.bank[1][..8])
}

/// Whether an SRCS record holds: a known kind and an owner, the unmapped flag exactly without a source, after the
/// record before it by (kind, owner, script, index).
fn srcs_ok(before: Option<&SrcsRecord>, a: &SrcsRecord) -> bool {
    let order = |r: &SrcsRecord| (r.kind, r.owner, r.script, r.index);
    let after = before.is_none_or(|p| order(p) < order(a));
    a.kind != 0
        && a.kind <= 3
        && a.owner != 0
        && a.flags & !1 == 0
        && a.reserved == 0
        && (a.flags & 1 == 0) == (a.source != 0)
        && after
}

/// ARES keyed with clear banks, LSTN by (source, type, index) (session/join/join_world's order), UNDK keyed with its
/// ID word 0, SRCS by (kind, owner, script, index) (version 13; C's join_shapes_ares_srcs).
fn ares_srcs(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    let ares = t.ares_records();
    require(keyed(ares, |r| r.portable) && ares.iter().all(ares_ok), c"ares_shape")?;
    let lstn = t.lstn_records();
    let lstn_ok = lstn
        .iter()
        .enumerate()
        .all(|(i, a)| a.source != 0 && a.kind <= 4 && a.flags & !1 == 0 && (i == 0 || t.lstn_order(i) < 0));
    require(lstn_ok, c"lstn_shape")?;
    let undk = t.undk_records();
    let undk_ok = undk.iter().all(|a| a.flags & !0x3f == 0 && a.reserved == 0 && zero(&a.state[8..16]));
    require(keyed(undk, |r| r.portable) && undk_ok, c"undk_shape")?;
    require(each(t.srcs_records(), srcs_ok), c"srcs_shape")
}

/// CUEI by ordinal with a runtime ID each, ANIL by (portable, part, place), BCLK by slot within the clock, HWCF's
/// kept check, TURT and SMOV keyed (version 13; C's join_shapes_cuei_smov).
fn cuei_smov(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    let cuei = each(t.cuei_records(), |before, a| {
        a.runtime != 0 && a.reserved == 0 && before.is_none_or(|p| p.ordinal < a.ordinal)
    });
    require(cuei, c"cuei_shape")?;
    let anil = each(t.anil_records(), |before, a| {
        a.portable != 0
            && a.reserved == 0
            && a.pad == 0
            && before.is_none_or(|p| (p.portable, p.part, p.place) < (a.portable, a.part, a.place))
    });
    require(anil, c"anil_shape")?;
    let entries = bclk_entries();
    let bclk = each(t.bclk_records(), |before, r| {
        let slot = r.slot & BCLK_SLOT;
        r.id != 0 && slot < entries && before.is_none_or(|p| p.slot & BCLK_SLOT < slot)
    });
    require(bclk, c"bclk_shape")?;
    require(t.kept_shape(KeptShape::Hwcf), c"hwcf_shape")?;
    require(keyed(t.turt_records(), |r| r.portable), c"turt_shape")?;
    require(keyed(t.smov_records(), |r| r.portable), c"smov_shape")
}

/// Whether a DEFR record holds: a trade's arrival or a unit's return with nothing else set, in list order.
fn defr_ok(before: Option<&DefrRecord>, r: &DefrRecord) -> bool {
    let arrived = trade_cargo_arrived_event::global::VTABLE.rva;
    let returned = return_unit_event::global::VTABLE.rva;
    let trade = r.flags == DEFR_TRADE && r.cls == arrived && r.word == 0 && (r.seller != 0 || r.buyer != 0);
    let unit = r.flags == DEFR_UNIT
        && r.cls == returned
        && r.stamp == 0
        && r.seller == 0
        && r.buyer == 0
        && r.partner == 0
        && r.amount == 0;
    r.portable != 0 && (trade || unit) && before.is_none_or(|p| p.index < r.index)
}

/// Whether an SPWN record holds: a region, a field (flag 1) or an area (flag 2) with nothing else set.
fn spwn_ok(r: &SpwnRecord) -> bool {
    let place_ok = if r.flags & 2 != 0 { r.sector != 0 } else { r.sector == 0 && r.area == 0 };
    r.portable != 0
        && r.region != 0
        && r.flags != 0
        && r.flags & !3 == 0
        && r.pad == 0
        && (r.flags & 1 != 0 || r.field == 0)
        && place_ok
}

/// BAYF keyed with a flag byte, DEFR in list order, DKEY by (container, key), SPWN keyed (version 13; C's
/// join_shapes_bayf_spwn).
fn bayf_spwn(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    let bayf = t.bayf_records();
    require(keyed(bayf, |r| r.portable) && bayf.iter().all(|r| r.flag <= 255 && r.pad == 0), c"bayf_shape")?;
    require(each(t.defr_records(), defr_ok), c"defr_shape")?;
    let dkey = each(t.dkey_records(), |before, r| {
        r.portable != 0 && before.is_none_or(|p| (p.portable, p.key) < (r.portable, r.key))
    });
    require(dkey, c"dkey_shape")?;
    let spwn = t.spwn_records();
    require(keyed(spwn, |r| r.portable) && spwn.iter().all(spwn_ok), c"spwn_shape")
}

/// Whether a REFP record holds: a ware, which 0 or 1, a price with hundredths, by (portable, which, ware).
fn refp_ok(before: Option<&RefpRecord>, r: &RefpRecord) -> bool {
    r.portable != 0
        && r.ware != 0
        && r.which <= 1
        && r.pad == 0
        && (r.buy % 100 != 0 || r.sell % 100 != 0)
        && before.is_none_or(|p| (p.portable, p.which, p.ware) < (r.portable, r.which, r.ware))
}

/// Whether a KIDS record holds: a parent and a child, a bucket's indices from 0 one by one, by (parent, bucket).
fn kids_ok(before: Option<&KidsRecord>, r: &KidsRecord) -> bool {
    let same = before.filter(|p| p.parent == r.parent && p.bucket == r.bucket);
    let index = same.map_or(0, |p| p.index.wrapping_add(1));
    let sorted = same.is_some() || before.is_none_or(|p| (p.parent, p.bucket) < (r.parent, r.bucket));
    r.parent != 0 && r.child != 0 && r.bucket < KIDS_BUCKETS && r.index == index && sorted
}

/// REFP by (portable, which, ware), DRON keyed with modes below 0x40, DOOR keyed with flags 1 .. 3, KIDS by (parent,
/// bucket, index) (version 13; C's join_shapes_refp_kids).
fn refp_kids(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    require(each(t.refp_records(), refp_ok), c"refp_shape")?;
    let dron = t.dron_records();
    let dron_ok = dron.iter().all(|r| r.pending.iter().all(|&mode| mode < DRON_MODES) && r.user < DRON_MODES);
    require(keyed(dron, |r| r.portable) && dron_ok, c"dron_shape")?;
    let door = t.door_records();
    require(keyed(door, |r| r.portable) && door.iter().all(|r| r.flags != 0 && r.flags <= 3), c"door_shape")?;
    require(each(t.kids_records(), kids_ok), c"kids_shape")
}

/// Whether a NEED record holds: a container's head (which 0: no amount, flags of three bits, a ware) before its
/// entries (which 1 or 2: no flags, a ware), sorted by container, then by (which, ware) within it.
fn need_ok(before: Option<&NeedRecord>, r: &NeedRecord) -> bool {
    let head = before.is_none_or(|p| p.portable != r.portable);
    let fields_ok =
        if r.which == 0 { r.amount == 0 && r.flags <= 7 && r.ware != 0 } else { r.flags == 0 && r.ware != 0 };
    let entry_after = |p: &NeedRecord| (p.which, p.ware) < (r.which, r.ware);
    let sorted = before.is_none_or(|p| p.portable <= r.portable && (head || entry_after(p)));
    r.portable != 0 && r.which <= 2 && r.pad == 0 && head == (r.which == 0) && fields_ok && sorted
}

/// ACCT keyed and never the default, NEED by container with its head first, PMOD keyed, SREF a rotation or a
/// position whose rest is 0 (version 13; C's join_shapes_acct_sref).
fn acct_sref(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    let acct = t.acct_records();
    require(keyed(acct, |r| r.portable) && acct.iter().all(|r| r.account >= 2), c"acct_shape")?;
    require(each(t.need_records(), need_ok), c"need_shape")?;
    require(keyed(t.pmod_records(), |r| r.portable), c"pmod_shape")?;
    let sref = t.sref_records().iter().all(|a| {
        let rest = a.kind == 2 && !zero(&a.value[16..48]);
        (a.kind == 1 || a.kind == 2) && a.pad == 0 && !rest
    });
    require(sref, c"sref_shape")
}

/// Whether an ANIS record holds: at most 64 stages, no first index without a stage, the +0x70 word 0 or 1, by
/// (portable, part).
fn anis_ok(before: Option<&AnisRecord>, a: &AnisRecord) -> bool {
    a.portable != 0
        && a.stages <= ANIS_STAGES_MAX
        && (a.stages != 0 || a.first == u32::MAX)
        && a.w70 <= 1
        && before.is_none_or(|p| (p.portable, p.part) < (a.portable, a.part))
}

/// ZREF keyed by zone without padding, ANIS by (portable, part), FOBJ in session/join/join_world's order with the
/// object 0 exactly when unmapped (version 13; C's join_shapes_zref_fobj).
fn zref_fobj(t: TablesOut, version: u32) -> Shaped {
    if version < VERSION_ALL {
        return Ok(());
    }
    let zref = t.zref_records();
    require(keyed(zref, |r| r.zone) && zref.iter().all(|r| r.pad == 0), c"zref_shape")?;
    require(each(t.anis_records(), anis_ok), c"anis_shape")?;
    let fobj = t.fobj_records().iter().enumerate().all(|(i, a)| {
        a.region != 0
            && a.flags & !1 == 0
            && a.reserved == 0
            && (a.flags & 1 == 0) == (a.object != 0)
            && (i == 0 || t.fobj_order(i) < 0)
    });
    require(fobj, c"fobj_shape")
}
