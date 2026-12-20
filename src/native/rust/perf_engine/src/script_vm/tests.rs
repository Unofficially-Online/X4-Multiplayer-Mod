//! Pure-`core` unit tests for `perf/script_vm`: multi-shard bit-identity, reversed shard order,
//! native fallback hand-back, step budget enforcement, and default-off switch parsing.
use super::aot_hot::{
    self, HASH_LIB_TARGET_SELECTION, HASH_MASSTRAFFIC_GENERIC, HASH_MOVE_SEEKENEMIES, HASH_ORDER_WAIT,
    HOT_SCRIPTS, LIB_TARGET_SELECTION_BB_BEST_SCORE, LIB_TARGET_SELECTION_BB_BEST_TARGET,
    LIB_TARGET_SELECTION_BB_IS_PLAYER_SHIP, LIB_TARGET_SELECTION_BB_PLAYER_AGE,
    LIB_TARGET_SELECTION_BB_PRIORITY, LIB_TARGET_SELECTION_BB_RETURN_VAR, LIB_TARGET_SELECTION_BB_TARGET,
    LIB_TARGET_SELECTION_BB_TARGET_COUNT, MASSTRAFFIC_GENERIC_BB_ARMED, MASSTRAFFIC_GENERIC_BB_EVADE_DEST,
    MASSTRAFFIC_GENERIC_BB_HOSTILE, MASSTRAFFIC_GENERIC_BB_RETURN_VAR, MOVE_SEEKENEMIES_BB_IS_PLAYER_SHIP,
    MOVE_SEEKENEMIES_BB_PURPOSE_OK, MOVE_SEEKENEMIES_BB_RETURN_VAR, ORDER_WAIT_BB_ALLOWDOCKED,
    ORDER_WAIT_BB_ELAPSED, ORDER_WAIT_BB_IS_DOCKED, ORDER_WAIT_BB_TIMEOUT,
};
use super::bytecode::{Op, Program};
use super::commit::{CommittedLog, apply_to_contexts, collect_and_sort, contexts_digest};
use super::live_bridge::{BridgeEnv, EmptyReadView, LiveBridge, VmOutcome, ticks_to_wait_ms};
use super::mode_of;
use super::value::Val;
use super::vm::{
    EffectBuf, EntitySnapshot, MAX_STEPS_PER_TICK, ScriptContext, ScriptReadView, ShardStats, SliceReadView,
    run_script_shard, step_entity,
};

/// Blackboard key holding the entity's target RID.
const BB_TARGET: u32 = 1;
/// Blackboard key storing the last RNG roll.
const BB_ROLL: u32 = 2;
/// Blackboard key storing the chosen posture (`1` combat, `2` trade).
const BB_POSTURE: u32 = 3;
/// Blackboard key storing computed engagement score.
const BB_SCORE: u32 = 4;

/// Order tag for attack maneuver.
const ORDER_ATTACK: u32 = 101;
/// Order tag for trade run.
const ORDER_TRADE: u32 = 202;
/// Signal ID notifying allies of an engagement.
const SIG_ENGAGE: u32 = 77;
/// Signal ID notifying trade partner.
const SIG_TRADE_READY: u32 = 88;

