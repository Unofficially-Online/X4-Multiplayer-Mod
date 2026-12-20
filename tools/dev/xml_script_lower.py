"""Deterministic X4 XML AI script compiler/lowerer for `perf/script_vm`.

Lowers hot X4 `aiscripts/*.xml` definitions into two semantically identical targets:
  - Target A (`--emit bytecode`): canonical `perf::script_vm::bytecode::Op` stream +
    constant pool + FNV-1a blackboard keys, failing closed to `Op::FallbackNative`
    for any unsupported or modded XML action.
  - Target B (`--emit rust-aot`): `#![no_std]` `#![forbid(unsafe_code)]` zero-dispatch
    Rust AOT functions executing directly against `ScriptContext`, `ScriptReadView`,
    and `EffectBuf` with `<= 2`-line `///` doc comments on every generated `fn`.

Usage:
  python tools/dev/xml_script_lower.py --emit bytecode path/to/script.xml
  python tools/dev/xml_script_lower.py --emit rust-aot path/to/script.xml -o out.rs
  python tools/dev/xml_script_lower.py --emit ir-json path/to/script.xml
"""

from __future__ import annotations

import argparse
import json
import math
import re
import struct
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path
from typing import Any

# Mirror constants from `src/native/rust/engine/perf/script_vm/{bytecode,value,vm}.rs`.
REG_COUNT = 16
MAX_CONSTS = 32
BB_CAP = 32
MAX_STEPS_PER_TICK = 256
TICKS_PER_SECOND = 60

# Reserve half the register file for expression temps so complex trees do not spill.
MAX_PINNED_VARS = 8

# 32-bit FNV-1a parameters (RFC / Fowler-Noll-Vo canonical constants).
FNV1A_32_OFFSET = 0x811C9DC5
FNV1A_32_PRIME = 0x01000193

# Deterministic `Op::FallbackNative { reason }` codes (never 0 or u16::MAX).
REASON_UNSUPPORTED_EXPR = 0x0001
REASON_REG_EXHAUSTED = 0x0002
REASON_CONST_POOL_FULL = 0x0003
REASON_UNDEFINED_LABEL = 0x0004
REASON_MALFORMED_ACTION = 0x0005
REASON_UNSUPPORTED_ATTR = 0x0006

RUST_KEYWORDS = frozenset(
    {
        'as', 'async', 'await', 'break', 'const', 'continue', 'crate', 'dyn',
        'else', 'enum', 'extern', 'false', 'fn', 'for', 'if', 'impl', 'in',
        'let', 'loop', 'match', 'mod', 'move', 'mut', 'pub', 'ref', 'return',
        'self', 'Self', 'static', 'struct', 'super', 'trait', 'true', 'type',
        'unsafe', 'use', 'where', 'while', 'abstract', 'become', 'box', 'do',
        'final', 'macro', 'override', 'priv', 'try', 'typeof', 'unsized',
        'virtual', 'yield',
    }
)

# Valid opcodes and their exact field schemas in `perf::script_vm::bytecode::Op`.
OP_SCHEMAS: dict[str, tuple[tuple[str, str], ...]] = {
    'LoadConst': (('dst', 'reg'), ('imm', 'const')),
    'LoadBlackboard': (('dst', 'reg'), ('key', 'u32')),
    'StoreBlackboard': (('key', 'u32'), ('src', 'reg')),
    'Add': (('dst', 'reg'), ('lhs', 'reg'), ('rhs', 'reg')),
    'Sub': (('dst', 'reg'), ('lhs', 'reg'), ('rhs', 'reg')),
    'Mul': (('dst', 'reg'), ('lhs', 'reg'), ('rhs', 'reg')),
    'CmpLt': (('dst', 'reg'), ('lhs', 'reg'), ('rhs', 'reg')),
    'CmpEq': (('dst', 'reg'), ('lhs', 'reg'), ('rhs', 'reg')),
    'Jump': (('target', 'pc'),),
    'JumpIfFalse': (('cond', 'reg'), ('target', 'pc')),
    'QueryDistance': (('dst', 'reg'), ('other_reg', 'reg')),
    'FindShip': (('dst', 'reg'), ('range_reg', 'reg'), ('mask', 'u32')),
    'FindTradeOffer': (('dst', 'reg'), ('ware_id', 'u16'), ('is_buy', 'u8'), ('min_amount_reg', 'reg')),
    'SetOrder': (('order_reg', 'reg'), ('target_reg', 'reg')),
    'SignalObject': (('target_reg', 'reg'), ('signal_id', 'u32'), ('payload_reg', 'reg')),
    'WaitTicks': (('ticks_reg', 'reg'),),
    'DrawRng': (('dst', 'reg'), ('salt', 'u32')),
    'FallbackNative': (('reason', 'u16'),),
    'Yield': (),
}

SELF_OBJECT_ALIASES = frozenset(
    {'', 'this', 'this.ship', 'this.object', 'this.assignedcontrolled', 'this.container'}
)
SELF_SPACE_ALIASES = frozenset(
    {'', 'this.sector', 'this.zone', 'this.space', 'this.cluster', 'this.ship.sector', 'this.ship.zone'}
)
X4_DATA_RVA_LO = 0x01BC1000
X4_DATA_RVA_HI = 0x06E2C310


def _rva_guard_comment(values: list[int]) -> str:
    """Return the build-table guard comment if any integer falls inside X4's data RVA range."""
    for v in values:
        if X4_DATA_RVA_LO <= v < X4_DATA_RVA_HI:
            return ' // x4_build_table: not an RVA'
    return ''


def fnv1a_32(text: str) -> int:
    """Deterministic 32-bit FNV-1a hash of UTF-8 text."""
    h = FNV1A_32_OFFSET
    for b in text.encode('utf-8'):
        h = ((h ^ b) * FNV1A_32_PRIME) & 0xFFFFFFFF
    return h


def blackboard_key_id(name: str) -> tuple[str, int]:
    """Normalize an X4 blackboard variable name (`$foo` -> `foo`) and hash via FNV-1a."""
    clean = name.strip()
    if clean.startswith('$'):
        clean = clean[1:]
    if not clean or not re.match(r'^[A-Za-z_][A-Za-z0-9_]*$', clean):
        raise ValueError(f'invalid blackboard variable name: {name!r}')
    return clean, fnv1a_32(clean)


def fallback_reason_for_tag(tag: str) -> int:
    """Deterministic non-zero 16-bit fallback reason code for an unsupported XML tag."""
    return 0x0100 | (fnv1a_32(f'tag:{tag}') & 0x7EFF)


def sanitize_rust_ident(raw: str, fallback: str = 'script') -> str:
    """Convert an arbitrary X4 script or variable name into a safe snake_case Rust identifier."""
    ident = re.sub(r'[^A-Za-z0-9]+', '_', raw.strip()).strip('_').lower()
    if not ident:
        ident = fallback
    if ident[0].isdigit():
        ident = f's_{ident}'
    if ident in RUST_KEYWORDS:
        ident = f'{ident}_{fallback}'
    return ident


def _format_rust_f64(value: float) -> str:
    """Format an IEEE-754 f64 deterministically as valid Rust source."""
    if not math.isfinite(value):
        bits = struct.unpack('<Q', struct.pack('<d', value))[0]
        return f'f64::from_bits(0x{bits:016x}u64)'
    if value == 0.0:
        bits = struct.unpack('<Q', struct.pack('<d', value))[0]
        return '-0.0_f64' if (bits >> 63) else '0.0_f64'
    text = repr(float(value))
    if '.' not in text and 'e' not in text and 'E' not in text:
        text += '.0'
    return f'{text}_f64'


def _format_rust_i64(value: int) -> str:
    """Format a signed 64-bit integer safely as Rust source."""
    if value == -(1 << 63):
        return 'i64::MIN'
    return f'{value}i64'


@dataclass(frozen=True)
class Val:
    """Mirror of `perf::script_vm::value::Val`."""

    kind: str
    value: Any = None

    def dedup_key(self) -> tuple[str, Any]:
        """Bit-exact deduplication key matching `Val::PartialEq`."""
        if self.kind == 'Float':
            bits = struct.unpack('<Q', struct.pack('<d', float(self.value)))[0]
            return ('Float', bits)
        return (self.kind, self.value)

    def to_rust(self) -> str:
        """Render as a canonical `Val::...` Rust expression."""
        if self.kind == 'Null':
            return 'Val::Null'
        if self.kind == 'Bool':
            return f'Val::Bool({"true" if self.value else "false"})'
        if self.kind == 'Int':
            return f'Val::Int({_format_rust_i64(int(self.value))})'
        if self.kind == 'Float':
            return f'Val::Float({_format_rust_f64(float(self.value))})'
        if self.kind == 'EntityRid':
            return f'Val::EntityRid({int(self.value)}u64)'
        if self.kind == 'SectorId':
            return f'Val::SectorId({int(self.value)}u32)'
        if self.kind == 'WareId':
            return f'Val::WareId({int(self.value)}u16)'
        if self.kind == 'OrderTag':
            return f'Val::OrderTag(0x{int(self.value):08x}u32)'
        raise ValueError(f'unknown Val kind: {self.kind!r}')

    def to_dict(self) -> dict[str, Any]:
        """Serialize to deterministic JSON-friendly dict."""
        if self.kind == 'Null':
            return {'kind': 'Null'}
        return {'kind': self.kind, 'value': self.value}


@dataclass(frozen=True)
class Op:
    """Mirror of `perf::script_vm::bytecode::Op`."""

    name: str
    fields: tuple[tuple[str, int], ...] = ()

    def field(self, key: str) -> int:
        """Return named integer field."""
        for k, v in self.fields:
            if k == key:
                return v
        raise KeyError(f'{self.name} has no field {key!r}')

    def to_rust(self, bb_const_by_id: dict[int, str] | None = None) -> str:
        """Render as a canonical `Op::...` Rust expression."""
        if not self.fields:
            return f'Op::{self.name}'
        parts: list[str] = []
        for k, v in self.fields:
            if k == 'key' and bb_const_by_id and v in bb_const_by_id:
                parts.append(f'{k}: {bb_const_by_id[v]}')
            elif k in ('key', 'signal_id', 'salt', 'mask'):
                parts.append(f'{k}: 0x{v:08x}u32')
            elif k in ('reason', 'ware_id'):
                parts.append(f'{k}: 0x{v:04x}u16')
            elif k == 'is_buy':
                parts.append(f'{k}: {v}u8')
            else:
                parts.append(f'{k}: {v}')
        return f'Op::{self.name} {{ {", ".join(parts)} }}'

    def to_dict(self) -> dict[str, Any]:
        """Serialize to deterministic JSON-friendly dict."""
        data: dict[str, Any] = {'op': self.name}
        for k, v in self.fields:
            data[k] = v
        return data


@dataclass(frozen=True)
class LoweredScript:
    """Verified lowered representation of one X4 XML AI script."""

    script_name: str
    rust_ident: str
    ops: tuple[Op, ...]
    consts: tuple[Val, ...]
    blackboard_keys: dict[str, int]
    labels: dict[str, int]
    supported_actions: int
    fallback_actions: int
    bytecode_ops: int
    fallback_reasons: tuple[tuple[int, str], ...]

    @property
    def coverage_ratio(self) -> float:
        """Fraction of XML actions lowered natively without `FallbackNative`."""
        total = self.supported_actions + self.fallback_actions
        return 1.0 if total == 0 else self.supported_actions / total

    def to_dict(self) -> dict[str, Any]:
        """Serialize full IR and coverage metrics to JSON-compatible dict."""
        return {
            'script_name': self.script_name,
            'rust_ident': self.rust_ident,
            'metrics': {
                'supported_actions': self.supported_actions,
                'fallback_actions': self.fallback_actions,
                'bytecode_ops': self.bytecode_ops,
                'blackboard_keys': len(self.blackboard_keys),
            },
            'blackboard_keys': dict(self.blackboard_keys),
            'labels': dict(self.labels),
            'consts': [c.to_dict() for c in self.consts],
            'ops': [op.to_dict() for op in self.ops],
            'fallback_reasons': [
                {'pc': pc, 'reason': desc} for pc, desc in self.fallback_reasons
            ],
        }


