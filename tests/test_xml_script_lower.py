"""Unit tests for tools/dev/xml_script_lower.py (X4 XML AI -> script_vm bytecode & Rust AOT)."""

from __future__ import annotations

import json
import math
import os
import subprocess
import sys
import tempfile
import unittest
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
TOOLS_DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(TOOLS_DEV))

import rust_doc_lines  # noqa: E402
import xml_script_lower as lowerer  # noqa: E402

LOWER_TOOL = TOOLS_DEV / 'xml_script_lower.py'
DOC_LINES_TOOL = TOOLS_DEV / 'rust_doc_lines.py'


COMBAT_TRADE_XML = """\
<?xml version="1.0" encoding="utf-8"?>
<aiscript name="fight.combat_trade.decision">
  <params>
    <param name="target"/>
  </params>
  <attention min="unknown">
    <actions>
      <label name="loop"/>
      <set_value name="$dist" exact="distance($target)"/>
      <set_value name="$roll" exact="random(9)"/>
      <set_value name="$score" exact="($dist + 250.0) - 3500.0"/>
      <do_if value="$dist &lt; 1500.0">
        <set_value name="$posture" exact="1"/>
        <create_order object="this.ship" id="'Attack'">
          <param name="target" value="$target"/>
        </create_order>
        <signal_objects object="$target" param="'engage'" param2="$roll"/>
        <wait exact="3"/>
      </do_if>
      <do_elseif value="$dist &lt; 3500.0">
        <set_value name="$posture" exact="2"/>
        <create_order id="'Patrol'" target="$target"/>
        <signal_objects object="$target" param="'intercept'" param2="$score"/>
        <wait exact="4"/>
      </do_elseif>
      <do_else>
        <set_value name="$posture" exact="3"/>
        <create_order id="'Trade'" target="$target"/>
        <signal_objects object="$target" param="'trade_ready'" param2="$roll"/>
        <wait exact="5"/>
      </do_else>
      <resume label="loop"/>
    </actions>
  </attention>
</aiscript>
"""

MODDED_SCRIPT_XML = """\
<aiscript name="mod.custom.patrol">
  <actions>
    <set_value name="$mode" exact="$requested_mode"/>
    <do_if value="$mode == 1">
      <set_value name="$result" exact="42"/>
      <wait exact="2"/>
    </do_if>
    <do_else>
      <set_value name="$result" exact="7"/>
      <run_custom_mod_action mode="experimental"/>
      <set_value name="$result" exact="999"/>
    </do_else>
  </actions>
</aiscript>
"""

DO_WHILE_XML = """\
<aiscript name="trade.batch.sum">
  <actions>
    <set_value name="$i" exact="0"/>
    <set_value name="$sum" exact="0"/>
    <do_while value="$i &lt; 4">
      <set_value name="$sum" exact="$sum + ($i * 2)"/>
      <set_value name="$i" operation="add" exact="1"/>
    </do_while>
    <return/>
  </actions>
</aiscript>
"""


# ---------------------------------------------------------------------------
# Pure-Python reference VM mirroring `perf/script_vm/vm.rs` & `value.rs`
# ---------------------------------------------------------------------------


def _lockstep_mix(x: int) -> int:
    x &= 0xFFFFFFFFFFFFFFFF
    x ^= x >> 30
    x = (x * 0xBF58476D1CE4E5B9) & 0xFFFFFFFFFFFFFFFF
    x ^= x >> 27
    x = (x * 0x94D049BB133111EB) & 0xFFFFFFFFFFFFFFFF
    x ^= x >> 31
    return x


def _script_rng(tick: int, entity_rid: int, pc: int, salt: int) -> int:
    a = _lockstep_mix(tick ^ 0x736372697074564D)
    b = _lockstep_mix(a ^ entity_rid)
    return _lockstep_mix(b ^ (((pc & 0xFFFF) << 32) | (salt & 0xFFFFFFFF)))


def _val_is_truthy(v: lowerer.Val) -> bool:
    if v.kind == 'Null':
        return False
    if v.kind == 'Bool':
        return bool(v.value)
    if v.kind == 'Float':
        return v.value != 0.0 and not math.isnan(v.value)
    return v.value != 0