/// Build a branching combat/trade AI decision program exercising arithmetic, distance, RNG, signals, orders, and waits.
fn build_combat_trade_program() -> Program<32> {
    let mut p = Program::<32>::new();
    let c_range = p.push_const(Val::Float(3500.0)).unwrap();
    let c_attack = p.push_const(Val::OrderTag(ORDER_ATTACK)).unwrap();
    let c_trade = p.push_const(Val::OrderTag(ORDER_TRADE)).unwrap();
    let c_posture_combat = p.push_const(Val::Int(1)).unwrap();
    let c_posture_trade = p.push_const(Val::Int(2)).unwrap();
    let c_wait_combat = p.push_const(Val::Int(3)).unwrap();
    let c_wait_trade = p.push_const(Val::Int(5)).unwrap();
    let c_bonus = p.push_const(Val::Float(250.0)).unwrap();

    p.push_op(Op::LoadBlackboard { dst: 0, key: BB_TARGET }).unwrap(); // 0
    p.push_op(Op::QueryDistance { dst: 1, other_reg: 0 }).unwrap(); // 1
    p.push_op(Op::LoadConst { dst: 2, imm: c_range }).unwrap(); // 2
    p.push_op(Op::CmpLt { dst: 3, lhs: 1, rhs: 2 }).unwrap(); // 3
    p.push_op(Op::DrawRng { dst: 4, salt: 9 }).unwrap(); // 4
    p.push_op(Op::StoreBlackboard { key: BB_ROLL, src: 4 }).unwrap(); // 5
    p.push_op(Op::LoadConst { dst: 7, imm: c_bonus }).unwrap(); // 6
    p.push_op(Op::Add { dst: 5, lhs: 1, rhs: 7 }).unwrap(); // 7
    p.push_op(Op::Sub { dst: 6, lhs: 5, rhs: 2 }).unwrap(); // 8
    p.push_op(Op::StoreBlackboard { key: BB_SCORE, src: 6 }).unwrap(); // 9
    p.push_op(Op::JumpIfFalse { cond: 3, target: 19 }).unwrap(); // 10

    // Combat branch (11..18)
    p.push_op(Op::LoadConst { dst: 8, imm: c_posture_combat }).unwrap(); // 11
    p.push_op(Op::StoreBlackboard { key: BB_POSTURE, src: 8 }).unwrap(); // 12
    p.push_op(Op::LoadConst { dst: 9, imm: c_attack }).unwrap(); // 13
    p.push_op(Op::SetOrder { order_reg: 9, target_reg: 0 }).unwrap(); // 14
    p.push_op(Op::SignalObject { target_reg: 0, signal_id: SIG_ENGAGE, payload_reg: 4 }).unwrap(); // 15
    p.push_op(Op::LoadConst { dst: 10, imm: c_wait_combat }).unwrap(); // 16
    p.push_op(Op::WaitTicks { ticks_reg: 10 }).unwrap(); // 17
    p.push_op(Op::Jump { target: 0 }).unwrap(); // 18

    // Trade branch (19..26)
    p.push_op(Op::LoadConst { dst: 8, imm: c_posture_trade }).unwrap(); // 19
    p.push_op(Op::StoreBlackboard { key: BB_POSTURE, src: 8 }).unwrap(); // 20
    p.push_op(Op::LoadConst { dst: 9, imm: c_trade }).unwrap(); // 21
    p.push_op(Op::SetOrder { order_reg: 9, target_reg: 0 }).unwrap(); // 22
    p.push_op(Op::SignalObject { target_reg: 0, signal_id: SIG_TRADE_READY, payload_reg: 4 }).unwrap(); // 23
    p.push_op(Op::LoadConst { dst: 10, imm: c_wait_trade }).unwrap(); // 24
    p.push_op(Op::WaitTicks { ticks_reg: 10 }).unwrap(); // 25
    p.push_op(Op::Jump { target: 0 }).unwrap(); // 26
    p
}

/// Construct 16 deterministic entities across 2 sectors with paired combat/trade targets.
fn make_scenario() -> ([EntitySnapshot; 16], [ScriptContext; 16]) {
    let mut snaps = [EntitySnapshot { rid: 0, sector_id: 0, pos: [0.0; 3], hull: 100.0, shield: 100.0 }; 16];
    let mut ctxs = [ScriptContext::new(0, 0); 16];
    for i in 0..16 {
        let rid = 1000 + (i as u64) * 17;
        let sector = if i < 12 { 1 } else { 2 };
        let x = (i as f64) * 600.0;
        let y = ((i % 3) as f64) * 150.0;
        snaps[i] = EntitySnapshot { rid, sector_id: sector, pos: [x, y, 0.0], hull: 1000.0, shield: 500.0 };
        let mut ctx = ScriptContext::new(rid, 0);
        // Point close entities to neighbors (combat) and far/cross-sector entities to trade targets.
        let target_idx = if i % 2 == 0 { (i + 1) % 16 } else { (i + 7) % 16 };
        let target_rid = 1000 + (target_idx as u64) * 17;
        ctx.blackboard.set(BB_TARGET, Val::EntityRid(target_rid));
        ctxs[i] = ctx;
    }
    (snaps, ctxs)
}

