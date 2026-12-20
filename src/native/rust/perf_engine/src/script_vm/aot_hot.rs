//! Auto-generated hot AI script kernels lowered by `tools/dev/xml_script_lower.py`: `masstraffic.generic`, `order.wait`, `move.seekenemies`, `lib.target.selection`.
//! Contains compact static bytecode tables, zero-dispatch AOT steppers, and an FNV-1a lookup table.

use super::bytecode::{Op, ProgramRef};
use super::value::Val;
use super::vm::{
    EffectBuf, MAX_STEPS_PER_TICK, ScriptContext, ScriptEffect, ScriptEffectKind, ScriptReadView, ShardStats,
    script_rng,
};

/// 32-bit FNV-1a offset basis matching `tools/dev/xml_script_lower.py`.
const FNV1A_32_OFFSET: u32 = 0x811c_9dc5;
/// 32-bit FNV-1a prime matching `tools/dev/xml_script_lower.py`.
const FNV1A_32_PRIME: u32 = 0x0100_0193;

/// Compute the deterministic 32-bit FNV-1a hash of an X4 AI script or blackboard variable name.
pub const fn script_name_hash(name: &str) -> u32 {
    let bytes = name.as_bytes();
    let mut h = FNV1A_32_OFFSET;
    let mut i = 0usize;
    while i < bytes.len() {
        h = (h ^ bytes[i] as u32).wrapping_mul(FNV1A_32_PRIME);
        i += 1;
    }
    h
}

/// Static descriptor for one AOT-lowered hot X4 AI script kernel.
#[derive(Clone, Copy, Debug)]
pub struct HotScriptEntry {
    /// Deterministic 32-bit FNV-1a hash of `name`.
    pub script_hash: u32,
    /// Canonical X4 AI script name (e.g. `"order.wait"`).
    pub name: &'static str,
    /// Borrowed static bytecode stream and constant pool.
    pub program: ProgramRef<'static>,
}

/// Emit one deferred effect with monotonically increasing `local_seq`.
#[inline]
fn emit_effect<const CAP: usize>(
    out: &mut EffectBuf<CAP>,
    entity_rid: u64,
    local_seq: &mut u32,
    stats: &mut ShardStats,
    kind: ScriptEffectKind,
) {
    let seq = *local_seq;
    *local_seq = local_seq.wrapping_add(1);
    if out.push(ScriptEffect { entity_rid, local_seq: seq, kind }) {
        stats.effects += 1;
    }
}

/// FNV-1a script hash for `masstraffic.generic`.
pub const HASH_MASSTRAFFIC_GENERIC: u32 = 0x958de909u32;
/// FNV-1a script hash for `order.wait`.
pub const HASH_ORDER_WAIT: u32 = 0xbf67df82u32;
/// FNV-1a script hash for `move.seekenemies`.
pub const HASH_MOVE_SEEKENEMIES: u32 = 0xd72a361au32;
/// FNV-1a script hash for `lib.target.selection`.
pub const HASH_LIB_TARGET_SELECTION: u32 = 0xee952defu32;

