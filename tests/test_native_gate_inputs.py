"""Protocol 3 input multiplexer: the container codec (Lua mirror vs Python reference, opt-in vs the C
functions of determinism/physics/hit_claims.h), the multiplexer's apply/proposal contract, the hit claim carrier,
the builders, and three synthetic clients running the real probe with pilot, orders and hit sections.

Synthetic clients only: this proves identical demultiplexing, receipts and proposals, not native X4.
"""
import contextlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest

from lupa.luajit21 import LuaRuntime, LuaError

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
MUX = (DEV / 'native_gate_inputs_core.lua').read_text(encoding='utf-8')
PROBE = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
ORDERS_CORE = (DEV / 'native_gate_player_orders_core.lua').read_text(encoding='utf-8')
ORDERS_GLUE = (DEV / 'native_gate_player_orders.lua').read_text(encoding='utf-8')
ENGINE = ROOT / 'src/native/engine'
sys.path[:0] = [str(DEV), str(ROOT / 'src')]
import native_gate_inputs as ref  # noqa: E402
import native_gate_player_orders as orders_ref  # noqa: E402
import native_gate_sandbox as sandbox  # noqa: E402
import native_gate_players as players  # noqa: E402

PILOT = '01' + '00' + '0102' + 'ff7f' * 7 + '0000' + '00' * 8          # 28 bytes, version 1
ORDERS = orders_ref.encode({'slot': 2, 'tick': 9, 'seq': 1, 'commands': [{'op': 'hold', 'subject': '000000000000a002'}]})
CLAIM = {'kind': 2, 'observe16': 0xbeef, 'projectile': '0123456789abcdef', 'target': '0000000000176ad5', 'point': [-8, 32767, 8]}
CLAIM_HEX = ('12' '00' 'efbe' 'efcdab8967452301' 'd56a170000000000' 'f8ff' 'ff7f' '0800')
HITS = '01' '21' 'efbe' 'd56a170000000000' '0002' 'efcdab8967452301' 'f8ff' 'ff7f' '0800'   # a lot: one claim, one target
OLD_HITS = '01' + CLAIM_HEX                                            # its first form, which recorded games have
OCTREE = '05000000' + '0d' + '00' * 15                                 # nav octree report: W=5, index 6, 8 and 9 built
NAVMESH = '21030000'                                                   # nav mesh report: the build taken at 801 is done here
# Stock piloting record v5 (players/input/pilot_stock.h): flags active, capture 0x0102, no cursor, aim or view, one state event BOOST=1.
STOCK = '05' + '01' + '0201' + '00' * 24 + '00' + '00' * 13 + '01' + '1140' + '01000000'
UI = '01' + '6400' + '01' + '0102' + '0100'   # UI replay section v1 (presentation/ui/replay/ui_replay.h): capture 100, one travel start
FFI = '01' + '03' + '0700' + '01'              # relayed UI FFI calls v1 (presentation/ui/replay/ui_exports.h): one record, export 7, one bool
HYBRID = '01' + '00' + '3c000000' + '2907000000000000' + '0000' + '00' * 8 + '00'   # hybrid record v1 header, no entries
JOIN = '01' + '04' + '03' + '58020000'   # hot join record v1 (native_gate_join.py): HANDOVER of slot 3 at tick 600
CHAT = '01' + '07' + '01' + '01' + '0103' + '566578' + '6869'   # chat part v1 (native_gate_chat_core.lua): one part, Vex says hi
MAPVIEW = '01' + '01' + '7b00000000' + '00' + '1209000000'   # map changes v1 (native_gate_map_fresh_core.lua): sector 0x7b shown, 0x912 no longer
SAVE = '01' + '50460000' + '7a1e0000'   # periodic save report v1 (native_gate_save_adapt): the save of tick 18000 took 7802 ms
# runtime ID recycling cells v1 (lockstep_runtime_ids.h rrc_report_text): round 3, cells 6 and 7 (count, key, check: 14 bytes each)
IDS = '01' + '03000000' + '0600' + '02' + ('0100' + '2a0000000200' + '112233445566') + ('ffff' + '2a0000000200' + '112233445566')

# The hits sections as the engine writes them, byte by byte: read from its own test, which fails when it writes others.
HIT_SECTIONS = [(what, ''.join(re.findall('"([0-9a-f]+)"', text))) for what, text in re.findall(
    r'\{"([^"]+)",\s*((?:"[0-9a-f]+"\s*)+)\}',
    (ENGINE / 'determinism/physics/tests/test_hit_native.h').read_text(encoding='utf-8').split('test_hitn_sections[] = {')[1].split('\n};')[0])]


def lua_core():
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute(MUX)
    return lua, lua.globals().X4LAN_INPUT_MUX_CORE


def lua_result(value):
    """(value, None) or (None, reason) from a Lua function returning v or nil,reason."""
    if isinstance(value, tuple):
        return value
    return value, None


def lua_sections(table):
    return {k: table[k] for k in ('pilot', 'chat', 'hits', 'ids', 'join', 'navmesh', 'octree', 'orders', 'stock', 'ui', 'save', 'ffi', 'hybrid', 'mapview')
            if table[k] is not None}


def blob(*parts):
    return ''.join(parts)


def container(*sections):
    out = '4d01'
    for kind, payload in sections:
        out += f'{kind:02x}{len(payload) // 2:02x}' + payload
    return out


VALID = {
    'empty': ('', {}),
    'pilot': (PILOT, {'pilot': PILOT}),
    'orders': (ORDERS, {'orders': ORDERS}),
    'hits': (container((0x48, HITS)), {'hits': HITS}),
    'pilot+hits': (container((0x01, PILOT), (0x48, HITS)), {'pilot': PILOT, 'hits': HITS}),
    'pilot+orders': (container((0x01, PILOT), (0x50, ORDERS)), {'pilot': PILOT, 'orders': ORDERS}),
    'hits+orders': (container((0x48, HITS), (0x50, ORDERS)), {'hits': HITS, 'orders': ORDERS}),
    'all': (container((0x01, PILOT), (0x48, HITS), (0x50, ORDERS)), {'pilot': PILOT, 'hits': HITS, 'orders': ORDERS}),
    # The nav octree report (kind 0x4f) sits between hits and orders; alone it needs the container, like hits.
    'octree': (container((0x4f, OCTREE)), {'octree': OCTREE}),
    'pilot+octree': (container((0x01, PILOT), (0x4f, OCTREE)), {'pilot': PILOT, 'octree': OCTREE}),
    'hits+octree+orders': (container((0x48, HITS), (0x4f, OCTREE), (0x50, ORDERS)), {'hits': HITS, 'octree': OCTREE, 'orders': ORDERS}),
    'all+octree': (container((0x01, PILOT), (0x48, HITS), (0x4f, OCTREE), (0x50, ORDERS)),
                   {'pilot': PILOT, 'hits': HITS, 'octree': OCTREE, 'orders': ORDERS}),
    # The nav mesh report (kind 0x4e, determinism/navigation/nav_mesh.h 'agreed') sits between the hot join record and the octree report.
    'navmesh': (container((0x4e, NAVMESH)), {'navmesh': NAVMESH}),
    'hits+navmesh+octree+orders': (container((0x48, HITS), (0x4e, NAVMESH), (0x4f, OCTREE), (0x50, ORDERS)),
                                   {'hits': HITS, 'navmesh': NAVMESH, 'octree': OCTREE, 'orders': ORDERS}),
    'join+navmesh': (container((0x4a, JOIN), (0x4e, NAVMESH)), {'join': JOIN, 'navmesh': NAVMESH}),
    # The stock piloting record (kind 0x53) has no legacy form: alone it is a container, last in wire order.
    'stock': (container((0x53, STOCK)), {'stock': STOCK}),
    'pilot+stock': (container((0x01, PILOT), (0x53, STOCK)), {'pilot': PILOT, 'stock': STOCK}),
    'orders+stock': (container((0x50, ORDERS), (0x53, STOCK)), {'orders': ORDERS, 'stock': STOCK}),
    # The UI replay's section (kind 0x55) has no legacy form either: it follows stock.
    'ui': (container((0x55, UI)), {'ui': UI}),
    'stock+ui': (container((0x53, STOCK), (0x55, UI)), {'stock': STOCK, 'ui': UI}),
    # Relayed UI FFI calls (kind 0x58): no legacy form, last in wire order.
    'ffi': (container((0x58, FFI)), {'ffi': FFI}),
    'ui+ffi': (container((0x55, UI), (0x58, FFI)), {'ui': UI, 'ffi': FFI}),
    # The hybrid sector record (kind 0x59, determinism/attention/hybrid.h) has no legacy form: alone a container, last in wire order.
    'hybrid': (container((0x59, HYBRID)), {'hybrid': HYBRID}),
    'stock+ui+hybrid': (container((0x53, STOCK), (0x55, UI), (0x59, HYBRID)), {'stock': STOCK, 'ui': UI, 'hybrid': HYBRID}),
    # Hot join records (kind 0x4a, between hits and octree) have no legacy form: alone a container.
    'join': (container((0x4a, JOIN)), {'join': JOIN}),
    'pilot+hits+join+orders': (container((0x01, PILOT), (0x48, HITS), (0x4a, JOIN), (0x50, ORDERS)),
                               {'pilot': PILOT, 'hits': HITS, 'join': JOIN, 'orders': ORDERS}),
    # The chat (kind 0x43, presentation only) has no legacy form: alone a container, right after pilot in wire order.
    'chat': (container((0x43, CHAT)), {'chat': CHAT}),
    'pilot+chat+stock': (container((0x01, PILOT), (0x43, CHAT), (0x53, STOCK)), {'pilot': PILOT, 'chat': CHAT, 'stock': STOCK}),
    # The periodic save report (kind 0x56, 9 bytes) has no legacy form: alone a container, between the UI events and the calls.
    'save': (container((0x56, SAVE)), {'save': SAVE}),
    # The map's changes (kind 0x5a) have no legacy form: alone a container, last in wire order.
    'mapview': (container((0x5a, MAPVIEW)), {'mapview': MAPVIEW}),
    'stock+hybrid+mapview': (container((0x53, STOCK), (0x59, HYBRID), (0x5a, MAPVIEW)), {'stock': STOCK, 'hybrid': HYBRID, 'mapview': MAPVIEW}),
    'pilot+ui+save+ffi': (container((0x01, PILOT), (0x55, UI), (0x56, SAVE), (0x58, FFI)), {'pilot': PILOT, 'ui': UI, 'save': SAVE, 'ffi': FFI}),
    # The runtime ID recycling cells (kind 0x49) have no legacy form: alone a container, right after the hit claims.
    'ids': (container((0x49, IDS)), {'ids': IDS}),
    'pilot+hits+ids+join': (container((0x01, PILOT), (0x48, HITS), (0x49, IDS), (0x4a, JOIN)), {'pilot': PILOT, 'hits': HITS, 'ids': IDS, 'join': JOIN}),
}
INVALID = [
    ('ABCD', 'encoding'), ('abc', 'encoding'), (PILOT[:-2], 'pilot_length'), ('33', 'channel'), ('4d', 'version'),
    ('4d02' + '480b' + HITS, 'version'), ('4d01', 'noncanonical'), (container((0x01, PILOT)), 'noncanonical'),
    (container((0x50, ORDERS)), 'noncanonical'), (container((0x01, PILOT), (0x48, HITS)) + '00', 'truncated'),
    (container((0x01, PILOT), (0x48, HITS)) + '5000', 'section_length'), ('4d01' + '4805' + HITS[:6], 'section_length'),
    (container((0x48, HITS), (0x01, PILOT)), 'order'), (container((0x48, HITS), (0x48, HITS)), 'order'),
    (container((0x02, PILOT), (0x48, HITS)), 'kind'), ('4d01' + '011d' + PILOT + '00' + '480b' + HITS, 'pilot_length'),
    (container((0x01, '02' + PILOT[2:]), (0x48, HITS)), 'pilot_length'), (container((0x48, HITS), (0x50, '51' + ORDERS[2:])), 'orders_channel'),
    ('50' * 241, 'too_long'),
    (container((0x4f, OCTREE[:-2])), 'octree_length'), (container((0x4f, OCTREE + '00')), 'octree_length'),
    (container((0x50, ORDERS), (0x4f, OCTREE)), 'order'), (container((0x4f, OCTREE), (0x48, HITS)), 'order'),
    (container((0x4f, OCTREE), (0x4f, OCTREE)), 'order'),
    (container((0x4e, NAVMESH[:-2])), 'navmesh_length'), (container((0x4e, NAVMESH + '00')), 'navmesh_length'),
    (container((0x4f, OCTREE), (0x4e, NAVMESH)), 'order'), (container((0x4e, NAVMESH), (0x4a, JOIN)), 'order'),
    (container((0x53, '02' + STOCK[2:])), 'stock_version'), (container((0x53, STOCK), (0x50, ORDERS)), 'order'),
    (container((0x53, STOCK), (0x53, STOCK)), 'order'),
    (container((0x55, '02' + UI[2:])), 'ui_version'), (container((0x55, UI), (0x53, STOCK)), 'order'),
    (container((0x58, '02' + FFI[2:])), 'ffi_version'), (container((0x58, FFI), (0x55, UI)), 'order'),
    (container((0x59, '02' + HYBRID[2:])), 'hybrid_version'), (container((0x59, HYBRID), (0x55, UI)), 'order'),
    (container((0x4a, '02' + JOIN[2:])), 'join_version'), (container((0x4f, OCTREE), (0x4a, JOIN)), 'order'),
    (container((0x4a, JOIN), (0x48, HITS)), 'order'),
    (container((0x43, '02' + CHAT[2:])), 'chat_version'), (container((0x48, HITS), (0x43, CHAT)), 'order'),
    (container((0x56, '02' + SAVE[2:])), 'save_length'), (container((0x56, SAVE[:-2])), 'save_length'),
    (container((0x56, SAVE + '00')), 'save_length'),
    (container((0x5a, '02' + MAPVIEW[2:])), 'mapview_length'), (container((0x5a, MAPVIEW[:-2])), 'mapview_length'), (container((0x5a, '01')), 'mapview_length'),
    (container((0x5a, MAPVIEW + '01' + '7b00000000' * 1 + '01' + '7c00000000' + '01' + '7d00000000')), 'mapview_length'),
    (container((0x5a, MAPVIEW), (0x59, HYBRID)), 'order'), (container((0x58, FFI), (0x56, SAVE)), 'order'),
    (container((0x49, '02' + IDS[2:])), 'ids_length'), (container((0x49, IDS[:-2])), 'ids_length'),
    (container((0x49, IDS[:14] + '03' + IDS[16:])), 'ids_length'), (container((0x49, IDS[:16])), 'ids_length'),
    (container((0x4a, JOIN), (0x49, IDS)), 'order'), (container((0x49, IDS), (0x48, HITS)), 'order'),
]