/// Run the 16-entity scenario across `shard_count` shards (optionally reversed) for 8 ticks.
fn run_with_shards(
    shard_count: usize,
    reverse_collect: bool,
) -> ([ScriptContext; 16], CommittedLog<128, 128, 32>) {
    let prog = build_combat_trade_program();
    let progs = [prog.as_view()];
    let (snaps, mut ctxs) = make_scenario();
    let view = SliceReadView::new(&snaps);
    let mut log = CommittedLog::<128, 128, 32>::new();
    let mut merged = EffectBuf::<256>::new();

    for tick in 1..=8u64 {
        let mut shard_bufs = [EffectBuf::<256>::new(); 8];
        let chunk = ctxs.len().div_ceil(shard_count);
        for (s, buf) in shard_bufs.iter_mut().enumerate().take(shard_count) {
            let start = s * chunk;
            let end = (start + chunk).min(ctxs.len());
            run_script_shard(tick, &mut ctxs, start..end, &progs, &view, buf);
            assert_eq!(buf.dropped(), 0);
        }
        let mut slices: [&[super::vm::ScriptEffect]; 8] = [&[]; 8];
        for (s, slot) in slices.iter_mut().enumerate().take(shard_count) {
            let src_idx = if reverse_collect { shard_count - 1 - s } else { s };
            *slot = shard_bufs[src_idx].as_slice();
        }
        collect_and_sort(&slices[..shard_count], &mut merged);
        assert_eq!(merged.dropped(), 0);
        apply_to_contexts(&mut ctxs, merged.as_slice(), &mut log);
    }
    (ctxs, log)
}

/// Multi-entity combat/trade AI script is bit-identical across 1, 2, 4, and 8 shards and reversed shard collection.
#[test]
fn multi_shard_combat_trade_is_bit_identical() {
    let (base_ctxs, base_log) = run_with_shards(1, false);
    assert!(!base_log.orders().is_empty());
    assert!(!base_log.signals().is_empty());
    // Both combat and trade postures must have been exercised.
    assert!(base_log.orders().iter().any(|o| o.order_tag == ORDER_ATTACK));
    assert!(base_log.orders().iter().any(|o| o.order_tag == ORDER_TRADE));
    let base_ctx_digest = contexts_digest(&base_ctxs);
    let base_log_digest = base_log.digest();

    for &(shards, rev) in &[(1, true), (2, false), (2, true), (4, false), (4, true), (8, false), (8, true)] {
        let (ctxs, log) = run_with_shards(shards, rev);
        assert_eq!(ctxs, base_ctxs);
        assert_eq!(log.orders(), base_log.orders());
        assert_eq!(log.signals(), base_log.signals());
        assert_eq!(log.fallbacks(), base_log.fallbacks());
        assert_eq!(contexts_digest(&ctxs), base_ctx_digest);
        assert_eq!(log.digest(), base_log_digest);
    }
}