/// Blackboard key `$__return` used by `masstraffic.generic`.
pub const MASSTRAFFIC_GENERIC_BB_RETURN_VAR: u32 = 0x61ec3281u32;
/// Blackboard key `$armed` used by `masstraffic.generic`.
pub const MASSTRAFFIC_GENERIC_BB_ARMED: u32 = 0xf22fe37cu32;
/// Blackboard key `$dist` used by `masstraffic.generic`.
pub const MASSTRAFFIC_GENERIC_BB_DIST: u32 = 0x4c604ba9u32;
/// Blackboard key `$evade_dest` used by `masstraffic.generic`.
pub const MASSTRAFFIC_GENERIC_BB_EVADE_DEST: u32 = 0x0a98eb7fu32;
/// Blackboard key `$hostile` used by `masstraffic.generic`.
pub const MASSTRAFFIC_GENERIC_BB_HOSTILE: u32 = 0x00919a8du32;
/// Blackboard key `$near_ship` used by `masstraffic.generic`.
pub const MASSTRAFFIC_GENERIC_BB_NEAR_SHIP: u32 = 0xe58b9b6au32;
/// Blackboard key `$roll` used by `masstraffic.generic`.
pub const MASSTRAFFIC_GENERIC_BB_ROLL: u32 = 0x16ff3d1eu32;
/// Constant pool for `masstraffic.generic`.
pub const MASSTRAFFIC_GENERIC_CONSTS: [Val; 7] = [
    Val::Float(250.0_f64),
    Val::Bool(false),
    Val::Bool(true),
    Val::OrderTag(0x8ba9331du32),
    Val::OrderTag(0xf90f6b5du32),
    Val::OrderTag(0x600e3021u32),
    Val::Int(30i64),
];
/// Canonical bytecode instructions for `masstraffic.generic`.
pub const MASSTRAFFIC_GENERIC_OPS: [Op; 36] = [
    Op::LoadConst { dst: 0, imm: 0 },                                      // 0
    Op::FindShip { dst: 1, range_reg: 0, mask: 0x00000000u32 },            // 1
    Op::StoreBlackboard { key: MASSTRAFFIC_GENERIC_BB_NEAR_SHIP, src: 1 }, // 2
    Op::LoadConst { dst: 0, imm: 1 },                                      // 3
    Op::JumpIfFalse { cond: 1, target: 8 },                                // 4
    Op::LoadBlackboard { dst: 2, key: MASSTRAFFIC_GENERIC_BB_HOSTILE },    // 5
    Op::JumpIfFalse { cond: 2, target: 8 },                                // 6
    Op::LoadConst { dst: 0, imm: 2 },                                      // 7
    Op::JumpIfFalse { cond: 0, target: 33 },                               // 8
    Op::QueryDistance { dst: 0, other_reg: 1 },                            // 9
    Op::StoreBlackboard { key: MASSTRAFFIC_GENERIC_BB_DIST, src: 0 },      // 10
    Op::LoadConst { dst: 3, imm: 0 },                                      // 11
    Op::CmpLt { dst: 3, lhs: 3, rhs: 0 },                                  // 12
    Op::LoadConst { dst: 4, imm: 1 },                                      // 13
    Op::CmpEq { dst: 3, lhs: 3, rhs: 4 },                                  // 14
    Op::JumpIfFalse { cond: 3, target: 33 },                               // 15
    Op::DrawRng { dst: 3, salt: 0x00000001u32 },                           // 16
    Op::StoreBlackboard { key: MASSTRAFFIC_GENERIC_BB_ROLL, src: 3 },      // 17
    Op::LoadBlackboard { dst: 4, key: MASSTRAFFIC_GENERIC_BB_ARMED },      // 18
    Op::JumpIfFalse { cond: 4, target: 24 },                               // 19
    Op::LoadConst { dst: 5, imm: 3 },                                      // 20
    Op::SetOrder { order_reg: 5, target_reg: 1 },                          // 21
    Op::SignalObject { target_reg: 1, signal_id: 0xb8633580u32, payload_reg: 3 }, // 22
    Op::Jump { target: 31 },                                               // 23
    Op::LoadBlackboard { dst: 4, key: MASSTRAFFIC_GENERIC_BB_EVADE_DEST }, // 24
    Op::JumpIfFalse { cond: 4, target: 29 },                               // 25
    Op::LoadConst { dst: 5, imm: 4 },                                      // 26
    Op::SetOrder { order_reg: 5, target_reg: 4 },                          // 27
    Op::Jump { target: 31 },                                               // 28
    Op::LoadConst { dst: 4, imm: 5 },                                      // 29
    Op::SetOrder { order_reg: 4, target_reg: 1 },                          // 30
    Op::StoreBlackboard { key: MASSTRAFFIC_GENERIC_BB_RETURN_VAR, src: 1 }, // 31
    Op::Yield,                                                             // 32
    Op::LoadConst { dst: 0, imm: 6 },                                      // 33
    Op::WaitTicks { ticks_reg: 0 },                                        // 34
    Op::Jump { target: 0 },                                                // 35
];
/// Step one entity through AOT-lowered `masstraffic.generic` without bytecode dispatch.
pub fn step_masstraffic_generic_aot<const CAP: usize>(
    tick: u64,
    ctx: &mut ScriptContext,
    view: &impl ScriptReadView,
    out: &mut EffectBuf<CAP>,
    stats: &mut ShardStats,
) {
    if ctx.native_fallback || tick < ctx.wake_tick {
        return;
    }
    stats.entities_run += 1;
    let mut local_seq = 0u32;
    let mut steps = 0u32;
    let mut pc = ctx.pc;
    loop {
        match pc {
            0..=4 => {
                if pc == 0 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 1;
                    ctx.regs.set(0, Val::Float(250.0_f64));
                }
                if pc == 1 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 2;
                    let max_range = ctx.regs.get(0).as_f64().unwrap_or(0.0);
                    let value = view
                        .find_nearest_ship(ctx.entity_rid, max_range, 0x00000000u32)
                        .map_or(Val::Null, Val::EntityRid);
                    ctx.regs.set(1, value);
                }
                if pc == 2 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 3;
                    let value = ctx.regs.get(1);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: MASSTRAFFIC_GENERIC_BB_NEAR_SHIP, value },
                    );
                }
                if pc == 3 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 4;
                    ctx.regs.set(0, Val::Bool(false));
                }
                if pc == 4 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(1).is_truthy() {
                        pc = 8;
                        continue;
                    }
                    pc = 5;
                }
            }
            5..=6 => {
                if pc == 5 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 6;
                    ctx.regs.set(2, ctx.blackboard.get(MASSTRAFFIC_GENERIC_BB_HOSTILE));
                }
                if pc == 6 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(2).is_truthy() {
                        pc = 8;
                        continue;
                    }
                    pc = 7;
                }
            }
            7 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 8;
                ctx.regs.set(0, Val::Bool(true));
            }
            8 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                if !ctx.regs.get(0).is_truthy() {
                    pc = 33;
                    continue;
                }
                pc = 9;
            }
            9..=15 => {
                if pc == 9 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 10;
                    let value = ctx
                        .regs
                        .get(1)
                        .as_entity()
                        .and_then(|other| view.distance(ctx.entity_rid, other))
                        .map_or(Val::Null, Val::Float);
                    ctx.regs.set(0, value);
                }
                if pc == 10 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 11;
                    let value = ctx.regs.get(0);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: MASSTRAFFIC_GENERIC_BB_DIST, value },
                    );
                }
                if pc == 11 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 12;
                    ctx.regs.set(3, Val::Float(250.0_f64));
                }
                if pc == 12 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 13;
                    ctx.regs.set(3, ctx.regs.get(3).cmp_lt(ctx.regs.get(0)));
                }
                if pc == 13 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 14;
                    ctx.regs.set(4, Val::Bool(false));
                }
                if pc == 14 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 15;
                    ctx.regs.set(3, ctx.regs.get(3).cmp_eq(ctx.regs.get(4)));
                }
                if pc == 15 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(3).is_truthy() {
                        pc = 33;
                        continue;
                    }
                    pc = 16;
                }
            }
            16..=19 => {
                if pc == 16 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 17;
                    let draw = (script_rng(tick, ctx.entity_rid, 16, 0x00000001u32) & i64::MAX as u64) as i64;
                    ctx.regs.set(3, Val::Int(draw));
                }
                if pc == 17 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 18;
                    let value = ctx.regs.get(3);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: MASSTRAFFIC_GENERIC_BB_ROLL, value },
                    );
                }
                if pc == 18 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 19;
                    ctx.regs.set(4, ctx.blackboard.get(MASSTRAFFIC_GENERIC_BB_ARMED));
                }
                if pc == 19 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(4).is_truthy() {
                        pc = 24;
                        continue;
                    }
                    pc = 20;
                }
            }
            20..=23 => {
                if pc == 20 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 21;
                    ctx.regs.set(5, Val::OrderTag(0x8ba9331du32));
                }
                if pc == 21 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 22;
                    if let Some(order_tag) = ctx.regs.get(5).as_order() {
                        let target_rid = ctx.regs.get(1).as_entity().unwrap_or(0);
                        emit_effect(
                            out,
                            ctx.entity_rid,
                            &mut local_seq,
                            stats,
                            ScriptEffectKind::IssueOrder { order_tag, target_rid },
                        );
                    }
                }
                if pc == 22 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 23;
                    if let Some(target_rid) = ctx.regs.get(1).as_entity() {
                        let payload = ctx.regs.get(3);
                        emit_effect(
                            out,
                            ctx.entity_rid,
                            &mut local_seq,
                            stats,
                            ScriptEffectKind::SignalEntity { target_rid, signal_id: 0xb8633580u32, payload },
                        );
                    }
                }
                if pc == 23 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 31;
                    continue;
                }
            }
            24..=25 => {
                if pc == 24 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 25;
                    ctx.regs.set(4, ctx.blackboard.get(MASSTRAFFIC_GENERIC_BB_EVADE_DEST));
                }
                if pc == 25 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(4).is_truthy() {
                        pc = 29;
                        continue;
                    }
                    pc = 26;
                }
            }
            26..=28 => {
                if pc == 26 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 27;
                    ctx.regs.set(5, Val::OrderTag(0xf90f6b5du32));
                }
                if pc == 27 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 28;
                    if let Some(order_tag) = ctx.regs.get(5).as_order() {
                        let target_rid = ctx.regs.get(4).as_entity().unwrap_or(0);
                        emit_effect(
                            out,
                            ctx.entity_rid,
                            &mut local_seq,
                            stats,
                            ScriptEffectKind::IssueOrder { order_tag, target_rid },
                        );
                    }
                }
                if pc == 28 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 31;
                    continue;
                }
            }
            29..=30 => {
                if pc == 29 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 30;
                    ctx.regs.set(4, Val::OrderTag(0x600e3021u32));
                }
                if pc == 30 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 31;
                    if let Some(order_tag) = ctx.regs.get(4).as_order() {
                        let target_rid = ctx.regs.get(1).as_entity().unwrap_or(0);
                        emit_effect(
                            out,
                            ctx.entity_rid,
                            &mut local_seq,
                            stats,
                            ScriptEffectKind::IssueOrder { order_tag, target_rid },
                        );
                    }
                }
            }
            31..=32 => {
                if pc == 31 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 32;
                    let value = ctx.regs.get(1);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: MASSTRAFFIC_GENERIC_BB_RETURN_VAR, value },
                    );
                }
                if pc == 32 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    stats.instructions += 1;
                    pc = 33;
                    break;
                }
            }
            33..=34 => {
                if pc == 33 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 34;
                    ctx.regs.set(0, Val::Int(30i64));
                }
                if pc == 34 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    stats.instructions += 1;
                    pc = 35;
                    let delay = ctx.regs.get(0).as_i64().unwrap_or(1).max(1) as u64;
                    let wake_tick = tick.saturating_add(delay);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::ScheduleWake { wake_tick },
                    );
                    break;
                }
            }
            35 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 0;
                continue;
            }
            _ => break,
        }
    }
    ctx.pc = pc;
}