def _val_arith(a: lowerer.Val, b: lowerer.Val, op: str) -> lowerer.Val:
    if a.kind == 'Int' and b.kind == 'Int':
        if op == '+':
            res = a.value + b.value
        elif op == '-':
            res = a.value - b.value
        else:
            res = a.value * b.value
        # Wrap to signed 64-bit two's complement.
        res &= 0xFFFFFFFFFFFFFFFF
        if res >= (1 << 63):
            res -= 1 << 64
        return lowerer.Val('Int', res)
    if a.kind in ('Int', 'Float') and b.kind in ('Int', 'Float'):
        fa, fb = float(a.value), float(b.value)
        if op == '+':
            return lowerer.Val('Float', fa + fb)
        if op == '-':
            return lowerer.Val('Float', fa - fb)
        return lowerer.Val('Float', fa * fb)
    return lowerer.Val('Null', None)


def _val_cmp_lt(a: lowerer.Val, b: lowerer.Val) -> lowerer.Val:
    if a.kind in ('Int', 'Float') and b.kind in ('Int', 'Float'):
        return lowerer.Val('Bool', float(a.value) < float(b.value))
    return lowerer.Val('Bool', False)


def _val_cmp_eq(a: lowerer.Val, b: lowerer.Val) -> lowerer.Val:
    if a.kind in ('Int', 'Float') and b.kind in ('Int', 'Float'):
        return lowerer.Val('Bool', float(a.value) == float(b.value))
    return lowerer.Val('Bool', a.kind == b.kind and a.value == b.value)


@dataclass
class _SimContext:
    entity_rid: int
    program_id: int = 0
    pc: int = 0
    wake_tick: int = 0
    native_fallback: bool = False
    last_order: tuple[int, int] = (0, 0)
    regs: list[lowerer.Val] = field(default_factory=lambda: [lowerer.Val('Null', None)] * lowerer.REG_COUNT)
    blackboard: dict[int, lowerer.Val] = field(default_factory=dict)