/// `FallbackNative` hands an unported or modded script cleanly back to X4's VM without executing trailing ops.
#[test]
fn fallback_native_hands_back_cleanly() {
    let mut mod_prog = Program::<8>::new();
    let c_val = mod_prog.push_const(Val::Int(42)).unwrap();
    let c_after = mod_prog.push_const(Val::Int(999)).unwrap();
    mod_prog.push_op(Op::LoadConst { dst: 0, imm: c_val }).unwrap();
    mod_prog.push_op(Op::StoreBlackboard { key: 10, src: 0 }).unwrap();
    mod_prog.push_op(Op::FallbackNative { reason: 7 }).unwrap();
    // Trailing op must never execute after FallbackNative.
    mod_prog.push_op(Op::LoadConst { dst: 1, imm: c_after }).unwrap();
    mod_prog.push_op(Op::StoreBlackboard { key: 10, src: 1 }).unwrap();

    let progs = [mod_prog.as_view()];
    let snaps = [EntitySnapshot { rid: 500, sector_id: 1, pos: [0.0; 3], hull: 100.0, shield: 50.0 }];
    let view = SliceReadView::new(&snaps);
    let mut ctxs = [ScriptContext::new(500, 0)];
    let mut buf = EffectBuf::<16>::new();
    let stats = run_script_shard(1, &mut ctxs, 0..1, &progs, &view, &mut buf);
    assert_eq!(stats.fallbacks, 1);
    assert!(ctxs[0].native_fallback);
    assert_eq!(ctxs[0].pc, 2);

    let mut log = CommittedLog::<8, 8, 8>::new();
    let summary = apply_to_contexts(&mut ctxs, buf.as_slice(), &mut log);
    assert_eq!(summary.fallbacks, 1);
    assert_eq!(ctxs[0].blackboard.get(10), Val::Int(42));
    assert_eq!(log.fallbacks().len(), 1);
    assert_eq!(log.fallbacks()[0].entity_rid, 500);
    assert_eq!(log.fallbacks()[0].pc, 2);
    assert_eq!(log.fallbacks()[0].reason, 7);

    // Subsequent ticks skip already-handed-back contexts.
    buf.clear();
    let stats2 = run_script_shard(2, &mut ctxs, 0..1, &progs, &view, &mut buf);
    assert_eq!(stats2.entities_run, 0);
    assert!(buf.is_empty());
}

/// An infinite loop is bounded deterministically by `MAX_STEPS_PER_TICK`.
#[test]
fn step_budget_stops_infinite_loop() {
    let mut loop_prog = Program::<4>::new();
    loop_prog.push_op(Op::Jump { target: 0 }).unwrap();
    let progs = [loop_prog.as_view()];
    let view = SliceReadView::new(&[]);
    let mut ctxs = [ScriptContext::new(77, 0)];
    let mut buf = EffectBuf::<8>::new();
    let stats = run_script_shard(1, &mut ctxs, 0..1, &progs, &view, &mut buf);
    assert_eq!(stats.instructions, u64::from(MAX_STEPS_PER_TICK));
    assert_eq!(stats.budget_yields, 1);
}

/// Switch `X4MP_SCRIPT_VM` defaults to off (0) when unset or malformed.
#[test]
fn switch_defaults_off() {
    assert_eq!(mode_of(0, 0, 2, 0), 0);
    assert_eq!(mode_of(1, b'0', 2, 0), 0);
    assert_eq!(mode_of(1, b'1', 2, 0), 1);
    assert_eq!(mode_of(1, b'2', 2, 0), 2);
    assert_eq!(mode_of(1, b'3', 2, 0), 0);
    assert_eq!(mode_of(2, b'2', 2, 0), 0);
}

/// Test read view backing both entity snapshots and deterministic trade offer lookup.
struct TradeTestView<'a> {
    /// Frozen entity snapshots.
    entities: &'a [EntitySnapshot],
    /// Single trade offer `(ware_id, is_buy, min_amount, offer_rid)` exposed to `FindTradeOffer`.
    offer: Option<(u16, u8, u32, u64)>,
}