/// Blackboard key `$allowdocked` used by `order.wait`.
pub const ORDER_WAIT_BB_ALLOWDOCKED: u32 = 0x3f5c19fcu32;
/// Blackboard key `$elapsed` used by `order.wait`.
pub const ORDER_WAIT_BB_ELAPSED: u32 = 0x7e31f39bu32;
/// Blackboard key `$is_docked` used by `order.wait`.
pub const ORDER_WAIT_BB_IS_DOCKED: u32 = 0xfdf62d78u32;
/// Blackboard key `$timeout` used by `order.wait`.
pub const ORDER_WAIT_BB_TIMEOUT: u32 = 0x97f68388u32;
/// Constant pool for `order.wait`.
pub const ORDER_WAIT_CONSTS: [Val; 6] = [
    Val::Bool(false),
    Val::Bool(true),
    Val::OrderTag(0x7ed1777du32),
    Val::Null,
    Val::Int(0i64),
    Val::Int(60i64),
];
/// Canonical bytecode instructions for `order.wait`.
pub const ORDER_WAIT_OPS: [Op; 33] = [
    Op::LoadBlackboard { dst: 1, key: ORDER_WAIT_BB_IS_DOCKED }, // 0
    Op::LoadConst { dst: 0, imm: 0 },                            // 1
    Op::JumpIfFalse { cond: 1, target: 9 },                      // 2
    Op::LoadBlackboard { dst: 2, key: ORDER_WAIT_BB_ALLOWDOCKED }, // 3
    Op::LoadConst { dst: 3, imm: 1 },                            // 4
    Op::JumpIfFalse { cond: 2, target: 7 },                      // 5
    Op::LoadConst { dst: 3, imm: 0 },                            // 6
    Op::JumpIfFalse { cond: 3, target: 9 },                      // 7
    Op::LoadConst { dst: 0, imm: 1 },                            // 8
    Op::JumpIfFalse { cond: 0, target: 13 },                     // 9
    Op::LoadConst { dst: 0, imm: 2 },                            // 10
    Op::LoadConst { dst: 3, imm: 3 },                            // 11
    Op::SetOrder { order_reg: 0, target_reg: 3 },                // 12
    Op::LoadBlackboard { dst: 1, key: ORDER_WAIT_BB_TIMEOUT },   // 13
    Op::LoadConst { dst: 2, imm: 4 },                            // 14
    Op::CmpLt { dst: 2, lhs: 2, rhs: 1 },                        // 15
    Op::LoadConst { dst: 0, imm: 0 },                            // 16
    Op::JumpIfFalse { cond: 2, target: 24 },                     // 17
    Op::LoadBlackboard { dst: 2, key: ORDER_WAIT_BB_ELAPSED },   // 18
    Op::CmpLt { dst: 3, lhs: 2, rhs: 1 },                        // 19
    Op::LoadConst { dst: 4, imm: 0 },                            // 20
    Op::CmpEq { dst: 3, lhs: 3, rhs: 4 },                        // 21
    Op::JumpIfFalse { cond: 3, target: 24 },                     // 22
    Op::LoadConst { dst: 0, imm: 1 },                            // 23
    Op::JumpIfFalse { cond: 0, target: 26 },                     // 24
    Op::Yield,                                                   // 25
    Op::LoadBlackboard { dst: 0, key: ORDER_WAIT_BB_ELAPSED },   // 26
    Op::LoadConst { dst: 1, imm: 5 },                            // 27
    Op::Add { dst: 2, lhs: 0, rhs: 1 },                          // 28
    Op::StoreBlackboard { key: ORDER_WAIT_BB_ELAPSED, src: 2 },  // 29
    Op::LoadConst { dst: 0, imm: 5 },                            // 30
    Op::WaitTicks { ticks_reg: 0 },                              // 31
    Op::Jump { target: 13 },                                     // 32
];
/// Step one entity through AOT-lowered `order.wait` without bytecode dispatch.
pub fn step_order_wait_aot<const CAP: usize>(
    tick: u64,
    ctx: &mut ScriptContext,
    view: &impl ScriptReadView,
    out: &mut EffectBuf<CAP>,
    stats: &mut ShardStats,
) {
    if ctx.native_fallback || tick < ctx.wake_tick {
        return;
    }
    stats.entities_run += 1;
    let mut local_seq = 0u32;
    let _ = view;
    let mut steps = 0u32;
    let mut pc = ctx.pc;
    loop {
        match pc {
            0..=2 => {
                if pc == 0 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 1;
                    ctx.regs.set(1, ctx.blackboard.get(ORDER_WAIT_BB_IS_DOCKED));
                }
                if pc == 1 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 2;
                    ctx.regs.set(0, Val::Bool(false));
                }
                if pc == 2 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(1).is_truthy() {
                        pc = 9;
                        continue;
                    }
                    pc = 3;
                }
            }
            3..=5 => {
                if pc == 3 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 4;
                    ctx.regs.set(2, ctx.blackboard.get(ORDER_WAIT_BB_ALLOWDOCKED));
                }
                if pc == 4 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 5;
                    ctx.regs.set(3, Val::Bool(true));
                }
                if pc == 5 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(2).is_truthy() {
                        pc = 7;
                        continue;
                    }
                    pc = 6;
                }
            }
            6 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 7;
                ctx.regs.set(3, Val::Bool(false));
            }
            7 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                if !ctx.regs.get(3).is_truthy() {
                    pc = 9;
                    continue;
                }
                pc = 8;
            }
            8 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 9;
                ctx.regs.set(0, Val::Bool(true));
            }
            9 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                if !ctx.regs.get(0).is_truthy() {
                    pc = 13;
                    continue;
                }
                pc = 10;
            }
            10..=12 => {
                if pc == 10 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 11;
                    ctx.regs.set(0, Val::OrderTag(0x7ed1777du32));
                }
                if pc == 11 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 12;
                    ctx.regs.set(3, Val::Null);
                }
                if pc == 12 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 13;
                    if let Some(order_tag) = ctx.regs.get(0).as_order() {
                        let target_rid = ctx.regs.get(3).as_entity().unwrap_or(0);
                        emit_effect(
                            out,
                            ctx.entity_rid,
                            &mut local_seq,
                            stats,
                            ScriptEffectKind::IssueOrder { order_tag, target_rid },
                        );
                    }
                }
            }
            13..=17 => {
                if pc == 13 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 14;
                    ctx.regs.set(1, ctx.blackboard.get(ORDER_WAIT_BB_TIMEOUT));
                }
                if pc == 14 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 15;
                    ctx.regs.set(2, Val::Int(0i64));
                }
                if pc == 15 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 16;
                    ctx.regs.set(2, ctx.regs.get(2).cmp_lt(ctx.regs.get(1)));
                }
                if pc == 16 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 17;
                    ctx.regs.set(0, Val::Bool(false));
                }
                if pc == 17 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(2).is_truthy() {
                        pc = 24;
                        continue;
                    }
                    pc = 18;
                }
            }
            18..=22 => {
                if pc == 18 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 19;
                    ctx.regs.set(2, ctx.blackboard.get(ORDER_WAIT_BB_ELAPSED));
                }
                if pc == 19 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 20;
                    ctx.regs.set(3, ctx.regs.get(2).cmp_lt(ctx.regs.get(1)));
                }
                if pc == 20 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 21;
                    ctx.regs.set(4, Val::Bool(false));
                }
                if pc == 21 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 22;
                    ctx.regs.set(3, ctx.regs.get(3).cmp_eq(ctx.regs.get(4)));
                }
                if pc == 22 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(3).is_truthy() {
                        pc = 24;
                        continue;
                    }
                    pc = 23;
                }
            }
            23 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 24;
                ctx.regs.set(0, Val::Bool(true));
            }
            24 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                if !ctx.regs.get(0).is_truthy() {
                    pc = 26;
                    continue;
                }
                pc = 25;
            }
            25 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                stats.instructions += 1;
                pc = 26;
                break;
            }
            26..=31 => {
                if pc == 26 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 27;
                    ctx.regs.set(0, ctx.blackboard.get(ORDER_WAIT_BB_ELAPSED));
                }
                if pc == 27 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 28;
                    ctx.regs.set(1, Val::Int(60i64));
                }
                if pc == 28 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 29;
                    ctx.regs.set(2, ctx.regs.get(0).eval_add(ctx.regs.get(1)));
                }
                if pc == 29 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 30;
                    let value = ctx.regs.get(2);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: ORDER_WAIT_BB_ELAPSED, value },
                    );
                }
                if pc == 30 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 31;
                    ctx.regs.set(0, Val::Int(60i64));
                }
                if pc == 31 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    stats.instructions += 1;
                    pc = 32;
                    let delay = ctx.regs.get(0).as_i64().unwrap_or(1).max(1) as u64;
                    let wake_tick = tick.saturating_add(delay);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::ScheduleWake { wake_tick },
                    );
                    break;
                }
            }
            32 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 13;
                continue;
            }
            _ => break,
        }
    }
    ctx.pc = pc;
}