def _step_and_commit(
    tick: int,
    ctx: _SimContext,
    script: lowerer.LoweredScript,
    positions: dict[int, tuple[int, float, float, float]],
    trade_offers: dict[tuple[int, int], tuple[int, int]] | None = None,
) -> list[tuple[str, dict[str, Any]]]:
    """Execute one tick of lowered bytecode with deferred barrier commit, matching `vm.rs`."""
    if ctx.native_fallback or tick < ctx.wake_tick:
        return []
    effects: list[tuple[str, dict[str, Any]]] = []
    steps = 0
    ops = script.ops
    consts = script.consts

    while ctx.pc < len(ops):
        if steps >= lowerer.MAX_STEPS_PER_TICK:
            break
        pc = ctx.pc
        op = ops[pc]
        ctx.pc = pc + 1
        steps += 1
        name = op.name
        if name == 'LoadConst':
            ctx.regs[op.field('dst')] = consts[op.field('imm')]
        elif name == 'LoadBlackboard':
            ctx.regs[op.field('dst')] = ctx.blackboard.get(op.field('key'), lowerer.Val('Null', None))
        elif name == 'StoreBlackboard':
            effects.append(('WriteBlackboard', {'key': op.field('key'), 'value': ctx.regs[op.field('src')]}))
        elif name == 'Add':
            ctx.regs[op.field('dst')] = _val_arith(ctx.regs[op.field('lhs')], ctx.regs[op.field('rhs')], '+')
        elif name == 'Sub':
            ctx.regs[op.field('dst')] = _val_arith(ctx.regs[op.field('lhs')], ctx.regs[op.field('rhs')], '-')
        elif name == 'Mul':
            ctx.regs[op.field('dst')] = _val_arith(ctx.regs[op.field('lhs')], ctx.regs[op.field('rhs')], '*')
        elif name == 'CmpLt':
            ctx.regs[op.field('dst')] = _val_cmp_lt(ctx.regs[op.field('lhs')], ctx.regs[op.field('rhs')])
        elif name == 'CmpEq':
            ctx.regs[op.field('dst')] = _val_cmp_eq(ctx.regs[op.field('lhs')], ctx.regs[op.field('rhs')])
        elif name == 'Jump':
            ctx.pc = op.field('target')
        elif name == 'JumpIfFalse':
            if not _val_is_truthy(ctx.regs[op.field('cond')]):
                ctx.pc = op.field('target')
        elif name == 'QueryDistance':
            other = ctx.regs[op.field('other_reg')]
            val = lowerer.Val('Null', None)
            if other.kind == 'EntityRid' and ctx.entity_rid in positions and other.value in positions:
                sa, ax, ay, az = positions[ctx.entity_rid]
                sb, bx, by, bz = positions[other.value]
                if sa == sb:
                    val = lowerer.Val('Float', math.sqrt((ax - bx) ** 2 + (ay - by) ** 2 + (az - bz) ** 2))
            ctx.regs[op.field('dst')] = val
        elif name == 'FindShip':
            rng_val = ctx.regs[op.field('range_reg')]
            max_r = float(rng_val.value) if rng_val.kind in ('Int', 'Float') else 0.0
            best_rid: int | None = None
            best_d2 = float('inf')
            if ctx.entity_rid in positions and max_r >= 0.0:
                sa, ax, ay, az = positions[ctx.entity_rid]
                for rid, (sb, bx, by, bz) in positions.items():
                    if rid == ctx.entity_rid or sb != sa:
                        continue
                    d2 = (ax - bx) ** 2 + (ay - by) ** 2 + (az - bz) ** 2
                    if d2 <= max_r * max_r and (best_rid is None or d2 < best_d2 or (d2 == best_d2 and rid < best_rid)):
                        best_d2 = d2
                        best_rid = rid
            ctx.regs[op.field('dst')] = lowerer.Val('EntityRid', best_rid) if best_rid is not None else lowerer.Val('Null', None)
        elif name == 'FindTradeOffer':
            ware_id = op.field('ware_id')
            is_buy = op.field('is_buy')
            min_v = ctx.regs[op.field('min_amount_reg')]
            min_amt = max(0, int(min_v.value)) if min_v.kind == 'Int' else 1
            offer = (trade_offers or {}).get((ware_id, is_buy))
            if offer is not None and offer[0] >= min_amt:
                ctx.regs[op.field('dst')] = lowerer.Val('EntityRid', offer[1])
            else:
                ctx.regs[op.field('dst')] = lowerer.Val('Null', None)
        elif name == 'SetOrder':
            order_v = ctx.regs[op.field('order_reg')]
            target_v = ctx.regs[op.field('target_reg')]
            if order_v.kind == 'OrderTag' or (order_v.kind == 'Int' and 0 <= order_v.value <= 0xFFFFFFFF):
                target_rid = target_v.value if target_v.kind == 'EntityRid' else 0
                effects.append(('IssueOrder', {'order_tag': int(order_v.value), 'target_rid': int(target_rid)}))
        elif name == 'SignalObject':
            target_v = ctx.regs[op.field('target_reg')]
            if target_v.kind == 'EntityRid':
                effects.append(
                    (
                        'SignalEntity',
                        {
                            'target_rid': int(target_v.value),
                            'signal_id': op.field('signal_id'),
                            'payload': ctx.regs[op.field('payload_reg')],
                        },
                    )
                )
        elif name == 'WaitTicks':
            tv = ctx.regs[op.field('ticks_reg')]
            delay = max(1, tv.value) if tv.kind == 'Int' else 1
            effects.append(('ScheduleWake', {'wake_tick': tick + delay}))
            break
        elif name == 'DrawRng':
            draw = _script_rng(tick, ctx.entity_rid, pc, op.field('salt')) & 0x7FFFFFFFFFFFFFFF
            ctx.regs[op.field('dst')] = lowerer.Val('Int', draw)
        elif name == 'FallbackNative':
            ctx.native_fallback = True
            ctx.pc = pc
            effects.append(('HandBackNative', {'pc': pc, 'reason': op.field('reason')}))
            break
        elif name == 'Yield':
            break
        else:
            raise AssertionError(f'unexpected op {name}')

    # Apply barrier effects in exact order (mirrors `commit::apply_to_contexts`).
    for kind, data in effects:
        if kind == 'WriteBlackboard':
            ctx.blackboard[data['key']] = data['value']
        elif kind == 'IssueOrder':
            ctx.last_order = (data['order_tag'], data['target_rid'])
        elif kind == 'ScheduleWake':
            ctx.wake_tick = data['wake_tick']
        elif kind == 'HandBackNative':
            ctx.native_fallback = True
    return effects