# ---------------------------------------------------------------------------
# Expression AST & recursive-descent parser
# ---------------------------------------------------------------------------


class _LoweringLimitError(Exception):
    """Internal control-flow exception converted into fail-closed `FallbackNative`."""

    def __init__(self, reason: int, detail: str) -> None:
        super().__init__(detail)
        self.reason = reason
        self.detail = detail


@dataclass(frozen=True)
class _ExprLit:
    val: Val


@dataclass(frozen=True)
class _ExprStr:
    text: str


@dataclass(frozen=True)
class _ExprVar:
    name: str
    key: int


@dataclass(frozen=True)
class _ExprUnary:
    op: str
    operand: Any


@dataclass(frozen=True)
class _ExprBin:
    op: str
    lhs: Any
    rhs: Any


@dataclass(frozen=True)
class _ExprDistance:
    target: Any


@dataclass(frozen=True)
class _ExprRandom:
    salt: int | None


_TOKEN_SPEC = re.compile(
    r"""
    \s*(?:
        (?P<DISTANCE_PROP>this(?:\.(?:ship|object|assignedcontrolled|container))?\.distanceto\.\{)
      | (?P<FLOAT>(?:\d+\.\d*|\.\d+)(?:[eE][+-]?\d+)?(?:km|ms|min|m|s)?)
      | (?P<HEX>0[xX][0-9a-fA-F]+)
      | (?P<INT>\d+(?:km|ms|min|m|s)?)
      | (?P<STR>'[^']*'|"[^"]*")
      | (?P<VAR>\$[A-Za-z_][A-Za-z0-9_]*)
      | (?P<IDENT>[A-Za-z_][A-Za-z0-9_]*)
      | (?P<OP>==|!=|<=|>=|[+\-*/<>,(){}])
      | (?P<BAD>.)
    )
    """,
    re.VERBOSE,
)

_KEYWORD_OPS = {
    'eq': '==',
    'ne': '!=',
    'lt': '<',
    'gt': '>',
    'le': '<=',
    'ge': '>=',
    'and': 'and',
    'or': 'or',
    'not': 'not',
}


def _parse_numeric_with_unit(raw: str, is_float: bool) -> Val:
    """Parse an X4 numeric literal with optional time (`ms`, `s`, `min`) or distance (`m`, `km`) unit."""
    if raw.endswith('km'):
        return Val('Float', float(raw[:-2]) * 1000.0)
    if raw.endswith('ms'):
        ticks = max(1, int(round((float(raw[:-2]) / 1000.0) * TICKS_PER_SECOND)))
        return Val('Int', ticks)
    if raw.endswith('min'):
        ticks = max(1, int(round(float(raw[:-3]) * 60.0 * TICKS_PER_SECOND)))
        return Val('Int', ticks)
    if raw.endswith('m'):
        return Val('Float', float(raw[:-1]))
    if raw.endswith('s'):
        ticks = max(1, int(round(float(raw[:-1]) * TICKS_PER_SECOND)))
        return Val('Int', ticks)
    if is_float:
        return Val('Float', float(raw))
    val = int(raw, 0)
    if val < -(1 << 63) or val > (1 << 63) - 1:
        raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'integer out of i64 range: {raw}')
    return Val('Int', val)


def _tokenize_expr(text: str) -> list[tuple[str, str]]:
    """Tokenize an X4 script expression deterministically."""
    tokens: list[tuple[str, str]] = []
    pos = 0
    n = len(text)
    while pos < n:
        match = _TOKEN_SPEC.match(text, pos)
        if not match:
            break
        pos = match.end()
        kind = match.lastgroup
        if kind is None:
            continue
        raw = match.group(kind)
        if kind == 'BAD':
            raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'unexpected token {raw!r}')
        if kind == 'IDENT' and raw in _KEYWORD_OPS:
            tokens.append(('OP', _KEYWORD_OPS[raw]))
        else:
            tokens.append((kind, raw))
    tokens.append(('EOF', ''))
    return tokens


class _ExprParser:
    """Deterministic recursive-descent parser for supported X4 AI script expressions."""

    def __init__(self, text: str) -> None:
        self.tokens = _tokenize_expr(text)
        self.idx = 0

    def _peek(self) -> tuple[str, str]:
        return self.tokens[self.idx]

    def _next(self) -> tuple[str, str]:
        tok = self.tokens[self.idx]
        self.idx += 1
        return tok

    def parse(self) -> Any:
        node = self._parse_or()
        kind, raw = self._peek()
        if kind != 'EOF':
            raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'unexpected trailing token {raw!r}')
        return node

    def _parse_or(self) -> Any:
        node = self._parse_and()
        while self._peek() == ('OP', 'or'):
            self._next()
            rhs = self._parse_and()
            node = _ExprBin('or', node, rhs)
        return node

    def _parse_and(self) -> Any:
        node = self._parse_not()
        while self._peek() == ('OP', 'and'):
            self._next()
            rhs = self._parse_not()
            node = _ExprBin('and', node, rhs)
        return node

    def _parse_not(self) -> Any:
        if self._peek() == ('OP', 'not'):
            self._next()
            return _ExprUnary('not', self._parse_not())
        return self._parse_eq()

    def _parse_eq(self) -> Any:
        node = self._parse_rel()
        while self._peek()[0] == 'OP' and self._peek()[1] in ('==', '!='):
            op = self._next()[1]
            rhs = self._parse_rel()
            node = _ExprBin(op, node, rhs)
        return node

    def _parse_rel(self) -> Any:
        node = self._parse_add()
        while self._peek()[0] == 'OP' and self._peek()[1] in ('<', '>', '<=', '>='):
            op = self._next()[1]
            rhs = self._parse_add()
            node = _ExprBin(op, node, rhs)
        return node

    def _parse_add(self) -> Any:
        node = self._parse_mul()
        while self._peek()[0] == 'OP' and self._peek()[1] in ('+', '-'):
            op = self._next()[1]
            rhs = self._parse_mul()
            node = _ExprBin(op, node, rhs)
        return node

    def _parse_mul(self) -> Any:
        node = self._parse_unary()
        while self._peek()[0] == 'OP' and self._peek()[1] == '*':
            op = self._next()[1]
            rhs = self._parse_unary()
            node = _ExprBin(op, node, rhs)
        if self._peek()[0] == 'OP' and self._peek()[1] == '/':
            raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, 'division not supported in script_vm')
        return node

    def _parse_unary(self) -> Any:
        if self._peek()[0] == 'OP' and self._peek()[1] in ('+', '-'):
            op = self._next()[1]
            operand = self._parse_unary()
            if isinstance(operand, _ExprLit) and operand.val.kind in ('Int', 'Float'):
                if op == '-':
                    return _ExprLit(Val(operand.val.kind, -operand.val.value))
                return operand
            return _ExprUnary(op, operand)
        return self._parse_primary()

    def _parse_primary(self) -> Any:
        kind, raw = self._peek()
        if kind == 'OP' and raw == '(':
            self._next()
            inner = self._parse_or()
            if self._peek() != ('OP', ')'):
                raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, 'unclosed parenthesis')
            self._next()
            return inner
        if kind == 'DISTANCE_PROP':
            self._next()
            target = self._parse_or()
            if self._peek() != ('OP', '}'):
                raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, 'unclosed distanceto.{...}')
            self._next()
            return _ExprDistance(target)
        if kind == 'FLOAT':
            self._next()
            return _ExprLit(_parse_numeric_with_unit(raw, is_float=True))
        if kind in ('INT', 'HEX'):
            self._next()
            return _ExprLit(_parse_numeric_with_unit(raw, is_float=False))
        if kind == 'STR':
            self._next()
            return _ExprStr(raw[1:-1])
        if kind == 'VAR':
            self._next()
            name, key = blackboard_key_id(raw)
            return _ExprVar(name, key)
        if kind == 'IDENT':
            self._next()
            low = raw.lower()
            if low == 'null':
                return _ExprLit(Val('Null', None))
            if low == 'true':
                return _ExprLit(Val('Bool', True))
            if low == 'false':
                return _ExprLit(Val('Bool', False))
            if low == 'distance':
                if self._peek() != ('OP', '('):
                    raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, 'distance requires (target)')
                self._next()
                target = self._parse_eq()
                if self._peek() != ('OP', ')'):
                    raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, 'distance takes 1 argument')
                self._next()
                return _ExprDistance(target)
            if low == 'random':
                if self._peek() == ('OP', '('):
                    self._next()
                    if self._peek() == ('OP', ')'):
                        self._next()
                        return _ExprRandom(None)
                    arg = self._parse_eq()
                    if self._peek() != ('OP', ')'):
                        raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, 'random takes 0 or 1 salt argument')
                    self._next()
                    if isinstance(arg, _ExprLit) and arg.val.kind == 'Int' and 0 <= arg.val.value <= 0xFFFFFFFF:
                        return _ExprRandom(int(arg.val.value))
                    raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, 'random salt must be u32 integer literal')
                return _ExprRandom(None)
            raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'unsupported identifier {raw!r}')
        raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'unexpected token {raw!r}')


def _parse_expr(text: str) -> Any:
    """Parse an expression string into an AST node."""
    stripped = text.strip()
    if not stripped:
        raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, 'empty expression')
    return _ExprParser(stripped).parse()


# ---------------------------------------------------------------------------
# XML -> IR / Bytecode Compiler
# ---------------------------------------------------------------------------


def _local_tag(elem: ET.Element) -> str:
    """Strip any XML namespace prefix from an element tag."""
    tag = elem.tag
    if not isinstance(tag, str):
        return ''
    return tag.rsplit('}', 1)[-1]