/// Blackboard key `$__return` used by `move.seekenemies`.
pub const MOVE_SEEKENEMIES_BB_RETURN_VAR: u32 = 0x61ec3281u32;
/// Blackboard key `$detected` used by `move.seekenemies`.
pub const MOVE_SEEKENEMIES_BB_DETECTED: u32 = 0x7a9df2a3u32;
/// Blackboard key `$dist` used by `move.seekenemies`.
pub const MOVE_SEEKENEMIES_BB_DIST: u32 = 0x4c604ba9u32;
/// Blackboard key `$is_player_ship` used by `move.seekenemies`.
pub const MOVE_SEEKENEMIES_BB_IS_PLAYER_SHIP: u32 = 0xf0815a42u32;
/// Blackboard key `$purpose_ok` used by `move.seekenemies`.
pub const MOVE_SEEKENEMIES_BB_PURPOSE_OK: u32 = 0x7cb648ecu32;
/// Constant pool for `move.seekenemies`.
pub const MOVE_SEEKENEMIES_CONSTS: [Val; 5] = [
    Val::Float(40000.0_f64),
    Val::Bool(false),
    Val::Bool(true),
    Val::OrderTag(0xf90f6b5du32),
    Val::Int(60i64),
];
/// Canonical bytecode instructions for `move.seekenemies`.
pub const MOVE_SEEKENEMIES_OPS: [Op; 26] = [
    Op::LoadConst { dst: 0, imm: 0 },                                       // 0
    Op::FindShip { dst: 1, range_reg: 0, mask: 0x00000000u32 },             // 1
    Op::StoreBlackboard { key: MOVE_SEEKENEMIES_BB_DETECTED, src: 1 },      // 2
    Op::LoadConst { dst: 0, imm: 1 },                                       // 3
    Op::JumpIfFalse { cond: 1, target: 15 },                                // 4
    Op::LoadBlackboard { dst: 3, key: MOVE_SEEKENEMIES_BB_PURPOSE_OK },     // 5
    Op::LoadConst { dst: 2, imm: 2 },                                       // 6
    Op::JumpIfFalse { cond: 3, target: 9 },                                 // 7
    Op::Jump { target: 13 },                                                // 8
    Op::LoadBlackboard { dst: 4, key: MOVE_SEEKENEMIES_BB_IS_PLAYER_SHIP }, // 9
    Op::JumpIfFalse { cond: 4, target: 12 },                                // 10
    Op::Jump { target: 13 },                                                // 11
    Op::LoadConst { dst: 2, imm: 1 },                                       // 12
    Op::JumpIfFalse { cond: 2, target: 15 },                                // 13
    Op::LoadConst { dst: 0, imm: 2 },                                       // 14
    Op::JumpIfFalse { cond: 0, target: 23 },                                // 15
    Op::QueryDistance { dst: 0, other_reg: 1 },                             // 16
    Op::StoreBlackboard { key: MOVE_SEEKENEMIES_BB_DIST, src: 0 },          // 17
    Op::SignalObject { target_reg: 1, signal_id: 0x9a6b5590u32, payload_reg: 0 }, // 18
    Op::LoadConst { dst: 2, imm: 3 },                                       // 19
    Op::SetOrder { order_reg: 2, target_reg: 1 },                           // 20
    Op::StoreBlackboard { key: MOVE_SEEKENEMIES_BB_RETURN_VAR, src: 1 },    // 21
    Op::Yield,                                                              // 22
    Op::LoadConst { dst: 0, imm: 4 },                                       // 23
    Op::WaitTicks { ticks_reg: 0 },                                         // 24
    Op::Jump { target: 0 },                                                 // 25
];
/// Step one entity through AOT-lowered `move.seekenemies` without bytecode dispatch.
pub fn step_move_seekenemies_aot<const CAP: usize>(
    tick: u64,
    ctx: &mut ScriptContext,
    view: &impl ScriptReadView,
    out: &mut EffectBuf<CAP>,
    stats: &mut ShardStats,
) {
    if ctx.native_fallback || tick < ctx.wake_tick {
        return;
    }
    stats.entities_run += 1;
    let mut local_seq = 0u32;
    let mut steps = 0u32;
    let mut pc = ctx.pc;
    loop {
        match pc {
            0..=4 => {
                if pc == 0 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 1;
                    ctx.regs.set(0, Val::Float(40000.0_f64));
                }
                if pc == 1 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 2;
                    let max_range = ctx.regs.get(0).as_f64().unwrap_or(0.0);
                    let value = view
                        .find_nearest_ship(ctx.entity_rid, max_range, 0x00000000u32)
                        .map_or(Val::Null, Val::EntityRid);
                    ctx.regs.set(1, value);
                }
                if pc == 2 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 3;
                    let value = ctx.regs.get(1);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: MOVE_SEEKENEMIES_BB_DETECTED, value },
                    );
                }
                if pc == 3 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 4;
                    ctx.regs.set(0, Val::Bool(false));
                }
                if pc == 4 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(1).is_truthy() {
                        pc = 15;
                        continue;
                    }
                    pc = 5;
                }
            }
            5..=7 => {
                if pc == 5 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 6;
                    ctx.regs.set(3, ctx.blackboard.get(MOVE_SEEKENEMIES_BB_PURPOSE_OK));
                }
                if pc == 6 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 7;
                    ctx.regs.set(2, Val::Bool(true));
                }
                if pc == 7 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(3).is_truthy() {
                        pc = 9;
                        continue;
                    }
                    pc = 8;
                }
            }
            8 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 13;
                continue;
            }
            9..=10 => {
                if pc == 9 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 10;
                    ctx.regs.set(4, ctx.blackboard.get(MOVE_SEEKENEMIES_BB_IS_PLAYER_SHIP));
                }
                if pc == 10 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(4).is_truthy() {
                        pc = 12;
                        continue;
                    }
                    pc = 11;
                }
            }
            11 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 13;
                continue;
            }
            12 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 13;
                ctx.regs.set(2, Val::Bool(false));
            }
            13 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                if !ctx.regs.get(2).is_truthy() {
                    pc = 15;
                    continue;
                }
                pc = 14;
            }
            14 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 15;
                ctx.regs.set(0, Val::Bool(true));
            }
            15 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                if !ctx.regs.get(0).is_truthy() {
                    pc = 23;
                    continue;
                }
                pc = 16;
            }
            16..=22 => {
                if pc == 16 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 17;
                    let value = ctx
                        .regs
                        .get(1)
                        .as_entity()
                        .and_then(|other| view.distance(ctx.entity_rid, other))
                        .map_or(Val::Null, Val::Float);
                    ctx.regs.set(0, value);
                }
                if pc == 17 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 18;
                    let value = ctx.regs.get(0);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: MOVE_SEEKENEMIES_BB_DIST, value },
                    );
                }
                if pc == 18 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 19;
                    if let Some(target_rid) = ctx.regs.get(1).as_entity() {
                        let payload = ctx.regs.get(0);
                        emit_effect(
                            out,
                            ctx.entity_rid,
                            &mut local_seq,
                            stats,
                            ScriptEffectKind::SignalEntity { target_rid, signal_id: 0x9a6b5590u32, payload },
                        );
                    }
                }
                if pc == 19 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 20;
                    ctx.regs.set(2, Val::OrderTag(0xf90f6b5du32));
                }
                if pc == 20 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 21;
                    if let Some(order_tag) = ctx.regs.get(2).as_order() {
                        let target_rid = ctx.regs.get(1).as_entity().unwrap_or(0);
                        emit_effect(
                            out,
                            ctx.entity_rid,
                            &mut local_seq,
                            stats,
                            ScriptEffectKind::IssueOrder { order_tag, target_rid },
                        );
                    }
                }
                if pc == 21 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 22;
                    let value = ctx.regs.get(1);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: MOVE_SEEKENEMIES_BB_RETURN_VAR, value },
                    );
                }
                if pc == 22 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    stats.instructions += 1;
                    pc = 23;
                    break;
                }
            }
            23..=24 => {
                if pc == 23 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 24;
                    ctx.regs.set(0, Val::Int(60i64));
                }
                if pc == 24 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    stats.instructions += 1;
                    pc = 25;
                    let delay = ctx.regs.get(0).as_i64().unwrap_or(1).max(1) as u64;
                    let wake_tick = tick.saturating_add(delay);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::ScheduleWake { wake_tick },
                    );
                    break;
                }
            }
            25 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 0;
                continue;
            }
            _ => break,
        }
    }
    ctx.pc = pc;
}