# ---------------------------------------------------------------------------
# Test Cases
# ---------------------------------------------------------------------------


class XmlScriptLowerTests(unittest.TestCase):
    def assert_doc_lines_pass(self, rust_source: str) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            rs_path = Path(tmp) / 'generated.rs'
            rs_path.write_text(rust_source, encoding='utf-8')
            self.assertEqual(rust_doc_lines.problems(rs_path), [])
            proc = subprocess.run(
                [sys.executable, '-B', str(DOC_LINES_TOOL), str(rs_path)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)

    def test_combat_trade_script_lowers_to_bytecode_and_rust_aot(self) -> None:
        ir = lowerer.lower_xml_to_ir(COMBAT_TRADE_XML)

        self.assertEqual(ir.script_name, 'fight.combat_trade.decision')
        self.assertEqual(ir.rust_ident, 'fight_combat_trade_decision')
        self.assertEqual(ir.fallback_actions, 0)
        self.assertEqual(ir.coverage_ratio, 1.0)
        self.assertGreaterEqual(ir.supported_actions, 18)
        self.assertEqual(ir.bytecode_ops, len(ir.ops))
        self.assertEqual(lowerer.verify_ir(ir), [])
        self.assertEqual(ir.labels['loop'], 0)

        # Deterministic FNV-1a blackboard keys for all referenced `$vars`.
        expected_keys = {'dist', 'posture', 'roll', 'score', 'target'}
        self.assertEqual(set(ir.blackboard_keys.keys()), expected_keys)
        for name, key_id in ir.blackboard_keys.items():
            self.assertEqual(key_id, lowerer.fnv1a_32(name))

        # Every expected bytecode opcode variant was emitted.
        emitted_ops = {op.name for op in ir.ops}
        self.assertTrue(
            {
                'LoadConst',
                'LoadBlackboard',
                'StoreBlackboard',
                'Add',
                'Sub',
                'CmpLt',
                'Jump',
                'JumpIfFalse',
                'QueryDistance',
                'SetOrder',
                'SignalObject',
                'WaitTicks',
                'DrawRng',
            }.issubset(emitted_ops)
        )
        self.assertNotIn('FallbackNative', emitted_ops)

        # Target A: canonical bytecode Rust module.
        bytecode_rs = lowerer.emit_bytecode_rust(ir)
        self.assertIn('#![no_std]', bytecode_rs)
        self.assertIn('#![forbid(unsafe_code)]', bytecode_rs)
        self.assertIn('pub const BB_TARGET: u32 =', bytecode_rs)
        self.assertIn('pub const FIGHT_COMBAT_TRADE_DECISION_OPS: [Op;', bytecode_rs)
        self.assertIn('pub const fn fight_combat_trade_decision_program_ref()', bytecode_rs)
        self.assertIn('pub fn build_fight_combat_trade_decision_program()', bytecode_rs)
        self.assertIn('Op::QueryDistance', bytecode_rs)
        self.assertIn('Op::SetOrder', bytecode_rs)
        self.assertIn('Op::SignalObject', bytecode_rs)
        self.assertIn('Op::WaitTicks', bytecode_rs)
        self.assert_doc_lines_pass(bytecode_rs)

        # Target B: zero-dispatch Rust AOT module.
        aot_rs = lowerer.emit_rust_aot(ir)
        self.assertIn('#![no_std]', aot_rs)
        self.assertIn('#![forbid(unsafe_code)]', aot_rs)
        self.assertIn('pub fn step_fight_combat_trade_decision_aot<const CAP: usize>(', aot_rs)
        self.assertIn('pub fn run_fight_combat_trade_decision_aot_shard<const CAP: usize>(', aot_rs)
        self.assertIn('ScriptContext', aot_rs)
        self.assertIn('ScriptReadView', aot_rs)
        self.assertIn('EffectBuf<CAP>', aot_rs)
        self.assertIn('ScriptEffectKind::WriteBlackboard', aot_rs)
        self.assertIn('ScriptEffectKind::IssueOrder', aot_rs)
        self.assertIn('ScriptEffectKind::SignalEntity', aot_rs)
        self.assertIn('ScriptEffectKind::ScheduleWake', aot_rs)
        self.assertIn('script_rng(tick, ctx.entity_rid,', aot_rs)
        self.assertNotIn('Op::', aot_rs)
        self.assert_doc_lines_pass(aot_rs)

    def test_combat_trade_bytecode_executes_all_three_branches_accurately(self) -> None:
        ir = lowerer.lower_xml_to_ir(COMBAT_TRADE_XML)
        bb = ir.blackboard_keys
        positions = {
            100: (1, 0.0, 0.0, 0.0),      # close fighter -> distance 1000.0 (< 1500)
            101: (1, 1000.0, 0.0, 0.0),   # target for 100
            200: (1, 0.0, 0.0, 0.0),      # mid-range interceptor -> distance 2500.0 (< 3500)
            201: (1, 2500.0, 0.0, 0.0),   # target for 200
            300: (1, 0.0, 0.0, 0.0),      # far trader -> cross-sector (Null distance -> else)
            301: (2, 100.0, 0.0, 0.0),    # target in sector 2
        }

        cases = [
            (100, 101, 1, lowerer.fnv1a_32('Attack'), lowerer.fnv1a_32('engage'), 4),
            (200, 201, 2, lowerer.fnv1a_32('Patrol'), lowerer.fnv1a_32('intercept'), 5),
            (300, 301, 3, lowerer.fnv1a_32('Trade'), lowerer.fnv1a_32('trade_ready'), 6),
        ]

        for rid, target_rid, exp_posture, exp_order, exp_sig, exp_wake in cases:
            ctx = _SimContext(entity_rid=rid)
            ctx.blackboard[bb['target']] = lowerer.Val('EntityRid', target_rid)
            effects = _step_and_commit(1, ctx, ir, positions)

            self.assertFalse(ctx.native_fallback)
            self.assertEqual(ctx.blackboard[bb['posture']], lowerer.Val('Int', exp_posture))
            self.assertEqual(ctx.last_order, (exp_order, target_rid))
            self.assertEqual(ctx.wake_tick, exp_wake)

            signals = [d for k, d in effects if k == 'SignalEntity']
            self.assertEqual(len(signals), 1)
            self.assertEqual(signals[0]['target_rid'], target_rid)
            self.assertEqual(signals[0]['signal_id'], exp_sig)

            # Sleeping ticks emit zero effects; waking tick resumes at `loop` cleanly.
            self.assertEqual(_step_and_commit(exp_wake - 1, ctx, ir, positions), [])
            wake_effects = _step_and_commit(exp_wake, ctx, ir, positions)
            self.assertTrue(any(k == 'IssueOrder' for k, _ in wake_effects))
            self.assertEqual(ctx.last_order, (exp_order, target_rid))

    def test_do_while_loop_executes_deterministically(self) -> None:
        ir = lowerer.lower_xml_to_ir(DO_WHILE_XML)
        self.assertEqual(ir.fallback_actions, 0)
        self.assertEqual(lowerer.verify_ir(ir), [])
        self.assertIn('Mul', {op.name for op in ir.ops})
        self.assertIn('Yield', {op.name for op in ir.ops})

        ctx = _SimContext(entity_rid=777)
        _step_and_commit(1, ctx, ir, {})
        self.assertEqual(ctx.blackboard[ir.blackboard_keys['i']], lowerer.Val('Int', 4))
        self.assertEqual(ctx.blackboard[ir.blackboard_keys['sum']], lowerer.Val('Int', 12))

        self.assert_doc_lines_pass(lowerer.emit_bytecode_rust(ir))
        self.assert_doc_lines_pass(lowerer.emit_rust_aot(ir))

    def test_unsupported_modded_tag_fails_closed_with_fallback_native(self) -> None:
        ir = lowerer.lower_xml_to_ir(MODDED_SCRIPT_XML)
        self.assertEqual(ir.fallback_actions, 1)
        self.assertGreater(ir.supported_actions, 0)
        self.assertEqual(lowerer.verify_ir(ir), [])

        fallback_ops = [(pc, op) for pc, op in enumerate(ir.ops) if op.name == 'FallbackNative']
        self.assertEqual(len(fallback_ops), 1)
        fb_pc, fb_op = fallback_ops[0]
        self.assertEqual(fb_op.field('reason'), lowerer.fallback_reason_for_tag('run_custom_mod_action'))
        self.assertEqual(ir.fallback_reasons, ((fb_pc, 'unsupported tag <run_custom_mod_action>'),))

        # Target A & B both represent FallbackNative cleanly and pass doc-line checks.
        bc_rs = lowerer.emit_bytecode_rust(ir)
        aot_rs = lowerer.emit_rust_aot(ir)
        self.assertIn('Op::FallbackNative', bc_rs)
        self.assertIn('ScriptEffectKind::HandBackNative', aot_rs)
        self.assertIn('ctx.native_fallback = true;', aot_rs)
        self.assert_doc_lines_pass(bc_rs)
        self.assert_doc_lines_pass(aot_rs)

        # Vanilla branch runs without fallback; modded branch stops at FallbackNative before `$result = 999`.
        bb = ir.blackboard_keys
        vanilla_ctx = _SimContext(entity_rid=10)
        vanilla_ctx.blackboard[bb['requested_mode']] = lowerer.Val('Int', 1)
        _step_and_commit(1, vanilla_ctx, ir, {})
        self.assertFalse(vanilla_ctx.native_fallback)
        self.assertEqual(vanilla_ctx.blackboard[bb['result']], lowerer.Val('Int', 42))

        modded_ctx = _SimContext(entity_rid=20)
        modded_ctx.blackboard[bb['requested_mode']] = lowerer.Val('Int', 2)
        mod_effects = _step_and_commit(1, modded_ctx, ir, {})
        self.assertTrue(modded_ctx.native_fallback)
        self.assertEqual(modded_ctx.pc, fb_pc)
        self.assertEqual(modded_ctx.blackboard[bb['result']], lowerer.Val('Int', 7))
        self.assertTrue(any(k == 'HandBackNative' and d['pc'] == fb_pc for k, d in mod_effects))

    def test_unsupported_expr_undefined_label_and_const_overflow_fail_closed(self) -> None:
        # Division operator, non-self create_order, and undefined resume label all fail closed.
        edge_xml = """\
        <aiscript name="edge.fallbacks">
          <actions>
            <set_value name="$bad_div" exact="10 / 2"/>
            <create_order object="$wingman" id="'Attack'"/>
            <resume label="nonexistent_label"/>
          </actions>
        </aiscript>
        """
        ir = lowerer.lower_xml_to_ir(edge_xml)
        self.assertEqual(lowerer.verify_ir(ir), [])
        self.assertEqual(ir.fallback_actions, 3)
        self.assertEqual([op.name for op in ir.ops], ['FallbackNative', 'FallbackNative', 'FallbackNative'])
        self.assertEqual(ir.ops[0].field('reason'), lowerer.REASON_UNSUPPORTED_EXPR)
        self.assertEqual(ir.ops[1].field('reason'), lowerer.REASON_UNSUPPORTED_ATTR)
        self.assertEqual(ir.ops[2].field('reason'), lowerer.REASON_UNDEFINED_LABEL)
        self.assert_doc_lines_pass(lowerer.emit_rust_aot(ir))

        # Exceeding MAX_CONSTS (32) fails closed rather than crashing or overflowing constant pool.
        many_consts = '\n'.join(f'<set_value name="$x" exact="{1000 + i}"/>' for i in range(40))
        overflow_ir = lowerer.lower_xml_to_ir(f'<aiscript name="overflow"><actions>{many_consts}</actions></aiscript>')
        self.assertEqual(lowerer.verify_ir(overflow_ir), [])
        self.assertLessEqual(len(overflow_ir.consts), lowerer.MAX_CONSTS)
        self.assertGreater(overflow_ir.fallback_actions, 0)
        self.assertTrue(
            any(
                op.name == 'FallbackNative' and op.field('reason') == lowerer.REASON_CONST_POOL_FULL
                for op in overflow_ir.ops
            )
        )

    def test_x4_distance_property_and_unit_literals(self) -> None:
        xml = """\
        <aiscript name="order.move.units">
          <actions>
            <set_value name="$d" exact="this.ship.distanceto.{$target}"/>
            <do_if value="$d lt 3.5km">
              <wait exact="500ms"/>
            </do_if>
            <do_else>
              <wait exact="2s"/>
            </do_else>
          </actions>
        </aiscript>
        """
        ir = lowerer.lower_xml_to_ir(xml)
        self.assertEqual(ir.fallback_actions, 0)
        self.assertEqual(lowerer.verify_ir(ir), [])
        self.assertIn(lowerer.Val('Float', 3500.0), ir.consts)
        self.assertIn(lowerer.Val('Int', 30), ir.consts)   # 500ms at 60 Hz
        self.assertIn(lowerer.Val('Int', 120), ir.consts)  # 2s at 60 Hz

    def test_empty_script_generates_valid_doc_checked_rust(self) -> None:
        ir = lowerer.lower_xml_to_ir('<aiscript name="empty.noop"><actions/></aiscript>')
        self.assertEqual(ir.bytecode_ops, 0)
        self.assertEqual(ir.fallback_actions, 0)
        self.assert_doc_lines_pass(lowerer.emit_bytecode_rust(ir))
        self.assert_doc_lines_pass(lowerer.emit_rust_aot(ir))

    def test_deterministic_output_across_runs_and_hash_seeds(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            xml_path = Path(tmp) / 'combat_trade.xml'
            xml_path.write_text(COMBAT_TRADE_XML, encoding='utf-8')

            for mode in ('bytecode', 'rust-aot', 'ir-json'):
                outputs: list[str] = []
                for seed in ('1', '424242', '987654321'):
                    env = dict(os.environ)
                    env['PYTHONHASHSEED'] = seed
                    proc = subprocess.run(
                        [sys.executable, '-B', str(LOWER_TOOL), '--emit', mode, str(xml_path)],
                        capture_output=True,
                        text=True,
                        env=env,
                        check=False,
                    )
                    self.assertEqual(proc.returncode, 0, proc.stderr)
                    outputs.append(proc.stdout)
                self.assertEqual(outputs[0], outputs[1])
                self.assertEqual(outputs[1], outputs[2])
                if mode == 'ir-json':
                    parsed = json.loads(outputs[0])
                    self.assertEqual(parsed['metrics']['fallback_actions'], 0)
                    self.assertEqual(parsed['metrics']['blackboard_keys'], 5)
                else:
                    self.assert_doc_lines_pass(outputs[0])

    def test_x4_idioms_boolean_move_find_and_return_value(self) -> None:
        xml = """\
        <aiscript name="trade.scout.idioms">
          <actions>
            <find_ship name="$enemy" space="this.sector" maxdistance="2km"/>
            <find_trade_offer name="$offer" space="this.sector" ware="5" buyer="true" minamount="10"/>
            <do_if value="$enemy and this.ship.distanceto.{$enemy} le 2km and not $docked">
              <move_to object="this.ship" destination="$enemy"/>
              <return value="$enemy"/>
            </do_if>
            <do_elseif value="$offer and ($priority ge 2 or $force_trade)">
              <move_to object="this.ship" destination="$offer"/>
              <remove_value name="$enemy"/>
              <return value="$offer"/>
            </do_elseif>
            <wait min="500ms" max="2s"/>
          </actions>
        </aiscript>
        """
        ir = lowerer.lower_xml_to_ir(xml)
        self.assertEqual(ir.fallback_actions, 0)
        self.assertEqual(lowerer.verify_ir(ir), [])
        emitted = {op.name for op in ir.ops}
        self.assertTrue({'FindShip', 'FindTradeOffer', 'QueryDistance', 'SetOrder', 'WaitTicks', 'Yield'}.issubset(emitted))

        positions = {
            1: (1, 0.0, 0.0, 0.0),
            2: (1, 1500.0, 0.0, 0.0),
        }
        offers = {(5, 1): (100, 999)}

        # Case 1: nearby enemy and not docked -> MoveTo enemy and return 2.
        ctx1 = _SimContext(entity_rid=1)
        ctx1.blackboard[ir.blackboard_keys['docked']] = lowerer.Val('Bool', False)
        _step_and_commit(1, ctx1, ir, positions, trade_offers=offers)
        self.assertEqual(ctx1.last_order, (lowerer.fnv1a_32('MoveTo'), 2))
        self.assertEqual(ctx1.blackboard[ir.blackboard_keys['__return']], lowerer.Val('EntityRid', 2))

        # Case 2: docked so enemy branch skipped -> takes trade offer branch via `ge` / `or`.
        ctx2 = _SimContext(entity_rid=1)
        ctx2.blackboard[ir.blackboard_keys['docked']] = lowerer.Val('Bool', True)
        ctx2.blackboard[ir.blackboard_keys['priority']] = lowerer.Val('Int', 2)
        _step_and_commit(1, ctx2, ir, positions, trade_offers=offers)
        self.assertEqual(ctx2.last_order, (lowerer.fnv1a_32('MoveTo'), 999))
        self.assertEqual(ctx2.blackboard[ir.blackboard_keys['__return']], lowerer.Val('EntityRid', 999))
        self.assertEqual(ctx2.blackboard[ir.blackboard_keys['enemy']], lowerer.Val('Null', None))

        self.assert_doc_lines_pass(lowerer.emit_bytecode_rust(ir))
        self.assert_doc_lines_pass(lowerer.emit_rust_aot(ir))

    def test_complex_wait_interrupt_and_find_filters_fail_closed(self) -> None:
        xml = """\
        <aiscript name="real.x4.fallbacks">
          <actions>
            <find_ship name="$enemy" space="this.sector">
              <match_relation faction="faction.player" relation="enemy"/>
            </find_ship>
            <find_trade_offer name="$offer" space="this.sector" ware="1">
              <match_seller owner="faction.argon"/>
            </find_trade_offer>
            <wait exact="1s">
              <interrupt>
                <conditions><event_gravidar_has_scanned object="this.ship"/></conditions>
              </interrupt>
            </wait>
          </actions>
        </aiscript>
        """
        ir = lowerer.lower_xml_to_ir(xml)
        self.assertEqual(lowerer.verify_ir(ir), [])
        self.assertEqual(ir.fallback_actions, 3)
        self.assertEqual([op.name for op in ir.ops], ['FallbackNative', 'FallbackNative', 'FallbackNative'])

    def test_emit_hot_bundle_rust_passes_doc_lines(self) -> None:
        s1 = lowerer.lower_xml_to_ir(COMBAT_TRADE_XML)
        s2 = lowerer.lower_xml_to_ir(DO_WHILE_XML)
        bundle = lowerer.emit_hot_bundle_rust([s1, s2], crate_path='super')
        self.assertIn('pub const HOT_SCRIPTS: [HotScriptEntry; 2]', bundle)
        self.assertIn('pub fn lookup_hot_script(script_hash: u32)', bundle)
        self.assertIn('pub fn step_hot_aot<const CAP: usize>(', bundle)
        self.assertNotIn('#![no_std]', bundle)
        self.assert_doc_lines_pass(bundle)


if __name__ == '__main__':
    unittest.main()