impl ScriptReadView for TradeTestView<'_> {
    /// Linear entity lookup delegated to `SliceReadView`.
    fn entity_snapshot(&self, rid: u64) -> Option<EntitySnapshot> {
        SliceReadView::new(self.entities).entity_snapshot(rid)
    }

    /// Nearest-ship scan delegated to `SliceReadView`.
    fn find_nearest_ship(&self, requester_rid: u64, max_range: f64, mask: u32) -> Option<u64> {
        SliceReadView::new(self.entities).find_nearest_ship(requester_rid, max_range, mask)
    }

    /// Return configured trade offer RID when ware, side, and amount match.
    fn find_best_trade_offer(&self, ware_id: u16, is_buy: u8, min_amount: u32) -> Option<u64> {
        let (w, b, amt, rid) = self.offer?;
        if w == ware_id && b == is_buy && amt >= min_amount { Some(rid) } else { None }
    }
}

/// Assert zero-dispatch AOT matches the bytecode interpreter bit-for-bit on `script_hash`.
fn assert_aot_matches_bytecode(
    script_hash: u32,
    tick: u64,
    initial: ScriptContext,
    view: &impl ScriptReadView,
) -> (ScriptContext, EffectBuf<32>, ShardStats) {
    let entry = aot_hot::lookup_hot_script(script_hash).expect("hot script must exist");
    let mut ctx_bc = initial;
    let mut eff_bc = EffectBuf::<32>::new();
    let mut stats_bc = ShardStats::default();
    step_entity(tick, &mut ctx_bc, &[entry.program], view, &mut eff_bc, &mut stats_bc);

    let mut ctx_aot = initial;
    let mut eff_aot = EffectBuf::<32>::new();
    let mut stats_aot = ShardStats::default();
    assert!(aot_hot::step_hot_aot(script_hash, tick, &mut ctx_aot, view, &mut eff_aot, &mut stats_aot));

    assert_eq!(ctx_aot, ctx_bc);
    assert_eq!(eff_aot.as_slice(), eff_bc.as_slice());
    assert_eq!(stats_aot, stats_bc);
    (ctx_aot, eff_aot, stats_aot)
}

/// FNV-1a lookup table in `aot_hot` is sorted, hash-accurate, and resolves all 4 hot kernels.
#[test]
fn aot_hot_lookup_table_is_sorted_and_complete() {
    assert_eq!(HOT_SCRIPTS.len(), 4);
    assert_eq!(aot_hot::script_name_hash("order.wait"), HASH_ORDER_WAIT);
    assert_eq!(aot_hot::script_name_hash("masstraffic.generic"), HASH_MASSTRAFFIC_GENERIC);
    assert_eq!(aot_hot::script_name_hash("move.seekenemies"), HASH_MOVE_SEEKENEMIES);
    assert_eq!(aot_hot::script_name_hash("lib.target.selection"), HASH_LIB_TARGET_SELECTION);

    for i in 1..HOT_SCRIPTS.len() {
        assert!(HOT_SCRIPTS[i - 1].script_hash < HOT_SCRIPTS[i].script_hash);
    }
    assert_eq!(aot_hot::lookup_hot_script(HASH_ORDER_WAIT).map(|e| e.name), Some("order.wait"));
    assert_eq!(
        aot_hot::lookup_hot_script(HASH_MASSTRAFFIC_GENERIC).map(|e| e.name),
        Some("masstraffic.generic")
    );
    assert_eq!(aot_hot::lookup_hot_script(HASH_MOVE_SEEKENEMIES).map(|e| e.name), Some("move.seekenemies"));
    assert_eq!(
        aot_hot::lookup_hot_script(HASH_LIB_TARGET_SELECTION).map(|e| e.name),
        Some("lib.target.selection")
    );
    assert!(aot_hot::lookup_hot_script(0xdead_beef).is_none());
}