/// Blackboard key `$__return` used by `lib.target.selection`.
pub const LIB_TARGET_SELECTION_BB_RETURN_VAR: u32 = 0x61ec3281u32;
/// Blackboard key `$best_score` used by `lib.target.selection`.
pub const LIB_TARGET_SELECTION_BB_BEST_SCORE: u32 = 0x0d279b1au32;
/// Blackboard key `$best_target` used by `lib.target.selection`.
pub const LIB_TARGET_SELECTION_BB_BEST_TARGET: u32 = 0x70cbc231u32;
/// Blackboard key `$dist` used by `lib.target.selection`.
pub const LIB_TARGET_SELECTION_BB_DIST: u32 = 0x4c604ba9u32;
/// Blackboard key `$is_player_ship` used by `lib.target.selection`.
pub const LIB_TARGET_SELECTION_BB_IS_PLAYER_SHIP: u32 = 0xf0815a42u32;
/// Blackboard key `$player_age` used by `lib.target.selection`.
pub const LIB_TARGET_SELECTION_BB_PLAYER_AGE: u32 = 0x67262274u32;
/// Blackboard key `$priority` used by `lib.target.selection`.
pub const LIB_TARGET_SELECTION_BB_PRIORITY: u32 = 0x94e4e309u32;
/// Blackboard key `$score` used by `lib.target.selection`.
pub const LIB_TARGET_SELECTION_BB_SCORE: u32 = 0xd22f9095u32;
/// Blackboard key `$target` used by `lib.target.selection`.
pub const LIB_TARGET_SELECTION_BB_TARGET: u32 = 0x32608848u32;
/// Blackboard key `$target_count` used by `lib.target.selection`.
pub const LIB_TARGET_SELECTION_BB_TARGET_COUNT: u32 = 0x9498ea44u32;
/// Constant pool for `lib.target.selection`.
pub const LIB_TARGET_SELECTION_CONSTS: [Val; 5] =
    [Val::Bool(false), Val::Bool(true), Val::Int(3600i64), Val::Int(1i64), Val::Float(1000.0_f64)];