class CodecTests(unittest.TestCase):
    def test_valid_blobs_decode_and_reencode_identically_in_lua_and_python(self):
        lua, K = lua_core()
        self.assertEqual(HITS, ref.encode_hits([CLAIM]))
        self.assertEqual(ref.decode_hits(OLD_HITS), [CLAIM])
        self.assertEqual(ref.decode(container((0x48, OLD_HITS))), {'hits': OLD_HITS})
        for name, (text, sections) in VALID.items():
            with self.subTest(blob=name):
                self.assertEqual(ref.decode(text), sections)
                self.assertEqual(ref.encode(sections), text)
                decoded, why = lua_result(K.decode(text))
                self.assertIsNone(why)
                self.assertEqual(lua_sections(decoded), sections)
                self.assertEqual(K.encode(lua.table_from(sections)), text)
                self.assertEqual(K.size(lua.table_from(sections)), len(text) // 2)
                # Legacy single forms stay byte-identical to what the exclusive adapters sent before.
                if name in ('pilot', 'orders'):
                    self.assertEqual(text, sections[name])

    def test_invalid_blobs_refuse_with_the_same_reason_in_lua_and_python(self):
        lua, K = lua_core()
        for text, reason in INVALID:
            with self.subTest(reason=reason, blob=text[:24]):
                with self.assertRaises(ref.Refused) as caught:
                    ref.decode(text)
                self.assertEqual(str(caught.exception), reason)
                self.assertEqual(lua_result(K.decode(text))[1], reason)

    def test_encoder_refuses_what_does_not_fit_or_is_malformed(self):
        lua, K = lua_core()
        big = '50' * 200
        cases = [({'pilot': PILOT, 'orders': big, 'hits': HITS}, 'too_long'), ({'pilot': PILOT[:-2]}, 'pilot_length'),
                 ({'orders': '51' + ORDERS[2:]}, 'orders_channel'), ({'hits': HITS[:-2]}, 'length'), ({'other': PILOT}, 'kind'),
                 ({'orders': '50' * 241}, 'too_long'), ({'octree': OCTREE[:-2]}, 'octree_length'),
                 ({'octree': OCTREE, 'orders': '50' * 230}, 'too_long'), ({'stock': '02' + STOCK[2:]}, 'stock_version'),
                 ({'stock': STOCK, 'orders': '50' * 220}, 'too_long')]
        for sections, reason in cases:
            with self.subTest(reason=reason):
                with self.assertRaises(ref.Refused) as caught:
                    ref.encode(sections)
                self.assertEqual(str(caught.exception), reason)
                self.assertEqual(lua_result(K.encode(lua.table_from(sections)))[1], reason)

    def test_hit_claims_round_trip_and_refuse_identically(self):
        lua, K = lua_core()
        claims = [CLAIM, dict(CLAIM, kind=1, projectile='00000000000000ff', point=[0, -32767, 1], observe16=0xbeed),
                  dict(CLAIM, projectile='00000000000000fe', target='00000000000000a1', observe16=0xbef1)]
        text = ref.encode_hits(claims)
        self.assertEqual(ref.decode_hits(text), claims)
        lua_claims = lua.eval(json_to_lua(claims))
        self.assertEqual(K.hits_encode(lua_claims), text)
        decoded = K.hits_decode(text)
        self.assertEqual([(c.kind, c.observe16, c.projectile, c.target, list(c.point.values())) for c in decoded.values()],
                         [(c['kind'], c['observe16'], c['projectile'], c['target'], c['point']) for c in claims])
        bad_payloads = [('00', 'length'), ('09' + CLAIM_HEX * 9, 'length'), ('01' + CLAIM_HEX[:-2], 'length'),
                        ('01' + '13' + CLAIM_HEX[2:], 'claim'), ('01' + '42' + CLAIM_HEX[2:], 'claim'), ('01' + '1201' + CLAIM_HEX[4:], 'claim'),
                        ('01' + CLAIM_HEX[:40] + '0080' + CLAIM_HEX[44:], 'point'), ('01' + CLAIM_HEX[:8] + '00' * 8 + CLAIM_HEX[24:], 'identity'),
                        ('02' + CLAIM_HEX + CLAIM_HEX, 'duplicate')]
        # A lot has one encoding. text: 3 claims, 2 targets, the oldest at 0xbeed.
        head, targets, rows = text[:8], [text[8:24], text[24:40]], [text[40 + 32 * i:72 + 32 * i] for i in range(3)]
        self.assertEqual((head, len(text)), ('0322edbe', 2 * (4 + 2 * 8 + 3 * 16)))
        lot = lambda h=head, t=targets, r=rows: h + ''.join(t) + ''.join(r)
        self.assertEqual(lot(), text)
        bad_payloads += [('0f' + text[2:], 'length'), (text[:-2], 'length'), (text + '00', 'length'), (lot('0320edbe'), 'length'),
                         (lot('0122edbe', targets, rows[:1]), 'length'), ('0122ed', 'length'),
                         (lot(t=[targets[0]] * 2), 'claim'), (lot(t=['00' * 8, targets[1]]), 'identity'),
                         (lot(r=[rows[2], rows[1], rows[0]]), 'claim'), (lot(r=[rows[0], rows[1], '0402' + rows[2][4:]]), 'claim'),
                         (lot(r=['0206' + rows[0][4:]] + rows[1:]), 'claim'), (lot(r=[rows[0], '0100' + rows[1][4:], rows[2]]), 'claim'),
                         (lot(r=[rows[0][:4] + '00' * 8 + rows[0][20:]] + rows[1:]), 'identity'),
                         (lot(r=[rows[0], rows[1][:4] + rows[0][4:20] + rows[1][20:], rows[2]]), 'duplicate'),
                         (lot(r=[rows[0][:20] + '0080' + rows[0][24:]] + rows[1:]), 'point')]
        for text, reason in bad_payloads:
            with self.subTest(reason=reason, payload=text[:12]):
                with self.assertRaises(ref.Refused) as caught:
                    ref.decode_hits(text)
                self.assertEqual(str(caught.exception), reason)
                self.assertEqual(lua_result(K.hits_decode(text))[1], reason)
        for claims, reason in (([], 'count'), ([CLAIM] * 15, 'count'), ([dict(CLAIM, kind=3)], 'claim'),
                               ([dict(CLAIM, projectile='0' * 16)], 'identity'), ([CLAIM, CLAIM], 'duplicate'),
                               ([dict(CLAIM, point=[0, 0, -32768])], 'point'),
                               ([CLAIM, dict(CLAIM, projectile='00000000000000ff', observe16=0xbeef + 32)], 'room'),
                               ([dict(CLAIM, projectile=f'{i + 1:016x}', target=f'{i + 1:016x}') for i in range(14)], 'room')):
            with self.subTest(reason=reason):
                with self.assertRaises(ref.Refused) as caught:
                    ref.encode_hits(claims)
                self.assertEqual(str(caught.exception), reason)
                self.assertEqual(lua_result(K.hits_encode(lua.eval(json_to_lua(claims))))[1], reason)

    def test_a_section_of_hits_named_by_their_touch_leaves(self):
        """The strings are the C test's (test_hit_native.h test_hitn_sections), which proves that hit_native/names.h writes them. They
        go the way of the game: the multiplexer's proposal, whose check ended a player's session at the first such hit (30 Dec)."""
        self.assertEqual([(what, len(text) // 2) for what, text in HIT_SECTIONS],
                         [('one hit', 6), ('70 hits, the first message', 176), ('70 hits, the second', 68), ('the largest a message can carry', 224),
                          ('one with a touch, one without', 34), ('one without', 28)])
        counts = {}
        for what, text in HIT_SECTIONS:
            with self.subTest(what=what):
                lua, K = lua_core()
                self.assertEqual(lua_result(K.section_ok('hits', text))[0], True)
                mux = K.mux(lambda *_: None)
                mux.register('hits', 'hits_native', lua.eval('function(text) return {proposal=function() return text end} end')(text))
                blob = mux.proposal(45)
                self.assertEqual((K.decode(blob).hits, ref.decode(blob)['hits']), (text, text))
                self.assertEqual(ref.encode({'hits': text}), blob)
                claims, mine = ref.decode_hits(text), list(K.hits_decode(text).values())
                self.assertEqual([(c.kind, c.observe16, c.place, c.projectile, c.target) for c in mine],
                                 [(c['kind'], c['observe16'], c.get('place'), c.get('projectile'), c.get('target')) for c in claims])
                counts[what] = (sum('place' in c for c in claims), len(claims))
        self.assertEqual(list(counts.values()), [(1, 1), (32, 38), (32, 32), (32, 41), (1, 2), (0, 1)])
        self.assertEqual(ref.decode_hits(HIT_SECTIONS[0][1]), [{'kind': 1, 'observe16': 45, 'place': 0}])

    def test_a_wrong_section_of_named_hits_is_refused_as_the_engine_does(self):
        lua, K = lua_core()
        both = dict(HIT_SECTIONS)['one with a touch, one without']
        full = dict(HIT_SECTIONS)['70 hits, the second']
        for text, reason in ((full[:-2], 'length'), (full + '00', 'length'), ('21' + full[2:] + 'ff0f', 'length'), ('2032' + full[4:], 'length'),
                             (both[:12], 'length'), (both[:14], 'length'), (both[:14] + '11' + both[16:], 'length'), (both[:-2], 'length'),
                             (full[:12] + full[8:12] + full[16:], 'claim'), (full[:10] + '8b' + full[12:], 'claim'), (full[:8] + '0210' + full[12:], 'claim')):
            with self.subTest(reason=reason, payload=text[:20], n=len(text)):
                with self.assertRaises(ref.Refused) as caught:
                    ref.decode_hits(text)
                self.assertEqual(str(caught.exception), reason)
                self.assertEqual(lua_result(K.hits_decode(text))[1], reason)

    def test_as_many_claims_go_in_as_the_room_and_their_age_allow(self):
        lua, K = lua_core()
        burst = [dict(CLAIM, projectile=f'{i + 1:016x}') for i in range(20)]
        for claims, room, expected in ((burst, 236, 14), (burst, 206, 12), (burst, 28, 1), (burst, 27, 0), (burst[:3], 236, 3),
                                       ([], 236, 0), ([CLAIM, dict(burst[0], observe16=0xbeef - 31)], 236, 2),
                                       ([CLAIM, dict(burst[0], observe16=0xbeef - 32)], 236, 1),
                                       ([dict(c, target=c['projectile']) for c in burst], 236, 9)):
            with self.subTest(room=room, claims=len(claims)):
                self.assertEqual(K.hits_fit(lua.eval(json_to_lua(claims)), room), expected)
                if expected:
                    self.assertLessEqual(len(ref.encode_hits(claims[:expected])) // 2, room)

    def test_observe_tick_reconstruction_matches_hit_stage(self):
        lua, K = lua_core()
        for observe16, r, expected in ((99, 100, 99), (75, 100, 75), (74, 100, None), (100, 100, None), (65535, 65537, 65535),
                                       (65534, 65540, 65534), (65514, 65540, None), (2, 65540, 65538), (0, 1, None), (0, 2, 0)):
            with self.subTest(observe16=observe16, r=r):
                if expected is None:
                    self.assertRaises(ref.Refused, ref.hit_observe, observe16, r)
                    self.assertEqual(lua_result(K.hit_observe(observe16, r))[1], 'far')
                else:
                    self.assertEqual(ref.hit_observe(observe16, r), expected)
                    self.assertEqual(K.hit_observe(observe16, r), expected)

    # The C functions themselves (opt-in: set X4LAN_ZIG to a zig executable).
    @unittest.skipUnless(os.environ.get('X4LAN_ZIG') and Path(os.environ.get('X4LAN_ZIG', '')).is_file(),
                         'set X4LAN_ZIG to the zig compiler to cross-check the C container codec')
    def test_c_container_codec_agrees_with_the_mirrors(self):
        cases = [text for text, _ in VALID.values()] + [text for text, _ in INVALID if re.fullmatch(r'(?:[0-9a-f]{2})*', text)]
        with tempfile.TemporaryDirectory() as d:
            harness = Path(d) / 'mux.c'
            harness.write_text(c_harness())
            exe = Path(d) / 'mux.exe'
            subprocess.run([os.environ['X4LAN_ZIG'], 'cc', '-std=c11', '-O1', '-I', str(ENGINE), '-o', str(exe), str(harness)],
                           check=True)
            out = subprocess.run([str(exe)], input='\n'.join(cases + ['H' + HITS, 'H' + '01' + CLAIM_HEX[:40] + '0080' + CLAIM_HEX[44:]]) + '\n',
                                 capture_output=True, text=True, check=True).stdout.splitlines()
        for text, line in zip(cases, out):
            with self.subTest(blob=text[:24]):
                try:
                    sections = ref.decode(text)
                    self.assertEqual(line, 'OK ' + ' '.join(sections.get(k, '-') for k in ('pilot', 'chat', 'hits', 'ids', 'join', 'navmesh', 'octree', 'orders', 'stock', 'ui', 'save', 'ffi', 'hybrid', 'mapview')) + ' ' +
                                     (ref.encode(sections) or '-'))
                except ref.Refused as error:
                    self.assertEqual(line, 'NO ' + str(error))
        self.assertEqual(out[len(cases)], 'HOK 1')
        self.assertEqual(out[len(cases) + 1], 'HNO')


def json_to_lua(value):
    if isinstance(value, bool):
        return 'true' if value else 'false'
    if isinstance(value, (int, float)):
        return repr(value)
    if isinstance(value, str):
        return '"' + value + '"'
    if isinstance(value, list):
        return '{' + ','.join(json_to_lua(v) for v in value) + '}'
    return '{' + ','.join(f'[{json_to_lua(k)}]={json_to_lua(v)}' for k, v in value.items()) + '}'


def c_harness():
    """The header itself (with its parts, and the seed that keys projectiles) and a line driver: the C is not
    copied, so its layout does not matter. Compiled with -I src/native/engine."""
    return ('#include <stdint.h>\n#include <stdio.h>\n#include <string.h>\n#define PILOT_RECORD_BYTES 28u\n#define PILOT_RECORD_VERSION 1u\n'
            '#include "core/seed_core.h"\n#include "determinism/physics/hit_claims.h"\n' + r'''
static void hex(const unsigned char *b,size_t n){if(!n){fputs("-",stdout);return;}for(size_t i=0;i<n;i++)printf("%02x",b[i]);}
int main(void){char line[2048];
 while(fgets(line,sizeof line,stdin)){
  size_t n=strcspn(line,"\r\n");line[n]=0;int h=line[0]=='H';const char *p=line+h;size_t m=strlen(p)/2;unsigned char b[1024];
  for(size_t i=0;i<m;i++){unsigned v;sscanf(p+2*i,"%2x",&v);b[i]=(unsigned char)v;}
  if(h){hit_claim c[HIT_CLAIMS_MAX];unsigned k=0;if(hit_payload_decode(b,(unsigned)m,c,&k))printf("HOK %u\n",k);else puts("HNO");continue;}
  input_sections s;const char *why;
  if(!input_mux_decode(b,m,&s,&why)){printf("NO %s\n",why);continue;}
  unsigned char again[512];size_t r=input_mux_encode(&s,again,sizeof again);
  fputs("OK ",stdout);hex(s.pilot,s.pilot_len);putchar(' ');hex(s.chat,s.chat_len);putchar(' ');hex(s.hits,s.hits_len);putchar(' ');hex(s.ids,s.ids_len);putchar(' ');hex(s.join,s.join_len);putchar(' ');hex(s.navmesh,s.navmesh_len);putchar(' ');hex(s.octree,s.octree_len);putchar(' ');
  hex(s.orders,s.orders_len);putchar(' ');hex(s.stock,s.stock_len);putchar(' ');hex(s.ui,s.ui_len);putchar(' ');hex(s.save,s.save_len);putchar(' ');hex(s.ffi,s.ffi_len);putchar(' ');hex(s.hybrid,s.hybrid_len);putchar(' ');hex(s.mapview,s.mapview_len);putchar(' ');hex(again,r);putchar('\n');
 }
 return 0;}
''')


class MuxTests(unittest.TestCase):
    def setUp(self):
        self.lua, self.K = lua_core()
        self.lua.execute('''
          logs={};seen={};refused={}
          M=X4LAN_INPUT_MUX_CORE.mux(function(s) logs[#logs+1]=s end)
          function section(name,payloads)
            return {apply=function(tick,inputs,clients,slot) seen[#seen+1]=name..'@'..tick..':'..table.concat(inputs,',')..'/'..clients..'/'..slot
                      return name=='orders' and 'PORDERS_1|'..tick or nil end,
                    proposal=function(tick,budget) seen[#seen+1]=name..'?'..tick..':'..budget;return payloads[tick] end,
                    refused=function(tick,why) refused[#refused+1]=name..'@'..tick..':'..why end}
          end
        ''')

    def logs(self):
        return list(self.lua.globals().logs.values())

    def test_apply_hands_every_section_its_slot_list_and_folds_one_receipt(self):
        self.lua.execute(f'''
          M.register('pilot','pilot',section('pilot',{{}}))
          M.register('orders','orders',section('orders',{{}}))
          M.register('hits','hits',section('hits',{{}}))
          receipt=M.apply(7,{{'{VALID["all"][0]}','{PILOT}','','{ORDERS}','33'}},5,2)
        ''')
        g = self.lua.globals()
        self.assertEqual(list(g.seen.values()), [
            f'pilot@7:{PILOT},{PILOT},,,/5/2', f'hits@7:{HITS},,,,/5/2', f'orders@7:{ORDERS},,,{ORDERS},/5/2'])
        self.assertEqual(g.receipt, f'INPUTS_1|7|1:pilot+hits+orders,2:pilot,3:-,4:orders,5:refused_channel|pilot:2/56|-|hits:1/28|-|'
                                    f'orders:2/{len(ORDERS)}|PORDERS_1|7')
        self.assertIn('INPUT_MUX_REFUSED tick=7 slot=5 reason=channel', self.logs())

    def test_a_section_nobody_registered_refuses_that_blob_on_every_client(self):
        self.lua.execute(f"M.register('pilot','pilot',section('pilot',{{}}));receipt=M.apply(3,{{'{VALID['pilot+hits'][0]}','{PILOT}'}},2,1)")
        g = self.lua.globals()
        self.assertEqual(list(g.seen.values()), [f'pilot@3:,{PILOT}/2/1'])
        self.assertTrue(g.receipt.startswith('INPUTS_1|3|1:refused_unregistered_hits,2:pilot|pilot:1/28|-'))
        with self.assertRaises(LuaError):
            self.lua.execute("M.apply(3,{'',''},2,1)")  # ticks must increase

    def test_proposal_packs_by_priority_within_the_budget_and_refuses_overflow(self):
        full = ref.encode_hits([dict(CLAIM, projectile=f'{i + 1:016x}') for i in range(14)])   # 236 bytes
        hits4 = ref.encode_hits([dict(CLAIM, projectile=f'{i + 1:016x}') for i in range(4)])
        big_orders = '50' + 'ab' * 119
        self.lua.execute(f'''
          M.register('hits','hits',section('hits',{{[1]='{full}',[2]='{hits4}',[4]='{full}'}}))
          M.register('orders','orders',section('orders',{{[1]='{big_orders}',[2]='{big_orders}',[3]='{ORDERS}'}}))
          M.register('pilot','pilot',section('pilot',{{[1]='{PILOT}',[2]='{PILOT}',[3]='{PILOT}'}}))
          p1=M.proposal(1);p1b=M.proposal(1);p2=M.proposal(2);p3=M.proposal(3);p4=M.proposal(4)
        ''')
        g = self.lua.globals()
        # Tick 1: pilot 30 + orders 122 leave 84 bytes for hits: 14 claims (238) are refused, not truncated.
        self.assertEqual(g.p1, container((0x01, PILOT), (0x50, big_orders)))
        self.assertEqual(g.p1b, g.p1)  # idempotent per tick: no second call to the sections
        self.assertEqual(list(g.refused.values()), ['hits@1:overflow'])
        self.assertIn('INPUT_MUX_OVERFLOW tick=1 section=hits bytes=236 budget=84', self.logs())
        self.assertEqual(g.p2, container((0x01, PILOT), (0x48, hits4), (0x50, big_orders)))
        self.assertEqual(g.p3, container((0x01, PILOT), (0x50, ORDERS)))
        self.assertEqual(g.p4, container((0x48, full)))
        seen = list(g.seen.values())
        self.assertEqual(seen[:3], ['pilot?1:472', 'orders?1:412', 'hits?1:168'])  # budgets in hex characters
        self.assertEqual(seen.count('pilot?1:472'), 1)
        for tick, proposals in ((1, {'pilot': PILOT, 'orders': big_orders, 'hits': full}), (2, {'pilot': PILOT, 'orders': big_orders, 'hits': hits4}),
                                (4, {'hits': full})):
            text, dropped = ref.pack(proposals)
            self.assertEqual(text, g['p%d' % tick])
            self.assertEqual(dropped, ['hits'] if tick == 1 else [])
        self.lua.execute("M.set_priority({'hits','pilot','orders'})")
        self.lua.execute(f"M.sections.hits.adapter=section('hits',{{[5]='{full}'}});M.sections.pilot.adapter=section('pilot',{{[5]='{PILOT}'}})")
        self.lua.execute(f"M.sections.orders.adapter=section('orders',{{[5]='{big_orders}'}});p5=M.proposal(5)")
        # Hits first: 14 claims leave nothing, so the pilot record and the orders are refused.
        self.assertEqual(g.p5, container((0x48, full)))
        self.assertEqual(ref.pack({'pilot': PILOT, 'orders': big_orders, 'hits': full}, ('hits', 'pilot', 'orders')), (g.p5, ['pilot', 'orders']))

    def test_a_filling_section_holds_its_plain_size_and_grows_into_the_room_left_last(self):
        """The UI replay's two passes: its plain size where it stands, then the room no section after it took.
        Every other section gets the room and the bytes it had; the ui section never gets less than before."""
        hits2 = ref.encode_hits([dict(CLAIM, projectile=f'{i + 1:016x}') for i in range(2)])
        stock = '05' + '00' * 42   # a full stock section: 43 bytes, 45 with its header
        self.lua.execute(f'''
          budgets={{}}
          M.register('stock','stock',section('stock',{{[2]='{stock}'}}))
          M.register('hits','hits',section('hits',{{[1]='{hits2}'}}))
          M.register('ui','ui',{{
            reserve=function(tick,budget) budgets[#budgets+1]='reserve@'..tick..':'..budget;return tick<=3 and 166 or 0 end,
            proposal=function(tick,budget) budgets[#budgets+1]='take@'..tick..':'..budget
              return '01'..string.rep('ab',math.min(budget/2,236)-1) end}})
          p1=M.proposal(1);p1b=M.proposal(1);p2=M.proposal(2);p3=M.proposal(3);p4=M.proposal(4)
          M.register('ffi','ffi',{{reserve=function() return nil end,proposal=function(tick,budget)
            budgets[#budgets+1]='ffi@'..tick..':'..budget;return '01ff' end}})
          p5=M.proposal(5)
        ''')
        g = self.lua.globals()
        ui = lambda n: '01' + 'ab' * (n - 1)
        # tick 1: the hits section after ui keeps the 68 bytes a 166-byte ui section leaves; ui grows into the rest
        self.assertEqual(g.p1, container((0x48, hits2), (0x55, ui(240 - 2 - (2 + len(hits2) // 2) - 2))))
        self.assertEqual(g.p1b, g.p1)
        # tick 2: a full stock section: 191 bytes of room for ui, as before, all of it used; tick 3: the whole 236
        self.assertEqual(g.p2, container((0x53, stock), (0x55, ui(191))))
        self.assertEqual(g.p3, container((0x55, ui(236))))
        self.assertEqual(g.p4, '')   # nothing held: no take
        self.assertEqual(list(g.budgets.values())[:4], ['reserve@1:472', 'take@1:380', 'reserve@2:382', 'take@2:382'])
        self.assertIn('reserve@4:472', list(g.budgets.values()))
        self.assertNotIn('take@4:472', list(g.budgets.values()))
        # an adapter without a reserve this tick (nil) proposes at its place, as before
        self.assertIn('ffi@5:472', list(g.budgets.values()))
        self.assertEqual(g.p5, container((0x58, '01ff')))
        self.assertEqual(list(g.refused.values()), [])

    def test_the_octree_report_is_offered_last_and_waits_for_room(self):
        big_orders = '50' + 'ab' * 119
        hits4 = ref.encode_hits([dict(CLAIM, projectile=f'{i + 1:016x}') for i in range(4)])
        self.lua.execute(f'''
          M.register('octree','octree',section('octree',{{[1]='{OCTREE}',[2]='{OCTREE}',[3]='{OCTREE}'}}))
          M.register('orders','orders',section('orders',{{[1]='{ORDERS}',[2]='{big_orders}'}}))
          M.register('pilot','pilot',section('pilot',{{[1]='{PILOT}',[2]='{PILOT}'}}))
          M.register('hits','hits',section('hits',{{[2]='{hits4}'}}))
          p1=M.proposal(1);p2=M.proposal(2);p3=M.proposal(3)
          receipt=M.apply(4,{{p1,p2,p3}},3,1)
        ''')
        g = self.lua.globals()
        # Wire order is kind order (hits 0x48 < octree 0x4f < orders 0x50); the report is offered after the others.
        self.assertEqual(g.p1, container((0x01, PILOT), (0x4f, OCTREE), (0x50, ORDERS)))
        self.assertEqual(g.p2, container((0x01, PILOT), (0x48, hits4), (0x50, big_orders)))  # full: the report waits a tick
        self.assertIn('INPUT_MUX_OVERFLOW tick=2 section=octree bytes=20 budget=6', self.logs())
        self.assertIn('octree@2:overflow', list(g.refused.values()))
        self.assertEqual(g.p3, container((0x4f, OCTREE)))
        seen = list(g.seen.values())
        self.assertEqual(seen[:4], ['pilot?1:472', 'orders?1:412', 'hits?1:' + str(2 * (240 - 2 - 30 - 2 - len(ORDERS) // 2 - 2)),
                                    'octree?1:' + str(2 * (240 - 2 - 30 - 2 - len(ORDERS) // 2 - 2))])
        self.assertIn(f'octree@4:{OCTREE},,{OCTREE}/3/1', seen)
        self.assertIn('|octree:2/40|', g.receipt)
        for tick, proposals in ((1, {'pilot': PILOT, 'orders': ORDERS, 'octree': OCTREE}),
                                (2, {'pilot': PILOT, 'orders': big_orders, 'hits': hits4, 'octree': OCTREE}), (3, {'octree': OCTREE})):
            text, dropped = ref.pack(proposals)
            self.assertEqual(text, g['p%d' % tick])
            self.assertEqual(dropped, ['octree'] if tick == 2 else [])
        # A priority list from before the section keeps working (the report goes last); one naming it is taken as is.
        self.lua.execute("M.set_priority({'hits','pilot','orders'});a=table.concat(M.priority,',')")
        self.lua.execute("M.set_priority({'octree','hits','pilot','orders'});b=table.concat(M.priority,',')")
        self.assertEqual((g.a, g.b), ('join,save,stock,ui,ffi,hits,chat,pilot,orders,navmesh,octree,mapview,ids,hybrid',
                                      'join,save,stock,ui,ffi,navmesh,octree,hits,chat,pilot,orders,mapview,ids,hybrid'))
        # The nav mesh report may be listed too; unlisted it is offered just before the octree report.
        self.lua.execute("M.set_priority({'navmesh','hits','pilot','orders'});g=table.concat(M.priority,',')")
        self.assertEqual(g.g, 'join,save,stock,ui,ffi,navmesh,hits,chat,pilot,orders,octree,mapview,ids,hybrid')
        # Stock may be listed too; unlisted it is offered first (it flies a slot).
        self.lua.execute("M.set_priority({'pilot','stock','orders','hits'});c=table.concat(M.priority,',')")
        self.assertEqual(g.c, 'join,save,pilot,stock,ui,ffi,orders,hits,chat,navmesh,octree,mapview,ids,hybrid')
        # The hybrid record may be listed too; unlisted it comes after everything else.
        self.lua.execute("M.set_priority({'hybrid','hits','pilot','orders'});d=table.concat(M.priority,',')")
        self.assertEqual(g.d, 'join,save,stock,ui,ffi,hybrid,hits,chat,pilot,orders,navmesh,octree,mapview,ids')
        # Hot join records may be listed too; unlisted they are offered first.
        self.lua.execute("M.set_priority({'hits','pilot','orders','join'});e=table.concat(M.priority,',')")
        self.assertEqual(g.e, 'save,stock,ui,ffi,hits,chat,pilot,orders,join,navmesh,octree,mapview,ids,hybrid')
        # The chat (presentation only) may be listed too; unlisted it follows the hit claims.
        self.lua.execute("M.set_priority({'chat','hits','pilot','orders'});f=table.concat(M.priority,',')")
        self.assertEqual(g.f, 'join,save,stock,ui,ffi,chat,hits,pilot,orders,navmesh,octree,mapview,ids,hybrid')
        # The periodic save report may be listed too; unlisted it is offered first after the hot join records.
        self.lua.execute("M.set_priority({'hits','pilot','orders','save'});h=table.concat(M.priority,',')")
        self.assertEqual(g.h, 'join,stock,ui,ffi,hits,chat,pilot,orders,save,navmesh,octree,mapview,ids,hybrid')

    def test_registration_owner_tags_and_malformed_proposals_fail_closed(self):
        self.lua.execute("M.register('orders','orders',section('orders',{}))")
        for bad in ("M.register('orders','someone',section('orders',{}))", "M.register('voice','voice',section('voice',{}))",
                    "M.register('hits','Hits',section('hits',{}))", "M.register('hits','hits',{apply=1})",
                    "M.set_priority({'pilot','pilot','orders'})", "M.set_priority({'pilot','orders'})"):
            with self.subTest(bad=bad), self.assertRaises(LuaError):
                self.lua.execute(bad)
        self.lua.execute("M.register('orders','orders',section('orders',{[1]='4d01'}))")  # same owner replaces (UI reload)
        with self.assertRaises(LuaError):
            self.lua.execute('M.proposal(1)')  # an orders payload must start with 0x50
        self.assertEqual(self.lua.eval('M.names()'), 'orders/orders')


class HitCarrierTests(unittest.TestCase):
    def test_scripted_claims_ride_the_wire_and_fold_into_the_receipt(self):
        lua, K = lua_core()
        lua.execute('''
          logs={}
          A=X4LAN_INPUT_MUX_CORE.hit_carrier({slot=2,log=function(s) logs[#logs+1]=s end,script={[2]={
            [10]={{kind=2,back=1,projectile='00000000000000a1',target='0000000000176c95',point={0,0,8}},
                  {kind=1,back=0,projectile='00000000000000a2',target='0000000000176ad5',point={-8,16,0}}},
            [11]={{kind=2,back=8,projectile='00000000000000a3',target='0000000000176c95',point={1,2,3}}}}}})
          p9=A.proposal(9,472);p10=A.proposal(10,56);q10=A.queued();p11=A.proposal(11,472)
        ''')
        g = lua.globals()
        self.assertIsNone(g.p9)
        claims = ref.decode_hits(g.p10)  # budget 56 hex = 28 bytes: one claim, one stays queued
        self.assertEqual([(c['kind'], c['observe16'], c['projectile']) for c in claims], [(2, 9, '00000000000000a1')])
        self.assertEqual(g.q10, 1)
        claims = ref.decode_hits(g.p11)
        self.assertEqual([(c['kind'], c['observe16'], c['projectile']) for c in claims], [(1, 10, '00000000000000a2'), (2, 3, '00000000000000a3')])
        # at step 34 the first has waited 24 steps, the most a claim may (HIT_WINDOW), the second 31
        lua.execute(f"r=A.apply(34,{{'', '{g.p11}', '{'01' + CLAIM_HEX[:40] + '0080' + CLAIM_HEX[44:]}'}})")
        self.assertEqual(g.r, 'HITS_1|34|2/1/in/10/00000000000000a2/0000000000176ad5/-8,16,0/carried;'
                              '2/2/out/-/00000000000000a3/0000000000176c95/1,2,3/refused_far;3:refused_point')
        self.assertIn('HIT_CLAIM tick=34 2/1/in/10/00000000000000a2/0000000000176ad5/-8,16,0/carried', list(g.logs.values()))
        for bad in ("{[2]={[10]={{kind=2,back=25,projectile='00000000000000a1',target='0000000000176c95',point={0,0,8}}}}}",
                    "{[2]={[10]={{kind=3,projectile='00000000000000a1',target='0000000000176c95',point={0,0,8}}}}}",
                    "{[9]={[10]={}}}"):
            with self.subTest(script=bad), self.assertRaises(LuaError):
                lua.execute('X4LAN_INPUT_MUX_CORE.hit_carrier({slot=2,script=' + bad + '})')


class ScriptDrawsTests(unittest.TestCase):
    """The scripts' draws beside the step's check (K.draws): three clients, each with its own multiplexer, hear each other's
    parts one step later, as in a session. A game's X4 is not here: the words are given."""

    def client(self, slot, chat=False):
        lua, _K = lua_core()
        lua.globals().own = slot
        lua.execute('''
          logs={};rings={};lines={};heard={};words=1000*own;sum='00000000000000aa'
          M=X4LAN_INPUT_MUX_CORE.mux(function() end)
          D=X4LAN_INPUT_MUX_CORE.draws({read=function() if words then return words,sum end end,log=function(s) logs[#logs+1]=s end,
            rings=function(step) rings[#rings+1]=step end,apart=function() return apart end,
            chat={proposal=function() return table.remove(lines,1) end,
                  apply=function(tick,inputs) for k,hex in ipairs(inputs) do if hex~='' then heard[#heard+1]=tick..'/'..k..'/'..hex end end end}})
          M.register('chat','chat',D.adapter)
        ''')
        return lua

    def play(self, clients, steps, before=lambda step: None, start=0):
        """Steps start+1 .. steps: every client's scripts draw seven words a step, then its part goes out with its proposal."""
        blobs, receipts = [''] * len(clients), []
        for step in range(start + 1, steps + 1):
            before(step)
            said = []
            for lua in clients:
                lua.globals().step, lua.globals().blobs = step, lua.table_from(blobs)
                said.append(lua.eval('''(function() local r=M.apply(step,blobs,#blobs,own);if words then words=words+7 end
                  D.note(step);return {r,M.proposal(step)} end)()'''))
            receipts.append({r[1] for r in said})
            blobs = [r[2] for r in said]
        return receipts

    def test_alike_scripts_are_compared_and_nothing_enters_the_receipt(self):
        clients = [self.client(k) for k in (1, 2, 3)]
        receipts = self.play(clients, 601)
        for step, receipt in enumerate(receipts, 1):   # the declared state: as if nobody had sent anything
            self.assertEqual(receipt, {f'INPUTS_1|{step}|1:-,2:-,3:-'})
        for lua in clients:
            g = lua.globals()
            # each client's words begin elsewhere (one joined later): only what was drawn since the last time counts
            self.assertEqual((g.D.sent, g.D.compared, g.D.unlike, list(g.rings.values())), (29, 58, 0, [0]))
            self.assertEqual(list(g.logs.values()), ['SCRIPT_DRAWS tick=600 sent=28 compared=56 unlike=0 first=- woken=0'])

    def test_the_first_unlike_step_is_named_alike_everywhere_and_the_rings_are_written_once(self):
        clients = [self.client(k) for k in (1, 2, 3)]

        def two_words_more(step):
            if step in (47, 90):
                clients[1].globals().words += 2
        self.play(clients, 130, two_words_more)
        for lua in clients:
            g = lua.globals()
            self.assertEqual(list(g.logs.values()), [
                'SCRIPT_DRAWS_UNLIKE step=60 from=40 heard=61 slots=1,2 words=140|142 sum=000000aa|000000aa unlike=1 first=60',
                'SCRIPT_DRAWS_UNLIKE step=100 from=80 heard=101 slots=1,2 words=140|142 sum=000000aa|000000aa unlike=2 first=60'])
            self.assertEqual(list(g.rings.values()), [0, 60])
            self.assertEqual(g.D.first_row, g.logs[1])

    def test_other_scripts_with_as_many_words_are_counted_for_themselves(self):
        # a menu open on player 2's PC alone woke its listeners in the step before 40 (a real game did so at 2,578)
        clients = [self.client(k) for k in (1, 2)]

        def a_menu_then_a_word_more(step):
            clients[1].globals().sum = '00000001000000ab' if step == 40 else '00000000000000aa'
            if step == 70:
                clients[1].globals().words += 1
        self.play(clients, 45, a_menu_then_a_word_more)
        woken = 'SCRIPT_DRAWS_WOKEN step=40 from=20 heard=41 slots=1,2 words=140|140 sum=000000aa|000000ab woken=1 first=40'
        for lua in clients:
            g = lua.globals()
            self.assertEqual((list(g.logs.values()), g.D.unlike, g.D.woken, g.D.first, g.D.first_row), ([woken], 0, 1, None, woken))
        self.play(clients, 90, a_menu_then_a_word_more, start=45)
        unlike = 'SCRIPT_DRAWS_UNLIKE step=80 from=60 heard=81 slots=1,2 words=140|141 sum=000000aa|000000aa unlike=1 first=80'
        for lua in clients:
            g = lua.globals()
            self.assertEqual((list(g.logs.values()), list(g.rings.values()), g.D.first_row), ([woken, unlike], [0, 40, 80], unlike))

    def test_a_chat_line_goes_first_and_the_chat_hears_nothing_of_the_parts(self):
        clients = [self.client(k) for k in (1, 2)]
        line = '010101014869'

        def says(step):
            if step == 40:
                clients[0].execute(f"lines={{'{line}','{line}'}}")
        self.play(clients, 50, says)
        for lua in clients:
            g = lua.globals()
            self.assertEqual(list(g.heard.values()), [f'41/1/{line}', f'42/1/{line}'])
            self.assertEqual((g.D.sent, g.D.compared, g.D.unlike), (1, 1, 0))

    def test_a_mangled_part_an_old_one_and_players_apart(self):
        lua = self.client(1)
        part = '010044' + '%08x' + '0000008c' + '000000aa'
        g = lua.globals()
        for tick, hexes in ((400, ['010044', part % 380, part % 381, part % 60]), (401, ['', '', part % 420, '010044' + 'ff' * 20])):
            g.blobs = lua.table_from([ref.encode({'chat': h}) if h else '' for h in hexes])
            lua.execute(f'M.apply({tick},blobs,4,1)')
        self.assertEqual((g.D.compared, g.D.unlike, len(g.logs), len(g.heard)), (0, 0, 0, 0))
        clients = [self.client(k) for k in (1, 2)]

        def part_at_50(step):
            if step == 50:
                for c in clients:
                    c.globals().apart = True
                clients[1].globals().words += 5
        self.play(clients, 200, part_at_50)
        for c in clients:
            self.assertEqual((c.globals().D.sent, c.globals().D.unlike), (1, 0))

    def test_a_gate_without_the_count_says_nothing(self):
        clients = [self.client(k) for k in (1, 2)]
        clients[1].globals().words = None
        self.play(clients, 100)
        self.assertEqual([c.globals().D.sent for c in clients], [4, 0])
        self.assertEqual([c.globals().D.unlike for c in clients], [0, 0])


S1, S2, S3 = '000000000000a001', '000000000000a002', '000000000000a003'


class ProbeClient:
    """One synthetic client: the real probe, input multiplexer, orders core/glue and hit carrier under
    LuaJIT; a mocked gate with wire piloting (protocol 3, three clients)."""

    def __init__(self, slot, octree=False, navmesh=False, split_at=None):
        self.slot = slot
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        cfg = {'native_gate_defaults': False, 'native_gate_test': True, 'test_profile': '45841', 'slot': f'p{slot}', 'native_gate_hash': 'clock',
               'native_gate_snapshot_sha': 'a' * 64, 'port': 12345, 'token': 'c' * 32, 'native_gate_clients': 3,
               'native_gate_serial_pathing': True, 'native_gate_world_identities': True, 'native_gate_pilot_inputs': True,
               'native_gate_pilot_slots': [S1, S2, S3], 'native_gate_pilot_source': 'wire', 'native_gate_pilot_delay': 3,
               'native_gate_pilot_suppress_local': True,
               'native_gate_player_orders': True, 'native_gate_player_orders_owners': {S1: 1, S2: 2, S3: 3},
               'native_gate_player_orders_players': 3,
               'native_gate_player_orders_script': {2: {2: [{'op': 'hold', 'subject': S2}]}, 1: {3: [{'op': 'hold', 'subject': S2}]}},
               'native_gate_hit_claims': 'carry'}
        if octree:
            cfg['native_gate_nav_octree'] = 'agreed'
        if navmesh:
            cfg['native_gate_nav_mesh'] = 'async'
            cfg['native_gate_nav_mesh_release'] = 'agreed'
        lua.execute('X4LAN_CONFIG=' + json_to_lua(cfg))
        lua.execute('''X4LAN_CONFIG.native_gate_hit_claims_script={
          [2]={[2]={{kind=2,back=0,projectile='00000000000000b1',target='000000000000a003',point={0,0,8}}}},
          [3]={[3]={{kind=1,back=1,projectile='00000000000000b2',target='000000000000a003',point={0,4,0}}}}}''')
        lua.execute('''
          hashes={};logs={};proposed={};staged={};events={};loads=0;reports=0;is_menu=true
          state={active=1,boot_phase=0,issued=0,report_tick=0,rng='0'}
          X4LAN_SHA256={digest=function(data) hashes[#hashes+1]=data;return string.rep('b',64) end}
          local ids={['000000000000a001']='11',['000000000000a002']='22',['000000000000a003']='33'}
          local saved={};for s,r in pairs(ids) do saved[r]=s end
          gate={boot=function() return 0 end,poll=function() return state end,
            load_requested=function() state.boot_phase=1;return 1 end,
            report=function(tick) reports=reports+1;state.report_tick=tick;return 1 end,stop=function() state.active=0;return 1 end,
            wire=function(version,clients) return (version==3 and clients==3) and 1 or 0 end,
            propose=function(tick,blob) assert(tick==state.issued);proposed[tick]=blob;return 1 end,
            saved_identity=function(r) return saved[r] or string.rep('0',16) end,
            pilot_inputs=function(manifest,source,delay) assert(source=='wire' and delay==3);return 1 end,
            pilot_inputs_status=function() return 'armed=1' end,
            pilot_inputs_frame=function() return 'PILOT_1:'..state.issued end,
            pilot_apply=function(slot,record) staged[#staged+1]=state.issued..'/'..slot..':'..record;return 1 end,
            pilot_capture=function() return string.format('01%02x%04x',SLOT,state.issued)..string.rep('0',48) end}
          package.loadlib=function(path) assert(not path:find('fixedtick'));return function() return gate end end
          local factions={'player'}
          local ffi={cdef=function() end,typeof=function() return true end,string=function(s) return s end,new=function() return {} end,
            C={GetSaveFolderPath=function() return 'fake/45841/save' end,GetCurrentGameTime=function() return 7 end,
              IsStartmenu=function() return is_menu end,ReloadSaveList=function() end,IsSaveListLoadingComplete=function() return true end,
              GetNumAllFactions=function() return 1 end,GetAllFactions=function(buf) buf[0]='player';return 1 end,
              GetNumAllFactionShips=function() return 3 end,
              GetAllFactionShips=function(buf) buf[0]=11;buf[1]=22;buf[2]=33;return 3 end,
              GetNumAllFactionStations=function() return 0 end,GetAllFactionStations=function() return 0 end,
              IsComponentClass=function() return true end}}
          require=function(name) assert(name=='ffi');return ffi end
          DebugError=function(s) logs[#logs+1]=s end
          RegisterEvent=function() end
          AddUITriggeredEvent=function(screen,control,args) events[#events+1]=screen..'/'..control..'/'..tostring(args.head) end
          ConvertStringToLuaID=function(s) return 'L'..s end
          ConvertIDTo64Bit=function(x) return tonumber((tostring(x):gsub('^L',''))) end
          GetClusters=function() return {} end
          SetScript=function(name,fn) update=fn end
          GetSaveList=function() return {{filename='save_009'}} end
          LoadGame=function() loads=loads+1 end
        ''')
        lua.globals().SLOT = slot
        # Nav octree 'agreed' (mocked gate): this client reports W = its slot + tick (little endian u32, empty bitmap);
        # the agreement returns a receipt of exactly what it was handed, so equal receipts mean equal admitted reports.
        lua.execute('''
          octree_agreed={};octree_armed=nil
          gate.nav_octree=function(mode,delay) octree_armed=mode..':'..tostring(delay);return 1 end
          gate.nav_octree_status=function() return 'mode=agreed installed=1' end
          gate.nav_octree_row=function() return nil end
          gate.nav_octree_report=function() return string.format('%02x000000',SLOT+state.issued)..string.rep('0',32) end
          gate.nav_octree_agree=function(tick,n,payloads) octree_agreed[#octree_agreed+1]=tick..'/'..n..'/'..payloads
            return 'OCT_1|'..tick..'|'..payloads end
        ''')
        if split_at:  # sector loading on: the players are in different sectors from this step on; slot 3 asked for one more
            lua.execute(f'''gate.split_attention_state=function() return 2,(state.issued or 0)>={split_at} and 1 or 0,2 end
              local agree=gate.nav_octree_agree
              gate.nav_octree_agree=function(tick,n,payloads) return agree(tick,n,payloads)..'|'..(SLOT==3 and 'more' or '') end''')
        # Nav mesh 'agreed' release (mocked gate): slot 2 and 3 report the build taken at 801 from tick 2, slot 1 from tick 4;
        # the agreement returns the constant receipt and keeps what it was handed.
        lua.execute('''
          navmesh_agreed={};navmesh_armed=nil
          gate.nav_mesh=function(mode,model,pose,release) navmesh_armed=mode..':'..tostring(release);return 1 end
          gate.nav_mesh_status=function() return 'mode=async installed=1' end
          gate.nav_mesh_row=function() return nil end
          gate.nav_mesh_frame=function() return 'NMESH_A1:test' end
          gate.nav_mesh_window=function() return 1 end
          gate.nav_mesh_report=function() if state.issued>=(SLOT==1 and 4 or 2) then return '21030000' end end
          gate.nav_mesh_agree=function(tick,n,payloads) navmesh_agreed[#navmesh_agreed+1]=tick..'/'..n..'/'..payloads;return 'NMA_1' end
        ''')
        for source in (MUX, ORDERS_CORE, ORDERS_GLUE, PROBE):
            lua.execute(source)
        lua.execute('update();update();update()')                       # arms before loading
        lua.execute('state.boot_phase=3;is_menu=false;state.wire_version=3;state.clients=3')
        for source in (MUX, ORDERS_CORE, ORDERS_GLUE, PROBE):            # the UI reloads with the game
            lua.execute(source)

    def tick(self, tick, inputs):
        self.lua.execute(f'state.issued={tick};state.inputs={json_to_lua(inputs)};update()')
        return self.lua.globals().proposed[tick]

    def values(self, name):
        return list(self.lua.globals()[name].values())


class SplitSidesTests(unittest.TestCase):
    """Both sides of a split in one log (K.sides): clients with their own multiplexer hear each other's pieces one step later,
    as in a session. A game's X4 is not here: a client's ships are given, and printed as the gate prints them."""
    FIRST, HEARD = 100, 130          # the first unlike step, and when a game hears of it

    @staticmethod
    def rows(step, ships, held=None):
        """The gate's lines (motion_digest.h mdg_rows_text) of {key: (sum, 18 floats)}, in the order given."""
        import struct
        ships = list(ships.items())
        lines = [f'MOTION_STEP tick={step} hash=1 near={len(ships)} slice=0 spaces=1 rows={len(ships)} scope=0 tlate=0']
        for i in range(0, len(ships), 120):
            lines.append(f'MOTION_HASHES tick={step} i={i}' + ''.join(
                f' {key:x}:{0xabc0 + (0 if key else 5):x}:{total:016x}:1' for key, (total, _w) in ships[i:i + 120]))
        for key, (total, words) in ships[:held]:
            lines.append(f'MOTION_SHIP tick={step} key={key:016x} space={0xabc0 + (0 if key else 5):016x} type=7 ctl=1 flags=1 count=1 '
                         f'hash={total:016x} w=' + ''.join('%08x' % struct.unpack('<I', struct.pack('<f', w)) for w in words))
        return '\n'.join(lines) + '\n'

    @staticmethod
    def ship(total, **words):
        names = ['x', 'y', 'z'] + [f't{i}' for i in range(9)] + ['vx', 'vy', 'vz', 'wx', 'wy', 'wz']
        return total, [float(words.get(name, 1.5)) for name in names]

    def client(self, slot, ships, may=True, sums=None, marks=None, rows=None, hold=None):
        lua, _K = lua_core()
        g = lua.globals()
        g.own, g.may = slot, may
        # steps the ring no longer holds: nil
        g.ships = rows or (lambda step: self.rows(step, ships(step)) if ships(step) is not None else None)
        g.marks, g.hold = marks, hold
        g.sums = lua.table_from(sums or {'world': '00000000000000aa', 'player': 'bb'})
        lua.execute('''
          logs={};lines={};heard={}
          M=X4LAN_INPUT_MUX_CORE.mux(function(s) logs[#logs+1]=s end)
          D=X4LAN_INPUT_MUX_CORE.draws({read=function() return 0,'00000000000000aa' end,log=function(s) logs[#logs+1]=s end,
            rings=function() end,apart=function() end,
            chat={proposal=function() return table.remove(lines,1) end,
                  apply=function(tick,inputs) for k,hex in ipairs(inputs) do if hex~='' then heard[#heard+1]=tick..'/'..k..'/'..hex end end end}})
          S=X4LAN_INPUT_MUX_CORE.sides({chat=D.adapter,slot=own,hz=60,log=function(s) logs[#logs+1]=s end,may=function() return may end,
            names={'player','world'},parts=function() return sums end,ships=function(step) return ships(step) end,hold=hold,marks=marks})
          M.register('chat','chat',S.adapter)
        ''')
        return lua

    def play(self, clients, steps, before=lambda step: None, silent=()):
        """Every step: what each PC proposed in the step before is applied by all, then it proposes. Returns (the receipts, the most
        bytes of a step's pieces of all PCs)."""
        blobs, receipts, most = [''] * len(clients), set(), 0
        for step in range(1, steps + 1):
            before(step)
            said = []
            for k, lua in enumerate(clients, 1):
                g = lua.globals()
                g.step, g.blobs = step, lua.table_from(blobs)
                if step == self.HEARD and k not in silent:
                    lua.execute(f'S.begin({self.FIRST},step)')
                said.append(lua.eval('{M.apply(step,blobs,#blobs,own),D.note(step) or 0,M.proposal(step)}'))
            self.assertEqual(len({r[1] for r in said}), 1)
            receipts.add(said[0][1].split('|', 2)[2])
            blobs = [r[3] or '' for r in said]
            most = max(most, sum(len(b) // 2 for b in blobs))
        return receipts, most

    def logs(self, lua, word='SPLIT_SIDES'):
        return [row for row in lua.globals().logs.values() if row.startswith(word)]

    def fleet(self, moved=None, unlike=0x2f0a1, **words):
        """200 ships, alike on every PC but for one from step 99 on."""
        def ships(step):
            if step not in (36, 99, 100):
                return None
            fleet = {0x10000 + 977 * i: self.ship(0x1000 + i, x=i) for i in range(200)}
            fleet[unlike] = self.ship(0x77, x=5)
            if moved and step >= 99:
                fleet[unlike] = self.ship(moved, **{'x': 5, **words})
            return fleet
        return ships

    def test_every_log_names_the_ship_and_its_first_unlike_word(self):
        clients = [self.client(1, self.fleet()), self.client(2, self.fleet(0x99, vx=-3.25, wz=2)), self.client(3, self.fleet())]
        receipts, most = self.play(clients, 400)
        self.assertEqual(receipts, {'1:-,2:-,3:-'})          # the declared state: as if nobody had sent anything
        self.assertLessEqual(most, 3 * (133 + 4))
        for lua in clients:
            rows = self.logs(lua)
            self.assertRegex(rows[0], r'^SPLIT_SIDES first=100 at=\d+ slots=1,2,3 off=- gone=- missing=- unread=- parts=- ships=201\|201\|201 unlike=1 held=- left_out=-$')
            self.assertEqual(rows[1], 'SPLIT_SIDES_SHIP first=100 key=0002f0a1 p1=00000077 p2=00000099 p3=00000077')
            words = [row for row in rows if row.startswith('SPLIT_SIDES_WORD')]
            self.assertEqual(words, [
                f'SPLIT_SIDES_WORD first=100 step={step} key=000000000002f0a1 slots=1|{k} unlike={n}{word}'
                for step, unlike in ((36, False), (99, True), (100, True))
                for k, n, word in ((2, 2, ' word=speed.x 1.5|-3.25') if unlike else (2, 0, ''), (3, 0, ''))])
            own = [row for row in rows if row.startswith('SPLIT_SIDES_ROW')]
            self.assertEqual(len(own), 9)
            self.assertIn(' step=100 key=000000000002f0a1 slot=2 space=000000000000abc0 type=00000007 ctl=00000001 flags=0001 '
                          'place=5,1.5,1.5 speed=-3.25,1.5,1.5 w=40a000003fc00000', own[7])
            self.assertRegex(rows[-1], r'^SPLIT_SIDES_END first=100 at=\d+ ships=1 rows=9 silent=- sent=\d+ bytes=\d+ waited=0$')
            self.assertEqual((len(rows), len(list(lua.globals().heard.values()))), (2 + 9 + 6 + 1, 0))
        self.assertEqual(self.logs(clients[0])[:-1], self.logs(clients[2])[:-1])

    def test_nothing_is_sent_without_a_split(self):
        clients = [self.client(k, self.fleet()) for k in (1, 2)]
        self.play(clients, 125)
        for lua in clients:
            self.assertEqual((lua.globals().S.sent, self.logs(lua)), (0, []))

    def test_chat_lines_and_the_draws_go_first_and_hear_nothing_of_the_pieces(self):
        clients = [self.client(1, self.fleet()), self.client(2, self.fleet(0x99, x=7))]
        line = '010101014869'

        def says(step):
            if step == 133:
                clients[0].execute(f"lines={{'{line}','{line}'}}")
        self.play(clients, 400, says)
        for lua in clients:
            g = lua.globals()
            self.assertEqual(list(g.heard.values()), [f'134/1/{line}', f'135/1/{line}'])
            self.assertGreater(g.D.compared, 15)
            self.assertIn('SPLIT_SIDES_WORD first=100 step=100 key=000000000002f0a1 slots=1|2 unlike=1 word=place.x 5|7', self.logs(lua))

    def test_a_player_who_sends_no_reports_sends_no_ship_and_still_reads_the_others(self):
        clients = [self.client(1, self.fleet(), may=False), self.client(2, self.fleet(0x99, x=7))]
        self.play(clients, 1200)
        off, on = clients
        self.assertEqual((off.globals().S.sent, off.globals().S.bytes), (1, 1))
        self.assertRegex(self.logs(on)[0], ' slots=2 off=1 gone=- missing=- .* unlike=0 held=- left_out=-$')
        self.assertEqual(len(self.logs(on)), 1)
        self.assertRegex(self.logs(off)[0], ' slots=1,2 off=1 .* unlike=1 held=- left_out=-$')
        self.assertIn(' p1=00000077 p2=00000099', self.logs(off)[1])
        self.assertIn(' silent=2 ', self.logs(off)[-1])

    def test_a_pc_without_the_ring_and_one_that_says_nothing_are_named_and_nobody_waits_long(self):
        clients = [self.client(1, self.fleet()), self.client(2, self.fleet(0x99, x=7)), self.client(3, lambda step: None),
                   self.client(4, self.fleet())]
        self.play(clients, 1000, silent=(4,))
        for lua in clients[:2]:
            row = self.logs(lua)[0]
            self.assertRegex(row, ' slots=1,2 off=- gone=3 missing=4 .* unlike=1 held=- left_out=-$')
            self.assertLess(int(re.search(r' at=(\d+)', row)[1]), 800)
            self.assertIn(' word=place.x 5|7', ' '.join(self.logs(lua)))

    def test_a_lost_piece_and_a_mangled_one_end_nothing(self):
        import random
        dice = random.Random(7)
        clients = [self.client(1, self.fleet()), self.client(2, self.fleet(0x99, x=7)), self.client(3, self.fleet())]
        swallow = clients[1].globals()

        def loses(step):
            if step == 135:                                  # player 2's piece of this step reaches nobody
                clients[1].execute('local f=S.adapter.proposal;S.adapter.proposal=function(t,b) f(t,b);S.adapter.proposal=f end')
        self.play(clients, 1000, loses)
        self.assertGreater(swallow.S.sent, 5)
        for lua in clients:
            self.assertRegex(self.logs(lua)[0], ' slots=1,3 off=- gone=- missing=2 .* unlike=0 held=- left_out=-$')
        lua = self.client(1, self.fleet())
        lua.execute(f'S.begin({self.FIRST},130)')
        for tick in range(131, 3800):              # a minute at the most, however long somebody talks
            head = '010053' + dice.choice(('00', '01', '02', 'ff')) + '%08x' % dice.choice((100, 99, 0, 2 ** 32 - 1))
            data = ''.join(dice.choice('0123456789abcdef') for _ in range(2 * dice.randrange(0, 60)))
            part = head + '%04x%04x' % (dice.choice((0, 0, len(data) // 2)), dice.choice((len(data) // 2, 65535))) + data
            lua.globals().blobs = lua.table_from(['', ref.encode({'chat': dice.choice((part, part[:dice.randrange(6, 26) & ~1]))})])
            lua.execute(f'M.apply({tick},blobs,2,1)')
        self.assertEqual([row for row in self.logs(lua) if 'ERROR' in row], [])
        self.assertTrue(lua.globals().S.done)

    def test_a_step_with_more_ships_than_fit_is_cut_and_only_what_all_sent_is_compared(self):
        def many(moved, more):
            def ships(step):
                fleet = {16 * i: self.ship(i, x=i) for i in range(1, 6001 + more)}
                fleet[16 * 40] = self.ship(moved, x=moved)
                return fleet if step == 100 else None
            return ships
        clients = [self.client(1, many(1, 0)), self.client(2, many(2, 500))]
        self.play(clients, 900)
        for lua in clients:
            rows = self.logs(lua)
            self.assertRegex(rows[0], r' ships=6000\(cut\)\|6500\(cut\) unlike=1 held=- left_out=-$')
            self.assertIn(' key=00000280 ', rows[1])
            self.assertIn(' word=place.x 1|2', ' '.join(rows))
            self.assertLess(lua.globals().S.bytes, 65536)
            self.assertLess(int(re.search(r' at=(\d+)', rows[-1])[1]), 600)

    def test_a_refused_piece_goes_again(self):
        clients = [self.client(1, self.fleet()), self.client(2, self.fleet(0x99, x=7))]

        def refuses(step):
            if step in (131, 134):
                clients[0].execute('local f=S.adapter.proposal;S.adapter.proposal=function(t,b) f(t,b);S.adapter.refused(t);S.adapter.proposal=f end')
        self.play(clients, 400, refuses)
        for lua in clients:
            self.assertRegex(self.logs(lua)[0], ' slots=1,2 .* missing=- .* unlike=1 held=- left_out=-$')

    def test_a_slice_watchs_rows_are_not_compared(self):
        def rows(value):                                     # the reader's other bank (flag 100): unlike by its nature
            return lambda step: self.rows(step, {16: self.ship(5)}).replace(f'{5:016x}:1\n', f'{5:016x}:1 10:abc5:{value:016x}:100\n')
        clients = [self.client(k, None, rows=rows(k)) for k in (1, 2)]
        self.play(clients, 300)
        for lua in clients:
            self.assertRegex(self.logs(lua)[0], ' ships=1\\|1 unlike=0 ')

    def test_a_ship_without_a_number_goes_by_its_place(self):
        clients = [self.client(1, lambda step: {0: self.ship(5, x=1)}), self.client(2, lambda step: {0: self.ship(6, x=2)})]
        self.play(clients, 300)
        for lua in clients:
            self.assertIn('SPLIT_SIDES_SHIP first=100 key=0000abc5 p1=00000005 p2=00000006', self.logs(lua))
            self.assertIn(' word=place.x 1|2', ' '.join(self.logs(lua)))

    def test_the_marks_of_the_last_updates_come_along_where_the_gate_keeps_them(self):
        asked = []

        def marks(slot):
            def lines(key, first, last):
                asked.append((slot, clients[slot - 1].globals().step, key, first, last))
                return ''.join(f'UPDATE_MARK tick={t} key={key} class={2 if t > 50 else 0} sums=' +
                               '.'.join('%x' % (0x100 * slot if t >= 96 and i == 4 else i) for i in range(25)) + '\n'
                               for t in range(first, last + 1))
            return lines

        def three(slot):                                     # a third ship, unlike too
            def ships(step):
                fleet = self.fleet(0x77 + slot, x=slot)(step)
                return fleet and {**fleet, 0x31337: self.ship(slot, y=slot)}
            return ships
        clients = [self.client(k, three(k), marks=marks(k), hold=lambda: 131, may=k < 3) for k in (1, 2, 3)]
        self.play(clients, 900)
        # one ship a step, each PC its own, near ships from ten steps before the split
        self.assertEqual({(slot, key, first, last) for slot, _step, key, first, last in asked},
                         {(k, key, 90, 102) for k in (1, 2, 3) for key in ('000000000002f0a1', '0000000000031337')})
        self.assertEqual(len({(slot, step) for slot, step, *_ in asked}), 6)
        for k, lua in enumerate(clients, 1):
            rows = self.logs(lua)
            self.assertRegex(rows[0], ' slots=%s off=3 .* unlike=2 held=131 left_out=-$' % ('1,2,3' if k == 3 else '1,2'))
            told = self.logs(lua, 'SPLIT_SIDES_MARK ')
            self.assertEqual(len(told), 2 * 10 * (3 if k == 3 else 2))     # the newest ten of a ship on each PC
            self.assertEqual([row for row in rows if 'MARK_UNLIKE' in row],
                             [f'SPLIT_SIDES_MARK_UNLIKE first=100 step=96 key={key} slots=1|2 places=5' for key in ('0002f0a1', '00031337')])
            self.assertIn(' silent=- ', rows[-1])

    def test_the_rows_come_through_the_reports_cleaning(self):
        from lockstep.launcher import report
        clients = [self.client(1, self.fleet()), self.client(2, self.fleet(0x99, x=7))]
        self.play(clients, 400)
        text = ''.join(f'[=ERROR=] 1.00 NATIVE_GATE {row}\n' for row in self.logs(clients[0]))
        self.assertEqual(report.Scrubber(user_names=['alice'], pc_names=['ALICE-PC'], home='C:\\Users\\alice').apply(text), text)

    def page(self, slot, ships, send='true', extra=''):
        """The page's own block and its caller (the desync record), with the ships' lines and the step's parts given."""
        lua, _K = lua_core()
        g = lua.globals()
        g.own, g.ships = slot, lambda step, *_: self.rows(step, ships(step)) if ships(step) is not None else None
        lua.execute(f'''
          logs={{}};wire3=true;cfg={{native_gate_split_sides={send},native_gate_desync_record=true,slot='p'..own}}
          X4LAN_NATIVE_INPUTS=X4LAN_INPUT_MUX_CORE.mux(function(s) logs[#logs+1]=s end)
          function input_section(name,owner,adapter) X4LAN_NATIVE_INPUTS.register(name,owner,adapter) end
          gate={{motion_digest_status=function() return 'near=1 docked=0 out=7 bays=2' end,motion_digest_rows=ships,sha256=function(s) return X4LAN_SHA(s) end}};{extra}
          ticklog={{motion_on=true,motion_armed=true,last=130,DESYNC={{parts=600,after=120,first_whole=10}},MOTION_LOOKS={{-64,64,128}},parts_ring={{}},
            write=function(s) logs[#logs+1]=s end,emit=function() end,motion_rows=function() return {{}} end,
            rid_ring_live=function() return false end,
            update_marks=function() end,route_marks=function() end,marks_short=function() end}}   -- their own tests: test_native_gate_desync_rid_ring.py
        ''')
        import hashlib
        g.X4LAN_SHA = lambda text: hashlib.sha256(text.encode()).hexdigest()
        lua.execute('\n'.join(re.search(rf'^{start}.*?{end}$', PROBE, re.S | re.M).group(0) for start, end in (
            (r'ticklog\.PART_NAMES=', r''), (r'function ticklog\.format_parts\(', '^end'), (r'function ticklog\.desync_row\(', '^end'),
            (r'if cfg\.native_gate_split_sides and ', '^end'), (r'function ticklog\.desync_record\(', '^end'))))
        lua.execute(f"ticklog.parts_ring[100]={{tick=100,data='alike|own{slot}|',parts={{6,12}},hash=string.rep('0',64)}}")
        return lua

    def test_the_page_begins_it_from_the_desyncs_record(self):
        pages = [self.page(1, self.fleet()), self.page(2, self.fleet(0x99, x=7), "'hear'"), self.page(3, self.fleet(0x99, x=7))]
        blobs = [''] * 3
        for step in range(1, 1000):
            said = []
            for k, lua in enumerate(pages, 1):
                lua.globals().step, lua.globals().blobs = step, lua.table_from(blobs)
                if step == 131:
                    lua.execute('ticklog.desync_record(100);ticklog.desync_record(101)')
                said.append(lua.eval('{X4LAN_NATIVE_INPUTS.apply(step,blobs,3,own),X4LAN_NATIVE_INPUTS.proposal(step)}')[2] or '')
            blobs = said
        for k, lua in enumerate(pages, 1):
            rows = self.logs(lua)
            self.assertEqual(rows[0], f'SPLIT_SIDES_ARMED sends={0 if k == 2 else 1}')
            self.assertRegex(rows[1], f' slots={"1,2,3" if k == 2 else "1,3"} off=2 gone=- missing=- unread=- parts=pilot ships=.* unlike=1 held=- left_out=7$')
            self.assertIn('SPLIT_SIDES_WORD first=100 step=100 key=000000000002f0a1 slots=1|3 unlike=1 word=place.x 5|7', rows)
            self.assertFalse([row for row in rows if 'ERROR' in row])

    def test_floats(self):
        import struct
        lua, K = lua_core()
        for value in (0.0, 1.5, -3.25, 1e-42, 6.1e-39, 3.4e38, -1e-6, 123456.789):
            word = struct.unpack('<I', struct.pack('<f', value))[0]
            self.assertEqual(K.float('%08x' % word), struct.unpack('<f', struct.pack('<I', word))[0])


class ProbeThreeClientTests(unittest.TestCase):
    def test_nav_octree_reports_ride_the_blob_between_hits_and_orders_and_agree_identically(self):
        clients = [ProbeClient(k, octree=True) for k in (1, 2, 3)]
        inputs, blobs = ['', '', ''], {}
        for tick in range(1, 6):
            blobs[tick] = [c.tick(tick, inputs) for c in clients]
            inputs = blobs[tick]
        for c in clients:
            logs = c.values('logs')
            self.assertFalse(any('ERROR' in line for line in logs), [line for line in logs if 'ERROR' in line])
            self.assertTrue(any('INPUT_SECTION ARMED section=octree owner=octree' in line for line in logs))
            self.assertTrue(any(line.endswith('NAV_OCTREE_ARMED mode=agreed') for line in logs))
            self.assertEqual(c.lua.globals().octree_armed, 'agreed:0')
        # Slot 2's tick-2 blob: pilot, hits, the octree report, orders, in kind order.
        self.assertEqual(list(ref.decode(blobs[2][1])), ['pilot', 'hits', 'octree', 'orders'])
        self.assertEqual(blobs[2][1][:4] + blobs[2][1][4:6], '4d0101')
        self.assertEqual(ref.decode(blobs[2][1])['octree'], '04000000' + '0' * 32)
        self.assertEqual(ref.decode(blobs[4][0]), {'pilot': '01010004' + '0' * 48, 'octree': '05000000' + '0' * 32})
        # Every client handed the gate the same admitted reports and folded the same receipt into its digest.
        agreed = [c.values('octree_agreed') for c in clients]
        self.assertTrue(all(a == agreed[0] for a in agreed))
        self.assertEqual(agreed[0][1], '2/3/' + ','.join(f'{k + 1:02x}000000' + '0' * 32 for k in (1, 2, 3)))
        hashes = [[h for h in c.values('hashes') if h.startswith('CLOCK_ONLY_1')] for c in clients]
        self.assertTrue(all(h == hashes[0] for h in hashes))
        self.assertIn('|octree:3/60|OCT_1|2|', hashes[0][1])

    def test_with_sector_loading_on_the_octrees_are_agreed_on_until_the_players_part(self):
        clients = [ProbeClient(k, octree=True, split_at=3) for k in (1, 2, 3)]
        inputs, blobs = ['', '', ''], {}
        for tick in range(1, 7):
            blobs[tick] = [c.tick(tick, inputs) for c in clients]
            inputs = blobs[tick]
        for c in clients:
            logs = c.values('logs')
            self.assertFalse(any('ERROR' in line for line in logs), [line for line in logs if 'ERROR' in line])
            self.assertTrue(any('SPLIT_ATTENTION_DIGEST_ACTIVE tick=3 split=1' in line for line in logs))
            self.assertEqual(c.lua.globals().octree_armed, 'agreed:0')
        agreed = [c.values('octree_agreed') for c in clients]
        self.assertTrue(all(a == agreed[0] for a in agreed))
        self.assertTrue(agreed[0][1].startswith('2/3/02000000'))
        # The step after the split and every later one end the agreement; nobody reports any more.
        self.assertEqual(agreed[0][3:], ['4/3/apart', '5/3/apart', '6/3/apart'])
        self.assertIn('octree', ref.decode(blobs[2][0]))
        self.assertNotIn('octree', ref.decode(blobs[5][0]))
        # A PC that asked for other octrees before the split showed is no reason to stop the game.
        hashes = [[h for h in c.values('hashes') if h.startswith('CLOCK_ONLY_1')] for c in clients]
        self.assertTrue(all(h == hashes[0] for h in hashes))
        self.assertFalse(any('OCT_1' in h for h in hashes[0]))


    def test_nav_mesh_reports_ride_the_blob_before_the_octree_report_and_agree_identically(self):
        clients = [ProbeClient(k, octree=True, navmesh=True) for k in (1, 2, 3)]
        inputs, blobs = ['', '', ''], {}
        for tick in range(1, 6):
            blobs[tick] = [c.tick(tick, inputs) for c in clients]
            inputs = blobs[tick]
        for c in clients:
            logs = c.values('logs')
            self.assertFalse(any('ERROR' in line for line in logs), [line for line in logs if 'ERROR' in line])
            self.assertTrue(any('INPUT_SECTION ARMED section=navmesh owner=navmesh' in line for line in logs))
            self.assertTrue(any(line.endswith('NAV_MESH_ARMED mode=async release=agreed') for line in logs))
            self.assertEqual(c.lua.globals().navmesh_armed, 'async:agreed')
        # Slot 2's tick-2 blob: pilot, hits, the nav mesh report, the octree report, orders, in kind order.
        self.assertEqual(list(ref.decode(blobs[2][1])), ['pilot', 'hits', 'navmesh', 'octree', 'orders'])
        self.assertEqual(ref.decode(blobs[2][1])['navmesh'], '21030000')
        self.assertNotIn('navmesh', ref.decode(blobs[3][0]))
        self.assertEqual(ref.decode(blobs[4][0])['navmesh'], '21030000')
        # Every client handed the gate the same admitted reports; the receipt carries the section and its constant receipt.
        agreed = [c.values('navmesh_agreed') for c in clients]
        self.assertTrue(all(a == agreed[0] for a in agreed))
        self.assertEqual(agreed[0][1], '2/3/,,')
        self.assertEqual(agreed[0][2], '3/3/,21030000,21030000')
        hashes = [[h for h in c.values('hashes') if h.startswith('CLOCK_ONLY_1')] for c in clients]
        self.assertTrue(all(h == hashes[0] for h in hashes))
        self.assertIn('|navmesh:2/8|NMA_1|octree:3/60|OCT_1|3|', hashes[0][2])

    def test_with_sector_loading_the_nav_mesh_reports_ride_in_the_form_for_players_apart(self):
        clients = [ProbeClient(k, navmesh=True, split_at=1) for k in (1, 2, 3)]
        inputs = ['', '', '']
        for tick in range(1, 6):
            inputs = [c.tick(tick, inputs) for c in clients]
        for c in clients:
            logs = c.values('logs')
            self.assertFalse(any('ERROR' in line for line in logs), [line for line in logs if 'ERROR' in line])
            self.assertTrue(any('INPUT_SECTION ARMED section=navmesh owner=navmesh' in line for line in logs))
            self.assertTrue(any(line.endswith('what=navmesh from=async/agreed to=async/apart') for line in logs))
            self.assertEqual(c.lua.globals().navmesh_armed, 'async:apart')
        agreed = [c.values('navmesh_agreed') for c in clients]
        self.assertTrue(all(a == agreed[0] for a in agreed))
        self.assertEqual(agreed[0][2], '3/3/,21030000,21030000')

    def test_pilot_orders_and_hit_claims_share_one_blob_per_slot_on_three_clients(self):
        clients = [ProbeClient(k) for k in (1, 2, 3)]
        inputs, blobs = ['', '', ''], {}
        for tick in range(1, 8):
            blobs[tick] = [c.tick(tick, inputs) for c in clients]
            inputs = blobs[tick]
        for c in clients:
            logs = c.values('logs')
            self.assertFalse(any('ERROR' in line for line in logs), [line for line in logs if 'ERROR' in line])
            self.assertTrue(any('INPUT_SECTION ARMED section=pilot owner=pilot' in line for line in logs))
            self.assertTrue(any('INPUT_SECTION ARMED section=orders owner=orders' in line for line in logs))
            self.assertTrue(any('INPUT_SECTION ARMED section=hits owner=hits' in line for line in logs))
        # Tick 2: slot 2's blob holds all three sections; slot 3's tick 3 pilot + hits; the rest pilot alone.
        self.assertEqual(sorted(ref.decode(blobs[2][1])), ['hits', 'orders', 'pilot'])
        self.assertEqual(sorted(ref.decode(blobs[3][0])), ['orders', 'pilot'])
        self.assertEqual(sorted(ref.decode(blobs[3][2])), ['hits', 'pilot'])
        self.assertEqual(ref.decode(blobs[4][0]), {'pilot': '01010004' + '0' * 48})  # legacy pilot form
        # Every client hashed the same declared data every tick and staged every slot's record.
        hashes = [[h for h in c.values('hashes') if h.startswith('CLOCK_ONLY_1')] for c in clients]
        self.assertEqual(len(hashes[0]), 7)
        self.assertTrue(all(h == hashes[0] for h in hashes))
        self.assertIn('INPUTS_1|3|1:pilot,2:pilot+hits+orders,3:pilot|pilot:3/84|-|hits:1/28|HITS_1|3|2/1/out/2/00000000000000b1/'
                      '000000000000a003/0,0,8/carried|orders:1/', hashes[0][2])
        staged = [c.values('staged') for c in clients]
        self.assertTrue(all(s == staged[0] for s in staged))
        self.assertIn('3/2:01020002' + '0' * 48, staged[0])
        # Orders: slot 2 holds its own ship (applied at 2+3), slot 1 holds slot 2's ship (refused at 3+3).
        for c in clients:
            self.assertEqual(c.values('events'), [f'X4LAN_PlayerOrders/Apply/tick=5 slot=2 op=hold subject={S2} target=-'])
            self.assertTrue(any(f'PLAYER_ORDER_APPLIED tick=6 slot=1 op=hold subject={S2} target=- result=refused_not_owner' in line
                                for line in c.values('logs')))
            self.assertTrue(any('HIT_CLAIM tick=4 3/1/in/2/00000000000000b2/000000000000a003/0,4,0/carried' in line for line in c.values('logs')))


class BuilderTests(unittest.TestCase):
    BASE = '''X4LAN_CONFIG.enabled = false
X4LAN_CONFIG.native_gate_test = true
X4LAN_CONFIG.native_gate_hash = "battle"
X4LAN_CONFIG.slot = "@X4LANE_SLOT@"
X4LAN_CONFIG.native_gate_snapshot_sha = "%s"
X4LAN_CONFIG.native_gate_snapshot_fixture = {'0000000000176a13'}
X4LAN_CONFIG.native_gate_serial_pathing = true
X4LAN_CONFIG.native_gate_world_identities = true
X4LAN_CONFIG.native_gate_bullet_rng = true
X4LAN_CONFIG.native_gate_nav_rng = true
X4LAN_CONFIG.native_gate_agent_rng = true
X4LAN_CONFIG.native_gate_ship_rng = true
X4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@
''' % ('7' * 64)

    def make_base(self, root, extra='', files=('ui/native_gate_probe.lua',)):
        base = root / 'base'
        for d in ('ui', 'native', 'md'):
            (base / d).mkdir(parents=True, exist_ok=True)
        (base / 'ui/config.lua.append').write_text(self.BASE + extra)
        (base / 'ui/native_gate_probe.lua').write_text('-- probe\n')
        (base / 'native/x4lan_gate_64.dll').write_bytes(b'dll')
        (base / 'ui.xml.files').write_text('\n'.join(files) + '\n')
        return base

    def test_sandbox_keeps_a_scripted_orders_block_next_to_wire_piloting(self):
        orders = ('X4LAN_CONFIG.native_gate_player_orders = true\nX4LAN_CONFIG.native_gate_player_orders_players = 2\n'
                  'X4LAN_CONFIG.native_gate_player_orders_owners = {["00000000000ae79c"]=1}\n')
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            base = self.make_base(root, orders, ('ui/native_gate_player_orders_core.lua', 'ui/native_gate_player_orders.lua', 'ui/native_gate_probe.lua'))
            with contextlib.redirect_stdout(io.StringIO()):
                sandbox.main(['overlay', '--base', str(base), '--out', str(root / 'out')])
            text = (root / 'out/ui/config.lua.append').read_text()
            self.assertIn('X4LAN_CONFIG.native_gate_player_orders = true', text)
            self.assertIn("X4LAN_CONFIG.native_gate_pilot_source = 'wire'", text)
            self.assertEqual((root / 'out/ui.xml.files').read_text().split()[0], 'ui/native_gate_inputs_core.lua')
            self.assertTrue((root / 'out/ui/native_gate_inputs_core.lua').is_file())
            for extra, files, message in (
                    (orders + 'X4LAN_CONFIG.native_gate_player_orders_capture = true\n', None, 'capture'),
                    (orders.replace('players = 2', 'players = 3'), None, '"players": 2'),
                    (orders, ('ui/native_gate_probe.lua',), 'native_gate_player_orders.lua')):
                with self.subTest(message=message), tempfile.TemporaryDirectory() as e:
                    bad = self.make_base(Path(e), extra, files or ('ui/native_gate_player_orders.lua', 'ui/native_gate_probe.lua'))
                    with self.assertRaises(ValueError) as caught:
                        sandbox.build_overlay(sandbox.build_parser().parse_args(['overlay', '--base', str(bad), '--out', str(Path(e) / 'o')]))
                    self.assertIn(message, str(caught.exception))

    def test_main_builder_adds_the_multiplexer_to_protocol_3_overlays(self):
        builder = __import__('build_native_gate_overlay')
        from unittest import mock
        with tempfile.TemporaryDirectory() as d:
            dll = Path(d) / 'gate.dll'
            dll.write_bytes(b'dll')
            for extra, expected in (([], False), (['--session-clients'], True)):
                out = Path(d) / f'out{len(extra)}'
                with mock.patch('sys.argv', ['build', '--gate-dll', str(dll), '--mode', 'clock', '--fixedtick-dll', str(dll), '--out', str(out), *extra]):
                    builder.main()
                files = (out / 'ui.xml.files').read_text().split()
                self.assertEqual('ui/native_gate_inputs_core.lua' in files, expected)
                self.assertEqual((out / 'ui/native_gate_inputs_core.lua').is_file(), expected)
                if expected:
                    self.assertLess(files.index('ui/native_gate_inputs_core.lua'), files.index('ui/native_gate_probe.lua'))

    def test_players_builder_runs_orders_with_human_pilots(self):
        args = players.defaults(players.build_parser().parse_args(['config', '--players', '3', '--mode', 'factions', '--orders', 'demo']))
        lines, plan, orders = players.config_block(args)
        self.assertIn("X4LAN_CONFIG.native_gate_pilot_source = 'wire'", lines)
        self.assertIn('X4LAN_CONFIG.native_gate_player_orders = true', lines)
        self.assertEqual(json.loads(json.dumps(orders))['ownership'], 'faction')


if __name__ == '__main__':
    unittest.main()