/// All 4 AOT hot kernels execute bit-identically to their canonical bytecode representations.
#[test]
fn aot_hot_kernels_match_bytecode_bit_for_bit() {
    let snaps = [
        EntitySnapshot { rid: 100, sector_id: 1, pos: [0.0, 0.0, 0.0], hull: 500.0, shield: 200.0 },
        EntitySnapshot { rid: 200, sector_id: 1, pos: [180.0, 0.0, 0.0], hull: 400.0, shield: 100.0 },
        EntitySnapshot { rid: 300, sector_id: 1, pos: [5000.0, 0.0, 0.0], hull: 900.0, shield: 400.0 },
    ];
    let view = SliceReadView::new(&snaps);

    // 1. order.wait: docked without allowdocked -> issues Undock and waits 1s (60 ticks).
    let mut wait_ctx = ScriptContext::new(100, 0);
    wait_ctx.blackboard.set(ORDER_WAIT_BB_IS_DOCKED, Val::Bool(true));
    wait_ctx.blackboard.set(ORDER_WAIT_BB_ALLOWDOCKED, Val::Bool(false));
    wait_ctx.blackboard.set(ORDER_WAIT_BB_TIMEOUT, Val::Int(120));
    wait_ctx.blackboard.set(ORDER_WAIT_BB_ELAPSED, Val::Int(0));
    let (_, wait_eff, _) = assert_aot_matches_bytecode(HASH_ORDER_WAIT, 10, wait_ctx, &view);
    assert!(wait_eff.as_slice().iter().any(|e| matches!(
        e.kind,
        super::vm::ScriptEffectKind::IssueOrder { order_tag, .. }
            if order_tag == aot_hot::script_name_hash("Undock")
    )));

    // 2. masstraffic.generic: hostile armed near ship <= 250m -> Attack + signal + return near ship.
    let mut mt_ctx = ScriptContext::new(100, 0);
    mt_ctx.blackboard.set(MASSTRAFFIC_GENERIC_BB_HOSTILE, Val::Bool(true));
    mt_ctx.blackboard.set(MASSTRAFFIC_GENERIC_BB_ARMED, Val::Bool(true));
    mt_ctx.blackboard.set(MASSTRAFFIC_GENERIC_BB_EVADE_DEST, Val::EntityRid(300));
    let (_, mt_eff, _) = assert_aot_matches_bytecode(HASH_MASSTRAFFIC_GENERIC, 20, mt_ctx, &view);
    assert!(mt_eff.as_slice().iter().any(|e| matches!(
        e.kind,
        super::vm::ScriptEffectKind::WriteBlackboard { key, value }
            if key == MASSTRAFFIC_GENERIC_BB_RETURN_VAR && value == Val::EntityRid(200)
    )));

    // 3. move.seekenemies: detects ship 200 with player override -> MoveTo + signal + return 200.
    let mut seek_ctx = ScriptContext::new(100, 0);
    seek_ctx.blackboard.set(MOVE_SEEKENEMIES_BB_PURPOSE_OK, Val::Bool(false));
    seek_ctx.blackboard.set(MOVE_SEEKENEMIES_BB_IS_PLAYER_SHIP, Val::Bool(true));
    let (_, seek_eff, _) = assert_aot_matches_bytecode(HASH_MOVE_SEEKENEMIES, 30, seek_ctx, &view);
    assert!(seek_eff.as_slice().iter().any(|e| matches!(
        e.kind,
        super::vm::ScriptEffectKind::IssueOrder { order_tag, target_rid }
            if order_tag == aot_hot::script_name_hash("MoveTo") && target_rid == 200
    )));
    assert!(seek_eff.as_slice().iter().any(|e| matches!(
        e.kind,
        super::vm::ScriptEffectKind::WriteBlackboard { key, value }
            if key == MOVE_SEEKENEMIES_BB_RETURN_VAR && value == Val::EntityRid(200)
    )));

    // 4. lib.target.selection: first-minute player grace demotes priority 2 -> 1 (score = 1000 - 180 = 820).
    let mut sel_ctx = ScriptContext::new(100, 0);
    sel_ctx.blackboard.set(LIB_TARGET_SELECTION_BB_PLAYER_AGE, Val::Int(1800)); // 30s <= 1min
    sel_ctx.blackboard.set(LIB_TARGET_SELECTION_BB_IS_PLAYER_SHIP, Val::Bool(true));
    sel_ctx.blackboard.set(LIB_TARGET_SELECTION_BB_TARGET_COUNT, Val::Int(3));
    sel_ctx.blackboard.set(LIB_TARGET_SELECTION_BB_PRIORITY, Val::Int(2));
    sel_ctx.blackboard.set(LIB_TARGET_SELECTION_BB_TARGET, Val::EntityRid(200));
    sel_ctx.blackboard.set(LIB_TARGET_SELECTION_BB_BEST_SCORE, Val::Float(900.0));
    sel_ctx.blackboard.set(LIB_TARGET_SELECTION_BB_BEST_TARGET, Val::EntityRid(300));
    let (_, sel_eff, _) = assert_aot_matches_bytecode(HASH_LIB_TARGET_SELECTION, 40, sel_ctx, &view);
    // Demoted score 820 < 900 keeps existing best_target 300.
    assert!(sel_eff.as_slice().iter().any(|e| matches!(
        e.kind,
        super::vm::ScriptEffectKind::WriteBlackboard { key, value }
            if key == LIB_TARGET_SELECTION_BB_RETURN_VAR && value == Val::EntityRid(300)
    )));
}