class _ScriptLowerer:
    """Single-pass lowering context from X4 XML action trees to `perf::script_vm` IR."""

    def __init__(self, script_name: str) -> None:
        self.script_name = script_name
        self.rust_ident = sanitize_rust_ident(script_name)
        self.ops: list[Op] = []
        self.consts: list[Val] = []
        self._const_index: dict[tuple[str, Any], int] = {}
        self.blackboard_keys: dict[str, int] = {}
        self.labels: dict[str, int] = {}
        self._pending_resumes: list[tuple[int, str]] = []
        self.supported_actions = 0
        self.fallback_actions = 0
        self.fallback_reasons: list[tuple[int, str]] = []
        self._rng_counter = 0

        # Register file tracking: `pinned` holds dominating live blackboard vars;
        # `loop_homes` holds fixed home registers for vars mutated inside active `<do_while>` loops;
        # `in_use_temps` holds scratch regs currently live during expression evaluation.
        self._pinned: dict[int, int] = {}
        self._pinned_order: list[int] = []
        self._loop_homes: dict[int, int] = {}
        self._in_use_temps: set[int] = set()

    # -- Constant pool & register management --

    def _intern_const(self, val: Val) -> int:
        key = val.dedup_key()
        if key in self._const_index:
            return self._const_index[key]
        if len(self.consts) >= MAX_CONSTS:
            raise _LoweringLimitError(REASON_CONST_POOL_FULL, 'constant pool exceeded MAX_CONSTS')
        idx = len(self.consts)
        self.consts.append(val)
        self._const_index[key] = idx
        return idx

    def _register_bb(self, name: str, key: int) -> None:
        if name not in self.blackboard_keys:
            if len(self.blackboard_keys) >= BB_CAP:
                raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, 'blackboard key count exceeded BB_CAP')
            self.blackboard_keys[name] = key

    def _used_regs(self) -> set[int]:
        return set(self._pinned.values()) | set(self._loop_homes.values()) | self._in_use_temps

    def _alloc_temp(self) -> int:
        used = self._used_regs()
        for r in range(REG_COUNT):
            if r not in used:
                self._in_use_temps.add(r)
                return r
        # Evict oldest non-loop-home pinned variable if scratch pressure demands it.
        for idx, evict_key in enumerate(self._pinned_order):
            if evict_key not in self._loop_homes:
                self._pinned_order.pop(idx)
                r = self._pinned.pop(evict_key)
                if r not in self._used_regs():
                    self._in_use_temps.add(r)
                    return r
        raise _LoweringLimitError(REASON_REG_EXHAUSTED, 'exhausted all 16 script_vm registers')

    def _free_temp(self, reg: int) -> None:
        self._in_use_temps.discard(reg)

    def _clear_cache(self, keep_loop_homes: bool = False) -> None:
        if keep_loop_homes and self._loop_homes:
            self._pinned = dict(self._loop_homes)
            self._pinned_order = list(self._loop_homes.keys())
        else:
            self._pinned.clear()
            self._pinned_order.clear()

    def _pin_var(self, key: int, reg: int) -> int:
        """Bind blackboard `key` to `reg` (safe aliasing: regs are never mutated in place)."""
        if key in self._pinned:
            self._pinned[key] = reg
            self._in_use_temps.discard(reg)
            return reg
        if len(self._pinned) >= MAX_PINNED_VARS:
            for idx, evict_key in enumerate(self._pinned_order):
                if evict_key not in self._loop_homes:
                    self._pinned_order.pop(idx)
                    self._pinned.pop(evict_key, None)
                    break
        self._pinned[key] = reg
        self._pinned_order.append(key)
        self._in_use_temps.discard(reg)
        return reg

    def _snapshot_cache(self) -> tuple[dict[int, int], list[int]]:
        return dict(self._pinned), list(self._pinned_order)

    def _restore_cache(self, snap: tuple[dict[int, int], list[int]]) -> None:
        self._pinned = dict(snap[0])
        self._pinned_order = list(snap[1])

    # -- Emission helpers --

    def _emit(self, name: str, **kwargs: int) -> int:
        pc = len(self.ops)
        fields = tuple(kwargs.items())
        self.ops.append(Op(name=name, fields=fields))
        return pc

    def _emit_fallback(self, reason: int, detail: str) -> None:
        self._in_use_temps.clear()
        pc = self._emit('FallbackNative', reason=reason)
        self.fallback_actions += 1
        self.fallback_reasons.append((pc, detail))
        self._clear_cache(keep_loop_homes=True)

    def _emit_load_const(self, val: Val, dst: int | None = None) -> int:
        imm = self._intern_const(val)
        reg = self._alloc_temp() if dst is None else dst
        self._emit('LoadConst', dst=reg, imm=imm)
        return reg

    def _is_temp(self, reg: int) -> bool:
        return reg in self._in_use_temps

    # -- Expression lowering --

    def _lower_expr(self, node: Any, target_dst: int | None = None) -> int:
        """Lower an expression AST node into a register (optionally targeting `target_dst`)."""
        if isinstance(node, _ExprLit):
            return self._emit_load_const(node.val, dst=target_dst)

        if isinstance(node, _ExprStr):
            return self._emit_load_const(Val('Int', fnv1a_32(node.text)), dst=target_dst)

        if isinstance(node, _ExprVar):
            self._register_bb(node.name, node.key)
            if node.key in self._pinned:
                return self._pinned[node.key]
            reg = self._alloc_temp() if target_dst is None else target_dst
            self._emit('LoadBlackboard', dst=reg, key=node.key)
            if target_dst is None:
                return self._pin_var(node.key, reg)
            return reg

        if isinstance(node, _ExprDistance):
            target_reg = self._lower_expr(node.target)
            if target_dst is not None:
                dst = target_dst
            else:
                dst = target_reg if self._is_temp(target_reg) else self._alloc_temp()
            self._emit('QueryDistance', dst=dst, other_reg=target_reg)
            if dst != target_reg:
                self._free_temp(target_reg)
            return dst

        if isinstance(node, _ExprRandom):
            self._rng_counter += 1
            salt = (
                node.salt
                if node.salt is not None
                else fnv1a_32(f'{self.script_name}:rng:{self._rng_counter}')
            )
            dst = self._alloc_temp() if target_dst is None else target_dst
            self._emit('DrawRng', dst=dst, salt=salt)
            return dst

        if isinstance(node, _ExprUnary):
            if node.op == '+':
                return self._lower_expr(node.operand, target_dst=target_dst)
            if node.op == 'not':
                operand_reg = self._lower_expr(node.operand)
                dst = self._alloc_temp() if target_dst is None else target_dst
                true_imm = self._intern_const(Val('Bool', True))
                false_imm = self._intern_const(Val('Bool', False))
                self._emit('LoadConst', dst=dst, imm=true_imm)
                jfalse_pc = self._emit('JumpIfFalse', cond=operand_reg, target=0)
                self._emit('LoadConst', dst=dst, imm=false_imm)
                self.ops[jfalse_pc] = Op('JumpIfFalse', (('cond', operand_reg), ('target', len(self.ops))))
                if dst != operand_reg:
                    self._free_temp(operand_reg)
                return dst
            if node.op == '-':
                zero_reg = self._emit_load_const(Val('Int', 0))
                rhs_reg = self._lower_expr(node.operand)
                dst = zero_reg if target_dst is None else target_dst
                self._emit('Sub', dst=dst, lhs=zero_reg, rhs=rhs_reg)
                if dst != zero_reg:
                    self._free_temp(zero_reg)
                if dst != rhs_reg:
                    self._free_temp(rhs_reg)
                return dst
            raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'unsupported unary op {node.op!r}')

        if isinstance(node, _ExprBin):
            if node.op == 'and':
                dst = self._alloc_temp() if target_dst is None else target_dst
                false_imm = self._intern_const(Val('Bool', False))
                true_imm = self._intern_const(Val('Bool', True))
                lhs_reg = self._lower_expr(node.lhs)
                self._emit('LoadConst', dst=dst, imm=false_imm)
                j1 = self._emit('JumpIfFalse', cond=lhs_reg, target=0)
                if lhs_reg != dst:
                    self._free_temp(lhs_reg)
                rhs_reg = self._lower_expr(node.rhs)
                j2 = self._emit('JumpIfFalse', cond=rhs_reg, target=0)
                if rhs_reg != dst:
                    self._free_temp(rhs_reg)
                self._emit('LoadConst', dst=dst, imm=true_imm)
                end_pc = len(self.ops)
                self.ops[j1] = Op('JumpIfFalse', (('cond', lhs_reg), ('target', end_pc)))
                self.ops[j2] = Op('JumpIfFalse', (('cond', rhs_reg), ('target', end_pc)))
                return dst
            if node.op == 'or':
                dst = self._alloc_temp() if target_dst is None else target_dst
                true_imm = self._intern_const(Val('Bool', True))
                false_imm = self._intern_const(Val('Bool', False))
                lhs_reg = self._lower_expr(node.lhs)
                self._emit('LoadConst', dst=dst, imm=true_imm)
                j_try_rhs = self._emit('JumpIfFalse', cond=lhs_reg, target=0)
                if lhs_reg != dst:
                    self._free_temp(lhs_reg)
                j_done_true = self._emit('Jump', target=0)
                rhs_start = len(self.ops)
                self.ops[j_try_rhs] = Op('JumpIfFalse', (('cond', lhs_reg), ('target', rhs_start)))
                rhs_reg = self._lower_expr(node.rhs)
                j_set_false = self._emit('JumpIfFalse', cond=rhs_reg, target=0)
                if rhs_reg != dst:
                    self._free_temp(rhs_reg)
                j_done_rhs_true = self._emit('Jump', target=0)
                false_pc = len(self.ops)
                self.ops[j_set_false] = Op('JumpIfFalse', (('cond', rhs_reg), ('target', false_pc)))
                self._emit('LoadConst', dst=dst, imm=false_imm)
                end_pc = len(self.ops)
                self.ops[j_done_true] = Op('Jump', (('target', end_pc),))
                self.ops[j_done_rhs_true] = Op('Jump', (('target', end_pc),))
                return dst

            lhs_reg = self._lower_expr(node.lhs)
            rhs_reg = self._lower_expr(node.rhs)
            if target_dst is not None:
                dst = target_dst
            elif self._is_temp(lhs_reg):
                dst = lhs_reg
            elif self._is_temp(rhs_reg):
                dst = rhs_reg
            else:
                dst = self._alloc_temp()
            if node.op == '+':
                self._emit('Add', dst=dst, lhs=lhs_reg, rhs=rhs_reg)
            elif node.op == '-':
                self._emit('Sub', dst=dst, lhs=lhs_reg, rhs=rhs_reg)
            elif node.op == '*':
                self._emit('Mul', dst=dst, lhs=lhs_reg, rhs=rhs_reg)
            elif node.op == '<':
                self._emit('CmpLt', dst=dst, lhs=lhs_reg, rhs=rhs_reg)
            elif node.op == '>':
                self._emit('CmpLt', dst=dst, lhs=rhs_reg, rhs=lhs_reg)
            elif node.op == '<=':
                self._emit('CmpLt', dst=dst, lhs=rhs_reg, rhs=lhs_reg)
                false_reg = self._emit_load_const(Val('Bool', False))
                self._emit('CmpEq', dst=dst, lhs=dst, rhs=false_reg)
                self._free_temp(false_reg)
            elif node.op == '>=':
                self._emit('CmpLt', dst=dst, lhs=lhs_reg, rhs=rhs_reg)
                false_reg = self._emit_load_const(Val('Bool', False))
                self._emit('CmpEq', dst=dst, lhs=dst, rhs=false_reg)
                self._free_temp(false_reg)
            elif node.op == '==':
                self._emit('CmpEq', dst=dst, lhs=lhs_reg, rhs=rhs_reg)
            elif node.op == '!=':
                self._emit('CmpEq', dst=dst, lhs=lhs_reg, rhs=rhs_reg)
                false_reg = self._emit_load_const(Val('Bool', False))
                self._emit('CmpEq', dst=dst, lhs=dst, rhs=false_reg)
                self._free_temp(false_reg)
            else:
                raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'unsupported binary op {node.op!r}')
            if dst != lhs_reg:
                self._free_temp(lhs_reg)
            if dst != rhs_reg:
                self._free_temp(rhs_reg)
            return dst

        raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'unsupported AST node {type(node).__name__}')

    # -- Transactional rollback on partial expression failure --

    def _checkpoint(self) -> tuple[int, int, dict[str, int], int, tuple[dict[int, int], list[int]]]:
        return (
            len(self.ops),
            len(self.consts),
            dict(self.blackboard_keys),
            self._rng_counter,
            self._snapshot_cache(),
        )

    def _rollback(self, cp: tuple[int, int, dict[str, int], int, tuple[dict[int, int], list[int]]]) -> None:
        op_len, const_len, bb_keys, rng_ctr, cache_snap = cp
        del self.ops[op_len:]
        if len(self.consts) > const_len:
            for c in self.consts[const_len:]:
                self._const_index.pop(c.dedup_key(), None)
            del self.consts[const_len:]
        self.blackboard_keys = bb_keys
        self._rng_counter = rng_ctr
        self._restore_cache(cache_snap)
        self._in_use_temps.clear()

    # -- Statement / XML action lowering --

    def lower_block(self, elements: list[ET.Element]) -> None:
        """Lower a sequence of sibling XML action elements."""
        i = 0
        n = len(elements)
        while i < n:
            elem = elements[i]
            tag = _local_tag(elem)
            if not tag:
                i += 1
                continue
            if tag == 'do_if':
                chain: list[ET.Element] = [elem]
                j = i + 1
                while j < n:
                    next_tag = _local_tag(elements[j])
                    if next_tag in ('do_elseif', 'do_else'):
                        chain.append(elements[j])
                        j += 1
                        if next_tag == 'do_else':
                            break
                    else:
                        break
                self._lower_if_chain(chain)
                i = j
                continue
            if tag in ('do_elseif', 'do_else'):
                self._emit_fallback(REASON_MALFORMED_ACTION, f'orphan <{tag}> without preceding <do_if>')
                i += 1
                continue
            self._lower_single_action(elem, tag)
            i += 1

    def _lower_single_action(self, elem: ET.Element, tag: str) -> None:
        cp = self._checkpoint()
        try:
            if tag == 'set_value':
                self._lower_set_value(elem)
            elif tag == 'remove_value':
                self._lower_remove_value(elem)
            elif tag == 'do_while':
                self._lower_do_while(elem)
            elif tag == 'label':
                self._lower_label(elem)
            elif tag == 'resume':
                self._lower_resume(elem)
            elif tag == 'wait':
                self._lower_wait(elem)
            elif tag == 'create_order':
                self._lower_create_order(elem)
            elif tag == 'move_to':
                self._lower_move_to(elem)
            elif tag == 'find_ship':
                self._lower_find_ship(elem)
            elif tag == 'find_trade_offer':
                self._lower_find_trade_offer(elem)
            elif tag == 'signal_objects':
                self._lower_signal_objects(elem)
            elif tag in ('return', 'yield'):
                self._lower_return(elem, tag)
            else:
                self._emit_fallback(fallback_reason_for_tag(tag), f'unsupported tag <{tag}>')
        except _LoweringLimitError as err:
            self._rollback(cp)
            self._emit_fallback(err.reason, f'<{tag}>: {err.detail}')
        finally:
            self._in_use_temps.clear()

    def _collect_written_vars(self, elem: ET.Element) -> list[tuple[str, int]]:
        """Collect distinct `(var_name, key)` pairs written by `<set_value>` inside `elem` in document order."""
        found: list[tuple[str, int]] = []
        seen: set[int] = set()
        for node in elem.iter():
            if _local_tag(node) == 'set_value':
                raw_name = node.attrib.get('name', '').strip()
                try:
                    var_name, key = blackboard_key_id(raw_name)
                except ValueError:
                    continue
                if key not in seen:
                    seen.add(key)
                    found.append((var_name, key))
        return found

    def _lower_set_value(self, elem: ET.Element) -> None:
        allowed = {'name', 'exact', 'operation'}
        extra = set(elem.attrib) - allowed
        if extra:
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'unsupported attributes {sorted(extra)}')
        raw_name = elem.attrib.get('name', '').strip()
        try:
            var_name, key = blackboard_key_id(raw_name)
        except ValueError as exc:
            raise _LoweringLimitError(REASON_MALFORMED_ACTION, str(exc)) from exc
        self._register_bb(var_name, key)

        operation = elem.attrib.get('operation', '').strip().lower()
        exact = elem.attrib.get('exact')
        home_dst = self._loop_homes.get(key)

        if operation:
            if operation not in ('add', 'subtract'):
                raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'unsupported operation {operation!r}')
            lhs_reg = self._lower_expr(_ExprVar(var_name, key))
            rhs_ast = _parse_expr(exact) if exact is not None else _ExprLit(Val('Int', 1))
            rhs_reg = self._lower_expr(rhs_ast)
            dst = home_dst if home_dst is not None else self._alloc_temp()
            self._emit('Add' if operation == 'add' else 'Sub', dst=dst, lhs=lhs_reg, rhs=rhs_reg)
            if dst != lhs_reg:
                self._free_temp(lhs_reg)
            if dst != rhs_reg:
                self._free_temp(rhs_reg)
            src_reg = dst
        elif exact is not None:
            ast = _parse_expr(exact)
            src_reg = self._lower_expr(ast, target_dst=home_dst)
            if home_dst is not None and src_reg != home_dst:
                # Copy-from-var into a loop-home register: emit `src_reg + 0` is numeric-only,
                # so reload directly from blackboard if not numeric, or re-pin conservatively.
                zero_reg = self._emit_load_const(Val('Int', 0))
                self._emit('Add', dst=home_dst, lhs=src_reg, rhs=zero_reg)
                self._free_temp(zero_reg)
                src_reg = home_dst
        else:
            src_reg = self._emit_load_const(Val('Bool', True), dst=home_dst)

        self._emit('StoreBlackboard', key=key, src=src_reg)
        self._pin_var(key, src_reg)
        self.supported_actions += 1

    def _lower_remove_value(self, elem: ET.Element) -> None:
        extra = set(elem.attrib) - {'name'}
        if extra or 'name' not in elem.attrib:
            raise _LoweringLimitError(
                REASON_UNSUPPORTED_ATTR if extra else REASON_MALFORMED_ACTION,
                f'<remove_value> invalid attributes {sorted(elem.attrib)}',
            )
        raw_name = elem.attrib['name'].strip()
        try:
            var_name, key = blackboard_key_id(raw_name)
        except ValueError as exc:
            raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, str(exc)) from exc
        self._register_bb(var_name, key)
        home_dst = self._loop_homes.get(key)
        null_reg = self._emit_load_const(Val('Null', None), dst=home_dst)
        self._emit('StoreBlackboard', key=key, src=null_reg)
        self._pin_var(key, null_reg)
        self.supported_actions += 1

    def _lower_if_chain(self, chain: list[ET.Element]) -> None:
        pre_snap = self._snapshot_cache()
        written_in_chain = {key for b in chain for _, key in self._collect_written_vars(b)}
        surviving = {k: r for k, r in pre_snap[0].items() if k not in written_in_chain}
        end_jumps: list[int] = []

        for idx, branch in enumerate(chain):
            btag = _local_tag(branch)
            is_last = idx == len(chain) - 1
            self._restore_cache(pre_snap)

            if btag in ('do_if', 'do_elseif'):
                extra = set(branch.attrib) - {'value'}
                if extra or 'value' not in branch.attrib:
                    self._emit_fallback(
                        REASON_UNSUPPORTED_ATTR if extra else REASON_MALFORMED_ACTION,
                        f'<{btag}> invalid attributes {sorted(branch.attrib)}',
                    )
                    return
                cp = self._checkpoint()
                try:
                    cond_reg = self._lower_expr(_parse_expr(branch.attrib['value']))
                    jfalse_pc = self._emit('JumpIfFalse', cond=cond_reg, target=0)
                    self._free_temp(cond_reg)
                except _LoweringLimitError as err:
                    self._rollback(cp)
                    self._emit_fallback(err.reason, f'<{btag}>: {err.detail}')
                    return
                self.supported_actions += 1
                self.lower_block(list(branch))
                surviving = {k: r for k, r in surviving.items() if self._pinned.get(k) == r}
                if not is_last:
                    if not self.ops or self.ops[-1].name not in ('Jump', 'FallbackNative'):
                        end_jumps.append(self._emit('Jump', target=0))
                self.ops[jfalse_pc] = Op('JumpIfFalse', (('cond', cond_reg), ('target', len(self.ops))))
            else:
                if branch.attrib:
                    self._emit_fallback(REASON_UNSUPPORTED_ATTR, f'<do_else> unexpected attributes {sorted(branch.attrib)}')
                    return
                self.supported_actions += 1
                self.lower_block(list(branch))
                surviving = {k: r for k, r in surviving.items() if self._pinned.get(k) == r}

        end_pc = len(self.ops)
        for jpc in end_jumps:
            self.ops[jpc] = Op('Jump', (('target', end_pc),))

        # Preserve loop homes and pre-branch pinned vars that no branch mutated or evicted.
        self._clear_cache(keep_loop_homes=True)
        for key in pre_snap[1]:
            if key in surviving and key not in self._pinned:
                self._pinned[key] = surviving[key]
                self._pinned_order.append(key)

    def _lower_do_while(self, elem: ET.Element) -> None:
        extra = set(elem.attrib) - {'value'}
        if extra or 'value' not in elem.attrib:
            raise _LoweringLimitError(
                REASON_UNSUPPORTED_ATTR if extra else REASON_MALFORMED_ACTION,
                f'<do_while> invalid attributes {sorted(elem.attrib)}',
            )
        prev_loop_homes = dict(self._loop_homes)
        written = self._collect_written_vars(elem)
        for var_name, key in written:
            self._register_bb(var_name, key)
            if key in self._loop_homes:
                continue
            if len(self._loop_homes) >= MAX_PINNED_VARS:
                break
            # Give each mutated loop variable a unique dedicated register before the loop header.
            existing = self._pinned.get(key)
            if existing is not None and sum(1 for r in self._pinned.values() if r == existing) == 1:
                home_reg = existing
            else:
                home_reg = self._alloc_temp()
                self._emit('LoadBlackboard', dst=home_reg, key=key)
                self._in_use_temps.discard(home_reg)
            self._loop_homes[key] = home_reg

        self._clear_cache(keep_loop_homes=True)
        loop_start = len(self.ops)
        cond_reg = self._lower_expr(_parse_expr(elem.attrib['value']))
        jfalse_pc = self._emit('JumpIfFalse', cond=cond_reg, target=0)
        self._free_temp(cond_reg)
        self.supported_actions += 1

        self.lower_block(list(elem))
        self._emit('Jump', target=loop_start)
        self.ops[jfalse_pc] = Op('JumpIfFalse', (('cond', cond_reg), ('target', len(self.ops))))
        self._loop_homes = prev_loop_homes
        self._clear_cache(keep_loop_homes=True)

    def _lower_label(self, elem: ET.Element) -> None:
        name = elem.attrib.get('name', '').strip()
        if not name:
            raise _LoweringLimitError(REASON_MALFORMED_ACTION, '<label> missing name')
        self._clear_cache(keep_loop_homes=True)
        target_pc = len(self.ops)
        self.labels[name] = target_pc
        self.supported_actions += 1

    def _lower_resume(self, elem: ET.Element) -> None:
        name = elem.attrib.get('label', '').strip()
        if not name:
            raise _LoweringLimitError(REASON_MALFORMED_ACTION, '<resume> missing label')
        target = self.labels.get(name, 0)
        jpc = self._emit('Jump', target=target)
        if name not in self.labels:
            self._pending_resumes.append((jpc, name))
        self._clear_cache(keep_loop_homes=True)
        self.supported_actions += 1

    def _lower_wait(self, elem: ET.Element) -> None:
        if any(_local_tag(c) for c in elem):
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, '<wait> with nested <interrupt> requires native VM')
        allowed = {'exact', 'min', 'max'}
        extra = set(elem.attrib) - allowed
        if extra:
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'<wait> unsupported attributes {sorted(extra)}')
        exact = elem.attrib.get('exact')
        min_attr = elem.attrib.get('min')
        if exact is not None:
            ticks_reg = self._lower_expr(_parse_expr(exact))
        elif min_attr is not None:
            ticks_reg = self._lower_expr(_parse_expr(min_attr))
        else:
            ticks_reg = self._emit_load_const(Val('Int', 1))
        self._emit('WaitTicks', ticks_reg=ticks_reg)
        self._free_temp(ticks_reg)
        self._clear_cache(keep_loop_homes=True)
        self.supported_actions += 1

    def _lower_move_to(self, elem: ET.Element) -> None:
        if any(_local_tag(c) for c in elem):
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, '<move_to> with child elements requires native VM')
        allowed = {'object', 'destination'}
        extra = set(elem.attrib) - allowed
        if extra:
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'<move_to> unsupported attributes {sorted(extra)}')
        obj = elem.attrib.get('object', '').strip()
        if obj not in SELF_OBJECT_ALIASES:
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'<move_to> non-self object {obj!r}')
        dest_expr = elem.attrib.get('destination', '').strip()
        if not dest_expr:
            raise _LoweringLimitError(REASON_MALFORMED_ACTION, '<move_to> missing destination')
        order_reg = self._emit_load_const(Val('OrderTag', fnv1a_32('MoveTo')))
        target_reg = self._lower_expr(_parse_expr(dest_expr))
        self._emit('SetOrder', order_reg=order_reg, target_reg=target_reg)
        self._free_temp(order_reg)
        self._free_temp(target_reg)
        self.supported_actions += 1

    def _lower_find_ship(self, elem: ET.Element) -> None:
        if any(_local_tag(c) for c in elem):
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, '<find_ship> with child filters requires native VM')
        allowed = {'name', 'space', 'maxdistance', 'mask'}
        extra = set(elem.attrib) - allowed
        if extra:
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'<find_ship> unsupported attributes {sorted(extra)}')
        space = elem.attrib.get('space', '').strip()
        if space not in SELF_SPACE_ALIASES:
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'<find_ship> unsupported space {space!r}')
        raw_name = elem.attrib.get('name', '').strip()
        try:
            var_name, key = blackboard_key_id(raw_name)
        except ValueError as exc:
            raise _LoweringLimitError(REASON_MALFORMED_ACTION, str(exc)) from exc
        self._register_bb(var_name, key)
        max_dist_expr = elem.attrib.get('maxdistance', '40km')
        range_reg = self._lower_expr(_parse_expr(max_dist_expr))
        raw_mask = elem.attrib.get('mask', '0').strip()
        if re.match(r'^(?:0[xX][0-9a-fA-F]+|\d+)$', raw_mask):
            mask = int(raw_mask, 0)
            if not (0 <= mask <= 0xFFFFFFFF):
                raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'<find_ship> mask out of u32 range: {raw_mask}')
        else:
            raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'<find_ship> non-literal mask {raw_mask!r}')
        home_dst = self._loop_homes.get(key)
        dst = home_dst if home_dst is not None else self._alloc_temp()
        self._emit('FindShip', dst=dst, range_reg=range_reg, mask=mask)
        if dst != range_reg:
            self._free_temp(range_reg)
        self._emit('StoreBlackboard', key=key, src=dst)
        self._pin_var(key, dst)
        self.supported_actions += 1

    def _lower_find_trade_offer(self, elem: ET.Element) -> None:
        if any(_local_tag(c) for c in elem):
            raise _LoweringLimitError(
                REASON_UNSUPPORTED_ATTR, '<find_trade_offer> with child filters requires native VM'
            )
        allowed = {'name', 'space', 'ware', 'buyer', 'seller', 'minamount'}
        extra = set(elem.attrib) - allowed
        if extra:
            raise _LoweringLimitError(
                REASON_UNSUPPORTED_ATTR, f'<find_trade_offer> unsupported attributes {sorted(extra)}'
            )
        space = elem.attrib.get('space', '').strip()
        if space not in SELF_SPACE_ALIASES:
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'<find_trade_offer> unsupported space {space!r}')
        raw_name = elem.attrib.get('name', '').strip()
        try:
            var_name, key = blackboard_key_id(raw_name)
        except ValueError as exc:
            raise _LoweringLimitError(REASON_MALFORMED_ACTION, str(exc)) from exc
        self._register_bb(var_name, key)
        raw_ware = elem.attrib.get('ware', '').strip()
        if not raw_ware:
            raise _LoweringLimitError(REASON_MALFORMED_ACTION, '<find_trade_offer> missing ware')
        if re.match(r'^(?:0[xX][0-9a-fA-F]+|\d+)$', raw_ware):
            ware_id = int(raw_ware, 0)
            if not (0 <= ware_id <= 0xFFFF):
                raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'ware_id out of u16 range: {raw_ware}')
        elif (raw_ware.startswith("'") and raw_ware.endswith("'")) or (
            raw_ware.startswith('"') and raw_ware.endswith('"')
        ):
            ware_id = fnv1a_32(raw_ware[1:-1]) & 0xFFFF
        elif re.match(r'^[A-Za-z_][A-Za-z0-9_.-]*$', raw_ware):
            ware_id = fnv1a_32(raw_ware) & 0xFFFF
        else:
            raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'dynamic ware not supported: {raw_ware!r}')
        buyer_flag = elem.attrib.get('buyer', '').strip().lower()
        seller_flag = elem.attrib.get('seller', '').strip().lower()
        if buyer_flag in ('true', '1') and seller_flag in ('true', '1'):
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, '<find_trade_offer> cannot set both buyer and seller')
        is_buy = 1 if buyer_flag in ('true', '1') else 0
        min_amt_expr = elem.attrib.get('minamount', '1')
        min_amt_reg = self._lower_expr(_parse_expr(min_amt_expr))
        home_dst = self._loop_homes.get(key)
        dst = home_dst if home_dst is not None else self._alloc_temp()
        self._emit('FindTradeOffer', dst=dst, ware_id=ware_id, is_buy=is_buy, min_amount_reg=min_amt_reg)
        if dst != min_amt_reg:
            self._free_temp(min_amt_reg)
        self._emit('StoreBlackboard', key=key, src=dst)
        self._pin_var(key, dst)
        self.supported_actions += 1

    def _lower_return(self, elem: ET.Element, tag: str) -> None:
        allowed = {'value'} if tag == 'return' else set()
        extra = set(elem.attrib) - allowed
        if extra:
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'<{tag}> unsupported attributes {sorted(extra)}')
        val_expr = elem.attrib.get('value')
        if val_expr is not None:
            ret_name, ret_key = blackboard_key_id('__return')
            self._register_bb(ret_name, ret_key)
            val_reg = self._lower_expr(_parse_expr(val_expr))
            self._emit('StoreBlackboard', key=ret_key, src=val_reg)
            self._free_temp(val_reg)
        self._emit('Yield')
        self.supported_actions += 1

    def _lower_create_order(self, elem: ET.Element) -> None:
        obj = elem.attrib.get('object', '').strip()
        if obj not in SELF_OBJECT_ALIASES:
            raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'<create_order> non-self object {obj!r}')
        raw_id = elem.attrib.get('id', '').strip()
        if not raw_id:
            raise _LoweringLimitError(REASON_MALFORMED_ACTION, '<create_order> missing id')

        target_expr = elem.attrib.get('target')
        for child in elem:
            ctag = _local_tag(child)
            if ctag == 'param':
                pname = child.attrib.get('name', '').strip()
                pval = child.attrib.get('value')
                if pname in ('target', 'destination') and pval is not None and target_expr is None:
                    target_expr = pval
            elif ctag:
                raise _LoweringLimitError(REASON_UNSUPPORTED_ATTR, f'<create_order> unsupported child <{ctag}>')

        order_reg = self._lower_order_id(raw_id)
        if target_expr is not None:
            target_reg = self._lower_expr(_parse_expr(target_expr))
        else:
            target_reg = self._emit_load_const(Val('Null', None))

        self._emit('SetOrder', order_reg=order_reg, target_reg=target_reg)
        self._free_temp(order_reg)
        self._free_temp(target_reg)
        self.supported_actions += 1

    def _lower_order_id(self, raw_id: str) -> int:
        if (raw_id.startswith("'") and raw_id.endswith("'")) or (raw_id.startswith('"') and raw_id.endswith('"')):
            return self._emit_load_const(Val('OrderTag', fnv1a_32(raw_id[1:-1])))
        if re.match(r'^(?:0[xX][0-9a-fA-F]+|\d+)$', raw_id):
            val = int(raw_id, 0)
            if 0 <= val <= 0xFFFFFFFF:
                return self._emit_load_const(Val('OrderTag', val))
            raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'order id out of u32 range: {raw_id}')
        if raw_id.startswith('$'):
            return self._lower_expr(_parse_expr(raw_id))
        if re.match(r'^[A-Za-z_][A-Za-z0-9_.-]*$', raw_id):
            return self._emit_load_const(Val('OrderTag', fnv1a_32(raw_id)))
        return self._lower_expr(_parse_expr(raw_id))

    def _lower_signal_objects(self, elem: ET.Element) -> None:
        target_expr = elem.attrib.get('object') or elem.attrib.get('objects')
        raw_param = elem.attrib.get('param', '').strip()
        if not target_expr or not raw_param:
            raise _LoweringLimitError(REASON_MALFORMED_ACTION, '<signal_objects> requires object and param')

        signal_id = self._resolve_static_u32_id(raw_param)
        target_reg = self._lower_expr(_parse_expr(target_expr))
        param2 = elem.attrib.get('param2')
        if param2 is not None:
            payload_reg = self._lower_expr(_parse_expr(param2))
        else:
            payload_reg = self._emit_load_const(Val('Null', None))

        self._emit('SignalObject', target_reg=target_reg, signal_id=signal_id, payload_reg=payload_reg)
        self._free_temp(target_reg)
        self._free_temp(payload_reg)
        self.supported_actions += 1

    def _resolve_static_u32_id(self, raw: str) -> int:
        if (raw.startswith("'") and raw.endswith("'")) or (raw.startswith('"') and raw.endswith('"')):
            return fnv1a_32(raw[1:-1])
        if re.match(r'^(?:0[xX][0-9a-fA-F]+|\d+)$', raw):
            val = int(raw, 0)
            if 0 <= val <= 0xFFFFFFFF:
                return val
            raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'signal_id out of u32 range: {raw}')
        if re.match(r'^[A-Za-z_][A-Za-z0-9_.-]*$', raw):
            return fnv1a_32(raw)
        raise _LoweringLimitError(REASON_UNSUPPORTED_EXPR, f'dynamic signal_id not supported: {raw!r}')

    def finalize(self) -> LoweredScript:
        """Resolve forward `<resume>` targets (fail-closed if undefined) and build verified IR."""
        for jpc, label_name in self._pending_resumes:
            if label_name in self.labels:
                self.ops[jpc] = Op('Jump', (('target', self.labels[label_name]),))
            else:
                self.ops[jpc] = Op('FallbackNative', (('reason', REASON_UNDEFINED_LABEL),))
                self.supported_actions = max(0, self.supported_actions - 1)
                self.fallback_actions += 1
                self.fallback_reasons.append((jpc, f'<resume>: undefined label {label_name!r}'))

        sorted_bb = dict(sorted(self.blackboard_keys.items()))
        sorted_labels = dict(sorted(self.labels.items()))
        script = LoweredScript(
            script_name=self.script_name,
            rust_ident=self.rust_ident,
            ops=tuple(self.ops),
            consts=tuple(self.consts),
            blackboard_keys=sorted_bb,
            labels=sorted_labels,
            supported_actions=self.supported_actions,
            fallback_actions=self.fallback_actions,
            bytecode_ops=len(self.ops),
            fallback_reasons=tuple(sorted(self.fallback_reasons)),
        )
        errors = verify_ir(script)
        if errors:
            raise ValueError('IR verification failed: ' + '; '.join(errors))
        return script