/// Canonical bytecode instructions for `lib.target.selection`.
pub const LIB_TARGET_SELECTION_OPS: [Op; 58] = [
    Op::LoadBlackboard { dst: 0, key: LIB_TARGET_SELECTION_BB_TARGET }, // 0
    Op::QueryDistance { dst: 1, other_reg: 0 },                         // 1
    Op::StoreBlackboard { key: LIB_TARGET_SELECTION_BB_DIST, src: 1 },  // 2
    Op::LoadBlackboard { dst: 5, key: LIB_TARGET_SELECTION_BB_PLAYER_AGE }, // 3
    Op::LoadConst { dst: 6, imm: 2 },                                   // 4
    Op::CmpLt { dst: 6, lhs: 6, rhs: 5 },                               // 5
    Op::LoadConst { dst: 7, imm: 0 },                                   // 6
    Op::CmpEq { dst: 6, lhs: 6, rhs: 7 },                               // 7
    Op::LoadConst { dst: 4, imm: 0 },                                   // 8
    Op::JumpIfFalse { cond: 6, target: 13 },                            // 9
    Op::LoadBlackboard { dst: 6, key: LIB_TARGET_SELECTION_BB_IS_PLAYER_SHIP }, // 10
    Op::JumpIfFalse { cond: 6, target: 13 },                            // 11
    Op::LoadConst { dst: 4, imm: 1 },                                   // 12
    Op::LoadConst { dst: 3, imm: 0 },                                   // 13
    Op::JumpIfFalse { cond: 4, target: 20 },                            // 14
    Op::LoadBlackboard { dst: 4, key: LIB_TARGET_SELECTION_BB_TARGET_COUNT }, // 15
    Op::LoadConst { dst: 7, imm: 3 },                                   // 16
    Op::CmpLt { dst: 7, lhs: 7, rhs: 4 },                               // 17
    Op::JumpIfFalse { cond: 7, target: 20 },                            // 18
    Op::LoadConst { dst: 3, imm: 1 },                                   // 19
    Op::LoadConst { dst: 2, imm: 0 },                                   // 20
    Op::JumpIfFalse { cond: 3, target: 27 },                            // 21
    Op::LoadBlackboard { dst: 3, key: LIB_TARGET_SELECTION_BB_PRIORITY }, // 22
    Op::LoadConst { dst: 7, imm: 3 },                                   // 23
    Op::CmpLt { dst: 7, lhs: 7, rhs: 3 },                               // 24
    Op::JumpIfFalse { cond: 7, target: 27 },                            // 25
    Op::LoadConst { dst: 2, imm: 1 },                                   // 26
    Op::JumpIfFalse { cond: 2, target: 43 },                            // 27
    Op::LoadConst { dst: 2, imm: 3 },                                   // 28
    Op::Sub { dst: 2, lhs: 3, rhs: 2 },                                 // 29
    Op::LoadConst { dst: 7, imm: 4 },                                   // 30
    Op::Mul { dst: 2, lhs: 2, rhs: 7 },                                 // 31
    Op::Sub { dst: 2, lhs: 2, rhs: 1 },                                 // 32
    Op::StoreBlackboard { key: LIB_TARGET_SELECTION_BB_SCORE, src: 2 }, // 33
    Op::LoadBlackboard { dst: 7, key: LIB_TARGET_SELECTION_BB_BEST_SCORE }, // 34
    Op::CmpLt { dst: 8, lhs: 7, rhs: 2 },                               // 35
    Op::JumpIfFalse { cond: 8, target: 42 },                            // 36
    Op::StoreBlackboard { key: LIB_TARGET_SELECTION_BB_BEST_SCORE, src: 2 }, // 37
    Op::StoreBlackboard { key: LIB_TARGET_SELECTION_BB_BEST_TARGET, src: 0 }, // 38
    Op::LoadBlackboard { dst: 7, key: LIB_TARGET_SELECTION_BB_TARGET }, // 39
    Op::StoreBlackboard { key: LIB_TARGET_SELECTION_BB_RETURN_VAR, src: 7 }, // 40
    Op::Yield,                                                          // 41
    Op::Jump { target: 55 },                                            // 42
    Op::LoadBlackboard { dst: 2, key: LIB_TARGET_SELECTION_BB_PRIORITY }, // 43
    Op::LoadConst { dst: 3, imm: 4 },                                   // 44
    Op::Mul { dst: 3, lhs: 2, rhs: 3 },                                 // 45
    Op::Sub { dst: 3, lhs: 3, rhs: 1 },                                 // 46
    Op::StoreBlackboard { key: LIB_TARGET_SELECTION_BB_SCORE, src: 3 }, // 47
    Op::LoadBlackboard { dst: 4, key: LIB_TARGET_SELECTION_BB_BEST_SCORE }, // 48
    Op::CmpLt { dst: 5, lhs: 4, rhs: 3 },                               // 49
    Op::JumpIfFalse { cond: 5, target: 55 },                            // 50
    Op::StoreBlackboard { key: LIB_TARGET_SELECTION_BB_BEST_SCORE, src: 3 }, // 51
    Op::StoreBlackboard { key: LIB_TARGET_SELECTION_BB_BEST_TARGET, src: 0 }, // 52
    Op::StoreBlackboard { key: LIB_TARGET_SELECTION_BB_RETURN_VAR, src: 0 }, // 53
    Op::Yield,                                                          // 54
    Op::LoadBlackboard { dst: 0, key: LIB_TARGET_SELECTION_BB_BEST_TARGET }, // 55
    Op::StoreBlackboard { key: LIB_TARGET_SELECTION_BB_RETURN_VAR, src: 0 }, // 56
    Op::Yield,                                                          // 57
];
/// Step one entity through AOT-lowered `lib.target.selection` without bytecode dispatch.
pub fn step_lib_target_selection_aot<const CAP: usize>(
    tick: u64,
    ctx: &mut ScriptContext,
    view: &impl ScriptReadView,
    out: &mut EffectBuf<CAP>,
    stats: &mut ShardStats,
) {
    if ctx.native_fallback || tick < ctx.wake_tick {
        return;
    }
    stats.entities_run += 1;
    let mut local_seq = 0u32;
    let mut steps = 0u32;
    let mut pc = ctx.pc;
    loop {
        match pc {
            0..=9 => {
                if pc == 0 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 1;
                    ctx.regs.set(0, ctx.blackboard.get(LIB_TARGET_SELECTION_BB_TARGET));
                }
                if pc == 1 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 2;
                    let value = ctx
                        .regs
                        .get(0)
                        .as_entity()
                        .and_then(|other| view.distance(ctx.entity_rid, other))
                        .map_or(Val::Null, Val::Float);
                    ctx.regs.set(1, value);
                }
                if pc == 2 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 3;
                    let value = ctx.regs.get(1);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: LIB_TARGET_SELECTION_BB_DIST, value },
                    );
                }
                if pc == 3 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 4;
                    ctx.regs.set(5, ctx.blackboard.get(LIB_TARGET_SELECTION_BB_PLAYER_AGE));
                }
                if pc == 4 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 5;
                    ctx.regs.set(6, Val::Int(3600i64));
                }
                if pc == 5 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 6;
                    ctx.regs.set(6, ctx.regs.get(6).cmp_lt(ctx.regs.get(5)));
                }
                if pc == 6 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 7;
                    ctx.regs.set(7, Val::Bool(false));
                }
                if pc == 7 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 8;
                    ctx.regs.set(6, ctx.regs.get(6).cmp_eq(ctx.regs.get(7)));
                }
                if pc == 8 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 9;
                    ctx.regs.set(4, Val::Bool(false));
                }
                if pc == 9 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(6).is_truthy() {
                        pc = 13;
                        continue;
                    }
                    pc = 10;
                }
            }
            10..=11 => {
                if pc == 10 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 11;
                    ctx.regs.set(6, ctx.blackboard.get(LIB_TARGET_SELECTION_BB_IS_PLAYER_SHIP));
                }
                if pc == 11 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(6).is_truthy() {
                        pc = 13;
                        continue;
                    }
                    pc = 12;
                }
            }
            12 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 13;
                ctx.regs.set(4, Val::Bool(true));
            }
            13..=14 => {
                if pc == 13 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 14;
                    ctx.regs.set(3, Val::Bool(false));
                }
                if pc == 14 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(4).is_truthy() {
                        pc = 20;
                        continue;
                    }
                    pc = 15;
                }
            }
            15..=18 => {
                if pc == 15 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 16;
                    ctx.regs.set(4, ctx.blackboard.get(LIB_TARGET_SELECTION_BB_TARGET_COUNT));
                }
                if pc == 16 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 17;
                    ctx.regs.set(7, Val::Int(1i64));
                }
                if pc == 17 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 18;
                    ctx.regs.set(7, ctx.regs.get(7).cmp_lt(ctx.regs.get(4)));
                }
                if pc == 18 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(7).is_truthy() {
                        pc = 20;
                        continue;
                    }
                    pc = 19;
                }
            }
            19 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 20;
                ctx.regs.set(3, Val::Bool(true));
            }
            20..=21 => {
                if pc == 20 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 21;
                    ctx.regs.set(2, Val::Bool(false));
                }
                if pc == 21 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(3).is_truthy() {
                        pc = 27;
                        continue;
                    }
                    pc = 22;
                }
            }
            22..=25 => {
                if pc == 22 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 23;
                    ctx.regs.set(3, ctx.blackboard.get(LIB_TARGET_SELECTION_BB_PRIORITY));
                }
                if pc == 23 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 24;
                    ctx.regs.set(7, Val::Int(1i64));
                }
                if pc == 24 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 25;
                    ctx.regs.set(7, ctx.regs.get(7).cmp_lt(ctx.regs.get(3)));
                }
                if pc == 25 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(7).is_truthy() {
                        pc = 27;
                        continue;
                    }
                    pc = 26;
                }
            }
            26 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 27;
                ctx.regs.set(2, Val::Bool(true));
            }
            27 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                if !ctx.regs.get(2).is_truthy() {
                    pc = 43;
                    continue;
                }
                pc = 28;
            }
            28..=36 => {
                if pc == 28 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 29;
                    ctx.regs.set(2, Val::Int(1i64));
                }
                if pc == 29 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 30;
                    ctx.regs.set(2, ctx.regs.get(3).eval_sub(ctx.regs.get(2)));
                }
                if pc == 30 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 31;
                    ctx.regs.set(7, Val::Float(1000.0_f64));
                }
                if pc == 31 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 32;
                    ctx.regs.set(2, ctx.regs.get(2).eval_mul(ctx.regs.get(7)));
                }
                if pc == 32 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 33;
                    ctx.regs.set(2, ctx.regs.get(2).eval_sub(ctx.regs.get(1)));
                }
                if pc == 33 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 34;
                    let value = ctx.regs.get(2);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: LIB_TARGET_SELECTION_BB_SCORE, value },
                    );
                }
                if pc == 34 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 35;
                    ctx.regs.set(7, ctx.blackboard.get(LIB_TARGET_SELECTION_BB_BEST_SCORE));
                }
                if pc == 35 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 36;
                    ctx.regs.set(8, ctx.regs.get(7).cmp_lt(ctx.regs.get(2)));
                }
                if pc == 36 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(8).is_truthy() {
                        pc = 42;
                        continue;
                    }
                    pc = 37;
                }
            }
            37..=41 => {
                if pc == 37 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 38;
                    let value = ctx.regs.get(2);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: LIB_TARGET_SELECTION_BB_BEST_SCORE, value },
                    );
                }
                if pc == 38 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 39;
                    let value = ctx.regs.get(0);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: LIB_TARGET_SELECTION_BB_BEST_TARGET, value },
                    );
                }
                if pc == 39 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 40;
                    ctx.regs.set(7, ctx.blackboard.get(LIB_TARGET_SELECTION_BB_TARGET));
                }
                if pc == 40 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 41;
                    let value = ctx.regs.get(7);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: LIB_TARGET_SELECTION_BB_RETURN_VAR, value },
                    );
                }
                if pc == 41 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    stats.instructions += 1;
                    pc = 42;
                    break;
                }
            }
            42 => {
                if steps >= MAX_STEPS_PER_TICK {
                    stats.budget_yields += 1;
                    break;
                }
                steps += 1;
                stats.instructions += 1;
                pc = 55;
                continue;
            }
            43..=50 => {
                if pc == 43 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 44;
                    ctx.regs.set(2, ctx.blackboard.get(LIB_TARGET_SELECTION_BB_PRIORITY));
                }
                if pc == 44 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 45;
                    ctx.regs.set(3, Val::Float(1000.0_f64));
                }
                if pc == 45 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 46;
                    ctx.regs.set(3, ctx.regs.get(2).eval_mul(ctx.regs.get(3)));
                }
                if pc == 46 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 47;
                    ctx.regs.set(3, ctx.regs.get(3).eval_sub(ctx.regs.get(1)));
                }
                if pc == 47 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 48;
                    let value = ctx.regs.get(3);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: LIB_TARGET_SELECTION_BB_SCORE, value },
                    );
                }
                if pc == 48 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 49;
                    ctx.regs.set(4, ctx.blackboard.get(LIB_TARGET_SELECTION_BB_BEST_SCORE));
                }
                if pc == 49 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 50;
                    ctx.regs.set(5, ctx.regs.get(4).cmp_lt(ctx.regs.get(3)));
                }
                if pc == 50 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    if !ctx.regs.get(5).is_truthy() {
                        pc = 55;
                        continue;
                    }
                    pc = 51;
                }
            }
            51..=54 => {
                if pc == 51 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 52;
                    let value = ctx.regs.get(3);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: LIB_TARGET_SELECTION_BB_BEST_SCORE, value },
                    );
                }
                if pc == 52 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 53;
                    let value = ctx.regs.get(0);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: LIB_TARGET_SELECTION_BB_BEST_TARGET, value },
                    );
                }
                if pc == 53 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 54;
                    let value = ctx.regs.get(0);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: LIB_TARGET_SELECTION_BB_RETURN_VAR, value },
                    );
                }
                if pc == 54 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    stats.instructions += 1;
                    pc = 55;
                    break;
                }
            }
            55..=57 => {
                if pc == 55 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 56;
                    ctx.regs.set(0, ctx.blackboard.get(LIB_TARGET_SELECTION_BB_BEST_TARGET));
                }
                if pc == 56 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    steps += 1;
                    stats.instructions += 1;
                    pc = 57;
                    let value = ctx.regs.get(0);
                    emit_effect(
                        out,
                        ctx.entity_rid,
                        &mut local_seq,
                        stats,
                        ScriptEffectKind::WriteBlackboard { key: LIB_TARGET_SELECTION_BB_RETURN_VAR, value },
                    );
                }
                if pc == 57 {
                    if steps >= MAX_STEPS_PER_TICK {
                        stats.budget_yields += 1;
                        break;
                    }
                    stats.instructions += 1;
                    pc = 58;
                    break;
                }
            }
            _ => break,
        }
    }
    ctx.pc = pc;
}