/// `LiveBridge` handles off (0), verify (1), active (2), wait-ms conversion, and fail-closed diffs.
#[test]
fn live_bridge_verify_and_active_modes_work_deterministically() {
    let bridge = LiveBridge::new();
    let mut env = BridgeEnv::new(100, 10);
    env.blackboard.set(ORDER_WAIT_BB_IS_DOCKED, Val::Bool(false));
    env.blackboard.set(ORDER_WAIT_BB_ALLOWDOCKED, Val::Bool(true));
    env.blackboard.set(ORDER_WAIT_BB_TIMEOUT, Val::Int(120));
    env.blackboard.set(ORDER_WAIT_BB_ELAPSED, Val::Int(0));

    // Mode 0 (off): pass-through.
    assert_eq!(
        bridge.try_step_script_with_mode(0, HASH_ORDER_WAIT, 0, &mut env, &EmptyReadView, None),
        VmOutcome::FallbackNative
    );
    assert_eq!(bridge.stats.snapshot().pass_throughs, 1);

    // Mode 2 (active): first step of order.wait adds 60 ticks and yields for 1000 ms (60 ticks at 60 Hz).
    let out1 = bridge.try_step_script_with_mode(2, HASH_ORDER_WAIT, 0, &mut env, &EmptyReadView, None);
    let VmOutcome::Yielded(next_pc, wait_ms) = out1 else {
        panic!("expected Yielded from order.wait, got {out1:?}");
    };
    assert_eq!(wait_ms, ticks_to_wait_ms(60));
    assert_eq!(wait_ms, 1000);
    assert_eq!(env.blackboard.get(ORDER_WAIT_BB_ELAPSED), Val::Int(60));

    // Resume after wait: elapsed becomes 120, yields again; third step completes (elapsed >= timeout).
    env.tick += 60;
    let out2 = bridge.try_step_script_with_mode(2, HASH_ORDER_WAIT, next_pc, &mut env, &EmptyReadView, None);
    let VmOutcome::Yielded(next_pc2, wait_ms2) = out2 else {
        panic!("expected second Yielded from order.wait, got {out2:?}");
    };
    assert_eq!(wait_ms2, 1000);
    assert_eq!(env.blackboard.get(ORDER_WAIT_BB_ELAPSED), Val::Int(120));

    env.tick += 60;
    let out3 = bridge.try_step_script_with_mode(2, HASH_ORDER_WAIT, next_pc2, &mut env, &EmptyReadView, None);
    assert_eq!(out3, VmOutcome::Completed);

    // Unknown script hash always falls back to native X4.
    assert_eq!(
        bridge.try_step_script_with_mode(2, 0x1234_5678, 0, &mut env, &EmptyReadView, None),
        VmOutcome::FallbackNative
    );

    let snap = bridge.stats.snapshot();
    assert_eq!(snap.active_steps, 3);
    assert_eq!(snap.active_yielded, 2);
    assert_eq!(snap.active_completed, 1);
    assert_eq!(snap.v_checked, 0);
    assert_eq!(snap.v_diffs, 0);

    // Mode 1 (verify): matching native outcome increments v_checked and returns FallbackNative.
    let v_ok = bridge.try_step_script_with_mode(
        1,
        HASH_ORDER_WAIT,
        next_pc2,
        &mut env,
        &EmptyReadView,
        Some(VmOutcome::Completed),
    );
    assert_eq!(v_ok, VmOutcome::FallbackNative);
    assert_eq!(bridge.stats.snapshot().v_checked, 1);
    assert_eq!(bridge.stats.snapshot().v_diffs, 0);

    // Verify mismatch increments v_diffs and fails subsequent mode 2 steps closed to FallbackNative.
    assert!(!bridge.verify_native_outcome(
        HASH_ORDER_WAIT,
        next_pc2,
        &env,
        &EmptyReadView,
        VmOutcome::Yielded(0, 500),
    ));
    assert_eq!(bridge.stats.snapshot().v_checked, 2);
    assert_eq!(bridge.stats.snapshot().v_diffs, 1);
    assert_eq!(
        bridge.try_step_script_with_mode(2, HASH_ORDER_WAIT, next_pc2, &mut env, &EmptyReadView, None),
        VmOutcome::FallbackNative
    );
}