# ---------------------------------------------------------------------------
# Pure-Python IR Verifier
# ---------------------------------------------------------------------------


def verify_ir(script: LoweredScript) -> list[str]:
    """Verify structural, register, constant-pool, and control-flow invariants of `LoweredScript`."""
    errors: list[str] = []
    if len(script.consts) > MAX_CONSTS:
        errors.append(f'constant pool length {len(script.consts)} exceeds MAX_CONSTS ({MAX_CONSTS})')
    if len(script.blackboard_keys) > BB_CAP:
        errors.append(f'blackboard key count {len(script.blackboard_keys)} exceeds BB_CAP ({BB_CAP})')
    if script.bytecode_ops != len(script.ops):
        errors.append(f'bytecode_ops ({script.bytecode_ops}) != len(ops) ({len(script.ops)})')
    if len(script.ops) > 0xFFFF:
        errors.append(f'instruction count {len(script.ops)} exceeds u16 PC space')

    known_bb_ids = set(script.blackboard_keys.values())
    for pc, op in enumerate(script.ops):
        schema = OP_SCHEMAS.get(op.name)
        if schema is None:
            errors.append(f'pc {pc}: unknown op {op.name!r}')
            continue
        actual_names = tuple(k for k, _ in op.fields)
        expected_names = tuple(k for k, _ in schema)
        if actual_names != expected_names:
            errors.append(f'pc {pc}: {op.name} fields {actual_names} != expected {expected_names}')
            continue
        for (fname, fval), (_, ftype) in zip(op.fields, schema):
            if ftype == 'reg' and not (0 <= fval < REG_COUNT):
                errors.append(f'pc {pc}: {op.name}.{fname}={fval} out of range 0..{REG_COUNT}')
            elif ftype == 'const' and not (0 <= fval < len(script.consts)):
                errors.append(f'pc {pc}: {op.name}.{fname}={fval} out of range 0..{len(script.consts)}')
            elif ftype == 'pc' and not (0 <= fval <= len(script.ops)):
                errors.append(f'pc {pc}: {op.name}.{fname}={fval} out of range 0..={len(script.ops)}')
            elif ftype == 'u8' and not (0 <= fval <= 0xFF):
                errors.append(f'pc {pc}: {op.name}.{fname}={fval} out of u8 range')
            elif ftype == 'u16' and not (0 <= fval <= 0xFFFF):
                errors.append(f'pc {pc}: {op.name}.{fname}={fval} out of u16 range')
            elif ftype == 'u32' and not (0 <= fval <= 0xFFFFFFFF):
                errors.append(f'pc {pc}: {op.name}.{fname}={fval} out of u32 range')
            if fname == 'key' and fval not in known_bb_ids:
                errors.append(f'pc {pc}: {op.name}.key=0x{fval:08x} missing from blackboard_keys')
    return errors