/// Sorted static FNV-1a lookup table of AOT-lowered hot X4 AI script kernels.
pub const HOT_SCRIPTS: [HotScriptEntry; 4] = [
    HotScriptEntry {
        script_hash: HASH_MASSTRAFFIC_GENERIC,
        name: "masstraffic.generic",
        program: ProgramRef { ops: &MASSTRAFFIC_GENERIC_OPS, consts: &MASSTRAFFIC_GENERIC_CONSTS },
    },
    HotScriptEntry {
        script_hash: HASH_ORDER_WAIT,
        name: "order.wait",
        program: ProgramRef { ops: &ORDER_WAIT_OPS, consts: &ORDER_WAIT_CONSTS },
    },
    HotScriptEntry {
        script_hash: HASH_MOVE_SEEKENEMIES,
        name: "move.seekenemies",
        program: ProgramRef { ops: &MOVE_SEEKENEMIES_OPS, consts: &MOVE_SEEKENEMIES_CONSTS },
    },
    HotScriptEntry {
        script_hash: HASH_LIB_TARGET_SELECTION,
        name: "lib.target.selection",
        program: ProgramRef { ops: &LIB_TARGET_SELECTION_OPS, consts: &LIB_TARGET_SELECTION_CONSTS },
    },
];

/// Look up a compiled hot AI script entry by its FNV-1a `script_hash` in O(log N) time.
pub fn lookup_hot_script(script_hash: u32) -> Option<&'static HotScriptEntry> {
    match HOT_SCRIPTS.binary_search_by_key(&script_hash, |entry| entry.script_hash) {
        Ok(idx) => Some(&HOT_SCRIPTS[idx]),
        Err(_) => None,
    }
}

/// Execute one entity through the matching zero-dispatch AOT kernel for `script_hash`.
pub fn step_hot_aot<const CAP: usize>(
    script_hash: u32,
    tick: u64,
    ctx: &mut ScriptContext,
    view: &impl ScriptReadView,
    out: &mut EffectBuf<CAP>,
    stats: &mut ShardStats,
) -> bool {
    match script_hash {
        HASH_MASSTRAFFIC_GENERIC => {
            step_masstraffic_generic_aot(tick, ctx, view, out, stats);
            true
        }
        HASH_ORDER_WAIT => {
            step_order_wait_aot(tick, ctx, view, out, stats);
            true
        }
        HASH_MOVE_SEEKENEMIES => {
            step_move_seekenemies_aot(tick, ctx, view, out, stats);
            true
        }
        HASH_LIB_TARGET_SELECTION => {
            step_lib_target_selection_aot(tick, ctx, view, out, stats);
            true
        }
        _ => false,
    }
}