/// `Op::FindShip` and `Op::FindTradeOffer` query `ScriptReadView` deterministically.
#[test]
fn find_ship_and_find_trade_offer_ops_execute() {
    let mut prog = Program::<8>::new();
    let c_range = prog.push_const(Val::Float(1000.0)).unwrap();
    let c_min = prog.push_const(Val::Int(25)).unwrap();
    prog.push_op(Op::LoadConst { dst: 0, imm: c_range }).unwrap();
    prog.push_op(Op::FindShip { dst: 1, range_reg: 0, mask: 0 }).unwrap();
    prog.push_op(Op::StoreBlackboard { key: 1, src: 1 }).unwrap();
    prog.push_op(Op::LoadConst { dst: 2, imm: c_min }).unwrap();
    prog.push_op(Op::FindTradeOffer { dst: 3, ware_id: 7, is_buy: 1, min_amount_reg: 2 }).unwrap();
    prog.push_op(Op::StoreBlackboard { key: 2, src: 3 }).unwrap();
    prog.push_op(Op::Yield).unwrap();

    let snaps = [
        EntitySnapshot { rid: 10, sector_id: 1, pos: [0.0, 0.0, 0.0], hull: 100.0, shield: 50.0 },
        EntitySnapshot { rid: 40, sector_id: 1, pos: [500.0, 0.0, 0.0], hull: 100.0, shield: 50.0 },
        EntitySnapshot { rid: 30, sector_id: 1, pos: [500.0, 0.0, 0.0], hull: 100.0, shield: 50.0 },
    ];
    let view = TradeTestView { entities: &snaps, offer: Some((7, 1, 50, 9001)) };
    let mut ctxs = [ScriptContext::new(10, 0)];
    let mut buf = EffectBuf::<16>::new();
    let mut log = CommittedLog::<8, 8, 8>::new();
    run_script_shard(1, &mut ctxs, 0..1, &[prog.as_view()], &view, &mut buf);
    apply_to_contexts(&mut ctxs, buf.as_slice(), &mut log);

    // Tie at 500m breaks by ascending entity RID (30 < 40).
    assert_eq!(ctxs[0].blackboard.get(1), Val::EntityRid(30));
    assert_eq!(ctxs[0].blackboard.get(2), Val::EntityRid(9001));
}