# ---------------------------------------------------------------------------
# Entry point: XML -> LoweredScript
# ---------------------------------------------------------------------------


def _extract_action_elements(root: ET.Element) -> tuple[str, list[ET.Element]]:
    """Extract script name and ordered action elements from `<aiscript>` or `<actions>`."""
    rtag = _local_tag(root)
    if rtag == 'actions':
        return root.attrib.get('name', 'anonymous'), list(root)
    if rtag != 'aiscript':
        raise ValueError(f'expected <aiscript> or <actions> root element, got <{rtag}>')

    name = root.attrib.get('name', 'anonymous').strip() or 'anonymous'
    actions: list[ET.Element] = []
    seen_attention = False
    for child in root:
        ctag = _local_tag(child)
        if ctag in ('params', 'order', 'patch', ''):
            continue
        if ctag == 'init':
            actions.extend(list(child))
        elif ctag == 'actions':
            actions.extend(list(child))
        elif ctag == 'attention' and not seen_attention:
            seen_attention = True
            for sub in child:
                if _local_tag(sub) == 'actions':
                    actions.extend(list(sub))
        elif ctag == 'interrupts':
            # Non-empty interrupt handlers fall back cleanly at the entry of the script.
            if list(child):
                actions.append(child)
    return name, actions


def lower_xml_to_ir(xml_text: str) -> LoweredScript:
    """Parse X4 XML AI script text, lower to verified `script_vm` IR, and return coverage metrics."""
    try:
        root = ET.fromstring(xml_text)
    except ET.ParseError as exc:
        raise ValueError(f'invalid XML script: {exc}') from exc

    script_name, action_elems = _extract_action_elements(root)
    lowerer = _ScriptLowerer(script_name)
    lowerer.lower_block(action_elems)
    return lowerer.finalize()


# ---------------------------------------------------------------------------
# Code Generation: Target A (Rust Bytecode) & Target B (Zero-Dispatch Rust AOT)
# ---------------------------------------------------------------------------


def _bb_const_table(script: LoweredScript) -> tuple[list[tuple[str, str, int]], dict[int, str]]:
    """Build deterministic `(const_ident, var_name, key_id)` entries and reverse ID lookup."""
    entries: list[tuple[str, str, int]] = []
    used_names: set[str] = set()
    by_id: dict[int, str] = {}
    for var_name, key_id in sorted(script.blackboard_keys.items()):
        base = f'BB_{sanitize_rust_ident(var_name, "var").upper()}'
        ident = base
        suffix = 2
        while ident in used_names:
            ident = f'{base}_{suffix}'
            suffix += 1
        used_names.add(ident)
        entries.append((ident, var_name, key_id))
        by_id[key_id] = ident
    return entries, by_id


def emit_bytecode_rust(script: LoweredScript, crate_path: str = 'perf_engine::script_vm') -> str:
    """Target A: emit canonical `perf::script_vm::bytecode::Op` tables and `Program` builder."""
    upper = script.rust_ident.upper()
    ident = script.rust_ident
    bb_entries, bb_by_id = _bb_const_table(script)

    lines: list[str] = [
        f'//! Auto-generated `perf::script_vm` bytecode lowered from X4 XML `{script.script_name}`.',
        (
            f'//! Coverage: supported_actions={script.supported_actions}, '
            f'fallback_actions={script.fallback_actions}, '
            f'bytecode_ops={script.bytecode_ops}, '
            f'blackboard_keys={len(script.blackboard_keys)}.'
        ),
        '#![no_std]',
        '#![forbid(unsafe_code)]',
        '',
        f'use {crate_path}::bytecode::{{Op, Program, ProgramRef}};',
        f'use {crate_path}::value::Val;',
        '',
    ]

    for const_ident, var_name, key_id in bb_entries:
        guard = _rva_guard_comment([key_id])
        lines.append(f'/// Blackboard FNV-1a key for `${var_name}`.')
        lines.append(f'pub const {const_ident}: u32 = 0x{key_id:08x}u32;{guard}')
    if bb_entries:
        lines.append('')

    lines.append(f'/// Constant pool for `{script.script_name}`.')
    if script.consts:
        lines.append(f'pub const {upper}_CONSTS: [Val; {len(script.consts)}] = [')
        for val in script.consts:
            guard = _rva_guard_comment([int(val.value)] if val.kind == 'OrderTag' else [])
            lines.append(f'    {val.to_rust()},{guard}')
        lines.append('];')
    else:
        lines.append(f'pub const {upper}_CONSTS: [Val; 0] = [];')
    lines.append('')

    lines.append(f'/// Canonical bytecode instruction stream for `{script.script_name}`.')
    if script.ops:
        lines.append(f'pub const {upper}_OPS: [Op; {len(script.ops)}] = [')
        for pc, op in enumerate(script.ops):
            u32_vals = [v for k, v in op.fields if k in ('key', 'signal_id', 'salt', 'mask')]
            guard = _rva_guard_comment(u32_vals)
            lines.append(f'    {op.to_rust(bb_by_id)}, // {pc}{guard}')
        lines.append('];')
    else:
        lines.append(f'pub const {upper}_OPS: [Op; 0] = [];')
    lines.append('')

    lines.extend(
        [
            f'/// Borrow the static lowered `ProgramRef` for `{script.script_name}`.',
            f"pub const fn {ident}_program_ref() -> ProgramRef<'static> {{",
            f'    ProgramRef {{ ops: &{upper}_OPS, consts: &{upper}_CONSTS }}',
            '}',
            '',
            f'/// Build a fixed-capacity `Program` copy for `{script.script_name}`.',
            f'pub fn build_{ident}_program() -> Program<{len(script.ops)}> {{',
            f'    let mut prog = Program::<{len(script.ops)}>::new();',
            '    let mut i = 0usize;',
            f'    while i < {upper}_CONSTS.len() {{',
            f'        let _ = prog.push_const({upper}_CONSTS[i]);',
            '        i += 1;',
            '    }',
            '    let mut j = 0usize;',
            f'    while j < {upper}_OPS.len() {{',
            f'        let _ = prog.push_op({upper}_OPS[j]);',
            '        j += 1;',
            '    }',
            '    prog',
            '}',
            '',
        ]
    )
    return '\n'.join(lines)


def _compute_basic_blocks(ops: tuple[Op, ...]) -> list[tuple[int, int]]:
    """Partition bytecode instructions into maximal basic blocks `(start_pc, end_pc_inclusive)`."""
    n = len(ops)
    if n == 0:
        return []
    leaders: set[int] = {0}
    terminators = {'Jump', 'JumpIfFalse', 'WaitTicks', 'Yield', 'FallbackNative'}
    for pc, op in enumerate(ops):
        if op.name in ('Jump', 'JumpIfFalse'):
            target = op.field('target')
            if 0 <= target < n:
                leaders.add(target)
        if op.name in terminators and pc + 1 < n:
            leaders.add(pc + 1)
    ordered = sorted(leaders)
    blocks: list[tuple[int, int]] = []
    for idx, start in enumerate(ordered):
        end = (ordered[idx + 1] - 1) if idx + 1 < len(ordered) else (n - 1)
        blocks.append((start, end))
    return blocks


def _render_aot_op_body(
    pc: int,
    op: Op,
    consts: tuple[Val, ...],
    bb_by_id: dict[int, str],
    indent: str,
) -> list[str]:
    """Render one bytecode op as direct zero-dispatch Rust statements matching `vm::step_entity`."""
    name = op.name
    breaks_loop = name in ('WaitTicks', 'FallbackNative', 'Yield')
    out: list[str] = [
        f'{indent}if steps >= MAX_STEPS_PER_TICK {{',
        f'{indent}    stats.budget_yields += 1;',
        f'{indent}    break;',
        f'{indent}}}',
    ]
    if not breaks_loop:
        out.append(f'{indent}steps += 1;')
    out.append(f'{indent}stats.instructions += 1;')
    if name == 'LoadConst':
        dst = op.field('dst')
        cval = consts[op.field('imm')]
        val_rust = cval.to_rust()
        guard = _rva_guard_comment([int(cval.value)] if cval.kind == 'OrderTag' else [])
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}ctx.regs.set({dst}, {val_rust});{guard}')
    elif name == 'LoadBlackboard':
        dst = op.field('dst')
        key_expr = bb_by_id.get(op.field('key'), f'0x{op.field("key"):08x}u32')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}ctx.regs.set({dst}, ctx.blackboard.get({key_expr}));')
    elif name == 'StoreBlackboard':
        key_expr = bb_by_id.get(op.field('key'), f'0x{op.field("key"):08x}u32')
        src = op.field('src')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}let value = ctx.regs.get({src});')
        out.append(
            f'{indent}emit_effect(out, ctx.entity_rid, &mut local_seq, stats, '
            f'ScriptEffectKind::WriteBlackboard {{ key: {key_expr}, value }});'
        )
    elif name == 'Add':
        dst, lhs, rhs = op.field('dst'), op.field('lhs'), op.field('rhs')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}ctx.regs.set({dst}, ctx.regs.get({lhs}).eval_add(ctx.regs.get({rhs})));')
    elif name == 'Sub':
        dst, lhs, rhs = op.field('dst'), op.field('lhs'), op.field('rhs')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}ctx.regs.set({dst}, ctx.regs.get({lhs}).eval_sub(ctx.regs.get({rhs})));')
    elif name == 'Mul':
        dst, lhs, rhs = op.field('dst'), op.field('lhs'), op.field('rhs')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}ctx.regs.set({dst}, ctx.regs.get({lhs}).eval_mul(ctx.regs.get({rhs})));')
    elif name == 'CmpLt':
        dst, lhs, rhs = op.field('dst'), op.field('lhs'), op.field('rhs')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}ctx.regs.set({dst}, ctx.regs.get({lhs}).cmp_lt(ctx.regs.get({rhs})));')
    elif name == 'CmpEq':
        dst, lhs, rhs = op.field('dst'), op.field('lhs'), op.field('rhs')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}ctx.regs.set({dst}, ctx.regs.get({lhs}).cmp_eq(ctx.regs.get({rhs})));')
    elif name == 'Jump':
        target = op.field('target')
        out.append(f'{indent}pc = {target};')
        out.append(f'{indent}continue;')
    elif name == 'JumpIfFalse':
        cond = op.field('cond')
        target = op.field('target')
        out.append(f'{indent}if !ctx.regs.get({cond}).is_truthy() {{')
        out.append(f'{indent}    pc = {target};')
        out.append(f'{indent}    continue;')
        out.append(f'{indent}}}')
        out.append(f'{indent}pc = {pc + 1};')
    elif name == 'QueryDistance':
        dst = op.field('dst')
        other_reg = op.field('other_reg')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}let value = ctx')
        out.append(f'{indent}    .regs')
        out.append(f'{indent}    .get({other_reg})')
        out.append(f'{indent}    .as_entity()')
        out.append(f'{indent}    .and_then(|other| view.distance(ctx.entity_rid, other))')
        out.append(f'{indent}    .map_or(Val::Null, Val::Float);')
        out.append(f'{indent}ctx.regs.set({dst}, value);')
    elif name == 'FindShip':
        dst = op.field('dst')
        range_reg = op.field('range_reg')
        mask = op.field('mask')
        guard = _rva_guard_comment([mask])
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}let max_range = ctx.regs.get({range_reg}).as_f64().unwrap_or(0.0);')
        out.append(f'{indent}let value = view')
        out.append(f'{indent}    .find_nearest_ship(ctx.entity_rid, max_range, 0x{mask:08x}u32){guard}')
        out.append(f'{indent}    .map_or(Val::Null, Val::EntityRid);')
        out.append(f'{indent}ctx.regs.set({dst}, value);')
    elif name == 'FindTradeOffer':
        dst = op.field('dst')
        ware_id = op.field('ware_id')
        is_buy = op.field('is_buy')
        min_amt_reg = op.field('min_amount_reg')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}let min_amount = ctx.regs.get({min_amt_reg}).as_i64().unwrap_or(1).max(0) as u32;')
        out.append(f'{indent}let value = view')
        out.append(f'{indent}    .find_best_trade_offer(0x{ware_id:04x}u16, {is_buy}u8, min_amount)')
        out.append(f'{indent}    .map_or(Val::Null, Val::EntityRid);')
        out.append(f'{indent}ctx.regs.set({dst}, value);')
    elif name == 'SetOrder':
        order_reg = op.field('order_reg')
        target_reg = op.field('target_reg')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}if let Some(order_tag) = ctx.regs.get({order_reg}).as_order() {{')
        out.append(f'{indent}    let target_rid = ctx.regs.get({target_reg}).as_entity().unwrap_or(0);')
        out.append(
            f'{indent}    emit_effect(out, ctx.entity_rid, &mut local_seq, stats, '
            'ScriptEffectKind::IssueOrder { order_tag, target_rid });'
        )
        out.append(f'{indent}}}')
    elif name == 'SignalObject':
        target_reg = op.field('target_reg')
        signal_id = op.field('signal_id')
        payload_reg = op.field('payload_reg')
        guard = _rva_guard_comment([signal_id])
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}if let Some(target_rid) = ctx.regs.get({target_reg}).as_entity() {{')
        out.append(f'{indent}    let payload = ctx.regs.get({payload_reg});')
        out.append(
            f'{indent}    emit_effect(out, ctx.entity_rid, &mut local_seq, stats, '
            f'ScriptEffectKind::SignalEntity {{ target_rid, signal_id: 0x{signal_id:08x}u32, payload }});{guard}'
        )
        out.append(f'{indent}}}')
    elif name == 'WaitTicks':
        ticks_reg = op.field('ticks_reg')
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}let delay = ctx.regs.get({ticks_reg}).as_i64().unwrap_or(1).max(1) as u64;')
        out.append(f'{indent}let wake_tick = tick.saturating_add(delay);')
        out.append(
            f'{indent}emit_effect(out, ctx.entity_rid, &mut local_seq, stats, '
            'ScriptEffectKind::ScheduleWake { wake_tick });'
        )
        out.append(f'{indent}break;')
    elif name == 'DrawRng':
        dst = op.field('dst')
        salt = op.field('salt')
        guard = _rva_guard_comment([salt])
        out.append(f'{indent}pc = {pc + 1};')
        out.append(
            f'{indent}let draw = (script_rng(tick, ctx.entity_rid, {pc}, 0x{salt:08x}u32) '
            f'& i64::MAX as u64) as i64;{guard}'
        )
        out.append(f'{indent}ctx.regs.set({dst}, Val::Int(draw));')
    elif name == 'FallbackNative':
        reason = op.field('reason')
        out.append(f'{indent}ctx.native_fallback = true;')
        out.append(
            f'{indent}emit_effect(out, ctx.entity_rid, &mut local_seq, stats, '
            f'ScriptEffectKind::HandBackNative {{ program_id: ctx.program_id, pc: {pc}, reason: 0x{reason:04x}u16 }});'
        )
        out.append(f'{indent}stats.fallbacks += 1;')
        out.append(f'{indent}break;')
    elif name == 'Yield':
        out.append(f'{indent}pc = {pc + 1};')
        out.append(f'{indent}break;')
    else:
        raise ValueError(f'unsupported AOT op {name!r}')
    return out


def emit_rust_aot(script: LoweredScript, crate_path: str = 'perf_engine::script_vm') -> str:
    """Target B: emit `#![no_std]` `#![forbid(unsafe_code)]` zero-dispatch Rust AOT functions."""
    ident = script.rust_ident
    bb_entries, bb_by_id = _bb_const_table(script)
    op_names = {op.name for op in script.ops}
    uses_val = bool(op_names & {'LoadConst', 'QueryDistance', 'FindShip', 'FindTradeOffer', 'DrawRng'})
    uses_effects = bool(
        op_names & {'StoreBlackboard', 'SetOrder', 'SignalObject', 'WaitTicks', 'FallbackNative'}
    )
    uses_rng = 'DrawRng' in op_names
    uses_view = bool(op_names & {'QueryDistance', 'FindShip', 'FindTradeOffer'})
    has_ops = len(script.ops) > 0

    vm_imports = ['EffectBuf', 'ScriptContext', 'ScriptReadView', 'ShardStats']
    if has_ops:
        vm_imports.append('MAX_STEPS_PER_TICK')
    if uses_effects:
        vm_imports.extend(['ScriptEffect', 'ScriptEffectKind'])
    if uses_rng:
        vm_imports.append('script_rng')
    vm_imports.sort()

    lines: list[str] = [
        f'//! Auto-generated zero-dispatch Rust AOT script lowered from X4 XML `{script.script_name}`.',
        (
            f'//! Coverage: supported_actions={script.supported_actions}, '
            f'fallback_actions={script.fallback_actions}, '
            f'bytecode_ops={script.bytecode_ops}, '
            f'blackboard_keys={len(script.blackboard_keys)}.'
        ),
        '#![no_std]',
        '#![forbid(unsafe_code)]',
        '',
        'use core::ops::Range;',
        '',
    ]
    if uses_val:
        lines.append(f'use {crate_path}::value::Val;')
    lines.append(f'use {crate_path}::vm::{{{", ".join(vm_imports)}}};')
    lines.append('')

    for const_ident, var_name, key_id in bb_entries:
        guard = _rva_guard_comment([key_id])
        lines.append(f'/// Blackboard FNV-1a key for `${var_name}`.')
        lines.append(f'pub const {const_ident}: u32 = 0x{key_id:08x}u32;{guard}')
    if bb_entries:
        lines.append('')

    if uses_effects:
        lines.extend(
            [
                '/// Emit one deferred effect with monotonically increasing `local_seq`.',
                '#[inline]',
                'fn emit_effect<const CAP: usize>(',
                '    out: &mut EffectBuf<CAP>,',
                '    entity_rid: u64,',
                '    local_seq: &mut u32,',
                '    stats: &mut ShardStats,',
                '    kind: ScriptEffectKind,',
                ') {',
                '    let seq = *local_seq;',
                '    *local_seq = local_seq.wrapping_add(1);',
                '    if out.push(ScriptEffect { entity_rid, local_seq: seq, kind }) {',
                '        stats.effects += 1;',
                '    }',
                '}',
                '',
            ]
        )

    lines.extend(
        [
            f'/// Execute one entity through AOT-lowered `{script.script_name}` without bytecode dispatch.',
            f'pub fn step_{ident}_aot<const CAP: usize>(',
            '    tick: u64,',
            '    ctx: &mut ScriptContext,',
            '    view: &impl ScriptReadView,',
            '    out: &mut EffectBuf<CAP>,',
            '    stats: &mut ShardStats,',
            ') {',
            '    if ctx.native_fallback || tick < ctx.wake_tick {',
            '        return;',
            '    }',
            '    stats.entities_run += 1;',
        ]
    )

    if not has_ops:
        lines.append('    let _ = (view, out);')
    else:
        if uses_effects:
            lines.append('    let mut local_seq = 0u32;')
        lines.append('    let mut steps = 0u32;')
        lines.append('    let mut pc = ctx.pc;')
        if not uses_view:
            lines.append('    let _ = view;')
        if not uses_effects:
            lines.append('    let _ = out;')
        lines.append('    loop {')
        lines.append('        match pc {')
        for start, end in _compute_basic_blocks(script.ops):
            if start == end:
                lines.append(f'            {start} => {{')
                lines.extend(
                    _render_aot_op_body(start, script.ops[start], script.consts, bb_by_id, '                ')
                )
                lines.append('            }')
            else:
                lines.append(f'            {start}..={end} => {{')
                for pc in range(start, end + 1):
                    lines.append(f'                if pc == {pc} {{')
                    lines.extend(
                        _render_aot_op_body(pc, script.ops[pc], script.consts, bb_by_id, '                    ')
                    )
                    lines.append('                }')
                lines.append('            }')
        lines.append('            _ => break,')
        lines.append('        }')
        lines.append('    }')
        lines.append('    ctx.pc = pc;')

    lines.extend(
        [
            '}',
            '',
            f'/// Execute AOT-lowered `{script.script_name}` across entity contexts in `range`.',
            f'pub fn run_{ident}_aot_shard<const CAP: usize>(',
            '    tick: u64,',
            '    contexts: &mut [ScriptContext],',
            '    range: Range<usize>,',
            '    view: &impl ScriptReadView,',
            '    out: &mut EffectBuf<CAP>,',
            ') -> ShardStats {',
            '    let start = range.start.min(contexts.len());',
            '    let end = range.end.min(contexts.len());',
            '    let mut stats = ShardStats::default();',
            '    if start >= end {',
            '        return stats;',
            '    }',
            '    for ctx in &mut contexts[start..end] {',
            f'        step_{ident}_aot(tick, ctx, view, out, &mut stats);',
            '    }',
            '    stats',
            '}',
            '',
        ]
    )
    return '\n'.join(lines)


def emit_hot_bundle_rust(scripts: list[LoweredScript], crate_path: str = 'super') -> str:
    """Emit a submodule bundling static bytecode, AOT steppers, and a sorted FNV-1a lookup table."""
    ordered = sorted(scripts, key=lambda s: (fnv1a_32(s.script_name), s.script_name))
    all_ops = {op.name for s in ordered for op in s.ops}
    uses_effects = bool(
        all_ops & {'StoreBlackboard', 'SetOrder', 'SignalObject', 'WaitTicks', 'FallbackNative'}
    )
    uses_rng = 'DrawRng' in all_ops

    vm_imports = ['EffectBuf', 'MAX_STEPS_PER_TICK', 'ScriptContext', 'ScriptReadView', 'ShardStats']
    if uses_effects:
        vm_imports.extend(['ScriptEffect', 'ScriptEffectKind'])
    if uses_rng:
        vm_imports.append('script_rng')
    vm_imports.sort()

    names_summary = ', '.join(f'`{s.script_name}`' for s in ordered)
    lines: list[str] = [
        f'//! Auto-generated hot AI script kernels lowered by `tools/dev/xml_script_lower.py`: {names_summary}.',
        '//! Contains compact static bytecode tables, zero-dispatch AOT steppers, and an FNV-1a lookup table.',
        '',
        f'use {crate_path}::bytecode::{{Op, ProgramRef}};',
        f'use {crate_path}::value::Val;',
        f'use {crate_path}::vm::{{{", ".join(vm_imports)}}};',
        '',
        '/// 32-bit FNV-1a offset basis matching `tools/dev/xml_script_lower.py`.',
        'const FNV1A_32_OFFSET: u32 = 0x811c_9dc5;',
        '/// 32-bit FNV-1a prime matching `tools/dev/xml_script_lower.py`.',
        'const FNV1A_32_PRIME: u32 = 0x0100_0193;',
        '',
        '/// Compute the deterministic 32-bit FNV-1a hash of an X4 AI script or blackboard variable name.',
        'pub const fn script_name_hash(name: &str) -> u32 {',
        '    let bytes = name.as_bytes();',
        '    let mut h = FNV1A_32_OFFSET;',
        '    let mut i = 0usize;',
        '    while i < bytes.len() {',
        '        h = (h ^ bytes[i] as u32).wrapping_mul(FNV1A_32_PRIME);',
        '        i += 1;',
        '    }',
        '    h',
        '}',
        '',
        '/// Static descriptor for one AOT-lowered hot X4 AI script kernel.',
        '#[derive(Clone, Copy, Debug)]',
        'pub struct HotScriptEntry {',
        '    /// Deterministic 32-bit FNV-1a hash of `name`.',
        '    pub script_hash: u32,',
        '    /// Canonical X4 AI script name (e.g. `"order.wait"`).',
        '    pub name: &\'static str,',
        '    /// Borrowed static bytecode stream and constant pool.',
        '    pub program: ProgramRef<\'static>,',
        '}',
        '',
    ]

    if uses_effects:
        lines.extend(
            [
                '/// Emit one deferred effect with monotonically increasing `local_seq`.',
                '#[inline]',
                'fn emit_effect<const CAP: usize>(',
                '    out: &mut EffectBuf<CAP>,',
                '    entity_rid: u64,',
                '    local_seq: &mut u32,',
                '    stats: &mut ShardStats,',
                '    kind: ScriptEffectKind,',
                ') {',
                '    let seq = *local_seq;',
                '    *local_seq = local_seq.wrapping_add(1);',
                '    if out.push(ScriptEffect { entity_rid, local_seq: seq, kind }) {',
                '        stats.effects += 1;',
                '    }',
                '}',
                '',
            ]
        )

    # Emit script hash constants and per-script static bytecode/const tables + AOT steppers.
    for script in ordered:
        upper = script.rust_ident.upper()
        ident = script.rust_ident
        h = fnv1a_32(script.script_name)
        h_guard = _rva_guard_comment([h])
        lines.append(f'/// FNV-1a script hash for `{script.script_name}`.')
        lines.append(f'pub const HASH_{upper}: u32 = 0x{h:08x}u32;{h_guard}')
    lines.append('')

    for script in ordered:
        upper = script.rust_ident.upper()
        ident = script.rust_ident
        bb_entries, _ = _bb_const_table(script)
        bb_by_id: dict[int, str] = {}
        for const_ident, var_name, key_id in bb_entries:
            scoped_const = f'{upper}_{const_ident}'
            bb_by_id[key_id] = scoped_const
            guard = _rva_guard_comment([key_id])
            lines.append(f'/// Blackboard key `${var_name}` used by `{script.script_name}`.')
            lines.append(f'pub const {scoped_const}: u32 = 0x{key_id:08x}u32;{guard}')

        lines.append(f'/// Constant pool for `{script.script_name}`.')
        lines.append(f'pub const {upper}_CONSTS: [Val; {len(script.consts)}] = [')
        for val in script.consts:
            guard = _rva_guard_comment([int(val.value)] if val.kind == 'OrderTag' else [])
            lines.append(f'    {val.to_rust()},{guard}')
        lines.append('];')

        lines.append(f'/// Canonical bytecode instructions for `{script.script_name}`.')
        lines.append(f'pub const {upper}_OPS: [Op; {len(script.ops)}] = [')
        for pc, op in enumerate(script.ops):
            u32_vals = [v for k, v in op.fields if k in ('key', 'signal_id', 'salt', 'mask')]
            guard = _rva_guard_comment(u32_vals)
            lines.append(f'    {op.to_rust(bb_by_id)}, // {pc}{guard}')
        lines.append('];')

        op_names = {op.name for op in script.ops}
        script_uses_effects = bool(
            op_names & {'StoreBlackboard', 'SetOrder', 'SignalObject', 'WaitTicks', 'FallbackNative'}
        )
        script_uses_view = bool(op_names & {'QueryDistance', 'FindShip', 'FindTradeOffer'})

        lines.extend(
            [
                f'/// Step one entity through AOT-lowered `{script.script_name}` without bytecode dispatch.',
                f'pub fn step_{ident}_aot<const CAP: usize>(',
                '    tick: u64,',
                '    ctx: &mut ScriptContext,',
                '    view: &impl ScriptReadView,',
                '    out: &mut EffectBuf<CAP>,',
                '    stats: &mut ShardStats,',
                ') {',
                '    if ctx.native_fallback || tick < ctx.wake_tick {',
                '        return;',
                '    }',
                '    stats.entities_run += 1;',
            ]
        )
        if script_uses_effects:
            lines.append('    let mut local_seq = 0u32;')
        else:
            lines.append('    let _ = out;')
        if not script_uses_view:
            lines.append('    let _ = view;')
        lines.append('    let mut steps = 0u32;')
        lines.append('    let mut pc = ctx.pc;')
        lines.append('    loop {')
        lines.append('        match pc {')
        for start, end in _compute_basic_blocks(script.ops):
            if start == end:
                lines.append(f'            {start} => {{')
                lines.extend(
                    _render_aot_op_body(start, script.ops[start], script.consts, bb_by_id, '                ')
                )
                lines.append('            }')
            else:
                lines.append(f'            {start}..={end} => {{')
                for pc in range(start, end + 1):
                    lines.append(f'                if pc == {pc} {{')
                    lines.extend(
                        _render_aot_op_body(pc, script.ops[pc], script.consts, bb_by_id, '                    ')
                    )
                    lines.append('                }')
                lines.append('            }')
        lines.append('            _ => break,')
        lines.append('        }')
        lines.append('    }')
        lines.append('    ctx.pc = pc;')
        lines.append('}')
        lines.append('')

    lines.append('/// Sorted static FNV-1a lookup table of AOT-lowered hot X4 AI script kernels.')
    lines.append(f'pub const HOT_SCRIPTS: [HotScriptEntry; {len(ordered)}] = [')
    for script in ordered:
        upper = script.rust_ident.upper()
        lines.append(
            f'    HotScriptEntry {{ script_hash: HASH_{upper}, name: "{script.script_name}", '
            f'program: ProgramRef {{ ops: &{upper}_OPS, consts: &{upper}_CONSTS }} }},'
        )
    lines.append('];')
    lines.append('')
    lines.extend(
        [
            '/// Look up a compiled hot AI script entry by its FNV-1a `script_hash` in O(log N) time.',
            'pub fn lookup_hot_script(script_hash: u32) -> Option<&\'static HotScriptEntry> {',
            '    match HOT_SCRIPTS.binary_search_by_key(&script_hash, |entry| entry.script_hash) {',
            '        Ok(idx) => Some(&HOT_SCRIPTS[idx]),',
            '        Err(_) => None,',
            '    }',
            '}',
            '',
            '/// Execute one entity through the matching zero-dispatch AOT kernel for `script_hash`.',
            'pub fn step_hot_aot<const CAP: usize>(',
            '    script_hash: u32,',
            '    tick: u64,',
            '    ctx: &mut ScriptContext,',
            '    view: &impl ScriptReadView,',
            '    out: &mut EffectBuf<CAP>,',
            '    stats: &mut ShardStats,',
            ') -> bool {',
            '    match script_hash {',
        ]
    )
    for script in ordered:
        upper = script.rust_ident.upper()
        ident = script.rust_ident
        lines.extend(
            [
                f'        HASH_{upper} => {{',
                f'            step_{ident}_aot(tick, ctx, view, out, stats);',
                '            true',
                '        }',
            ]
        )
    lines.extend(
        [
            '        _ => false,',
            '    }',
            '}',
            '',
        ]
    )
    return '\n'.join(lines)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    """CLI entry point for lowering X4 XML AI scripts to bytecode, Rust AOT, hot bundle, or IR JSON."""
    parser = argparse.ArgumentParser(
        description='Lower X4 XML AI scripts into perf::script_vm bytecode or zero-dispatch Rust AOT.'
    )
    parser.add_argument('input', nargs='+', help='Path(s) to X4 aiscripts/*.xml file(s), or "-" for stdin.')
    parser.add_argument(
        '--emit',
        choices=('bytecode', 'rust-aot', 'aot-hot', 'ir-json'),
        default='bytecode',
        help='Lowering target (default: bytecode).',
    )
    parser.add_argument('-o', '--output', help='Write generated output to this file instead of stdout.')
    parser.add_argument(
        '--crate-path',
        default='perf_engine::script_vm',
        help='Rust module path to perf_engine::script_vm (default: perf_engine::script_vm).',
    )
    parser.add_argument('--stats', action='store_true', help='Print IR coverage summary to stderr.')
    args = parser.parse_args(argv)

    scripts: list[LoweredScript] = []
    for item in args.input:
        xml_text = sys.stdin.read() if item == '-' else Path(item).read_text(encoding='utf-8')
        scripts.append(lower_xml_to_ir(xml_text))

    if args.emit == 'aot-hot':
        rendered = emit_hot_bundle_rust(scripts, crate_path=args.crate_path)
    else:
        if len(scripts) != 1:
            parser.error(f'--emit {args.emit} expects exactly one input file')
        script = scripts[0]
        if args.emit == 'bytecode':
            rendered = emit_bytecode_rust(script, crate_path=args.crate_path)
        elif args.emit == 'rust-aot':
            rendered = emit_rust_aot(script, crate_path=args.crate_path)
        else:
            rendered = json.dumps(script.to_dict(), indent=2, sort_keys=False) + '\n'

    if args.output:
        Path(args.output).write_text(rendered, encoding='utf-8', newline='\n')
    else:
        sys.stdout.write(rendered)

    if args.stats:
        for script in scripts:
            sys.stderr.write(
                f'{script.script_name}: supported={script.supported_actions} '
                f'fallback={script.fallback_actions} ops={script.bytecode_ops} '
                f'bb_keys={len(script.blackboard_keys)}\n'
            )
    return 0


if __name__ == '__main__':
    sys.exit(main())
