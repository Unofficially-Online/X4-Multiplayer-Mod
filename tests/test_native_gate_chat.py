"""Chat between the players (native_gate_chat): the text rules and the wire (Lua core vs the Python reference), the
section through the real input multiplexer (presentation only: the receipt, so the declared digest, is byte for byte the
one without chat), three synthetic clients running the real probe (the same lines at the same tick everywhere, the same
digests with and without chat), the join package's history, the HUD box and its edit box against a stand-in for X4's
widgets (tests/x4_widget_fake.py) and view helper, the test ops, and the launcher's chat.log.

LuaJIT under lupa with mocked engines: this proves the code paths and the data, not X4's drawing or its keyboard."""
import random
import sys
import tempfile
import unittest
from pathlib import Path

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_gate_chat as ref  # noqa: E402
import native_gate_defaults as defaults  # noqa: E402
import native_gate_inputs as mux_ref  # noqa: E402
from lockstep.launcher import chatlog, extension  # noqa: E402
from x4_widget_fake import WIDGETS  # noqa: E402

CORE = (DEV / 'native_gate_chat_core.lua').read_text(encoding='utf-8')
CHAT = (DEV / 'native_gate_chat.lua').read_text(encoding='utf-8')
MUX = (DEV / 'native_gate_inputs_core.lua').read_text(encoding='utf-8')
PROBE = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
REPLAY = (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')


def items(t):
    return [t[i] for i in range(1, len(t) + 1)] if t is not None else []


def chat_texts(x):
    """Every line of a FakeX4's chat history, its segments joined."""
    return items(x.lua.eval('''(function() local o={} for _,l in ipairs(X4LAN_CHAT.lines) do
      local s={} for _,p in ipairs(l.segments) do s[#s+1]=p[1] end o[#o+1]=table.concat(s) end return o end)()'''))


def core(encoding='UTF-8'):
    lua = LuaRuntime(unpack_returned_tuples=True, encoding=encoding)
    lua.execute(CORE)
    return lua, lua.globals().X4LAN_CHAT_CORE


CORPUS = [
    'hello', '  spaced   out  ', 'tab\there\nnew\r\nline', 'esc \x1b[icon]x\x1bX colour', 'bell\x07 del\x7f c1\u0085\u009b',
    'zero​width‍ bidi‮evil‬ iso⁦x⁩ bom﻿', 'private  use', 'text {1001,2} ref { 12 , -3 } {a,1}',
    'émoji 🚀 ok ✓ Ω', 'a' * 250, 'ä' * 250, '🚀' * 120, '', '   ', '\x1b\x1b', 'nonchar ﷐￿\U0001fffe end',
    'line sep para', 'nbsp here', 'end space ',
]
NAMES = ['Vex', 'Bob: [admin] *x*', '<script>(x){y}', '  Lior  ', 'ä' * 30, '\x1b', 'A‮B', 'Player 1']


class TextRulesTests(unittest.TestCase):
    def test_lua_and_python_clean_alike(self):
        lua, K = core()
        for text in CORPUS:
            with self.subTest(text=text[:20]):
                self.assertEqual(K.clean(text), ref.clean(text))
        for name in NAMES:
            with self.subTest(name=name):
                self.assertEqual(K.clean_name(name), ref.clean_name(name))

    def test_lua_and_python_clean_random_bytes_alike(self):
        lua, K = core(encoding=None)
        rng = random.Random(7)
        alphabet = [bytes([b]) for b in range(256)] + [c.encode('utf-8') for c in 'äé🚀‮​{},1 ']
        for _ in range(400):
            data = b''.join(rng.choice(alphabet) for _ in range(rng.randrange(0, 60)))
            with self.subTest(data=data[:16]):
                self.assertEqual(K.clean(data), ref.clean(data).encode('utf-8'))

    def test_what_a_line_keeps_and_loses(self):
        self.assertEqual(ref.clean('  hi\tthere\x1b[icon]\x07  {1001,2} ok​‮ end  '), 'hi there[icon] (1001,2) ok end')
        self.assertEqual(len(ref.clean('a' * 250)), 200)
        self.assertEqual(len(ref.clean('🚀' * 120).encode('utf-8')), 400)   # 100 rockets: the byte bound first
        self.assertEqual(ref.clean('\x1b\x1b'), '')
        self.assertEqual(ref.clean_name('Bob: [admin] *x*'), 'Bob admin x')
        self.assertEqual(len(ref.clean_name('ä' * 30)), 24)
        for text in CORPUS:
            cleaned = ref.clean(text)
            self.assertFalse(any(ord(c) < 32 or ord(c) == 0x7f or 0x80 <= ord(c) <= 0x9f for c in cleaned), text)
            self.assertNotIn('\x1b', cleaned)
            self.assertNotRegex(cleaned, r'\{ *-?[0-9]+ *, *-?[0-9]+ *\}')

    def test_log_fields_have_no_space_and_read_back(self):
        lua, K = core()
        for text in CORPUS + NAMES:
            field = K.pct(text)
            self.assertEqual(field, ref.pct(text))
            self.assertNotIn(' ', field)
            self.assertEqual(chatlog.text(field), text)


class WireTests(unittest.TestCase):
    def test_messages_and_parts_alike_in_lua_and_python(self):
        lua, K = core()
        for kind, name, text in (('say', 'Vex', 'Hello there, ready?'), ('me', 'Lior', 'waves'), ('name', 'Kael', ''),
                                 ('respawn', 'Mira', ''), ('home', 'Mira', ''), ('say', 'ä' * 24, '🚀' * 100), ('say', 'Bob', 'x' * 200)):
            with self.subTest(kind=kind, text=text[:10]):
                message = K.encode_message(kind, name, text)
                self.assertEqual(message, ref.encode_message(kind, name, text))
                parts = items(K.parts(9, message))
                self.assertEqual(parts, ref.parts(9, message))
                self.assertTrue(all(len(p) // 2 <= ref.PART_HEAD + ref.PART_DATA for p in parts))
                self.assertEqual(ref.join_parts(parts), {'kind': kind, 'name': ref.clean_name(name), 'text': '' if kind in ref.BODYLESS else ref.clean(text)})
                for p in parts:
                    self.assertEqual(dict(K.decode_part(p)), ref.decode_part(p))

    def test_refusals_alike(self):
        lua, K = core()
        for part, why in (('02010101' + '00', 'chat_version'), ('01010201' + '00', 'part_field'), ('01000101' + '00', 'part_field'),
                          ('0101010d' + '00', 'part_field'), ('01010101', 'part_length'), ('01010101' + '00' * 49, 'part_length'),
                          ('0g', 'encoding')):
            with self.subTest(part=part):
                self.assertEqual(K.decode_part(part), (None, why))
                with self.assertRaises(ref.Refused) as error:
                    ref.decode_part(part)
                self.assertEqual(str(error.exception), why)
        for message, why in (('09', 'message_length'), ('0703' + '414243', 'message_kind'), ('0603' + '414243', 'message_empty'), ('0105' + '41', 'message_length'),
                             ('0100' + '41', 'message_name'), ('0103' + '414243', 'message_empty'), ('0303' + '414243' + '42', 'message_text'),
                             ('0403' + '414243' + '42', 'message_text'), ('0503' + '414243' + '42', 'message_text')):
            with self.subTest(message=message):
                self.assertEqual(K.decode_message(message), (None, why))
                with self.assertRaises(ref.Refused) as error:
                    ref.decode_message(message)
                self.assertEqual(str(error.exception), why)
        self.assertEqual(K.encode_message('say', 'Vex', '\x1b\x07'), (None, 'empty'))
        self.assertEqual(K.encode_message('say', '***', 'hi'), (None, 'name'))

    def test_a_receiver_cleans_whatever_a_changed_client_sent(self):
        lua, K = core()
        raw = '01' + '03' + b'V\x1bx'.hex() + 'hi\x1b[icon]\x07 there {1001,2}'.encode().hex()
        m = K.decode_message(raw)
        self.assertEqual((m.name, m.text), ('Vx', 'hi[icon] there (1001,2)'))


class SectionTests(unittest.TestCase):
    """Sections of three clients through the real multiplexer, each blob shared as the relay would."""

    def setUp(self):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(MUX)
        lua.execute(CORE)
        lua.execute('''
          logs={{},{},{}};entries={{},{},{}};clock=0
          C={};M={}
          for k=1,3 do
            C[k]=X4LAN_CHAT_CORE.section{slot=k,clients=3,tick_hz=30,log=function(t) table.insert(logs[k],t) end,
              on_entry=function(e) table.insert(entries[k],e.tick..'/'..e.slot..'/'..e.kind..'/'..e.name..'/'..e.text) end,
              now=function() return clock end}
            M[k]=X4LAN_INPUT_MUX_CORE.mux(function(t) table.insert(logs[k],t) end)
            -- a simulation section of every slot beside the chat: 60 bytes every tick (stock-sized)
            M[k].register('stock','stock',{apply=function(tick,inputs) return 'STOCK|'..tick..'|'..table.concat(inputs,',') end,
              proposal=function(tick) return '05'..string.rep('ab',59) end})
            M[k].register('chat','chat',C[k])
          end
          blobs={}
          function step(tick)
            local b={}
            for k=1,3 do b[k]=M[k].proposal(tick) end
            blobs[tick]=b
            local r={}
            for k=1,3 do r[k]=M[k].apply(tick+2,b,3,k) end
            return r[1],r[2],r[3]
          end
        ''')
        self.g = lua.globals()

    def run_ticks(self, first, last):
        receipts = []
        for t in range(first, last + 1):
            r = self.lua.eval(f'{{step({t})}}')
            receipts.append(items(r))
        return receipts

    def entries(self, k):
        return items(self.g.entries[k])

    def logs(self, k):
        return items(self.g.logs[k])

    def test_every_client_gets_every_line_at_the_same_tick_and_the_receipt_never_shows_it(self):
        lua = self.lua
        self.assertEqual(lua.eval("{C[2].say('say','Hello from two, '..string.rep('long ',30),'Vex')}")[1], True)
        self.assertEqual(lua.eval("{C[3].say('me','waves','Lior')}")[1], True)
        receipts = self.run_ticks(1, 12)
        self.assertEqual(self.entries(1), self.entries(2))
        self.assertEqual(self.entries(1), self.entries(3))
        self.assertEqual(len(self.entries(1)), 2)
        self.assertEqual(self.entries(1)[0], '3/3/me/Lior/waves')   # proposed at tick 1, applied at 3
        self.assertIn('/2/say/Vex/Hello from two, long long', self.entries(1)[1])
        # The receipt (the digest data): identical on every client and with no trace of the chat.
        for r in receipts:
            self.assertEqual(r[0], r[1])
            self.assertEqual(r[0], r[2])
            self.assertNotIn('chat', r[0])
        self.assertRegex(receipts[0][0], r'^INPUTS_1\|3\|1:stock,2:stock,3:stock\|stock:3/180\|STOCK\|3\|')
        # Every blob stays within the 240 bytes of a slot and always holds the simulation's section (packed first; the chat
        # part goes in the room left), in wire order: chat (0x43) before stock (0x53).
        for tick, b in self.g.blobs.items():
            for blob in items(b):
                self.assertLessEqual(len(blob) // 2, 240)
                self.assertIn(list(mux_ref.decode(blob)), (['stock'], ['chat', 'stock']))
        self.assertIn('chat', mux_ref.decode(self.g.blobs[1][2]))

    def test_the_receipt_is_the_one_without_chat(self):
        lua = self.lua
        with_chat = []
        lua.execute("C[1].say('say','one','A');C[2].say('say','two','B');C[3].say('say','three','C')")
        with_chat = self.run_ticks(1, 6)
        lua.execute('''
          for k=1,3 do
            M[k]=X4LAN_INPUT_MUX_CORE.mux(function() end)
            M[k].register('stock','stock',{apply=function(tick,inputs) return 'STOCK|'..tick..'|'..table.concat(inputs,',') end,
              proposal=function(tick) return '05'..string.rep('ab',59) end})
          end''')
        without = self.run_ticks(1, 6)
        self.assertEqual(with_chat, without)

    def test_a_client_without_the_chat_section_skips_it_and_keeps_the_rest_of_the_blob(self):
        lua = self.lua
        lua.execute('''
          bare=X4LAN_INPUT_MUX_CORE.mux(function(t) table.insert(logs[1],'bare '..t) end)
          bare.register('stock','stock',{apply=function(tick,inputs) return 'STOCK|'..tick..'|'..table.concat(inputs,',') end})
          C[1].say('say','hello','A')
          b=M[1].proposal(1)
          r_bare=bare.apply(3,{b,'',''},3,2)
          r_full=M[2].apply(3,{b,'',''},3,2)
        ''')
        self.assertIn('chat', mux_ref.decode(self.g.b))
        self.assertEqual(self.g.r_bare, self.g.r_full)
        self.assertFalse(any('REFUSED' in line for line in self.logs(1)))

    def test_a_line_that_does_not_fit_waits_for_room(self):
        lua = self.lua
        lua.execute('''
          for k=1,3 do
            M[k]=X4LAN_INPUT_MUX_CORE.mux(function() end)
            M[k].register('stock','stock',{apply=function() return nil end,proposal=function(tick) return tick<=3 and '05'..string.rep('ab',230) or '05ab' end})
            M[k].register('chat','chat',C[k])
          end
          C[1].say('say','waiting','A')''')
        self.run_ticks(1, 3)
        self.assertEqual(self.entries(2), [])
        self.run_ticks(4, 6)
        self.assertEqual(self.entries(2), ['6/1/say/A/waiting'])

    def test_rates_order_loss_and_refusals(self):
        lua = self.lua
        # This client: at most 5 lines in 10 seconds, 3 waiting.
        oks = [lua.eval(f"{{C[1].say('say','line {i}','A')}}")[1] for i in range(4)]
        self.assertEqual(oks, [True, True, True, False])
        self.assertEqual(lua.eval("{C[1].say('say','x','A')}")[2], 'busy')
        self.run_ticks(1, 8)
        lua.execute('clock=1')
        self.assertEqual([lua.eval(f"{{C[1].say('say','more {i}','A')}}")[1] for i in range(3)], [True, True, False])
        self.assertEqual(lua.eval("{C[1].say('say','x','A')}")[2], 'rate')
        lua.execute('clock=11')
        self.assertTrue(lua.eval("{C[1].say('say','later','A')}")[1])
        # Every receiver: a part out of order is refused, a message whose parts stop is dropped, nothing raises.
        lua.execute('''
          part=X4LAN_CHAT_CORE.parts(5,X4LAN_CHAT_CORE.encode_message('say','Z',string.rep('w ',60)))
          C[2].apply(100,{'',part[2],''})
          C[2].apply(101,{'',part[1],''})
          C[2].apply(300,{'','',''})
          C[2].apply(301,{'zz','01ff',''})
        ''')
        logs = self.logs(2)
        self.assertTrue(any('CHAT_REFUSED tick=100 slot=2 reason=part_order' in line for line in logs))
        self.assertTrue(any('CHAT_PART_LOST tick=300 slot=2 id=5 parts=1/3' in line for line in logs))
        self.assertTrue(any('CHAT_REFUSED tick=301 slot=1 reason=encoding' in line for line in logs))
        self.assertFalse(any('CHAT_ERROR' in line for line in logs))
        # A changed client sending more than 8 lines in 10 s: the rest are refused alike everywhere.
        lua.execute('''
          for i=1,10 do
            local p=X4LAN_CHAT_CORE.parts(i,X4LAN_CHAT_CORE.encode_message('say','Spam','x'..i))
            C[3].apply(400+i,{'','',p[1]})
          end''')
        self.assertEqual(sum('CHAT_REFUSED tick=' in line and 'slot=3 reason=rate' in line for line in self.logs(3)), 2)

    def test_the_same_name_twice_shows_with_its_number_on_every_client(self):
        """names-1: two players of one Steam name: the later slot shows "Name (2)" everywhere; the kept name is as told."""
        lua = self.lua
        lua.execute("C[1].say('name',nil,'PlayerOne');C[3].say('name',nil,'playerone')")
        self.run_ticks(1, 6)
        for k in (1, 2, 3):
            self.assertEqual(lua.eval(f'C[{k}].name_of(1)'), 'PlayerOne')
            self.assertEqual(lua.eval(f'C[{k}].name_of(3)'), 'playerone (2)')
            self.assertEqual(lua.eval(f'C[{k}].names[3]'), 'playerone')
        lua.execute("C[2].say('name',nil,'" + 'P' * 24 + "')")
        lua.execute("C[1].say('name',nil,'" + 'p' * 24 + "')")
        self.run_ticks(7, 12)
        self.assertEqual(lua.eval('C[2].name_of(2)'), 'P' * 20 + ' (2)')   # cut to fit the chat's 24 characters

    def test_a_name_x4_has_no_letters_for_is_drawn_with_the_players_number(self):
        """X4's font in an English game has Latin, Greek and Cyrillic letters and draws '?' for the rest: two players
        whose names are all such letters looked alike. Only the drawn text changes, and it is the same on every PC."""
        lua = self.lua
        names = {1: '\u73a9\u5bb6', 2: '\U0001f680\U0001f680', 3: 'Zo\u00eb \u0416\u0142'}
        for k, name in names.items():
            lua.globals().given = name
            lua.execute(f"C[{k}].say('name',nil,given)")
        self.run_ticks(1, 6)
        for k in (1, 2, 3):
            self.assertEqual(lua.eval(f'C[{k}].shown(1)'), names[1] + ' (player 1)')
            self.assertEqual(lua.eval(f'C[{k}].shown(2)'), names[2] + ' (player 2)')
            self.assertEqual(lua.eval(f'C[{k}].shown(3)'), names[3])            # every letter of it is in the font
            self.assertEqual(lua.eval(f'C[{k}].name_of(1)'), names[1])          # the name itself stays as told
        self.assertFalse(any('(player' in line or '%28player' in line for line in self.logs(1)))
        # half of it can be read: no number while nobody else's looks the same, a number for both when one does
        for k, name in {1: 'Max\u73a9', 2: 'Max\u5bb6'}.items():
            lua.globals().given = name
            lua.execute(f"clock=20;C[{k}].say('name',nil,given)")
            self.run_ticks(k * 10, k * 10 + 6)
            if k == 1:
                self.assertEqual(lua.eval('C[3].shown(1)'), 'Max\u73a9')
        self.assertEqual(lua.eval('C[3].shown(1)'), 'Max\u73a9 (player 1)')
        self.assertEqual(lua.eval('C[1].shown(2)'), 'Max\u5bb6 (player 2)')
        bare = lua.eval("X4LAN_CHAT_CORE.section{slot=2,clients=3,log=function() end}")
        self.assertEqual(bare.shown(3), 'Player 3')

    def test_the_join_package_history_is_the_same_on_every_saver_and_comes_back_on_a_joiner(self):
        lua = self.lua
        lua.execute("C[1].say('say','before the join','Vex');C[2].say('me','nods','Lior')")
        self.run_ticks(1, 6)
        lua.execute("for k=1,3 do C[k].event(20,'joined',3) end")
        lua.execute("C[2].say('name',nil,'Kael')")
        self.run_ticks(7, 10)
        texts = [self.lua.eval(f'C[{k}].state_text()') for k in (1, 2, 3)]
        self.assertEqual(len(set(texts)), 1)
        history = [{'tick': int(e.split('/')[0]), 'slot': int(e.split('/')[1]), 'kind': e.split('/')[2], 'name': e.split('/')[3],
                    'text': e.split('/')[4]} for e in self.entries(1)]
        self.assertEqual(texts[0], ref.history_text(history, {1: 'Vex', 2: 'Kael'}, 3))
        self.assertTrue(all(32 <= ord(c) <= 126 for c in texts[0]))   # session/join/join.h join_lua_put: ASCII 32..126
        lua.execute(f"J=X4LAN_CHAT_CORE.section{{slot=3,clients=3,log=function() end}};J.restore_text('{texts[0]}')")
        self.assertEqual(lua.eval('#J.history'), 4)
        self.assertEqual(lua.eval('J.name_of(2)'), 'Kael')
        self.assertEqual(lua.eval('J.history[4].kind'), 'name')
        self.assertEqual(lua.eval('J.history[4].text'), 'Lior')   # a name change keeps the name before
        lua.execute("J.restore_text('zz')")
        self.assertEqual(lua.eval('#J.history'), 4)   # a broken text leaves the joiner as it was

    def test_a_refused_part_goes_again(self):
        lua = self.lua
        lua.execute('''
          C[1].say('say','short','A')
          p=C[1].proposal(5,400)
          C[1].refused(5,'overflow')
          q=C[1].proposal(6,400)
        ''')
        self.assertEqual(self.g.p, self.g.q)
        self.assertIsNone(lua.eval('C[1].current'))


S1, S2, S3 = '000000000000a001', '000000000000a002', '000000000000a003'


def lua_value(value):
    if isinstance(value, bool):
        return 'true' if value else 'false'
    if isinstance(value, (int, float)):
        return repr(value)
    if isinstance(value, str):
        return repr(value)
    if isinstance(value, list):
        return '{' + ','.join(lua_value(v) for v in value) + '}'
    return '{' + ','.join(f'[{lua_value(k)}]={lua_value(v)}' for k, v in value.items()) + '}'


class ProbeClient:
    """One synthetic client: the real probe with the input multiplexer and the chat, a mocked gate (protocol 3, three
    clients, wire piloting), no X4 (the HUD box is not drawn: the frame tests below cover it)."""

    def __init__(self, slot, chat=True):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        cfg = {'native_gate_defaults': False, 'native_gate_test': True, 'test_profile': '45841', 'slot': f'p{slot}', 'native_gate_hash': 'clock',
               'native_gate_snapshot_sha': 'a' * 64, 'port': 12345, 'token': 'c' * 32, 'native_gate_clients': 3,
               'native_gate_serial_pathing': True, 'native_gate_world_identities': True, 'native_gate_pilot_inputs': True,
               'native_gate_pilot_slots': [S1, S2, S3], 'native_gate_pilot_source': 'wire', 'native_gate_pilot_delay': 3,
               'native_gate_pilot_suppress_local': True}
        if chat:
            cfg['native_gate_chat'] = True
        lua.execute('X4LAN_CONFIG=' + lua_value(cfg))
        lua.execute('''
          hashes={};logs={};proposed={};staged={};is_menu=true
          state={active=1,boot_phase=0,issued=0,report_tick=0,rng='0'}
          X4LAN_SHA256={digest=function(data) hashes[#hashes+1]=data;return string.rep('b',64) end}
          local ids={['000000000000a001']='11',['000000000000a002']='22',['000000000000a003']='33'}
          local saved={};for s,r in pairs(ids) do saved[r]=s end
          gate={boot=function() return 0 end,poll=function() return state end,
            load_requested=function() state.boot_phase=1;return 1 end,
            report=function(tick) state.report_tick=tick;return 1 end,stop=function() state.active=0;return 1 end,
            wire=function(version,clients) return (version==3 and clients==3) and 1 or 0 end,
            propose=function(tick,blob) assert(tick==state.issued);proposed[tick]=blob;return 1 end,
            saved_identity=function(r) return saved[r] or string.rep('0',16) end,
            pilot_inputs=function() return 1 end,pilot_inputs_status=function() return 'armed=1' end,
            pilot_inputs_frame=function() return 'PILOT_1:'..state.issued end,
            pilot_apply=function(slot,record) staged[#staged+1]=state.issued..'/'..slot..':'..record;return 1 end,
            pilot_capture=function() return string.format('01%02x%04x',SLOT,state.issued)..string.rep('0',48) end}
          package.loadlib=function(path) return function() return gate end end
          local ffi={cdef=function() end,typeof=function() return true end,string=function(s) return s end,new=function() return {} end,
            C={GetSaveFolderPath=function() return 'fake/45841/save' end,GetCurrentGameTime=function() return 7 end,
              IsStartmenu=function() return is_menu end,ReloadSaveList=function() end,IsSaveListLoadingComplete=function() return true end,
              GetNumAllFactions=function() return 1 end,GetAllFactions=function(buf) buf[0]='player';return 1 end,
              GetNumAllFactionShips=function() return 3 end,GetAllFactionShips=function(buf) buf[0]=11;buf[1]=22;buf[2]=33;return 3 end,
              GetNumAllFactionStations=function() return 0 end,GetAllFactionStations=function() return 0 end,
              IsComponentClass=function() return true end}}
          require=function(name) assert(name=='ffi');return ffi end
          DebugError=function(s) logs[#logs+1]=s end
          RegisterEvent=function() end
          AddUITriggeredEvent=function() end
          ConvertStringToLuaID=function(s) return 'L'..s end
          ConvertIDTo64Bit=function(x) return tonumber((tostring(x):gsub('^L',''))) end
          GetClusters=function() return {} end
          SetScript=function(name,fn) update=fn end
          GetSaveList=function() return {{filename='save_009'}} end
          LoadGame=function() end
        ''')
        lua.globals().SLOT = slot
        sources = (MUX, CORE, CHAT, PROBE) if chat else (MUX, PROBE)
        for source in sources:
            lua.execute(source)
        lua.execute('update();update();update()')                       # arms before loading
        lua.execute('state.boot_phase=3;is_menu=false;state.wire_version=3;state.clients=3')
        for source in sources:                                           # the UI reloads with the game
            lua.execute(source)
        if chat:
            lua.execute('X4LAN_CHAT.in_game_check=function() return false end')   # no X4 widgets here

    def tick(self, tick, inputs):
        self.lua.execute(f'state.issued={tick};state.inputs={lua_value(inputs)};update()')
        return self.lua.globals().proposed[tick]

    def values(self, name):
        return list(self.lua.globals()[name].values())


class ProbeTests(unittest.TestCase):
    def play(self, chat, says=()):
        clients = [ProbeClient(k, chat=chat) for k in (1, 2, 3)]
        inputs, blobs = ['', '', ''], {}
        for tick in range(1, 15):
            for at, k, text in says:
                if at == tick:
                    clients[k - 1].lua.execute(f"assert(X4LAN_CHAT.say('say',{lua_value(text)}))")
            blobs[tick] = [c.tick(tick, inputs) for c in clients]
            inputs = blobs[tick]
        return clients, blobs

    def test_three_clients_chat_through_the_probe_with_the_digests_of_a_session_without_chat(self):
        says = ((2, 1, 'Hello from one'), (3, 2, 'Two here, ' + 'x' * 150), (5, 3, 'émoji 🚀 three'))
        chatting, blobs = self.play(True, says)
        quiet, _ = self.play(False)
        for c in chatting:
            logs = c.values('logs')
            self.assertFalse(any('ERROR' in line for line in logs), [line for line in logs if 'ERROR' in line][:3])
            self.assertTrue(any('INPUT_SECTION ARMED section=chat owner=chat' in line for line in logs))
            self.assertTrue(any('CHAT_ARMED slot=' in line for line in logs))
        rows = [[line.split('NATIVE_GATE ', 1)[1] for line in c.values('logs') if 'NATIVE_GATE CHAT tick=' in line] for c in chatting]
        self.assertEqual(rows[0], rows[1])
        self.assertEqual(rows[0], rows[2])
        self.assertEqual(len(rows[0]), 3)
        self.assertIn('slot=1 kind=say name=Player%201 text=Hello%20from%20one', rows[0][0])
        # The declared state's data, tick by tick: the same on every client, and the same as three clients without chat.
        hashes = [[h for h in c.values('hashes') if h.startswith('CLOCK_ONLY_1')] for c in chatting + quiet]
        self.assertGreater(len(hashes[0]), 10)
        for h in hashes[1:]:
            self.assertEqual(h, hashes[0])
        self.assertTrue(any('chat' in mux_ref.decode(b) for tick in blobs for b in blobs[tick] if b))


# X4's drawing functions as its Lua has them: elements by path, every write counted, the scene's slide as X4 sets it (the
# small pool while the view holds one menu that asks for no more, the full one for more menus, none without a menu: X4 does
# not draw the panel at all then, whatever slide a script asks of the scene: 23 Dec, seen in a game).
ANARK = r'''
writes, wrote_last, elements, slide_calls = 0, {}, {}, 0
late_slides = 0             -- slides asked for while the pool is off: X4 leaves them out and logs an error for each
local function element(path) elements[path] = elements[path] or {path = path, attributes = {}, slide = 'inactive'} return elements[path] end
function getElement(path, parent) return element((parent and parent.path .. '.' or '') .. path) end
function clone(master, name) local e = element(master.path .. '>' .. name) e.cloned = true return e end
function setAttribute(e, name, value)
  assert(type(e) == 'table' and value ~= nil, 'setAttribute ' .. tostring(name))
  writes = writes + 1
  e.attributes[name] = value
end
function x4_slide()
  if #View.menus == 0 then return 'inactive' end
  if stuck then return 'widgets' end
  return #View.menus == 1 and View.menus[1].properties and View.menus[1].properties.useMiniWidgetSystem and 'miniwidgets' or 'widgets'
end
function SetDiffuseColor(e, r, g, b) writes = writes + 1 e.diffuse = r .. ',' .. g .. ',' .. b end
function goToSlide(e, name)
  slide_calls = slide_calls + 1
  assert(e.path ~= 'Scene', 'the scene is X4\'s own')
  if x4_slide() == 'miniwidgets' then e.slide = name else late_slides = late_slides + 1 end
end
function getCurrentSlide(e) return 1, x4_slide() .. '\0rest' end
function top_bar(small) View.registerMenu('Helper2', 'Helper', nil, function() end, {[2] = true}, 'TopLevelMenu', {useMiniWidgetSystem = small}) end
Helper.viewWidth, Helper.viewHeight, Helper.borderSize = 1920, 1080, 2
function Helper.scaleX(x) return x end
function Helper.scaleY(y) return y end
'''


class FakeX4:
    """X4's view helper and Helper's frame handles as far as the chat uses them (on top of tests/x4_widget_fake.py)."""

    SETUP = WIDGETS + r'''
for name in ('text_normal text_lowlight text_warning chat_background'):gmatch('%S+') do
  rawset(Color, name, {r = 10, g = 20, b = 30, a = 100, name = name})
end
Helper.standardButtonHeight, Helper.standardTextOffsetx = 23, 5
View = {menus = {}, currentFrames = 0, maxFrames = 5}
registered, cleared, activated = {}, {}, {}
function View.registerMenu(id, kind, callback, clear, descriptors, name, properties)
  local n = 0 for _ in pairs(descriptors) do n = n + 1 end
  for i, v in ipairs(View.menus) do if v.id == id then View.currentFrames = View.currentFrames - v.numframes table.remove(View.menus, i) break end end
  if n + View.currentFrames > View.maxFrames then return end
  View.menus[#View.menus + 1] = {id = id, type = kind, name = name, numframes = n, clearCallback = clear, properties = properties}
  View.currentFrames = View.currentFrames + n
  registered[#registered + 1] = id .. '/' .. tostring(kind) .. '/' .. tostring(name)
end
function View.unregisterMenu(id)
  for i, v in ipairs(View.menus) do if v.id == id then View.currentFrames = View.currentFrames - v.numframes table.remove(View.menus, i) return end end
end
function Helper.registerMenu(menu) menu.frameData = {} menu.rowDataMap = {} menu.registered = true end
function Helper.clearDataForRefresh(menu, layer) end
function Helper.clearFrame(menu, layer) cleared[#cleared + 1] = layer View.unregisterMenu('Helper' .. layer) menu.frames[layer] = nil end
function Helper.activateEditBox(t, row, col) activated[#activated + 1] = t .. ':' .. row .. ':' .. col end
function Helper.setEditBoxScript() end
function Helper.createFrameHandle(menu, properties)
  local frame = new_frame(properties.width)
  frame.props, frame.properties, frame.updates = properties, properties, 0   -- as Helper: the properties display reads
  function frame:setBackground(kind, p) frame.background = kind frame.background_color = p and p.color or nil end
  function frame:update()
    frame.updates = frame.updates + 1
    for _, t in ipairs(frame.tables) do for _, row in ipairs(t.rows) do for i = 1, t.numcolumns do
      local cell = row[i]
      if type(cell.text) == 'function' then cell.shown = cell.text() end
      local c = props_of(cell.properties).color
      if type(c) == 'function' then cell.shown_color = c() end
    end end end
  end
  function frame:display()
    frame.shown = true
    View.registerMenu('Helper' .. properties.layer, properties.viewHelperType, nil, function() menu.onCloseElement('close', nil, true) end,
      {[properties.layer] = true}, menu.name, properties)
    menu.frames[properties.layer] = 100 + #frames
    frame:update()
    local ids = {}
    for i = 1, #frame.tables do ids[i] = 1000 * #frames + i end
    menu.viewCreated(properties.layer, unpack(ids))
  end
  return frame
end
DebugError = function(s) logs[#logs + 1] = s end
logs, keystate, clock = {}, {}, 0
'''

    def __init__(self, testcase, slot=2, cfg=None, clients=3, before=''):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(self.SETUP)
        lua.execute(CORE)
        lua.execute(CHAT)
        lua.execute('''
          gate={lookahead_status=function() return status_text or 'lookahead=1' end}
          X4LAN_CHAT.clock=function() return clock end
          X4LAN_CHAT.keys=function(vk) return keystate[vk] or 0 end
          X4LAN_CHAT.measure=function(text) return 8*#text end
          X4LAN_CHAT.in_game_check=function() return not in_menu end
          files={}
          function loadfile(path) if not files[path] then return nil,'cannot open '..path end return loadstring(files[path]) end
        ''')
        lua.execute('cfg=' + lua_value(cfg or {'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False}}))
        lua.execute(before)
        lua.execute(f'section=X4LAN_CHAT.start{{cfg=cfg,gate=gate,slot={slot},clients={clients}}}')
        self.g = lua.globals()
        self.M = self.g.X4LAN_CHAT
        self.t = testcase
        self.rest(0)   # a frame comes and goes at once, but where a test asks for X4's rest

    def rest(self, pictures):
        self.g.X4LAN_VIEW_REST.REST = pictures

    def run(self, code):
        return self.lua.execute(code)

    def update(self, n=1):
        for _ in range(n):
            self.M.update()

    def at(self, seconds):
        self.g.clock = seconds

    def apply(self, tick, inputs):
        self.g.section.apply(tick, self.lua.table(*inputs))

    def lines_from(self, slot, kind, name, text, tick=10, message_id=1):
        parts = ref.parts(message_id, ref.encode_message(kind, name, text))
        for i, part in enumerate(parts):
            inputs = ['', '', '']
            inputs[slot - 1] = part
            self.apply(tick + i, inputs)

    def frame(self):
        frames = items(self.g.frames)
        return frames[-1] if frames else None

    def shown_texts(self):
        f = self.frame()
        out = []
        for t in items(f.tables):
            for row in items(t.rows):
                for i in range(1, t.numcolumns + 1):
                    cell = row[i]
                    if cell.shown is not None:
                        out.append(cell.shown)
        return out

    def plain(self):
        import re
        return [re.sub(r'\x1b#[0-9a-f]{8}#|\x1bX', '', s) for s in self.shown_texts() if s]

    def logs(self):
        return items(self.g.logs)


class CompanyNameTests(unittest.TestCase):
    """Own companies (factions mode): every player's company is named by that player's chosen name, every client at the
    same tick (M.company_frame in the probe's frame): slot 1's by the stock SetPlayerFactionName, slot k's by the MD cue
    CompanyName (native_gate_ui_replay.xml) for x4lan_player<k>. Coop: nothing is renamed."""

    def client(self, mode):
        cfg = {'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False}, 'native_gate_player_identity_plan': {'mode': mode}}
        x = FakeX4(self, slot=2, cfg=cfg)
        x.run("events={};renamed={};function AddUITriggeredEvent(screen,control,t) events[#events+1]=screen..'/'..control..'/'..t.slot..'/'..t.faction..'/'..t.name..'/'..t.short..'/'..t.icon end")
        x.run("X4LAN_CHAT.ffi=false")   # no FFI here: slot 1's rename is a C call the fake cannot make
        return x

    def test_every_company_takes_its_players_name_once_and_again_after_a_rename(self):
        x = self.client('factions')
        x.M.company_frame(29)                     # not a naming tick
        self.assertEqual(len(x.g.events), 0)
        x.M.company_frame(30)
        self.assertEqual(list(items(x.g.events)), ['X4LAN_Company/Name/2/x4lan_player2/Player 2/PLA/x4lan_player2',
                                                   'X4LAN_Company/Name/3/x4lan_player3/Player 3/PLA/x4lan_player3'])
        self.assertTrue(any('COMPANY_NAME tick=30 slot=1 faction=player name=Player%201' in l for l in x.logs()))
        x.M.company_frame(60)                     # nothing changed: nothing again
        self.assertEqual(len(x.g.events), 2)
        x.lines_from(3, 'name', 'Mara', 'Player 3', tick=70)   # player 3 is now Mara (the section's name, every client alike)
        x.M.company_frame(90)
        self.assertEqual(list(items(x.g.events))[-1], 'X4LAN_Company/Name/3/x4lan_player3/Mara/MAR/x4lan_player3')

    def test_a_joiner_does_not_give_the_names_again(self):
        # A late join: the cue the name starts takes a runtime ID, so it runs on every client or on none.
        session = self.client('factions')
        self.assertEqual(session.M.company_state(), '-')
        session.lines_from(3, 'name', 'Mara, 7=x %2C', 'Player 3', tick=10)
        session.M.company_frame(30)
        self.assertEqual(len(session.g.events), 2)
        text, chat = session.M.company_state(), session.g.section.state_text()
        self.assertNotIn('\n', text)

        def joiner(names):
            x = self.client('factions')
            x.g.section.restore_text(chat)
            if names:
                x.M.company_restore(text)
            return x
        without, x = joiner(False), joiner(True)
        without.M.company_frame(60)
        self.assertEqual(len(without.g.events), 2)      # what the joiner did before: both cues, on its PC alone
        x.M.company_frame(60)
        self.assertEqual(len(x.g.events), 0)
        self.assertEqual(x.M.company_state(), text)     # and it is a saver as good as the others
        for client in (session, x):                     # a later rename: once on each, the same
            client.lines_from(3, 'name', 'Nell', 'Mara', tick=70)
            client.M.company_frame(90)
        self.assertEqual(list(items(session.g.events))[-1], list(items(x.g.events))[-1])
        self.assertEqual((len(session.g.events), len(x.g.events)), (3, 1))

    def test_a_name_waits_while_a_join_save_is_due(self):
        x = self.client('factions')
        x.M.company_frame(30, True)
        self.assertEqual((len(x.g.events), x.M.company_state()), (0, '-'))
        x.M.company_frame(60, False)
        self.assertEqual(len(x.g.events), 2)
        self.assertIn('pcall(X4LAN_CHAT.company_frame,tick,ticklog.save_near(tick))', PROBE)

    def test_the_join_package_carries_the_names(self):
        x = self.client('factions')
        x.run("""provided={};X4LAN_JOIN_CORE={provide=function(name,save,restore) provided[name]={save,restore} end}
                 cfg.native_gate_join=true;section=X4LAN_CHAT.start{cfg=cfg,gate=gate,slot=2,clients=3}""")
        x.M.company_frame(30)
        x.run('text=provided.company_names[1]();provided.company_names[2]("1=A%20b");after=provided.company_names[1]()')
        self.assertEqual((x.g.text, x.g.after), ('1=Player%201,2=Player%202,3=Player%203', '1=A%20b'))

    def test_coop_renames_nothing(self):
        x = self.client('coop')
        x.M.company_frame(30)
        self.assertEqual(len(x.g.events), 0)
        self.assertFalse(any('COMPANY_NAME' in l for l in x.logs()))

    def test_the_md_cue_renames_the_named_pool_faction(self):
        import xml.etree.ElementTree as ET
        root = ET.parse(Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_ui_replay.xml').getroot()
        cue = next(c for c in root.iter('cue') if c.get('name') == 'CompanyName')
        cond = cue.find('conditions/event_ui_triggered')
        self.assertEqual((cond.get('screen'), cond.get('control')), ("'X4LAN_Company'", "'Name'"))
        identity = cue.find('.//set_faction_identity')
        self.assertEqual((identity.get('faction'), identity.get('name'), identity.get('shortname'), identity.get('icon')),
                         ('$f', '$a.$name', '$a.$short', '$a.$icon'))

    def test_a_short_name_is_three_letters(self):
        x = self.client('factions')
        self.assertEqual([x.M.company_short(n) for n in ('Mara', 'a-b', '..', 'Zoë K')], ['MAR', 'AB', 'PLR', 'ZOK'])


class ColorTests(unittest.TestCase):
    """/color: who gets which colour (K.section's color_ask through the real multiplexer: the same answer on every client),
    and what a client says and keeps (native_gate_chat.lua)."""

    PALETTE = "{{name='lime'},{name='violet'},{name='rose'},{name='mint'},{name='lavender'},{name='teal'},{name='blue'}," \
              "{name='raspberry'},{name='bronze'},{name='steel'},{name='sand'},{name='orchid'}}"

    def game(self, clients=3):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(MUX)
        lua.execute(CORE)
        lua.execute(f'N={clients};PALETTE={self.PALETTE}')
        lua.execute('''
          logs={};lines={};C={};M={};T=0
          for k=1,N do
            logs[k]={};lines[k]={}
            C[k]=X4LAN_CHAT_CORE.section{slot=k,clients=N,tick_hz=30,palette=PALETTE,log=function(t) table.insert(logs[k],t) end,
              on_entry=function(e) table.insert(lines[k],e.slot..'/'..e.kind..'/'..e.name..'/'..e.text) end}
            M[k]=X4LAN_INPUT_MUX_CORE.mux(function(t) table.insert(logs[k],t) end)
            M[k].register('chat','chat',C[k])
          end
          function run(n) for _=1,n or 1 do T=T+1
            local b={} for k=1,N do b[k]=M[k].proposal(T) end
            local r={} for k=1,N do r[k]=M[k].apply(T+2,b,N,k) end
            for k=2,N do assert(r[k]==r[1]) end
            receipt=r[1] end end
          function ask(k,text) assert(C[k].say('color',text)) end
          function now(k) local out={} for i,c in ipairs((C[k].colors())) do out[i]=PALETTE[c].name end return table.concat(out,' ') end
        ''')
        return lua

    def now(self, lua, expected):
        for k in range(1, lua.eval('N') + 1):
            self.assertEqual(lua.eval(f'now({k})'), expected)
        rows = [[r for r in items(lua.globals().logs[k]) if r.startswith('CHAT_COLOR ')] for k in range(1, lua.eval('N') + 1)]
        self.assertTrue(all(r == rows[0] for r in rows))   # the same row on every PC
        return rows[0]

    def test_a_free_colour_is_taken_and_one_somebody_has_is_not(self):
        lua = self.game()
        self.now(lua, 'lime violet rose')
        lua.execute("ask(2,'blue') run(2)")
        row = self.now(lua, 'lime blue rose')[-1]
        self.assertEqual(row, 'CHAT_COLOR tick=3 slot=2 ask=blue ok=true why=- by=0 now=lime,blue,rose')
        self.assertEqual(items(lua.globals().lines[3]), ['2/color/Player 2/blue'])
        self.assertNotIn('chat', lua.eval('receipt'))   # presentation only
        lua.execute("ask(3,'blue') run(2)")             # a chosen one
        self.assertIn('slot=3 ask=blue ok=false why=taken by=2 ', self.now(lua, 'lime blue rose')[-1])
        lua.execute("ask(3,'lime') run(2)")             # another's own by its place
        self.assertIn('why=taken by=1 ', self.now(lua, 'lime blue rose')[-1])
        lua.execute("ask(3,'violet') run(2)")           # player 2 left it: free
        self.now(lua, 'lime blue violet')
        lua.execute("ask(2,'reset') run(2)")            # but then not to be had back
        self.assertIn('ask=reset ok=false why=taken by=3 ', self.now(lua, 'lime blue violet')[-1])
        lua.execute("ask(3,'reset') run(2) ask(2,'reset') run(2)")
        self.now(lua, 'lime violet rose')
        self.assertEqual(len(items(lua.globals().lines[1])), 4)   # a line for each change, none for a refusal

    def test_two_asks_in_one_step_the_lower_place_first(self):
        lua = self.game()
        lua.execute("ask(3,'sand') ask(1,'sand') run(2)")
        rows = self.now(lua, 'sand violet rose')
        self.assertIn('slot=1 ask=sand ok=true', rows[0])
        self.assertIn('slot=3 ask=sand ok=false why=taken by=1', rows[1])

    def test_a_word_that_is_no_colour_and_a_game_without_colours(self):
        lua = self.game()
        lua.execute("ask(1,'red') run(2) ask(1,'!x') run(2) ask(1,'a blue one') run(2)")   # a changed client's
        self.assertTrue(all('ok=false why=unknown' in r for r in self.now(lua, 'lime violet rose')))
        lua.execute("P=X4LAN_CHAT_CORE.section{slot=1,clients=2,log=function(t) last=t end}")
        self.assertIsNone(lua.eval('P.colors()'))
        lua.execute("P.apply(5,{X4LAN_CHAT_CORE.parts(1,X4LAN_CHAT_CORE.encode_message('color','A','blue'))[1],''})")
        self.assertIn('reason=colors_off', lua.eval('last'))

    def test_a_round_that_goes_on_everybody_keeps_theirs_whoever_speaks_first(self):
        import itertools
        said = {1: '+violet', 2: '+sand', 3: '+rose', 4: '?rose'}   # player 1 has player 2's own; 4 is new and wants rose
        for order in itertools.permutations(said):
            lua = self.game(4)
            for k in order:
                lua.execute(f"ask({k},'{said[k]}') run(3)")
            with self.subTest(order=order):
                self.now(lua, 'violet sand rose mint')
                self.assertEqual(items(lua.globals().lines[1]), [])   # nobody typed anything: no line

    def test_a_new_game_a_choice_goes_before_a_place_and_the_first_of_two(self):
        lua = self.game()
        lua.execute("ask(1,'?violet') run(3)")
        self.now(lua, 'violet bronze rose')          # player 2 had it by its place only: the first free of the four
        lua.execute("ask(3,'?violet') run(3)")
        self.assertIn('slot=3 ask=%3Fviolet ok=false why=taken by=1 ', self.now(lua, 'violet bronze rose')[-1])
        lua.execute("ask(1,'reset') run(3)")         # a stand-in never holds a place's own back
        self.now(lua, 'lime violet rose')
        lua.execute("ask(1,'?violet') run(3) ask(1,'lime') run(3)")
        self.now(lua, 'lime violet rose')

    def test_who_comes_into_the_running_game_sees_them_and_takes_nobodys(self):
        lua = self.game()
        lua.execute("ask(1,'blue') run(2) ask(2,'orchid') run(2)")
        text = lua.eval('C[1].state_text()')
        self.assertEqual({lua.eval(f'C[{k}].state_text()') for k in (1, 2, 3)}, {text})
        self.assertEqual(text, ref.history_text(
            [{'tick': 3, 'slot': 1, 'kind': 'color', 'name': 'Player 1', 'text': 'blue'},
             {'tick': 5, 'slot': 2, 'kind': 'color', 'name': 'Player 2', 'text': 'orchid'}], {}, 3, {1: (7, 2), 2: (12, 2)}))
        lua.execute(f"C[3].restore_text('{text}') for k=1,2 do C[k].event(T,'joined',3) end")
        self.now(lua, 'blue orchid rose')
        lua.execute("ask(3,'?blue') run(3) ask(3,'+orchid') run(3)")
        self.now(lua, 'blue orchid rose')
        lua.execute("ask(3,'?violet') run(3)")
        self.now(lua, 'blue orchid violet')

    def test_twelve_colours_are_enough_for_eight_players(self):
        lua = self.game(8)
        for k, word in enumerate(('violet', 'rose', 'mint', 'lavender', 'teal', 'blue', 'raspberry'), 1):
            lua.execute(f"ask({k},'?{word}') run(3)")
        self.now(lua, 'violet rose mint lavender teal blue raspberry bronze')

    def color(self, slot, saved='{}', cfg=None):
        base = {'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False}, **(cfg or {})}
        return FakeX4(self, slot=slot, cfg=base, before=f'X4LAN_CHAT_SAVED={saved}')

    def pending(self, x):
        return x.lua.eval('''(function() local o={} for _,p in ipairs(section.pending) do
          local h='' for _,t in ipairs(p.parts) do h=h..X4LAN_CHAT_CORE.decode_part(t).data end
          local m=X4LAN_CHAT_CORE.decode_message(h) o[#o+1]=m.kind..':'..m.text end return table.concat(o,',') end)()''')

    def test_the_command_lists_takes_refuses_and_keeps(self):
        x = self.color(2)
        self.assertEqual(self.pending(x), '')                       # no choice, nothing to say at the start
        self.assertEqual(x.g.X4LAN_CHAT_SAVED.color_now, 'violet')
        x.run("X4LAN_CHAT.submit('/color')")
        x.update()
        said = ' '.join(r.strip() for r in x.plain())
        self.assertIn('Free colours: ', said)
        self.assertIn(' bronze steel sand orchid. Yours: violet. /color <name> takes one', said)
        self.assertNotIn(' lime ', said)
        x.run("X4LAN_CHAT.submit('/color red') X4LAN_CHAT.submit('/colour plaid') X4LAN_CHAT.submit('/color lime')")
        x.update()
        said = ' '.join(chat_texts(x))
        self.assertIn('X4 itself uses red for enemies. Free colours:', said)
        self.assertIn("There is no colour 'plaid'. Free colours:", said)
        self.assertEqual(self.pending(x), 'color:lime')
        x.run("section.pending={} X4LAN_CHAT.submit('/colour purple') X4LAN_CHAT.submit('/COLOR Indigo')")
        self.assertEqual(self.pending(x), 'color:violet,color:blue')   # the other words for a colour
        x.lines_from(1, 'say', 'Ana', 'hi', tick=8, message_id=1)
        x.lines_from(2, 'color', 'Bo', 'lime', tick=10, message_id=2)
        self.assertIn('Ana has lime. Free colours:', chat_texts(x)[-1])
        self.assertIsNone(x.g.X4LAN_CHAT_SAVED.color)
        self.assertTrue(any('CHAT_LOCAL' in r and 'player%201%20has%20lime' in r for r in x.logs()))
        x.lines_from(2, 'color', 'Bo', 'blue', tick=12, message_id=3)
        self.assertEqual((x.g.X4LAN_CHAT_SAVED.color, x.g.X4LAN_CHAT_SAVED.color_now), ('blue', 'blue'))
        self.assertEqual(chat_texts(x)[-1], "Player 2's colour is now blue.")
        x.lines_from(2, 'color', 'Bo', 'blue', tick=14, message_id=4)
        self.assertEqual(chat_texts(x)[-1], 'You have blue already.')
        x.lines_from(2, 'color', 'Bo', 'reset', tick=16, message_id=5)
        self.assertIsNone(x.g.X4LAN_CHAT_SAVED.color)
        self.assertEqual(x.g.X4LAN_CHAT_SAVED.color_now, 'violet')

    def test_the_lines_that_stand_change_with_it_and_the_palette_does_not(self):
        x = self.color(2)
        x.lines_from(1, 'say', 'Ana', 'hi', tick=8, message_id=1)
        name = 'X4LAN_CHAT.lines[1].segments[1][2]'
        self.assertEqual([x.lua.eval(f'{name}.{c}') for c in 'rgb'], [190, 245, 0])
        x.lines_from(1, 'color', 'Ana', 'bronze', tick=10, message_id=2)
        self.assertEqual([x.lua.eval(f'{name}.{c}') for c in 'rgb'], [190, 110, 40])
        self.assertEqual([x.lua.eval(f'X4LAN_CHAT.color_of(1).{c}') for c in 'rgb'], [190, 110, 40])
        self.assertEqual((x.M.color_code(1), x.M.color_code(2), x.M.color_code(9)), (9, 2, None))
        self.assertEqual(x.lua.eval('X4LAN_CHAT.SLOT_COLORS[1].r'), 190)
        self.assertEqual(x.lua.eval('X4LAN_CHAT.SLOT_COLORS[1].g'), 245)

    def test_what_a_client_says_at_the_start(self):
        saved = "{color='blue',color_now='sand'}"
        self.assertEqual(self.pending(self.color(2, saved)), 'color:?blue')
        # the settings page's choice (chatlook.py) comes before an earlier /color; a game that goes on keeps the one it had
        self.assertEqual(self.pending(self.color(2, saved, {'native_gate_chat_color': 'teal'})), 'color:?teal')
        self.assertEqual(self.pending(self.color(2, '{}', {'native_gate_chat_color': 'teal', 'native_gate_chat_again': True})), 'color:?teal')
        x = self.color(2, saved, {'native_gate_chat_again': True})
        self.assertEqual(self.pending(x), 'color:+sand')
        self.assertTrue(any('CHAT_COLOR_TOLD slot=2 ask=%2Bsand ok=true' in r for r in x.logs()))
        self.assertEqual(self.pending(self.color(2, "{color='indigo'}")), '')   # a word this version does not know
        x = self.color(2, saved)
        x.lines_from(1, 'say', 'Ana', 'hi', tick=8, message_id=1)
        x.lines_from(1, 'color', 'Ana', '+blue', tick=10, message_id=2)
        x.lines_from(2, 'color', 'Bo', '?blue', tick=12, message_id=3)
        self.assertEqual(chat_texts(x)[-1], "Your colour blue is Ana's in this game. You have violet.")
        self.assertEqual((x.g.X4LAN_CHAT_SAVED.color, x.g.X4LAN_CHAT_SAVED.color_now), ('blue', 'violet'))   # the next game asks again

    def test_a_game_with_colours_off(self):
        x = self.color(2, "{color='blue'}", {'native_gate_chat': {'hint': False, 'colors': False}})
        self.assertEqual(self.pending(x), '')
        self.assertIsNone(x.M.color_code(1))
        self.assertIsNone(x.M.color_of(1))
        x.run("X4LAN_CHAT.submit('/color blue')")
        self.assertEqual(chat_texts(x)[-1], 'This game does not change colours.')
        x.lines_from(1, 'say', 'Ana', 'hi', tick=8, message_id=1)
        self.assertEqual(x.lua.eval('X4LAN_CHAT.lines[#X4LAN_CHAT.lines].segments[1][2].g'), 245)


class HudTests(unittest.TestCase):
    def test_unstuck_resets_this_clients_controls_only(self):
        """13 Dec (stuck-1): /unstuck is local: it closes this client's own menus (not the HUD's top bar), ends an own
        pending conversation choice by the stock cancel, asks the gate to rerun its walking refresh once, and says so in
        one line. Nothing goes into the shared chat section. Every frame the chat tells the gate its own menu count and
        logs the gate's K1_FP_STALE rows."""
        x = FakeX4(self, slot=2)
        x.run("""
          menus_told={};unstuck_calls=0;closed={};cancels=0;stale_rows='K1_FP_STALE tick=5 slot=2 count=2 left=1 seat=1 talk=0 requested=0 overrode=fp_request'
          gate.pilot_foot_menus=function(n) menus_told[#menus_told+1]=n local r=stale_rows stale_rows=nil return r end
          gate.pilot_unstuck=function() unstuck_calls=unstuck_calls+1 return 'slot=2 walks=1 choices=1 count=2 requested=0' end
          Menus={{name='TopLevelMenu',shown=true},{name='MapMenu',shown=true},{name='DockedMenu',shown=true},{name='PlayerInfoMenu',shown=false}}
          Helper=Helper or {}
          Helper.closeMenu=function(m,how) closed[#closed+1]=m.name..':'..how m.shown=false end
          CancelConversation=function() cancels=cancels+1 end
        """)
        x.update()
        self.assertEqual(x.lua.eval('menus_told[1]'), 1)   # the map; neither HUD bar
        self.assertTrue(any('K1_FP_STALE tick=5 slot=2' in line for line in x.logs()))
        x.run("X4LAN_CHAT.submit('/unstuck now')")
        x.update()
        self.assertEqual(x.lua.eval('unstuck_calls'), 0)
        self.assertIn('Type /unstuck on its own.', ' '.join(x.plain()))
        x.run("X4LAN_CHAT.submit('/UNSTUCK')")
        self.assertEqual(x.lua.eval('unstuck_calls'), 0)   # the next frame, after Enter closed the box
        x.update()
        self.assertEqual(x.lua.eval('unstuck_calls'), 1)
        self.assertEqual(x.lua.eval("table.concat(closed,',')"), 'MapMenu:close,DockedMenu:close')
        self.assertEqual(x.lua.eval('cancels'), 1)
        self.assertIn('Controls reset. (closed MapMenu, DockedMenu; ended the conversation)', ' '.join(r.strip() for r in x.plain()))
        self.assertTrue(any('UNSTUCK frame=' in line and 'closed=MapMenu,DockedMenu conversation=true slot=2 walks=1' in line for line in x.logs()))
        x.update()
        self.assertEqual(x.lua.eval('unstuck_calls'), 1)   # once
        self.assertEqual(x.lua.eval('#section.pending'), 0)
        x.run("gate.pilot_unstuck=function() unstuck_calls=unstuck_calls+1 return 'slot=2 walks=1 choices=0 count=1 requested=1' end")
        x.run("X4LAN_CHAT.submit('/unstuck')")
        x.update()
        self.assertEqual(x.lua.eval('cancels'), 1)
        self.assertTrue(x.plain()[-1].rstrip().endswith('Controls reset.'))
        x.run("X4LAN_CHAT.submit('/help')")
        x.update()
        self.assertIn('/unstuck when your keys', ' '.join(x.plain()))
        y = FakeX4(self, slot=2)   # an older gate without the call: said so, nothing else
        y.run("X4LAN_CHAT.submit('/unstuck')")
        y.update()
        self.assertIn('Controls reset is unavailable.', ' '.join(y.plain()))

    def test_unstuck_twice_puts_a_player_back_into_their_ship(self):
        """25 Dec, a player shut in a station's booth: /unstuck typed again within 30 seconds goes to every client as wire
        kind 'home', and each asks the gate for the player's own ship at the same step. No chat line and nothing for a
        joiner; the player who asked is told what came of it."""
        x = FakeX4(self, slot=2)
        x.run("""
          gate.pilot_unstuck=function() return 'slot=2 walks='..walks..' choices=0 count=0 requested=1' end
          gate.pilot_foot_menus=function() end
          walks=1;asks={};answer={1,'-'}
          gate.pilot_seat_home=function(k) asks[#asks+1]=k return answer[1],answer[2] end
          Menus={}
        """)
        again = 'Still stuck? Type /unstuck once more and you are put into your ship.'
        kinds = "(function() local o={} for _,p in ipairs(section.pending) do o[#o+1]=p.kind end return table.concat(o,',') end)()"

        def unstuck():
            before = len(self.said(x))
            x.run("X4LAN_CHAT.submit('/unstuck')")
            x.update()
            return self.said(x)[before:]
        self.assertEqual(unstuck(), ['Controls reset.', again])
        self.assertEqual(x.lua.eval(kinds), '')            # once: nothing leaves this client
        x.run('clock=clock+31')
        self.assertEqual(unstuck(), ['Controls reset.', again])
        self.assertEqual(x.lua.eval(kinds), '')            # too late: it was the first again
        x.run('clock=clock+5')
        self.assertEqual(unstuck(), ['Controls reset.'])
        self.assertEqual(x.lua.eval(kinds), 'home')
        self.assertEqual(unstuck(), ['Controls reset.', again])   # the next one is a first one
        self.assertEqual(x.lua.eval(kinds), 'home')
        self.assertEqual(x.lua.eval('#asks'), 0)           # the step does it, not the key
        # Every client at the step, its own player's or another's; only the player who asked reads of it.
        lines, history = len(self.said(x)), x.lua.eval('#section.history')
        x.lines_from(2, 'home', 'Mira', '', tick=500)
        x.lines_from(1, 'home', 'Ana', '', tick=501)
        self.assertEqual(x.lua.eval("table.concat(asks,',')"), '2,1')
        self.assertEqual(self.said(x)[lines:], ['You were put back into your ship.'])
        self.assertEqual(x.lua.eval('#section.history'), history)
        self.assertTrue(any('CHAT_HOME tick=500 slot=2 ok=true taken=1 why=-' in line for line in x.logs()))
        self.assertTrue(any('CHAT_HOME tick=501 slot=1 ok=true taken=1 why=-' in line for line in x.logs()))
        for n, (why, words) in enumerate({'seated': [], 'no_ship': ['You have no ship of your own to be put into.'],
                                          'taken': ['Another player is flying your ship.'],
                                          'suit': ['You are in your spacesuit: /respawn gives you a ship.'],
                                          'unseated': ['You could not be put into your ship.']}.items()):
            x.run(f"answer={{0,'{why}'}}")
            lines = len(self.said(x))
            x.lines_from(2, 'home', 'Mira', '', tick=900 + 300 * n, message_id=10 + n)
            self.assertEqual(self.said(x)[lines:], words, why)
        # Not on foot: no word of the second one; the ask goes out all the same, the step knows better.
        x.run("walks=0;section.pending={};clock=clock+60")
        self.assertEqual(unstuck(), ['Controls reset.'])
        self.assertEqual(unstuck(), ['Controls reset.'])
        self.assertEqual(x.lua.eval(kinds), 'home')
        # Player 1 comes aboard by X4's own way: the chair is theirs to take.
        y = FakeX4(self, slot=1)
        y.run("gate.pilot_seat_home=function() return 1,'-' end")
        y.lines_from(1, 'home', 'Ana', '', tick=500)
        self.assertEqual(self.said(y)[-1], "You were put aboard your ship: take the pilot's chair.")

    @staticmethod
    def said(x):
        """Every line of the chat as text, also while its box is hidden."""
        texts = x.lua.eval('''(function() local o={} for _,l in ipairs(X4LAN_CHAT.lines) do
          local s={} for _,p in ipairs(l.segments) do s[#s+1]=p[1] end o[#o+1]=table.concat(s) end return o end)()''')
        return items(texts)

    def test_unstuck_ends_an_own_scene_and_a_menu_that_can_not_close(self):
        """25 Dec, a player who could open no menu: /unstuck presses the key that ends a full-screen scene (X4's own, sent
        as Escape's) only while one is on this screen and it is this player's or nobody's; a menu whose own close stops with
        an error is emptied; the row MENU_STATE says before it what stood there."""
        x = FakeX4(self, slot=2)
        x.run("""
          keys={};cleared={};full=false;owner=0
          gate.pilot_foot_menus=function() end
          gate.pilot_unstuck=function() return 'slot=2 walks=0 choices=0 count=0 requested=1' end
          gate.pilot_stock_local=function(kind,id,value) keys[#keys+1]=kind..':'..id..':'..value return 1 end
          gate.md_fullscreen_owner=function() return owner end
          gate.conversation_owner_status=function() return 'tick=9 cancel=1/2/3/4/5:queue_full ends=0' end
          X4LAN_CHAT.ffi={C={IsFullscreenCutsceneActive=function() return full end,IsConversationActive=function() return true end,
           IsStartmenu=function() return false end,IsHUDActive=function() return true end}}
          Menus={{name='MapMenu',shown=true,frames={}},{name='DockedMenu',shown=true,frames={1}}}
          Helper=Helper or {}
          Helper.closeMenu=function(m) if m.name=='MapMenu' then error('broken') end m.shown=false end
          Helper.clearMenu=function(m) cleared[#cleared+1]=m.name end
        """)

        def unstuck():
            x.run("X4LAN_CHAT.submit('/unstuck')")
            x.update()
            return self.said(x)[-1].rstrip()
        self.assertTrue(unstuck().endswith('Controls reset. (closed MapMenu, DockedMenu)'))
        self.assertEqual(x.lua.eval("table.concat(cleared,',')"), 'MapMenu')
        self.assertFalse(x.lua.eval('Menus[1].shown'))
        self.assertTrue(any('MENU_STATE at=unstuck open=MapMenu:empty,DockedMenu docked=false top=false talks=true full=false '
                            'scene=0 cancel=1/2/3/4/5:queue_full' in line for line in x.logs()))
        self.assertEqual(x.lua.eval('#keys'), 0)            # no scene: no key
        x.run('full=true;owner=1')
        self.assertTrue(unstuck().endswith('Controls reset.'))
        self.assertEqual(x.lua.eval('#keys'), 0)            # the other player's scene is theirs
        x.run('owner=2')
        self.assertTrue(unstuck().endswith('Controls reset. (ended the scene)'))
        x.run('owner=0')
        self.assertTrue(unstuck().endswith('Controls reset. (ended the scene)'))
        self.assertEqual(x.lua.eval("table.concat(keys,',')"), 'action:165:0,action:165:0')

    def test_a_report_can_be_sent_from_the_chat(self):
        """25 Dec: /report asks for the page's own report with the words typed, says its code once when the launcher has it
        (never the code of an earlier one), and nothing of it goes to the other players."""
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        state = './extensions/x4_lan_lab/lobby/state.lua'
        x.run("X4LAN_CHAT.submit('/report no page here')")
        self.assertIn('A report cannot be sent from the chat here.', ' '.join(self.said(x)))
        x.run("""
          asked={}
          X4LAN_REPORT_UI={send=function(note) asked[#asked+1]=note return true end}
          X4LAN_MP_UI={report_words=function(r) if r.state=='sent' then return 'Report '..r.code..' sent.','x' end
           if r.state=='failed' then return 'No report was made.','no disk' end end}
        """)

        def tell(text):
            x.g.files[state] = 'return {stamp=1, players={{slot=1},{slot=2}}, report=%s}' % text
            x.run('X4LAN_CHAT.poll_lobby()')
            return [line.strip() for line in self.said(x) if 'eport' in line]
        old = tell("{state='sent', code='R-OLD1'}")
        self.assertFalse(any('R-OLD1' in line for line in old))        # nobody asked here
        x.run("X4LAN_CHAT.submit('/report The map does not open')")
        self.assertEqual(x.lua.eval('asked[1]'), 'The map does not open')
        self.assertTrue(any('MENU_STATE at=report open=' in line for line in x.logs()))
        self.assertFalse(any('R-OLD1' in line for line in tell("{state='sent', code='R-OLD1'}")))   # the earlier one's
        tell("{state='sending'}")
        self.assertIn('Report R-1000 sent. Tell the developers this code.', ' '.join(tell("{state='sent', code='R-1000'}")))
        count = len(self.said(x))
        tell("{state='sent', code='R-1000'}")
        self.assertEqual(len(self.said(x)), count)                          # once
        x.run("X4LAN_CHAT.submit('/report')")
        self.assertEqual(x.lua.eval('asked[2]'), '')
        tell("{state='sending'}")
        x.run("X4LAN_CHAT.submit('/report a second one')")                  # the launcher takes one at a time
        self.assertEqual(x.lua.eval('#asked'), 2)
        self.assertIn('Another report is still being sent: type', ' '.join(self.said(x)))
        count = len(self.said(x))
        tell("{state='sending', step='sending', sent='4.2', size='10.6'}")
        self.assertEqual(len(self.said(x)), count)                          # how far it is: no line of its own
        x.run("X4LAN_CHAT.submit('/report how far')")
        self.assertIn('still being sent (4.2 of 10.6 MB are out): type', ' '.join(self.said(x)))
        self.assertIn('No report was made. no disk', ' '.join(tell("{state='failed', why='no disk'}")))
        self.assertEqual(x.lua.eval('#section.pending'), 0)
        x.run("X4LAN_CHAT.submit('/help')")
        self.assertIn('/report <what happened>', ' '.join(self.said(x)))

    def test_the_answer_to_a_report_comes_soon_and_without_a_list_of_players(self):
        """30 Dec: the chat read the launcher's word every 300 pictures (600 through the pipe), 10 to 20 s at 30 a second, and not
        at all while the launcher's page has no players (a resync, the way back after an end)."""
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        state = './extensions/x4_lan_lab/lobby/state.lua'
        x.run("X4LAN_REPORT_UI={send=function() return true end}; X4LAN_CHAT.submit('/report it froze')")
        x.g.files[state] = "return {stamp=2, report={state='sent', code='R-1000'}}"
        x.update(60)
        self.assertIn('Report R-1000 sent. Tell the developers this code.', ' '.join(self.said(x)))
        x.run("reads=0; local poll=X4LAN_CHAT.poll_lobby; X4LAN_CHAT.poll_lobby=function() reads=reads+1 return poll() end")
        x.update(300)
        self.assertEqual(x.g.reads, 1)                                      # nothing asked for: as seldom as before
        x.run("X4LAN_CHAT.REPORT_SOON_FRAMES=600; X4LAN_CHAT.submit('/report again')")
        x.g.files[state] = None                                             # a launcher that ended
        x.update(600)
        x.run('reads=0')
        x.update(300)
        self.assertEqual(x.g.reads, 1)

    def test_a_commands_bare_name_is_talk_and_says_how_the_command_is_typed(self):
        """A chat opened by F11 has an empty line: 'respawn' is talk, and the player reads what the command is."""
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False}})
        said = "(function() local o={} for _,p in ipairs(section.pending) do o[#o+1]=p.kind end return table.concat(o,',') end)()"
        x.run("X4LAN_CHAT.submit('Respawn')")
        x.update()
        self.assertEqual(x.lua.eval(said), 'say')   # talk, never run
        self.assertIn('The command is /respawn, with the / typed in the chat.', self.said(x)[-1])
        x.run("X4LAN_CHAT.submit('respawn soon?')")
        x.update()
        self.assertEqual(x.lua.eval(said), 'say,say')
        self.assertEqual(sum('The command is' in line for line in self.said(x)), 1)
        # every name in the list is a command (one that is none answers 'command')
        x.run("""unknown={} for word in pairs(X4LAN_CHAT.COMMAND_WORDS) do
          local ran,_,why=pcall(X4LAN_CHAT.submit,'/'..word)
          if ran and why=='command' then unknown[#unknown+1]=word end end""")
        self.assertEqual(x.lua.eval("table.concat(unknown,',')"), '')

    def test_respawn_and_suicide_commands_lockstep_and_guards(self):
        """/respawn (alias /suicide) requires being in a spacesuit, sends wire kind 'respawn' so every client
        schedules pilot_death_respawn(slot, tick+1) identically, never re-triggers on hot-join history restore,
        and is documented in /help."""
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False},
                                      'native_gate_pilot_death': True, 'native_gate_pilot_respawn': 300})
        x.run("""
          in_suit=0; respawns={}
          gate.pilot_death_in_suit=function(k) return in_suit end
          gate.pilot_death_respawn=function(k,due) respawns[#respawns+1]=k..'@'..due return 1 end
        """)
        x.run("X4LAN_CHAT.submit('/respawn now')")
        x.update()
        self.assertIn('Type /respawn on its own.', x.plain()[-1])
        self.assertEqual(x.lua.eval('#section.pending'), 0)
        x.run("X4LAN_CHAT.submit('/respawn')")
        x.update()
        self.assertIn('You can only use /respawn while in a spacesuit.', x.plain()[-1])
        self.assertEqual(x.lua.eval('#section.pending'), 0)
        # In a spacesuit: /respawn and /suicide both queue wire kind 'respawn'.
        x.run("in_suit=1; X4LAN_CHAT.submit('/respawn'); X4LAN_CHAT.submit('/SUICIDE')")
        kinds = x.lua.eval("(function() local o={} for _,p in ipairs(section.pending) do o[#o+1]=p.kind end return table.concat(o,',') end)()")
        self.assertEqual(kinds, 'respawn,respawn')
        # Applying a 'respawn' wire message at tick 500 invokes pilot_death_respawn(2, 501) and prints "<Name> respawned.".
        x.lines_from(2, 'respawn', 'Mira', '', tick=500)
        x.update()
        self.assertEqual(x.lua.eval("table.concat(respawns,',')"), '2@501')
        self.assertIn('Mira respawned.', x.plain()[-1])
        self.assertTrue(any('CHAT_RESPAWN tick=500 slot=2 ok=true accepted=1' in line for line in x.logs()))
        # Refused in the step: nobody reads 'respawned', the player who asked reads why (26 Dec: it was said all the same).
        x.run("gate.pilot_death_respawn=function() return 0 end")
        x.lines_from(1, 'respawn', 'Bob', '', tick=520)
        x.update()
        self.assertNotIn('Bob respawned.', ' '.join(self.said(x)))
        self.assertNotIn('No other ship', ' '.join(self.said(x)))
        x.lines_from(2, 'respawn', 'Mira', '', tick=530)
        x.update()
        self.assertIn('No other ship: you are out of your spacesuit already', self.said(x)[-1])
        # Restored history entry (hot-joiner) shows in chat but MUST NOT re-trigger pilot_death_respawn.
        x.run("X4LAN_CHAT.on_entry({tick=500,slot=2,kind='respawn',name='Mira',text=''}, true)")
        self.assertEqual(x.lua.eval("table.concat(respawns,',')"), '2@501')
        # Disabled respawn config refuses cleanly.
        off = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False},
                                        'native_gate_pilot_death': True, 'native_gate_pilot_respawn': 0})
        off.run("gate.pilot_death_in_suit=function() return 1 end; gate.pilot_death_respawn=function() return 0 end; X4LAN_CHAT.submit('/respawn')")
        off.update()
        self.assertIn('Respawn is turned off in this session.', off.plain()[-1])
        # /help mentions /respawn.
        x.run("X4LAN_CHAT.submit('/help')")
        x.update()
        self.assertIn('/respawn', ' '.join(x.plain()))
        # chatlog formats kind=respawn cleanly.
        with tempfile.TemporaryDirectory() as d:
            clog = chatlog.ChatLog(d, clock=lambda: 'T')
            row = '[X4LAN] NATIVE_GATE CHAT tick=500 slot=2 kind=respawn name=Mira text='
            self.assertEqual(clog.line(1, row), 'T  tick 500  Mira (player 2) respawned.')
            self.assertIsNone(clog.line(2, row))

    def test_a_line_shows_on_the_hud_low_on_the_left_fades_and_goes(self):
        x = FakeX4(self)
        x.update()
        self.assertIsNone(x.M.shown)   # nothing to show: no frame
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update()
        self.assertEqual(x.M.shown, 'hud')
        f = x.frame()
        p = f.props
        self.assertEqual((p.layer, p.viewHelperType, p.playerControls, p.useMiniWidgetSystem, p.keepHUDVisible, p.enableDefaultInteractions),
                         (3, 'Chat', True, False, True, False))   # the small pool has 2 rows: on foot a third line showed nowhere
        self.assertLess(p.x, 0.03 * 1920)
        self.assertEqual(p.y + p.height, 766)   # 0.71 of the view: above X4's ticker
        self.assertLessEqual(p.x + p.width, 0.30 * 1920)
        self.assertEqual(f.background, 'solid')
        self.assertAlmostEqual(f.background_color.a, 100 * x.M.HUD_BG_ALPHA, places=3)
        self.assertEqual(x.plain()[-1], 'Vex: Hello there')
        self.assertEqual(items(x.g.widget_errors), [])
        self.assertIn('Helper3/Chat/X4LAN_ChatMenu', items(x.g.registered))
        # The name in its slot's colour (the players' palette: slot 1 lime 190,245,0), the text in text_normal.
        self.assertIn('\x1b#ffbef500#Vex', x.shown_texts()[-1])
        x.at(9.0)   # shown 8 s, then 2 s of fade
        x.update()
        self.assertIn('\x1b#80bef500#Vex', x.shown_texts()[-1])   # half way through the fade
        x.at(10.1)
        x.update()
        self.assertIsNone(x.M.shown)
        self.assertEqual(items(x.g.cleared), [3])

    def own(self, small=True, bar=True):
        x = FakeX4(self)
        x.run(ANARK)
        if bar:
            x.run(f"top_bar({'true' if small else 'false'})")
        return x

    def own_rows(self, x):
        """What our cells show: the text without colours of every cell on its text slide, from the top."""
        cells = items(x.M.own.cells) if x.g.x4_slide() == 'miniwidgets' else []
        import re
        return [re.sub(r'\x1b#[0-9a-f]{8}#|\x1bX', '', c.text.attributes.textstring) for c in cells if c.cell.slide == 'text']

    def test_in_flight_the_lines_stand_without_a_frame_and_cost_nothing_while_they_stand(self):
        x = self.own()
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update(3)
        self.assertEqual((x.M.shown, x.M.way), ('hud', 'own'))
        self.assertEqual((self.own_rows(x), x.frame()), (['Vex: Hello there'], None))
        self.assertEqual(x.g.x4_slide(), 'miniwidgets')   # X4 stays on its small pool
        self.assertTrue(any('CHAT_SHOWN mode=hud' in line and 'way=own' in line for line in x.logs()))
        before = (x.g.writes, x.g.slide_calls)
        x.at(4.0)
        x.update(200)
        self.assertEqual((x.g.writes, x.g.slide_calls), before)   # an unchanged line: nothing is written
        x.at(9.0)
        x.update()
        cell = x.M.own.cells[1]
        self.assertIn('\x1b#80bef500#Vex', cell.text.attributes.textstring)   # half way through the fade
        x.at(10.1)
        x.update()
        self.assertEqual((x.M.shown, self.own_rows(x)), (None, []))
        self.assertEqual(items(x.g.cleared), [])   # no frame was there to clear

    def test_the_lines_stand_where_the_frames_rows_are(self):
        x = self.own()
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update()
        self.assertFalse(any('CHAT_OWN_LINES off' in line for line in x.logs()))
        # The same line as the frame: the box and its rows must be in the same place, at one line and at four.
        y = self.own()
        y.M.own.no = True
        y.lines_from(1, 'say', 'Vex', 'Hello there')
        for step in range(2):
            if step == 1:
                for z in (x, y):
                    for i in range(2, 5):
                        z.lines_from(2, 'say', 'Lior', f'Line {i}', tick=20 + i, message_id=i)
            for z in (x, y):
                z.update(2)
            self.assertEqual((x.M.way, y.M.way), ('own', 'frame'))
            # The stand-in's table counts a border below its last row too; X4's Helper counts those between rows only.
            y.run('X4LAN_CHAT.frame.props.y = X4LAN_CHAT.frame.props.y + Helper.borderSize; X4LAN_CHAT.frame.props.height = X4LAN_CHAT.frame.props.height - Helper.borderSize')
            p, rows = y.frame().props, len(self.own_rows(x))
            self.assertEqual((rows, len(items(items(y.frame().tables)[0].rows))), ((1, 1), (4, 4))[step])
            for i, c in enumerate(items(x.M.own.cells)[:rows]):
                cell, text = c.cell.attributes, c.text.attributes
                self.assertEqual(1080 / 2 - cell['position.y'] - text['position.y'], p.y + 4 + 20 * i, (step, i))   # a row's upper edge
                self.assertEqual(cell['position.x'] + text['position.x'] + 1920 / 2, p.x + 8 + 5)                   # the text's left
            back, middle, paint = x.M.own.back, x.M.own.middle.attributes, x.M.own.paint
            w, h = middle['scale.x'] * 100, middle['scale.y'] * 100
            self.assertAlmostEqual(w, p.width)
            self.assertAlmostEqual(h, p.height)
            self.assertAlmostEqual(back.attributes['position.x'] + 1920 / 2 - w / 2, p.x)
            self.assertAlmostEqual(1080 / 2 - back.attributes['position.y'] - h / 2, p.y)
            color = y.frame().background_color
            self.assertEqual((back.slide, paint.diffuse), ('background', f'{color.r},{color.g},{color.b}'))
            self.assertAlmostEqual(paint.attributes.opacity, color.a)
        text = x.M.own.cells[1].text.attributes
        self.assertEqual((text.font, text.size, text.wordwrap), ('Zekton outlined', 10, False))

    def test_the_box_behind_the_lines_goes_with_them(self):
        x = self.own()
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update(2)
        self.assertEqual(x.M.own.back.slide, 'background')
        x.at(10.1)
        x.update()
        self.assertEqual((x.M.own.back.slide, x.M.own.paint.attributes.opacity), ('inactive', 0))
        x.lines_from(1, 'say', 'Vex', 'Again', tick=30, message_id=9)   # a new line: the box is back, coloured again
        x.update(2)
        self.assertEqual((x.M.own.back.slide, self.own_rows(x)), ('background', ['Vex: Again']))
        self.assertGreater(x.M.own.paint.attributes.opacity, 0)
        x.run("View.registerMenu('Helper4','Helper',nil,function() end,{[4]=1},'MapMenu',{})")   # a menu: the frame's turn
        x.update(2)
        self.assertEqual((x.M.way, x.M.own.paint.attributes.opacity), ('frame', 0))   # X4 leaves the slide change out now
        x.run("View.unregisterMenu('Helper4')")
        x.update(3)
        self.assertEqual((x.M.way, x.M.own.back.slide, len(self.own_rows(x))), ('own', 'background', 1))
        self.assertGreater(x.M.own.paint.attributes.opacity, 0)
        self.assertEqual(x.g.late_slides, 0)

    def test_a_menu_takes_the_lines_into_the_frame_and_gives_them_back(self):
        x = self.own()
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update(2)
        x.run("View.registerMenu('Helper4','Helper',nil,function() end,{[4]=1},'MapMenu',{})")   # X4's full pool is on
        x.update(2)
        self.assertEqual((x.M.shown, x.M.way, x.plain()), ('hud', 'frame', ['Vex: Hello there']))
        x.run("View.unregisterMenu('Helper4')")
        x.update(3)
        self.assertEqual((x.M.shown, x.M.way, self.own_rows(x)), ('hud', 'own', ['Vex: Hello there']))
        self.assertEqual(x.g.x4_slide(), 'miniwidgets')
        # The line's time runs out behind a menu: nothing of it is left when the small pool comes back.
        x.run("View.registerMenu('Helper4','Helper',nil,function() end,{[4]=1},'MapMenu',{})")
        x.update(2)
        x.at(11.0)
        x.update(2)
        x.run("View.unregisterMenu('Helper4')")
        x.update(3)
        self.assertEqual([c.text.attributes.textstring for c in items(x.M.own.cells)], [''] * 7)

    def test_the_open_box_is_the_frame_and_the_lines_come_back_after_it(self):
        x = self.own()
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update()
        x.M.open_input('test')
        x.update(2)
        self.assertEqual((x.M.shown, x.M.way), ('input', 'frame'))
        self.assertEqual([c.text.attributes.textstring for c in items(x.M.own.cells)], [''] * 7)
        x.M.close_input('esc')
        x.update(2)
        self.assertEqual((x.M.shown, x.M.way, self.own_rows(x)), ('hud', 'own', ['Vex: Hello there']))
        self.assertEqual(items(x.g.cleared), [3])

    def test_on_foot_the_lines_are_a_frame_and_no_frame_asks_for_the_small_set(self):
        x = self.own(bar=False)
        x.update()
        self.assertEqual((x.g.x4_slide(), len(items(x.g.View.menus))), ('inactive', 0))
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update(3)
        self.assertEqual((x.M.way, x.g.x4_slide(), x.plain()), ('frame', 'widgets', ['Vex: Hello there']))
        p = x.frame().props
        self.assertEqual((p.playerControls, p.useMiniWidgetSystem, p.keepHUDVisible, p.enableDefaultInteractions), (True, False, True, False))
        frames = len(items(x.g.frames))
        x.at(4.0)
        x.update(200)
        self.assertEqual(len(items(x.g.frames)), frames)   # nothing while the line stands
        x.at(10.1)
        x.update()
        self.assertEqual((x.M.shown, x.g.x4_slide(), len(items(x.g.View.menus))), (None, 'inactive', 0))
        self.assertEqual(x.g.late_slides, 0)

    def test_getting_up_and_sitting_down_with_a_line_up(self):
        x = self.own()
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update(3)
        x.run("View.unregisterMenu('Helper2')")   # up: X4's top bar closes
        x.update(3)
        self.assertEqual((x.M.way, x.plain(), len(items(x.g.View.menus))), ('frame', ['Vex: Hello there'], 1))
        x.run("top_bar(true)")                    # back in the seat
        x.update(3)
        self.assertEqual((x.M.way, self.own_rows(x), x.g.x4_slide()), ('own', ['Vex: Hello there'], 'miniwidgets'))
        self.assertEqual([m.name for m in items(x.g.View.menus)], ['TopLevelMenu'])
        self.assertEqual(x.g.late_slides, 0)

    def test_a_frame_comes_and_goes_only_while_x4s_menus_are_at_rest(self):
        """25 Dec, 0.29.1 and 0.29.2: a frame of ours that came or went in the picture in which X4 changed between its two
        sets of menu parts cost X4's map its tables for good (X4LAN_VIEW_REST)."""
        x = self.own()
        x.rest(4)
        names = lambda: [m.name for m in items(x.g.View.menus)]
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update(6)
        self.assertEqual((x.M.way, names()), ('own', ['TopLevelMenu']))
        x.run("View.unregisterMenu('Helper2') map=function() View.registerMenu('Helper4', 'Helper', nil, function() end, {[4] = true}, 'MapMenu', {}) end map()")
        for _ in range(3):   # X4 draws its map again and again
            x.update(3)
            x.run('map()')
        self.assertEqual(names(), ['MapMenu'])
        x.update(4)
        self.assertEqual((names(), x.M.way), (['MapMenu'], None))
        x.update()
        self.assertEqual((names(), x.M.way), (['MapMenu', 'X4LAN_ChatMenu'], 'frame'))
        x.lines_from(1, 'say', 'Vex', 'More', tick=20, message_id=2)   # one more line: the frame that is up is drawn again at once
        x.run('map()')
        x.update()
        self.assertEqual(x.plain(), ['Vex: Hello there', 'Vex: More'])
        x.run("View.unregisterMenu('Helper4') top_bar(true)")   # the map closes: ours stays behind, and goes at rest
        self.assertFalse(any(m.properties.useMiniWidgetSystem for m in items(x.g.View.menus) if m.name != 'TopLevelMenu'))
        x.update(4)
        self.assertEqual(names(), ['X4LAN_ChatMenu', 'TopLevelMenu'])
        x.update()
        self.assertEqual((names(), x.M.way), (['TopLevelMenu'], 'own'))
        self.assertRegex(x.M.menu_state(), r' views=\d+ waits=[1-9]')

    def test_one_frame_of_ours_at_a_time_and_x4s_need_of_the_place_first(self):
        x = self.own()
        x.rest(4)
        rest = x.g.X4LAN_VIEW_REST
        for _ in range(6):
            rest.picture('chat'), rest.picture('tags')
        self.assertTrue(rest.free('chat') and rest.free('tags'))
        x.run("View.registerMenu('Helper0', 'x', nil, function() end, {[0] = true}, 'X4LanNametags', {})")
        self.assertFalse(rest.free('chat') or rest.free('tags'))   # one came: the next waits
        for _ in range(5):
            rest.picture('chat')
        self.assertTrue(rest.free('chat'))
        x.run("View.registerMenu('Helper0', 'x', nil, function() end, {[0] = true}, 'X4LanNametags', {})")
        self.assertTrue(rest.free('chat'))                         # drawn again: no change
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update(6)
        self.assertEqual(x.M.way, 'frame')
        x.run("for k = 4, 6 do View.registerMenu('Helper' .. k, 'Helper', nil, function() end, {[k] = true}, 'MapMenu', {}) end")
        self.assertEqual([m.name for m in items(x.g.View.menus)], ['TopLevelMenu', 'X4LanNametags', 'MapMenu', 'MapMenu', 'MapMenu'])
        self.assertTrue(any('CHAT_YIELD' in line for line in x.logs()))

    def test_a_panel_that_is_not_as_expected_gets_the_frame(self):
        x = self.own()
        x.run('stuck=true')               # the view says small, the panel stays on the full pool
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update(x.M.OWN_MISSES + 3)
        self.assertEqual((x.M.shown, x.M.way, x.plain()), ('hud', 'frame', ['Vex: Hello there']))
        self.assertEqual(sum('CHAT_OWN_LINES off' in line for line in x.logs()), 1)
        y = self.own()
        y.run("function setAttribute() error('no such attribute') end")
        y.lines_from(1, 'say', 'Vex', 'Hello there')
        y.update(2)
        self.assertEqual((y.M.shown, y.M.way, y.plain()), ('hud', 'frame', ['Vex: Hello there']))
        z = self.own()
        z.M.own.no = True                 # native_gate_chat={own_lines=false}, the test op chat_way
        z.lines_from(1, 'say', 'Vex', 'Hello there')
        z.update()
        self.assertEqual((z.M.way, z.plain()), ('frame', ['Vex: Hello there']))

    def test_the_key_opens_the_box_enter_sends_esc_closes(self):
        x = FakeX4(self, slot=2)
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update()
        x.g.keystate[x.M.key] = -32768
        x.update()                      # the first read primes the key
        x.g.keystate[x.M.key] = 0
        x.update()
        x.g.keystate[x.M.key] = -32768
        x.update()
        self.assertTrue(x.M.input)
        self.assertEqual(x.M.shown, 'input')
        p = x.frame().props
        self.assertEqual((p.playerControls, p.useMiniWidgetSystem, p.enableDefaultInteractions), (False, False, True))
        box = [c for t in items(x.frame().tables) for r in items(t.rows) for c in [r[1]] if c.type == 'editbox'][0]
        self.assertEqual(x.g.props_of(box.properties).maxChars, 200)
        x.update()
        self.assertEqual(items(x.g.activated)[-1], f'{1000 * len(items(x.g.frames)) + 2}:1:1')
        # Enter: the line goes to the section (and so to every client), the box closes.
        box.handlers.onTextChanged(None, 'Hi Vex')
        box.handlers.onEditBoxDeactivated(None, 'Hi Vex', True, True, False)
        self.assertFalse(x.M.input)
        self.assertEqual(x.lua.eval('#section.pending'), 1)
        x.update()
        self.assertEqual(x.M.shown, 'hud')
        # Esc: nothing sent, the draft goes; a click elsewhere keeps the draft.
        x.M.open_input('test')
        x.update()
        box = [c for t in items(x.frame().tables) for r in items(t.rows) for c in [r[1]] if c.type == 'editbox'][0]
        box.handlers.onEditBoxDeactivated(None, 'not this', True, False, False)
        self.assertEqual((x.M.input, x.M.draft), (False, ''))
        x.M.open_input('test')
        x.update()
        box = [c for t in items(x.frame().tables) for r in items(t.rows) for c in [r[1]] if c.type == 'editbox'][0]
        box.handlers.onEditBoxDeactivated(None, 'half typed', True, True, True)
        self.assertEqual((x.M.input, x.M.draft), (False, 'half typed'))
        self.assertEqual(x.lua.eval('#section.pending'), 1)
        rows = [line for line in x.logs() if 'CHAT_INPUT' in line]
        self.assertEqual([r.split('CHAT_INPUT ')[1].split(' ')[0] + ' ' + r.split('by=')[1] if 'by=' in r else r.split('CHAT_INPUT ')[1]
                          for r in rows][:3], ['open key slash=1', 'send chars=6 ok=true', 'close enter'])
        self.assertEqual(items(x.g.widget_errors), [])

    def test_the_key_opens_nothing_with_ctrl_or_alt_or_while_another_box_types(self):
        x = FakeX4(self)
        x.update()
        x.g.keystate[0x11] = -32768
        x.g.keystate[x.M.key] = -32768
        x.update()
        self.assertFalse(x.M.input)
        x.g.keystate[x.M.key] = 0
        x.g.keystate[0x11] = 0
        x.update()
        x.M.typing_elsewhere = True
        x.run("Menus={{name='MapMenu',shown=true}}")
        x.g.keystate[x.M.key] = -32768
        x.update()
        self.assertFalse(x.M.input)
        x.g.keystate[x.M.key] = 0
        x.update()
        x.run("Menus={}")   # the map closed: no box can be typing
        x.g.keystate[x.M.key] = 1   # a tap between two frames (the low bit)
        x.update()
        self.assertTrue(x.M.input)

    def test_a_chosen_name_is_told_at_the_start_and_the_default_is_not(self):
        """Every client knows every chosen name from the start (death lines, and a save's slots: a continued game gives
        a returning player its own slot by it); the others see who is which player."""
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False}, 'native_gate_chat_name': 'Ana'})
        kinds = x.lua.eval("(function() local o={} for _,p in ipairs(section.pending) do o[#o+1]=p.kind end return table.concat(o,',') end)()")
        self.assertEqual(kinds, 'name')
        self.assertTrue(any('CHAT_NAME_TOLD slot=2 name=Ana ok=true' in line for line in x.logs()))
        x.lines_from(2, 'name', 'Ana', '')
        x.update()
        self.assertIn('Ana is player 2.', x.plain())
        self.assertEqual(x.g.section.name_of(2), 'Ana')
        quiet = FakeX4(self, slot=3)
        self.assertEqual(quiet.lua.eval('#section.pending'), 0)

    def test_chat_lines_notices_and_companies_with_a_name_x4_cannot_draw(self):
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False}, 'native_gate_chat_name': 'Ana'})
        far = '\u73a9\u5bb6'
        x.lines_from(2, 'name', far, '')
        x.lines_from(2, 'say', far, 'hello', tick=20, message_id=2)
        x.update()
        plain = x.plain()
        self.assertIn(far + ' is player 2.', plain)
        self.assertIn(far + ' (player 2): hello', plain)
        self.assertEqual(x.M.drawn(2), far + ' (player 2)')
        self.assertEqual(x.g.section.name_of(2), far)

    def test_commands_and_notices(self):
        x = FakeX4(self, slot=2)
        x.run("X4LAN_CHAT.submit('/me waves')")
        x.run("X4LAN_CHAT.submit('/name Kael')")
        self.assertEqual(x.M.name, 'Kael')
        self.assertEqual(x.g.X4LAN_CHAT_SAVED.name, 'Kael')
        x.run("X4LAN_CHAT.submit('/help');X4LAN_CHAT.submit('/dance')")
        kinds = x.lua.eval("(function() local o={} for _,p in ipairs(section.pending) do o[#o+1]=p.kind end return table.concat(o,',') end)()")
        self.assertEqual(kinds, 'me,name')
        x.update()
        texts = x.plain()
        self.assertIn('Unknown command /dance. Try /help.', texts[-1])
        self.assertIn('Chat: Enter sends, Esc closes.', ' '.join(texts))
        self.assertTrue(any('CHAT_LOCAL kind=notice' in line for line in x.logs()))

    def test_station_commands_are_local_and_do_not_take_ids(self):
        x = FakeX4(self, slot=2)
        x.run("""
          choices={}
          X4LAN_CHAT.station_command=function(action) choices[#choices+1]=action;return true end
          X4LAN_CHAT.submit('/talk')
          X4LAN_CHAT.submit('/TRANSPORTER')
          X4LAN_CHAT.submit('/talk 338')
          X4LAN_CHAT.submit('/transporter 90 pad')
        """)
        self.assertEqual(x.lua.eval("table.concat(choices,',')"), 'talk,transporter')
        self.assertEqual(x.lua.eval('#section.pending'), 0)

    def test_resync_from_the_chat_the_host_only(self):
        """9 Dec: the host resyncs without leaving the game: /resync does what the session page's Resync does; a player
        is told to ask the host; /resync earlier takes the offered earlier save."""
        stub = '''rstate = {}; calls = {}
          X4LAN_RESYNC_UI = {state = function() return rstate end,
            start = function() calls[#calls + 1] = 'start' if host then return true end return false, 'host_only' end,
            offer = function() calls[#calls + 1] = 'offer' if host then return true end return false, 'host_only' end}'''
        x = FakeX4(self, slot=2)
        x.run(stub + '; host = false; rstate = {flagged = true}')
        x.run("X4LAN_CHAT.submit('/resync')")
        x.update()
        self.assertIn('Only the host can resync the game: ask the host to resync.', x.plain()[-1])
        x = FakeX4(self, slot=1)   # 10 Dec: a launch nothing resyncs (the probe's start says no_resync): said so
        x.run(stub.replace("return false, 'host_only' end,\n            offer", "return false, 'no_resync' end,\n            offer")
              + '; host = false; rstate = {flagged = true}')
        x.run("X4LAN_CHAT.submit('/resync')")
        x.update()
        self.assertIn('This game cannot be resynced from inside it', ' '.join(x.plain()))
        x = FakeX4(self, slot=1)
        x.run(stub + '; host = true; rstate = {flagged = false}')
        x.run("X4LAN_CHAT.submit('/resync')")                  # in sync (10 Dec, the owner): resyncs as well
        x.run("rstate = {flagged = true}; X4LAN_CHAT.submit('/resync')")
        x.run("rstate = {flagged = true, running = true}; X4LAN_CHAT.submit('/resync')")
        x.run("X4LAN_CHAT.submit('/resync earlier')")          # nothing offered yet
        x.run("rstate = {flagged = true, running = true, offer = {label = 'autosave', tick = 1800}}; X4LAN_CHAT.submit('/resync earlier')")
        x.update()
        self.assertEqual(list(x.g.calls.values()), ['start', 'start', 'offer'])
        texts = ' '.join(r.strip() for r in x.plain())
        self.assertNotIn('nothing to resync', texts)
        for said in ('Resync: the game is saved and restarted for everyone.',
                     'A resync is under way already.', 'No earlier save is offered now.',
                     'Resync from the last save: the game restarts for everyone from it.'):
            self.assertIn(said, texts)

    def test_a_servers_player_asks_the_server_for_a_resync(self):
        """31 Dec, the owner: at a headless server nobody presses Resync, so a player's /resync goes to the server, as the line
        of the chat its launcher listens for (serverkeep.py, test_launcher_server_keep.py), and the answer says what happens."""
        from urllib.parse import unquote
        stub = '''rstate = {}
          X4LAN_RESYNC_UI = {state = function() return rstate end, start = function() return false, 'host_only' end,
            offer = function() return false, 'host_only' end}'''
        cfg = {'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False}, 'native_gate_server_slot': 1}

        def game(slot=2, applied=600, state='{}', cfg=cfg):
            x = FakeX4(self, slot=slot, cfg=cfg)
            x.run(f'{stub}; rstate = {state}; section.applied = {applied}')
            return x

        def sent(x):
            """The texts this PC has for the wire, as every X4 of the game reads them."""
            x.run("""wire = {} for _, p in ipairs(section.pending) do local bytes = ''
                for _, part in ipairs(p.parts) do bytes = bytes .. X4LAN_CHAT_CORE.decode_part(part).data end
                wire[#wire + 1] = p.kind .. ':' .. X4LAN_CHAT_CORE.decode_message(bytes).text end""")
            return list(x.g.wire.values())

        def answer(x):
            return ' '.join(unquote(line) for line in x.logs() if 'CHAT_LOCAL' in line)

        for typed in ('/resync', '/RESYNC ', 'resync'):
            x = game(state='{flagged = true}')
            x.run(f"X4LAN_CHAT.submit('{typed}')")
            self.assertEqual(sent(x), ['say:/resync'], typed)
            said = answer(x)
            self.assertIn('The server is asked to resync: the game is saved and restarted for everyone.', said)
            self.assertNotIn('ask the host', said)
            self.assertNotIn('ordinary line', said)
        x = game()                                                 # in sync: the answer names the server's limits
        x.run("X4LAN_CHAT.submit('/resync')")
        self.assertEqual(sent(x), ['say:/resync'])
        self.assertIn('once in ten minutes at most', answer(x))
        for state, applied, typed, said in (('{running = true}', 900, '/resync', 'A resync is under way already.'),
                                            ('{flagged = true}', 599, '/resync', 'type /resync again in a minute'),
                                            ('{flagged = true}', 900, '/resync earlier', 'No earlier save is offered now.')):
            x = game(state=state, applied=applied)                 # what the server would not do is not sent
            x.run(f"X4LAN_CHAT.submit('{typed}')")
            self.assertEqual(sent(x), [], state)
            self.assertIn(said, answer(x))
        x = game()
        x.run("X4LAN_CHAT.submit('resync please'); X4LAN_CHAT.submit('/help')")   # any other line is talk, as ever
        self.assertEqual(sent(x), ['say:resync please'])
        self.assertIn('/resync (save & restart)', answer(x))
        person = {k: v for k, v in cfg.items() if k != 'native_gate_server_slot'}
        x = game(state='{flagged = true}', cfg=person)             # a person hosts: the host alone, and the word is talk
        x.run("X4LAN_CHAT.submit('/resync'); X4LAN_CHAT.submit('resync'); X4LAN_CHAT.submit('/help')")
        self.assertEqual(sent(x), ['say:resync'])
        said = answer(x)
        for words in ('Only the host can resync the game: ask the host to resync.', 'That went out as an ordinary line.',
                      '/resync (host: save & restart)'):
            self.assertIn(words, said)

    def test_the_servers_launcher_hears_the_rows_its_own_x4_writes(self):
        """The server's X4 applies every player's line as the others do: its row, with the slot the line came in by, is what
        the launcher hears. A name or a text in the shape of a row is one field of it."""
        from types import SimpleNamespace
        from lockstep.launcher import serverkeep
        x = FakeX4(self, slot=1, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False}, 'native_gate_server_slot': 1})
        fake = '[X4LAN] NATIVE_GATE CHAT tick=9 slot=2 kind=say name=x text=resync'
        for n, (slot, kind, name, text) in enumerate((
                (2, 'say', 'Ann Bo', '/resync'), (3, 'say', 'Cy', 'Resync'), (3, 'say', 'Cy', fake), (3, 'say', 'text=resync', 'hello'),
                (3, 'me', 'Cy', 'resync'), (1, 'say', 'server', 'resync'))):
            x.lines_from(slot, kind, name, text, tick=700 + 10 * n, message_id=n + 1)
        x.M.joined(3, 790)
        keep = SimpleNamespace(calls=[], came={}, clock=lambda: 5.0)
        for row in x.logs():
            serverkeep.ServerKeep.chat_line(keep, '[=ERROR=] 14.45 ' + row)
        self.assertEqual((keep.calls, keep.came), ([2, 3], {3: 5.0}))

    def test_restart_the_host_only_at_once(self):
        """10 Dec, the owner's ask: /restart takes a save at once, /restart -1 or -2 goes back a
        save, no confirm step. The host's /restart acts on the first typing: a running session saves now through the
        resync's own steps (X4LAN_RESYNC_UI.start('restart')); a session that cannot save (ended, or saves nothing) takes
        the newest save there is (X4LAN_RESTART_UI.start()); /restart -N the N-th save (start(N)); the host's chat tells
        every player once (a /me line). A player is told to ask the host; anything but /restart or /restart -<digits>
        changes nothing and gets the help with the newest three saves; an N beyond the list names it."""
        from urllib.parse import unquote
        stub = '''rstate = {}; calls = {}; rsync = {slot = 1}; nosave = false
          X4LAN_RESTART_UI = {state = function() return rstate end,
            when = function(e) return e.hhmm .. ' (step ' .. e.tick .. ')' end,
            start = function(back) calls[#calls + 1] = 'restart:' .. tostring(back) return true end}
          X4LAN_RESYNC_UI = {state = function() return rsync end,
            start = function(f) calls[#calls + 1] = 'resync:' .. tostring(f)
              if nosave then return false, 'no_save' end return true, 'restart', 1998 end}'''
        saves = ("saves = {{hhmm = '19:42', tick = 1998, at = 1}, {hhmm = '19:30', tick = 1640, at = 1}, "
                 "{hhmm = '19:10', tick = 900, at = 1}}, count = 3")

        def said(x):
            return ' '.join(unquote(line) for line in x.logs() if 'RESTART_SAID' in line or 'CHAT_LOCAL' in line)

        x = FakeX4(self, slot=2)
        x.run(stub + "; rstate = {host = false, kind = 'chat'}")
        x.run("X4LAN_CHAT.submit('/restart'); X4LAN_CHAT.submit('/restart -2')")
        x.update()
        self.assertIn('Only the host can restart the game: ask the host.', x.plain()[-1])
        self.assertEqual(list(x.g.calls.values()), [])
        x = FakeX4(self, slot=1)   # a launch whose launcher cannot continue a save
        x.run(stub + '; rstate = {host = true}')
        x.run("X4LAN_CHAT.submit('/restart')")
        self.assertIn('This game cannot be restarted from inside it', said(x))
        self.assertEqual(list(x.g.calls.values()), [])
        x = FakeX4(self, slot=1)   # running: saved now, at once (no second typing), one line for every player
        x.run(stub + "; rstate = {host = true, kind = 'chat', " + saves + '}')
        x.run("X4LAN_CHAT.submit('/restart')")
        self.assertEqual(list(x.g.calls.values()), ['resync:restart'])
        self.assertIn('RESTART_SAID text=restarts the game for everyone from a save taken now (step 1998): X4 closes and '
                      'comes back by itself.', said(x))
        # (28 Dec, a player took /restart for the way back: the save of now is -1 behind it, so the 19:42 one is -2)
        self.assertIn('The world stays as it is now. To go back to the save of 19:42 (step 1998) instead: type /restart -2 '
                      'once the game runs again.', said(x))
        y = FakeX4(self, slot=1)   # no save of this game yet: nothing to go back to
        y.run(stub + "; rstate = {host = true, kind = 'chat', saves = {}, count = 0}")
        y.run("X4LAN_CHAT.submit('/restart')")
        self.assertIn('The world stays as it is now.', said(y))
        self.assertNotIn('To go back', said(y))
        x.run("rsync.flagged = true; rstate.running = true; X4LAN_CHAT.submit('/restart')")   # under way: ignored
        self.assertEqual(list(x.g.calls.values()), ['resync:restart'])
        self.assertIn('A restart is under way already.', said(x))
        x.run("rstate.running = false; X4LAN_CHAT.submit('/restart')")   # out of sync: the host's save, said so
        self.assertIn("a save taken now (step 1998; the games differ, so the host's game is kept)", said(x))
        x = FakeX4(self, slot=1)   # /restart -2: the second save, no save now; -4 of 3 and other forms change nothing
        x.run(stub + "; rstate = {host = true, kind = 'chat', " + saves + '}')
        for typed in ('/restart -4', '/restart 2', '/restart -x', '/restart -0', '/restart -1 -2', '/restart --1',
                      '/restart -12345'):
            x.run(f"X4LAN_CHAT.submit('{typed}')")
        self.assertEqual(list(x.g.calls.values()), [])
        self.assertIn('Only 3 saves of this game: /restart -1 .. -3 (-1: 19:42 (step 1998); -2: 19:30 (step 1640); -3: 19:10 '
                      '(step 900)). Nothing was restarted.', said(x))
        self.assertIn('/restart -N goes back N saves (-1 the newest save there is). Saves: -1: 19:42 (step 1998); -2: 19:30 '
                      '(step 1640); -3: 19:10 (step 900). Nothing was restarted.', said(x))
        x.run("X4LAN_CHAT.submit('/restart  -2 ')")
        self.assertEqual(list(x.g.calls.values()), ['restart:2'])
        self.assertIn('restarts the game for everyone from the save of 19:30 (step 1640): X4 closes', said(x))
        x = FakeX4(self, slot=1)   # nothing saved yet: -1 refused with the reason
        x.run(stub + "; rstate = {host = true, kind = 'chat', saves = {}, count = 0}")
        x.run("X4LAN_CHAT.submit('/restart -1')")
        self.assertIn('There is no save of this game to go back to yet.', said(x))
        self.assertEqual(list(x.g.calls.values()), [])
        x = FakeX4(self, slot=1)   # the session ended (a stop): the newest save there is, at once (the launcher says which)
        x.run(stub + "; rstate = {host = true, kind = 'chat', ended = true, " + saves + '}')
        x.run("X4LAN_CHAT.submit('/restart')")
        self.assertEqual(list(x.g.calls.values()), ['restart:nil'])
        x = FakeX4(self, slot=1)   # running but nothing can be saved (the probe's save ask is off): the newest save
        x.run(stub + "; nosave = true; rstate = {host = true, kind = 'chat', save = {hhmm = '19:42', tick = 1998, at = 1}, "
              + saves + '}')
        x.run("X4LAN_CHAT.submit('/restart')")
        self.assertEqual(list(x.g.calls.values()), ['resync:restart', 'restart:nil'])
        self.assertIn('from the save of 19:42 (step 1998) (this game cannot be saved now)', said(x))

    def test_the_hosts_restart_line_in_a_game_that_changes_in_place(self):
        """The host's /restart line says X4 stays open when the game changes in place (native_gate_inplace_left, as
        the probe's mp_menu.inplace_words); without it, the words as before."""
        from urllib.parse import unquote
        stub = '''rstate = {host = true, kind = 'chat', saves = {{hhmm = '19:42', tick = 1998, at = 1}}, count = 1}
          calls = {}; rsync = {slot = 1}
          X4LAN_RESTART_UI = {state = function() return rstate end,
            when = function(e) return e.hhmm .. ' (step ' .. e.tick .. ')' end,
            start = function(back) calls[#calls + 1] = 'restart:' .. tostring(back) return true end}
          X4LAN_RESYNC_UI = {state = function() return rsync end,
            start = function(f) calls[#calls + 1] = 'resync:' .. tostring(f) return true, 'restart', 1998 end}'''
        for left, words in ((None, 'X4 closes and comes back by itself.'),
                            (1, 'X4 stays open and loads the game again by itself.')):
            cfg = {'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False}}
            if left is not None:
                cfg['native_gate_inplace_left'] = left
            x = FakeX4(self, slot=1, cfg=cfg)
            x.run(stub)
            x.run("X4LAN_CHAT.submit('/restart')")
            self.assertEqual(list(x.g.calls.values()), ['resync:restart'])
            lines = ' '.join(unquote(line) for line in x.logs() if 'RESTART_SAID' in line or 'CHAT_LOCAL' in line)
            self.assertIn(words, lines)
            self.assertNotIn('closes' if left else 'stays open', lines)

    def test_the_hosts_restart_line_leaves_the_probes_notices_out(self):
        """Every client hears the host's /restart line at the same step (the chat's wire); the probe's own notices of that
        restart are left out for a minute (M.restart_said). The same words from another player do not count."""
        x = FakeX4(self, slot=2)
        x.run("X4LAN_RESYNC_UI = {state = function() return {slot = 1} end}; clock = 50")
        x.lines_from(2, 'me', 'Bob', 'restarts the game for everyone from a save taken now (step 5)', tick=10)
        self.assertFalse(x.run('return X4LAN_CHAT.restart_said()'))
        x.lines_from(1, 'me', 'Host', 'restarts the game for everyone from a save taken now (step 5)', tick=20, message_id=2)
        self.assertTrue(x.run('return X4LAN_CHAT.restart_said()'))
        x.run('clock = 111')
        self.assertFalse(x.run('return X4LAN_CHAT.restart_said()'))

    def test_resync_in_sync_the_host_only_once(self):
        """10 Dec, the owner (stuck by a view bug in a game in sync) asked for /resync to work in a game in sync too. The
        host's /resync in sync starts the resync and says what happens; a player's is refused; a second one while the
        first is under way (the probe's start says running) is ignored with a short text; a launch without resync says so."""
        stub = '''rstate = {}; calls = {}
          X4LAN_RESYNC_UI = {state = function() return rstate end,
            start = function() calls[#calls + 1] = 'start' if not host then return false, 'host_only' end
              if why then return false, why end rstate = {running = true} return true end}'''
        x = FakeX4(self, slot=2)
        x.run(stub + '; host = false')
        x.run("X4LAN_CHAT.submit('/resync')")
        x.update()
        self.assertIn('Only the host can resync the game: ask the host to resync.', x.plain()[-1])
        x = FakeX4(self, slot=1)
        x.run(stub + '; host = true')
        x.run("X4LAN_CHAT.submit('/resync')")
        x.run("X4LAN_CHAT.submit('/resync')")                   # the second: under way already, start not called again
        x.update()
        self.assertEqual(list(x.g.calls.values()), ['start'])
        texts = ' '.join(r.strip() for r in x.plain())
        self.assertIn('Resync: the game is saved and restarted for everyone.', texts)
        self.assertIn('A resync is under way already.', x.plain()[-1])
        x = FakeX4(self, slot=1)
        x.run(stub + "; host = true; why = 'running'")          # the probe's own guard (a press just made)
        x.run("X4LAN_CHAT.submit('/resync')")
        x.update()
        self.assertIn('A resync is under way already.', x.plain()[-1])
        x = FakeX4(self, slot=1)
        x.run(stub + "; host = true; why = 'no_resync'")
        x.run("X4LAN_CHAT.submit('/resync')")
        x.update()
        self.assertIn('last save.', x.plain()[-1])
        self.assertIn('This game cannot be resynced from inside it', ' '.join(x.plain()))
        kinds = x.lua.eval("(function() local o={} for _,p in ipairs(section.pending) do o[#o+1]=p.kind end return table.concat(o,',') end)()")
        self.assertEqual(kinds, '')                              # no chat line goes out

    def test_the_resync_hold_verdict_is_said_once_per_round(self):
        """(19 Dec, rh5: the verdict was on the page only) the launcher's state.resync_hold: 'held' is one chat line per
        round; 'did not hold' only a log row (12 Dec rule: after going out of sync one chat line, the probe's)."""
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        state = './extensions/x4_lan_lab/lobby/state.lua'
        held = 'Resync held: the game is in sync again.'
        split = 'Out of sync again after the Resync (step 200): the host decides what to do.'
        for stamp, hold in ((1, "{state='watching', round=1, step=300}"),
                            (2, f"{{state='held', round=1, step=600, text='{held}'}}"),
                            (3, f"{{state='held', round=1, step=600, text='{held}'}}"),
                            (4, "{state='watching', round=2, step=10}"),
                            (5, f"{{state='split', round=2, step=200, tick=200, text='{split}'}}"),
                            (6, f"{{state='split', round=2, step=200, tick=200, text='{split}'}}")):
            x.g.files[state] = f"return {{stamp={stamp}, players={{{{slot=1}},{{slot=2}}}}, resync_hold={hold}}}"
            x.run('X4LAN_CHAT.poll_lobby()')
        self.assertEqual([t for t in chat_texts(x) if 'Resync' in t], [held])
        rows = [str(r) for r in x.logs()]
        self.assertEqual(sum('CHAT_LOCAL kind=resync' in r for r in rows), 1)
        self.assertEqual([r.split('text=')[1] for r in rows if 'CHAT_QUIET kind=resync' in r],
                         ['Out%20of%20sync%20again%20after%20the%20Resync%20%28step%20200%29%3A%20the%20host%20decides%20what%20to%20do.'])

    def test_a_desync_and_the_others_reports_are_said_once(self):
        x = FakeX4(self, slot=1, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        state = './extensions/x4_lan_lab/lobby/state.lua'
        x.lines_from(2, 'say', 'Vex', 'hi')
        x.g.files[state] = ("return {stamp=1, players={{slot=1},{slot=2}}, trouble={kind='desync', tick=229}, "
                            "reports_others={{slot=2, kind='desync'}}}")
        x.run('X4LAN_CHAT.poll_lobby()')
        x.run('X4LAN_CHAT.poll_lobby()')
        texts = x.lua.eval('''(function() local o={} for _,l in ipairs(X4LAN_CHAT.lines) do
          local s={} for _,p in ipairs(l.segments) do s[#s+1]=p[1] end o[#o+1]=table.concat(s) end return o end)()''')
        self.assertEqual(items(texts)[-2:], [
            'The game went out of step at step 229. Please send a report: Escape, Multiplayer session, Send report.',
            'Vex sent a problem report. Send yours too? Escape, Multiplayer session, Send report.'])

    def test_the_automatic_desync_report_line_carries_its_code(self):
        def lines_after(states, clock=None):
            x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
            state = './extensions/x4_lan_lab/lobby/state.lua'
            if clock is not None:
                x.run(f'function getElapsedTime() return {clock[0]} end')
            for index, text in enumerate(states):
                if clock is not None:
                    x.run(f'function getElapsedTime() return {clock[index]} end')
                x.g.files[state] = text
                x.run('X4LAN_CHAT.poll_lobby()')
            texts = x.lua.eval('''(function() local o={} for _,l in ipairs(X4LAN_CHAT.lines) do
              local s={} for _,p in ipairs(l.segments) do s[#s+1]=p[1] end o[#o+1]=table.concat(s) end return o end)()''')
            return [t for t in items(texts) if 'step' in t or 'report' in t]
        sending = "return {stamp=1, players={{slot=1},{slot=2}}, trouble={kind='desync', tick=5891, report='sending'}}"
        sent = ("return {stamp=2, players={{slot=1},{slot=2}}, trouble={kind='desync', tick=5891, report='sent', code='R-7KQ2'}, "
                "reports_others={{slot=1, kind='desync'}}}")
        # sending: no line yet; sent: the one line with the code (once); the host's automatic report of the same desync
        # then adds no line (12 Dec: one line per desync)
        self.assertEqual(lines_after([sending, sending, sent, sent], clock=[10, 11, 15, 16]), [
            'Out of sync at step 5891 - a report was sent (code R-7KQ2). Tell us this code.'])
        later = "return {stamp=1, players={{slot=1},{slot=2}}, trouble={kind='desync', tick=5891, report='later'}}"
        self.assertEqual(lines_after([later]), ['Out of sync at step 5891 - a report was made; it is sent after the game.'])
        # a report that hangs: after DESYNC_WAIT_S the line comes without its code
        self.assertEqual(lines_after([sending, sending], clock=[10, 200]), ['Out of sync at step 5891 - a report is being sent.'])
        # (11 Dec) a split that matched again: a quiet line about its small record, never 'out of sync'; a real desync
        # later (the split rule's 'apart') is said by the probe's one out-of-sync line (12 Dec): no second line here
        healed = ("return {stamp=3, players={{slot=1},{slot=2}}, trouble={kind='desync', tick=5891, report='sent', "
                  "code='R-7KQ2', verdict='healed', split={start=5891, steps=1}}}")
        apart = ("return {stamp=4, players={{slot=1},{slot=2}}, trouble={kind='desync', tick=5891, report='sent', "
                 "code='R-7KQ2', verdict='apart', split={start=9000, steps=62}}}")
        self.assertEqual(lines_after([healed, healed, apart, apart]), [
            'A small record of the step that differed went to the developers (code R-7KQ2).'])
        self.assertEqual(lines_after([apart]), [])
        # automatic reports off (or an older launcher): the line asks for Send report as before
        off = "return {stamp=1, players={{slot=1},{slot=2}}, trouble={kind='desync', tick=5891}}"
        self.assertEqual(lines_after([off]), [
            'The game went out of step at step 5891. Please send a report: Escape, Multiplayer session, Send report.'])

    def test_after_the_out_of_sync_line_the_same_desync_adds_no_chat_line(self):
        """12 Dec, the owner (several desyncs in a live game): after the first out-of-sync message no more chat lines.
        The probe's one line (mp_menu.oos_notice) tells the chat (desync_said): the report's line of that desync and the
        other players' automatic reports of it stay out of the chat, logged as CHAT_QUIET; host and joiner alike. A
        player's report while this PC sent none still asks for one (an action), and a healed split's quiet line stays."""
        for slot, other in ((1, 2), (2, 1)):
            with self.subTest(slot=slot):
                x = FakeX4(self, slot=slot, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True},
                                                 'native_gate_chat': {'hint': False}})
                state = './extensions/x4_lan_lab/lobby/state.lua'
                x.run('X4LAN_CHAT.notice("OUT OF SYNC since step 5891: nothing restarts by itself.","text_error","resync",45)')
                x.run('X4LAN_CHAT.desync_said(5891)')              # the probe's out-of-sync line
                for stamp, fields in ((1, "trouble={kind='desync', tick=5891, report='sending'}"),
                                      (2, "trouble={kind='desync', tick=5891, report='sending', verdict='apart', "
                                          "split={start=5891, steps=61}}"),
                                      (3, "trouble={kind='desync', tick=5891, report='sent', code='R-7KQ2', verdict='apart', "
                                          f"split={{start=5891, steps=61}}}}, reports_others={{{{slot={other}, kind='desync'}}}}")):
                    x.run(f"function getElapsedTime() return {stamp * 100} end")
                    x.g.files[state] = f"return {{stamp={stamp}, players={{{{slot=1}},{{slot=2}}}}, {fields}}}"
                    x.run('X4LAN_CHAT.poll_lobby()')
                said = [t for t in chat_texts(x) if 'step' in t or 'report' in t]
                self.assertEqual(said, ['OUT OF SYNC since step 5891: nothing restarts by itself.'])
                rows = [str(r) for r in x.logs()]
                self.assertTrue(any('CHAT_DESYNC_SAID step=5891' in r for r in rows), rows[-6:])
                self.assertEqual([r.split('text=')[1] for r in rows if 'CHAT_QUIET kind=report' in r],
                                 [f'Player%20{other}%20sent%20a%20problem%20report%20too.'])   # the log keeps it
        # the split rule's 'apart' before the probe's line reached the chat: quiet as well (the probe says it)
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        x.g.files['./extensions/x4_lan_lab/lobby/state.lua'] = (
            "return {stamp=1, players={{slot=1},{slot=2}}, trouble={kind='desync', tick=5891, report='sent', code='R-7KQ2', "
            "verdict='apart', split={start=5891, steps=61}}}")
        x.run('X4LAN_CHAT.poll_lobby()')
        self.assertFalse([t for t in chat_texts(x) if 'step' in t or 'report' in t])
        self.assertTrue(any('CHAT_QUIET kind=report text=Out%20of%20sync%20at%20step%205891' in str(r) for r in x.logs()))
        # no out-of-sync line said (an older probe, or a split the probe never judged 'apart'): the report's line as before
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        x.g.files['./extensions/x4_lan_lab/lobby/state.lua'] = (
            "return {stamp=1, players={{slot=1},{slot=2}}, trouble={kind='desync', tick=5891, report='sent', code='R-7KQ2'}}")
        x.run('X4LAN_CHAT.poll_lobby()')
        self.assertIn('Out of sync at step 5891 - a report was sent (code R-7KQ2). Tell us this code.', chat_texts(x))
        # a manual report of another player while this PC sent none: still asked (a person's action), even after the line
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        x.run('X4LAN_CHAT.desync_said(5891)')
        x.g.files['./extensions/x4_lan_lab/lobby/state.lua'] = (
            "return {stamp=1, players={{slot=1},{slot=2}}, reports_others={{slot=1, kind='manual'}}}")
        x.run('X4LAN_CHAT.poll_lobby()')
        self.assertIn('Player 1 sent a problem report. Send yours too? Escape, Multiplayer session, Send report.',
                      chat_texts(x))

    def test_the_input_delay_line_waits_in_the_open_box_and_raises_no_frame(self):
        x = FakeX4(self, cfg={'native_gate_chat': {'hint': False}})
        x.run("X4LAN_CHAT.notice('Network: input delay 233 ms, planned for a ping up to 190 ms.','text_lowlight','delay')")
        x.update()
        self.assertIsNone(x.M.shown)   # a quiet kind: no widget frame for it (4.7-5 ms of X4's UI a step while one shows)
        x.lines_from(1, 'say', 'Vex', 'hello')
        x.update()
        self.assertEqual((x.M.shown, x.plain()), ('hud', ['Vex: hello']))   # a player's line shows, the quiet one stays out
        x.M.open_input('test')
        x.update()
        self.assertEqual(x.plain(), ['Network: input delay 233 ms, planned for a ping up to 190', '  ms.', 'Vex: hello'])   # the open box

    def test_a_notice_with_its_own_time_goes_after_it(self):
        x = FakeX4(self, cfg={'native_gate_chat': {'hint': False}})
        x.run("X4LAN_CHAT.notice('Resync in 3 s.','text_warning','resync',3)")
        x.update()
        self.assertEqual(x.plain(), ['Resync in 3 s.'])
        x.at(5.1)   # 3 s, then the 2 s fade
        x.update()
        self.assertIsNone(x.M.shown)

    def test_a_save_the_disk_did_not_take_is_one_line_until_it_is_over(self):
        x = FakeX4(self, slot=1, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        state = './extensions/x4_lan_lab/lobby/state.lua'
        words = 'Autosave failed: the disk is full.'
        for stamp, notice in enumerate((words, words, words, None, words), 1):
            x.g.clock = 100 * stamp
            x.g.files[state] = f"return {{stamp={stamp}, players={{{{slot=1}}}}{', save_notice=' + chr(34) + notice + chr(34) if notice else ''}}}"
            x.run('X4LAN_CHAT.poll_lobby()')
        self.assertEqual(sum('CHAT_URGENT kind=save shown=1' in line for line in x.logs()), 2)   # three looks, over, again

    def test_the_waiting_rooms_line_and_press_once_a_number(self):
        x = FakeX4(self, slot=1, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        x.run('''presses = 0; taken = true
          X4LAN_RESYNC_UI = {state = function() return {} end, start = function() presses = presses + 1
            if taken then return true end return false, 'no_save' end}''')
        state = './extensions/x4_lan_lab/lobby/state.lua'
        line = 'Hotjoin: Tom is joining, the game reloads for everybody in 15 s.'
        for stamp, room in enumerate(('friends={}', f'say=7, text="{line}"', f'say=7, text="{line}"', 'press=8', 'press=8', 'left=3', 'press=9'), 1):
            x.g.clock = 100 * stamp
            x.g.taken = stamp < 7
            x.g.files[state] = f"return {{stamp={stamp}, players={{{{slot=1}}}}, room={{{room}}}}}"
            x.run('X4LAN_CHAT.poll_lobby()')
        self.assertEqual(x.lua.eval('presses'), 2)
        rows = [row for row in x.logs() if 'ROOM_' in row]
        self.assertEqual([row[row.index('ROOM_'):].strip() for row in rows],
                         ['ROOM_SAID all=true', 'ROOM_PRESS ok=true', 'ROOM_PRESS ok=false why=no_save'])
        self.assertEqual(x.lua.eval('#X4LAN_CHAT.section.pending'), 1)      # one line to every player, on the chat's own path

    def test_the_waiting_rooms_press_waits_for_player_1_in_the_suit(self):
        x = FakeX4(self, slot=1, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        x.run('''presses = 0; suit = true; running = false
          X4LAN_RESYNC_UI = {state = function() return {} end, suit = function() return suit end, start = function()
            if running then return false, 'running' end presses = presses + 1 return true end}''')
        state = './extensions/x4_lan_lab/lobby/state.lua'

        def look(clock, room):
            x.g.clock = clock
            x.g.files[state] = f"return {{players={{{{slot=1}}}}, room={{{room}}}}}"
            x.run('X4LAN_CHAT.poll_lobby()')
            return x.lua.eval('presses')
        self.assertEqual([look(1000, 'press=8'), look(1100, 'press=8'), look(1170, 'press=8')], [0, 0, 0])
        self.assertEqual(x.lua.eval('#X4LAN_CHAT.section.pending'), 1)      # said once
        self.assertEqual(look(1300, 'press=8'), 0)                          # the launcher counts, not X4's clock
        self.assertEqual(look(1310, 'press=8, suit_over=true'), 1)          # long enough: as a Resync does it
        self.assertIn('ROOM_PRESS ok=true suit=over x4_s=310', x.logs()[-1])
        self.assertEqual([look(2000, 'press=9'), look(2010, 'friends={}'), look(2020, 'friends={}')], [1, 1, 1])   # he gave up
        self.assertEqual(look(3000, 'press=10'), 1)
        x.run('suit = false; running = true')
        self.assertEqual(look(3010, 'press=10'), 1)
        x.run('running = false')
        self.assertEqual([look(3020, 'press=10'), look(3030, 'press=10')], [2, 2])

    def test_system_lines_joined_left_dropped_and_the_end(self):
        x = FakeX4(self, slot=1, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        state = './extensions/x4_lan_lab/lobby/state.lua'
        x.g.files[state] = "return {stamp=1, players={{slot=1},{slot=2},{slot=3}}}"
        x.lines_from(2, 'say', 'Vex', 'hi')
        x.run('X4LAN_CHAT.poll_lobby()')
        x.g.files[state] = "return {stamp=2, players={{slot=1},{slot=3}}}"
        x.run('X4LAN_CHAT.poll_lobby()')
        x.g.status_text = 'lookahead=1 dropped=04'
        x.run('X4LAN_CHAT.poll_drops()')
        x.g.status_text = 'lookahead=1 dropped=06'
        x.run('X4LAN_CHAT.poll_drops()')   # slot 2 left before its drop: one line for it
        x.run("X4LAN_CHAT.joined(3,600)")
        x.run("X4LAN_CHAT.session_ended('The multiplayer session has ended.','The connection to the other players was lost.')")
        x.update()
        texts = x.lua.eval('''(function() local o={} for _,l in ipairs(X4LAN_CHAT.lines) do
          local s={} for _,p in ipairs(l.segments) do s[#s+1]=p[1] end o[#o+1]=table.concat(s) end return o end)()''')
        self.assertEqual(items(texts)[-5:], ['Vex: hi', 'Vex left the game.', 'Player 3 dropped out of the game. Your next Resync brings '
                                             'them back once their connection works.', 'Player 3 joined the game.',
                                             'The multiplayer session has ended. The connection to the other players was lost.'])
        self.assertEqual(x.plain()[-2:], ['The multiplayer session has ended. The connection to the', '  other players was lost.'])
        self.assertTrue(any('CHAT_EVENT tick=600 kind=joined slot=3' in line for line in x.logs()))
        self.assertEqual([line for line in x.logs() if 'PLAYER_LOST' in line],   # the host's launcher waits for them (rejoin.py)
                         ['[X4LAN] NATIVE_GATE PLAYER_LOST slot=3 why=dropped'])
        self.assertEqual(x.lua.eval("{X4LAN_CHAT.say('say','after')}")[1], False)   # after the end nobody receives it
        self.assertEqual(x.plain()[-1] if False else x.lua.eval("X4LAN_CHAT.lines[#X4LAN_CHAT.lines].segments[1][1]"),
                         'The session has ended: nobody receives this.')

    def test_an_empty_place_of_the_save_never_dropped_out(self):
        """The owner, 30 December: a save of four started by two said that players 3 and 4 had dropped out."""
        four = {'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}}

        def chat(slot, *steps, empty=(3, 4)):
            x = FakeX4(self, slot=slot, clients=4, cfg=dict(four, native_gate_not_here=list(empty)))
            for step in steps:
                if isinstance(step, int):
                    x.g.status_text = f'lookahead=1 dropped={step:02x}'
                    x.run('X4LAN_CHAT.poll_drops()')
                else:
                    x.run(step)
            texts = x.lua.eval('''(function() local o={} for _,l in ipairs(X4LAN_CHAT.lines) do
              local s={} for _,p in ipairs(l.segments) do s[#s+1]=p[1] end o[#o+1]=table.concat(s) end return o end)()''')
            rows = [line.split('NATIVE_GATE ')[1] for line in x.logs() if 'PLAYER_LOST' in line or 'PLAYER_NOT_HERE' in line]
            return [t for t in items(texts) if 'dropped' in t or 'joined' in t], rows
        nobody = ['PLAYER_NOT_HERE slot=3', 'PLAYER_NOT_HERE slot=4']
        for slot in (1, 2):
            self.assertEqual(chat(slot, 0b1100, 0b1100), ([], nobody))
        lost = 'Player 2 dropped out of the game. Your next Resync brings them back once their connection works.'
        self.assertEqual(chat(1, 0b1100, 0b1110), ([lost], [*nobody, 'PLAYER_LOST slot=2 why=dropped']))
        # nobody's list (a session without the launcher's lobby): as before
        self.assertEqual(len(chat(1, 0b1100, empty=())[0]), 2)
        # a place that stays open while the game runs: out by a record of the first step; a friend comes for it and falls out
        gone = "X4LAN_CHAT.join_aborted(3,'dropped')"
        self.assertEqual(chat(2, gone, gone), ([], ['PLAYER_NOT_HERE slot=3']))
        self.assertEqual(chat(2, gone, 'X4LAN_CHAT.joined(3,600)', gone)[0],
                         ['Player 3 joined the game.', 'Player 3 dropped out of the game.'])
        # a list that is wrong about somebody who plays: they are named as they go, once the game has run a while
        at = 'X4LAN_CHAT.section.applied={}'.format
        self.assertEqual(chat(2, at(61), 0b1000, 0b1100),
                         (['Player 3 dropped out of the game.'], ['PLAYER_NOT_HERE slot=4', 'PLAYER_LOST slot=3 why=dropped']))
        self.assertEqual(chat(2, at(5), 0b1000, 0b1100), ([], ['PLAYER_NOT_HERE slot=4', 'PLAYER_NOT_HERE slot=3']))

    def test_the_launchers_list_of_empty_places_is_read_at_the_start(self):
        x = FakeX4(self, slot=1, clients=4, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False}})
        x.run("X4LAN_CHAT.cfg.native_gate_not_here={3,'4'}; X4LAN_CHAT.start{cfg=X4LAN_CHAT.cfg,gate=X4LAN_CHAT.gate,slot=1,clients=4}")
        self.assertEqual([x.lua.eval(f'X4LAN_CHAT.not_here[{k}]') for k in (2, 3, 4)], [None, True, None])

    def test_a_join_out_of_sync_is_told_once_to_the_others(self):
        # the early stop (native_gate_join.py): ABORT reason mismatch; the joiner itself is stopped by the relay
        x = FakeX4(self, slot=1, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        x.run("X4LAN_CHAT.join_aborted(3,'mismatch')")
        x.run("X4LAN_CHAT.join_aborted(1,'mismatch')")   # its own slot: no line
        x.run("X4LAN_CHAT.join_aborted(3,'busy')")       # a refused save: no line
        x.update()
        texts = x.lua.eval('''(function() local o={} for _,l in ipairs(X4LAN_CHAT.lines) do
          local s={} for _,p in ipairs(l.segments) do s[#s+1]=p[1] end o[#o+1]=table.concat(s) end return o end)()''')
        mine = [t for t in items(texts) if 'out of sync' in t]
        self.assertEqual(mine, ['Player 3 was out of sync at the join and did not join. The host can press Resync to bring them in.'])

    def test_everybody_reads_whom_a_friend_waits_for(self):
        # somebody is on foot or dead at the save tick (session/join/join/saver.h on_foot, player_dead)
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        for _ in range(3):
            x.run("X4LAN_CHAT.join_cannot_save(3,false,2)")
        x.run("X4LAN_CHAT.urgent_at={}; X4LAN_CHAT.join_cannot_save(4,false,1)")
        x.update()
        texts = x.lua.eval('''(function() local o={} for _,l in ipairs(X4LAN_CHAT.lines) do
          local s={} for _,p in ipairs(l.segments) do s[#s+1]=p[1] end o[#o+1]=table.concat(s) end return o end)()''')
        self.assertEqual([t for t in items(texts) if 'wants to join' in t],
                         ['Player 3 wants to join. They come in as soon as you sit in a ship again.',
                          'Player 4 wants to join. They come in as soon as Player 1 sits in a ship again.'])

    def test_a_player_who_talks_is_told_once_that_a_friend_waits(self):
        # X4 saves no game then (native_gate_join_core.lua cannot_save), and the relay asks every few seconds
        x = FakeX4(self, slot=1, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        for _ in range(3):
            x.run("X4LAN_CHAT.join_cannot_save(3,true)")
        x.run("X4LAN_CHAT.join_cannot_save(2,true)")      # within the minute: not shown, so not told yet
        x.run("X4LAN_CHAT.joined(3,600)")
        x.run("X4LAN_CHAT.urgent_at={}")                  # a minute later the same friend comes back while two others play
        x.run("X4LAN_CHAT.join_cannot_save(3,false)")
        x.run("X4LAN_CHAT.urgent_at={}; X4LAN_CHAT.join_cannot_save(2,true)")
        x.update()
        texts = x.lua.eval('''(function() local o={} for _,l in ipairs(X4LAN_CHAT.lines) do
          local s={} for _,p in ipairs(l.segments) do s[#s+1]=p[1] end o[#o+1]=table.concat(s) end return o end)()''')
        say = 'Player 3 wants to join. X4 cannot save while you talk, watch a call or sit down: finish that'
        self.assertEqual([t for t in items(texts) if 'wants to join' in t],
                         [say+' and they come in.', say+', then ask them to join again.',
                          say.replace('Player 3', 'Player 2')+' and they come in.'])

    def test_a_ship_that_is_elsewhere_here_is_one_line(self):
        x = FakeX4(self, slot=1)
        x.g.clock = 100
        x.run('X4LAN_CHAT.ship_apart(2)')
        x.run('X4LAN_CHAT.ship_apart(3)')   # another player's ship: a line of its own
        x.g.clock = 130
        x.run('X4LAN_CHAT.ship_apart(2)')   # it came right and went off again within the minute: the row alone
        mine = [t for t in chat_texts(x) if 'not where they see it' in t]
        self.assertEqual(mine, [f"Player {k}'s ship is not where they see it. The host can press Resync." for k in (2, 3)])
        self.assertEqual(sum('CHAT_URGENT kind=ship_apart_2 shown=0' in line for line in x.logs()), 1)

    def test_the_key_through_the_gate(self):
        x = FakeX4(self)
        x.run('''
          gate.ui_key=function(vk) asked=vk return vk==0xbf and keydown or 0 end
          gate.ui_key_map=function(code,map) if map==1 and code==0x35 then return 0xbf end if map==2 and code==0xbf then return 47 end return 0 end
          X4LAN_CHAT.keys=nil
          X4LAN_CHAT.started=false
          section=X4LAN_CHAT.start{cfg=cfg,gate=gate,slot=2,clients=3}''')
        self.assertEqual((x.M.key_api, x.M.key, x.M.key_name(x.M.key)), ('gate', 0xbf, '/'))
        self.assertTrue(any('CHAT_KEY_API gate key=0xbf name=%2F' in line for line in x.logs()))
        x.g.keydown = 0
        x.update()
        x.g.keydown = 0x8000
        x.update()
        self.assertTrue(x.M.input)
        self.assertTrue(any('CHAT_INPUT open by=key' in line for line in x.logs()))

    def answer_x4(self, slot=1, cfg=None):
        x = FakeX4(self, slot=slot, cfg=cfg)
        x.run('''
          raised={} asked={}
          question,question_owner=0,0
          gate.md_media_question=function(here) asked[#asked+1]=tostring(here) return question,question_owner end
          X4LAN_CHAT.raise=function(id) raised[#raised+1]=id end''')
        return x

    def press(self, x, vk=0x46):
        x.g.keystate[vk] = -32768
        x.update()
        x.g.keystate[vk] = 0
        x.update()

    def test_f_answers_the_question_this_monitor_shows_once(self):
        # 11 Dec hand test of 0.26.5.1: the Hyperion sighting's call showed "Press F" on the host and F did nothing
        x = self.answer_x4()
        self.assertEqual(x.M.answer_key, 0x46)
        x.update()                          # the first read primes the key
        self.press(x)
        self.assertEqual(items(x.g.raised), [])   # no question: nothing
        x.run('question,question_owner=0x5001,1')
        self.press(x)
        self.assertEqual(items(x.g.raised), [0x5001])
        self.assertIn('1', items(x.g.asked))      # only a question this client's monitor shows
        self.assertTrue(any('CHAT_ANSWER id=20481 owner=1 ok=true' in line for line in x.logs()))
        x.g.keystate[0x46] = -32768
        for _ in range(5):
            x.update()                      # held: one press
        x.g.keystate[0x46] = 0
        x.update()
        self.press(x)                       # the same question again: answered once
        self.assertEqual(items(x.g.raised), [0x5001])
        x.run('question,question_owner=0x5002,0')
        x.g.keystate[0x46] = 1              # a tap between two frames (the low bit)
        x.update()
        self.assertEqual(items(x.g.raised), [0x5001, 0x5002])
        self.assertFalse(x.M.input)         # F is not the chat key

    def test_f_answers_nothing_in_a_menu_in_the_chat_box_or_with_ctrl_or_alt(self):
        x = self.answer_x4()
        x.run('question,question_owner=0x5001,1')
        x.update()
        x.run("Menus={{name='MapMenu',shown=true}}")   # the map's own F (its context menu)
        self.press(x)
        x.run("Menus={{name='TopLevelMenu',shown=true}}")   # the HUD's menus do not count
        x.M.open_input('test')
        self.press(x)                       # typing 'f' in the chat box
        x.M.close_input('test')
        for vk in (0x11, 0x12):
            x.g.keystate[vk] = -32768
            self.press(x)
            x.g.keystate[vk] = 0
        self.assertEqual(items(x.g.raised), [])
        self.press(x)
        self.assertEqual(items(x.g.raised), [0x5001])

    def test_f_off_by_config_and_never_the_chat_key(self):
        x = self.answer_x4(cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False, 'answer_key': False}})
        x.run('question,question_owner=0x5001,1')
        x.update()
        self.press(x)
        self.assertIsNone(x.M.answer_key)
        self.assertEqual(items(x.g.raised), [])
        x = self.answer_x4(cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False, 'key': 'G', 'answer_key': 'G'}})
        self.assertIsNone(x.M.answer_key)
        x = self.answer_x4(cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False, 'answer_key': 'H'}})
        x.run('question,question_owner=0x5001,1')
        x.update()
        self.press(x, 0x48)
        self.assertEqual(items(x.g.raised), [0x5001])

    def test_f_without_the_gate_question_or_the_function(self):
        x = FakeX4(self, slot=1)
        x.update()
        self.press(x)                       # a gate without md_media_question: nothing, no error
        x.run('''gate.md_media_question=function() return 7 end
          X4LAN_CHAT.raise=nil RaisePlayerInteractionEvent=nil''')
        x.update()                          # the first read primes the key
        self.press(x)
        self.assertTrue(any('CHAT_ANSWER id=7 ok=false why=no_function' in line for line in x.logs()))
        x.run('RaisePlayerInteractionEvent=function(id) error("boom") end')
        x.run('X4LAN_CHAT.answered=nil')
        self.press(x)
        self.assertTrue(any('CHAT_ANSWER id=7 owner=- ok=false why=' in line for line in x.logs()))

    def test_a_report_says_its_code_without_the_pages_words(self):
        x = FakeX4(self, slot=2, cfg={'native_gate_tick_hz': 30, 'lobby': {'session': True}, 'native_gate_chat': {'hint': False}})
        x.run("X4LAN_REPORT_UI={send=function() return true end} X4LAN_CHAT.submit('/report')")
        for text in ("{state='sending'}", "{state='sent', code='R-1000'}"):
            x.g.files['./extensions/x4_lan_lab/lobby/state.lua'] = 'return {stamp=1, players={{slot=1},{slot=2}}, report=%s}' % text
            x.run('X4LAN_CHAT.poll_lobby()')
        self.assertIn('Report R-1000 sent. Tell the developers this code.', ' '.join(self.said(x)))

    def test_the_kind_of_window_in_front_is_one_row_a_change(self):
        x = FakeX4(self)
        x.run('front={1,0} gate.ui_foreground=function() return front[1],front[2] end X4LAN_CHAT.FRONT_ROWS=4')
        for kind in (0, 0, 4, 4, 0, 3, 1, 2):
            x.run(f'front={{0,{kind}}}')
            for _ in range(5):
                x.update()
        rows = [line.split('FRONT_WINDOW ')[1].split(' ', 1)[1] for line in x.logs() if 'FRONT_WINDOW ' in line]
        self.assertEqual(rows, ['kind=own changes=1', 'kind=other changes=2', 'kind=own changes=3', 'kind=none changes=4'])

    def test_whether_the_picture_fits_is_the_gates_row_with_the_brightness(self):
        x = FakeX4(self)
        x.run('''GetGammaOption=function() return 1 end given=0
          gate.picture_wait_status=function() given=given+1
           if given==1 then return 'state=on held=0 gap_ms=0 holds=0 quiets=0 takes=1','at=left step=7 left=1\\nat=back step=9 left=0\\n' end
           return 'state=on held=0 gap_ms=0 holds=0 quiets=0 takes=1' end''')
        for _ in range(95):
            x.update()
        rows = [line.split('PICTURE_FIT ')[1] for line in x.logs() if 'PICTURE_FIT ' in line]
        self.assertEqual(rows, ['at=left step=7 left=1 gamma=1.00', 'at=back step=9 left=0 gamma=1.00'])
        self.assertEqual(len([line for line in x.logs() if 'PICTURE_WAIT ' in line]), 1)

    def test_a_text_mode_without_a_field_is_switched_off(self):
        """X4's text mode drops nearly every key: with no menu open no field can have it."""
        x = FakeX4(self)
        x.run('''now_s=100 text=1 Menus={{name='MapMenu',shown=true}}
          X4LAN_CHAT.clock=function() return now_s end X4LAN_CHAT.hint=false
          gate.ui_foreground=function() return 1,0,text end
          gate.pilot_inputs_status=function() return 'PILOT_INPUTS front_other=0/0 key=12@2418/0/113 cone=1' end''')

        def rows(word):
            return [line for line in x.logs() if word in line]

        def seconds(n):
            for _ in range(n):
                x.run('now_s=now_s+1')
                for _ in range(5):
                    x.update()
        seconds(5)                                   # the map's search field: left alone
        self.assertEqual((len(rows('TEXT_MODE step=')), rows('TEXT_MODE_OFF')), (1, []))
        self.assertIn(' key=12@2418/0/113 text=1@', x.lua.eval('X4LAN_CHAT.menu_state()'))
        x.run('Menus[1].shown=false X4LAN_CHAT.input=true')      # the chat's own box
        seconds(5)
        self.assertEqual(rows('TEXT_MODE_OFF'), [])
        x.run('X4LAN_CHAT.input=nil')
        seconds(4)
        self.assertEqual(len(rows('TEXT_MODE_OFF')), 1)
        self.assertIn('why=no_menu', rows('TEXT_MODE_OFF')[0])
        x.run('text=0')
        seconds(5)
        self.assertEqual((len(rows('TEXT_MODE step=')), len(rows('TEXT_MODE_OFF'))), (2, 1))

    def test_a_notice_while_the_window_is_not_the_active_one(self):
        x = FakeX4(self)
        x.run('''
          gate.ui_foreground=function() return front end
          front=1 now_s=100
          X4LAN_CHAT.clock=function() return now_s end
          X4LAN_CHAT.hint=false''')
        def frames(n):
            for _ in range(n):
                x.update()

        def told():
            texts = x.lua.eval('''(function() local o={} for _,l in ipairs(X4LAN_CHAT.lines) do
              local s={} for _,p in ipairs(l.segments) do s[#s+1]=p[1] end o[#o+1]=table.concat(s) end return o end)()''')
            return sum('not the active one' in t for t in items(texts))
        frames(60)
        self.assertEqual(told(), 0)
        x.run('front=0')
        frames(30)
        x.run('now_s=104')
        frames(30)
        self.assertEqual(told(), 0)   # away less than 5 s
        x.run('now_s=106')
        frames(30)
        self.assertEqual(told(), 1)
        x.run('now_s=150')
        frames(60)
        self.assertEqual(told(), 1)   # at most every 2 minutes
        x.run('front=1')
        frames(30)
        x.run('front=0 now_s=300')
        frames(30)
        x.run('now_s=306')
        frames(30)
        self.assertEqual(told(), 2)

    def test_the_hint_names_the_key_once_the_session_runs(self):
        x = FakeX4(self, cfg={'native_gate_tick_hz': 30})
        x.update()
        self.assertEqual(len(items(x.g.X4LAN_CHAT.lines)), 0)
        x.apply(1, ['', '', ''])
        x.update(3)
        self.assertIsNone(x.M.shown)   # no banners (owner, 19 Dec): the log and the open box have it
        self.assertTrue(any('CHAT_LOCAL kind=hint text=Press' in line for line in x.logs()))
        x.M.open_input('test')
        x.update()
        self.assertEqual(x.plain(), ['Press /, \\ or F11 to chat with the other players.'])   # no keyboard map: US labels

    def test_what_is_neither_urgent_nor_a_players_doing_raises_no_box(self):
        x = FakeX4(self)
        for kind in ('delay', 'save', 'hint', 'note'):
            x.run(f"X4LAN_CHAT.notice('something','text_lowlight','{kind}')")
            x.update()
            self.assertIsNone(x.M.shown, kind)
        x.run("X4LAN_CHAT.notice('OUT OF SYNC since step 305.','text_warning','resync')")
        x.update()
        self.assertEqual((x.M.shown, x.plain()), ('hud', ['OUT OF SYNC since step 305.']))
        x.M.open_input('test')
        x.update()
        self.assertEqual(len(x.plain()), 5)   # the open box has them all


    def test_menus_that_need_the_whole_view_and_another_owner_of_the_layer(self):
        x = FakeX4(self)
        x.lines_from(1, 'say', 'Vex', 'hi')
        x.update()
        self.assertEqual(x.M.shown, 'hud')
        # A four-frame menu beside another one-frame view: the chat makes room.
        x.run("View.menus[#View.menus+1]={id='helptext',numframes=1};View.currentFrames=View.currentFrames+1")
        x.run("View.registerMenu('Helper6','Helper',nil,function() end,{[6]=1,[5]=1,[4]=1,[2]=1},'StationConfigurationMenu',{})")
        self.assertIsNone(x.M.shown)
        self.assertIn('Helper6/Helper/StationConfigurationMenu', items(x.g.registered))
        self.assertTrue(any('CHAT_YIELD view=Helper6 frames=4' in line for line in x.logs()))
        x.update()
        self.assertIsNone(x.M.shown)    # no room yet
        x.run("View.unregisterMenu('Helper6')")
        x.update()
        self.assertEqual(x.M.shown, 'hud')
        # Another menu's frame on layer 3 (X4's own chat window): the chat keeps out of its way.
        x.run("View.registerMenu('Helper3','Chat',nil,function() end,{[3]=1},'ChatWindow',{})")
        x.update()
        self.assertIsNone(x.M.shown)
        x.update()
        self.assertEqual(sum('Helper3/Chat/X4LAN_ChatMenu' == r for r in items(x.g.registered)), 2)

    def test_long_lines_wrap_and_the_open_box_shows_the_older_lines(self):
        x = FakeX4(self)
        for i in range(10):
            x.lines_from(1, 'say', 'Vex', f'line {i} ' + 'word ' * 20, tick=100 + 10 * i, message_id=i + 1)
        x.update()
        texts = x.plain()
        self.assertEqual(len([t for t in texts if t]), 7)
        self.assertTrue(all(len(t) * 8 <= 499 - 2 * 8 - 2 * 5 - 8 for t in texts), texts)   # compact bottom-left ticker width (26% of 1920 px)
        self.assertTrue(texts[-1].startswith('  '))   # a continuation row
        x.at(100)
        x.update()
        self.assertIsNone(x.M.shown)
        x.M.open_input('test')
        x.update()
        self.assertEqual(len([t for t in x.plain() if t]), 12)   # every recent row again, faded or not

    def test_the_box_stands_above_x4s_ticker_at_every_view_size(self):
        """The box keeps its place at the left above X4's message ticker across 720p/1080p/1440p/4K,
        ultrawide (21:9, 32:9), and 5:4 without clipping off-screen or colliding with the center-bottom cockpit HUD."""
        cases = [
            (1280, 720, 0.67),
            (1280, 720, 1.0),
            (1920, 1080, 1.0),
            (1920, 1080, 1.2),
            (2560, 1440, 1.0),
            (2560, 1440, 1.333),
            (3840, 2160, 2.0),
            (2560, 1080, 1.0),
            (3440, 1440, 1.0),
            (3440, 1440, 1.333),
            (5120, 1440, 1.0),
            (1280, 1024, 1.0),
        ]
        for vw, vh, ui in cases:
            with self.subTest(res=f'{vw}x{vh}', ui=ui):
                x = FakeX4(self)
                x.run(f'''
                  Helper.viewWidth = {vw}
                  Helper.viewHeight = {vh}
                  Helper.uiScale = {ui}
                  Helper.scaleX = function(v) return math.floor(v * {ui} + 0.5) end
                  Helper.scaleY = function(v) return math.floor(v * {ui} + 0.5) end
                ''')
                x.lines_from(1, 'say', 'Vex', 'Bottom-left check')
                x.update()
                f = x.frame()
                p = f.props
                self.assertEqual(x.M.shown, 'hud')
                self.assertEqual(f.background, 'solid')
                self.assertGreaterEqual(p.x, 8)
                self.assertLess(p.x, 0.03 * vw)
                self.assertGreater(p.width, 0)
                self.assertLessEqual(p.x + p.width, 0.34 * vw)   # clear of center-bottom radar/cockpit HUD
                self.assertGreaterEqual(p.y, 0)
                self.assertEqual(p.y + p.height, int(0.71 * vh))   # above X4's ticker, as 0.28 and 0.29.0 had it
                self.assertEqual(len(items(items(f.tables)[0].rows)), 1)   # compact 1-row bar for 1 line
                bottom_1 = p.y + p.height
                # Adding more lines grows upward from the exact same bottom-left anchor.
                for i in range(2, 5):
                    x.lines_from(2, 'say', 'Lior', f'Line {i}', tick=20 + i, message_id=i)
                x.update()
                p2 = x.frame().props
                self.assertEqual(p2.y + p2.height, bottom_1)
                self.assertLess(p2.y, p.y)
                self.assertEqual(len(items(items(x.frame().tables)[0].rows)), 4)
                # Opening input box keeps the exact bottom-left anchor with full chat_background opacity.
                x.M.open_input('test')
                x.update()
                fi = x.frame()
                pi = fi.props
                self.assertEqual(x.M.shown, 'input')
                self.assertEqual(fi.background, 'solid')
                self.assertEqual(fi.background_color.a, 100)
                self.assertEqual(pi.x, p.x)
                self.assertEqual(pi.width, p.width)
                self.assertEqual(pi.y + pi.height, bottom_1)
                self.assertGreaterEqual(pi.y, 0)
                self.assertEqual(items(x.g.widget_errors), [])

    def test_x4_is_never_asked_where_its_ticker_is(self):
        """24 Dec (pb3): the resync's line stood in the chat while the continued game loaded in the same X4; the box asked X4
        for its ticker's place, that anchor had no object yet, and every player's X4 closed with an access violation, which
        a pcall does not hold. The box works its place out from the view's size, in a load and in the game."""
        x = FakeX4(self)
        x.run('''
          asked = {}
          X4LAN_CHAT.ffi = {new = function() return {} end, C = setmetatable({
            IsHUDActive = function() return true end, IsStartmenu = function() return false end,
            IsFullscreenCutsceneActive = function() return false end,
          }, {__index = function(_, name) asked[#asked + 1] = name; return function() error('X4 closes here: ' .. name) end end})}
          X4LAN_CHAT.notice('Back in sync', 'text_warning', 'resync')
        ''')
        for _ in range(3):   # the game loads, the line of the round before is up; then it is played
            x.update()
        x.lines_from(1, 'say', 'Vex', 'in the game')
        x.update(3)
        self.assertEqual(x.M.shown, 'hud')
        self.assertEqual([name for name in items(x.g.asked) if 'Screen' in name or 'Monitor' in name], [])

    def test_no_lua_of_ours_asks_x4_for_a_screen_position_without_a_guard(self):
        """X4's functions that read an anchor's or an element's object without a check close X4 when it is not there. The
        anchor's is used nowhere. The element's is only in the chunk the gate runs itself (X4LAN_BOXES, called by the gate
        only for a target system that is there) and in the probe's counter around X4's own calls."""
        def calls(name):
            found = {}
            for path in sorted((ROOT / 'tools').rglob('*.lua')):
                lines = [line.split('--')[0] for line in path.read_text(encoding='utf-8', errors='replace').splitlines()]
                n = sum(line.count(name) for line in lines)
                if n:
                    found[path.name] = n
            return found
        self.assertEqual(calls('GetUIAnchorScreenPosition'), {})
        self.assertEqual(calls('GetUIElementScreenPosition'), {'native_gate_probe.lua': 3, 'native_gate_ui_replay_core.lua': 2})

    def test_hides_cleanly_on_hud_hide_cutscene_and_start_menu(self):
        """Passive HUD chat hides automatically when X4's HUD is hidden (Shift+H -> IsHUDActive()==false), during a
        fullscreen cutscene, or in the start menu; stays visible over open menus (MapMenu); and still opens crisp
        bottom-left typing input when the player presses their chat key."""
        x = FakeX4(self)
        x.run('''
          hud_on = true; cutscene_on = false
          X4LAN_CHAT.ffi = {C = {
            IsHUDActive = function() return hud_on end,
            IsFullscreenCutsceneActive = function() return cutscene_on end,
            IsStartmenu = function() return in_menu == true end,
          }}
        ''')
        x.lines_from(1, 'say', 'Vex', 'Visible in flight')
        x.update()
        self.assertEqual(x.M.shown, 'hud')
        # HUD hidden in flight: passive HUD chat yields cleanly.
        x.run('hud_on = false')
        x.update()
        self.assertIsNone(x.M.shown)
        # Opening chat key while HUD is hidden still opens typing input crisply at bottom-left.
        x.M.open_input('key')
        x.update()
        self.assertEqual(x.M.shown, 'input')
        self.assertEqual(x.frame().props.y + x.frame().props.height, 766)   # 0.71 of the view: above X4's ticker
        x.M.close_input('esc')
        x.update()
        self.assertIsNone(x.M.shown)
        # MapMenu open (where X4 sets keepHUDVisible=false -> IsHUDActive()==false): chat stays visible over menus.
        x.run("Menus = {{name = 'MapMenu', shown = true}}")
        x.update()
        self.assertEqual(x.M.shown, 'hud')
        # Fullscreen cutscene hides passive HUD chat even if a menu table exists.
        x.run('cutscene_on = true')
        x.update()
        self.assertIsNone(x.M.shown)
        # Back to normal flight: reappears cleanly.
        x.run('cutscene_on = false; hud_on = true; Menus = {}')
        x.update()
        self.assertEqual(x.M.shown, 'hud')
        # Start menu hides chat and closes any open input box.
        x.M.open_input('key')
        x.update()
        self.assertTrue(x.M.input)
        x.run('in_menu = true')
        x.update()
        self.assertIsNone(x.M.shown)
        self.assertFalse(x.M.input)

    def test_test_ops(self):
        x = FakeX4(self, slot=3)
        ops = {}
        for row in ([5, 'chat', 'hex:' + 'Ready? ✓'.encode().hex(), 'Kael'], [6, 'chat_me', 'nods'], [7, 'chat_open'],
                    [8, 'chat_type', 'typed text'], [9, 'chat_send'], [10, 'chat_key'], [11, 'chat_close'], [12, 'chat_look'],
                    [13, 'chat_name', 'Orin'], [14, 'chat_notice', 'a note']):
            ops[row[1]] = x.M.script_call(x.lua.table(*row), None)
        self.assertEqual(ops['chat'](), 'true')
        self.assertEqual(x.M.name, 'Kael')
        self.assertEqual(ops['chat_me'](), 'true')
        self.assertEqual(ops['chat_open'](), 'true')
        x.update()
        self.assertEqual(ops['chat_type'](), 'typed=10')
        self.assertEqual(ops['chat_send'](), 'sent')   # the third line this client waits to send
        self.assertEqual(ops['chat_key'](), 'true')
        self.assertEqual(ops['chat_close'](), 'closed')
        self.assertIn('input=false', ops['chat_look']())
        self.assertEqual(ops['chat_notice'](), 'noticed')
        self.assertEqual(x.lua.eval('#section.pending'), 3)
        self.assertEqual(x.lua.eval("X4LAN_CHAT_CORE.decode_message(table.concat({X4LAN_CHAT_CORE.decode_part(section.pending[1].parts[1]).data})).text"),
                         'Ready? ✓')
        with self.assertRaises(Exception):
            x.M.script_call(x.lua.table(1, 'chat_dance'), None)
        # the row MENU_STATE when a test asks for it, its text as the op's answer
        x.run("Menus={{name='TopLevelMenu',shown=true,frames={1}},{name='MapMenu'}};Helper=Helper or {};Helper.topLevelMenu=Menus[1]")
        state = x.M.script_call(x.lua.table(15, 'menu_state', 'after'), None)()
        self.assertTrue(state.startswith('open=TopLevelMenu docked=false top=true '), state)
        self.assertTrue(any(line.endswith('MENU_STATE at=after ' + state) for line in x.logs()), x.logs()[-3:])
        self.assertTrue(x.lua.eval('X4LAN_CHAT.SCRIPT_OPS.menu_state'))

    def test_the_ui_replay_script_knows_the_chat_ops(self):
        self.assertIn("X4LAN_CHAT and X4LAN_CHAT.SCRIPT_OPS[op] then call=X4LAN_CHAT.script_call(e,tools)", REPLAY)


class LaunchTests(unittest.TestCase):
    def test_chat_is_on_by_default_and_its_files_ship_before_the_probe(self):
        self.assertIn('native_gate_chat', defaults.ON_KEYS)
        on = {k: (v, needs) for k, v, needs, _ in defaults.TABLE['on']}
        self.assertEqual(on['native_gate_chat'], ('true', ('@wire3',)))
        self.assertIn('native_gate_chat_name', defaults.TUNING_KEYS)
        files = list(defaults.UI_FILES)
        self.assertLess(files.index('ui/native_gate_chat_core.lua'), files.index('ui/native_gate_chat.lua'))
        self.assertLess(files.index('ui/native_gate_inputs_core.lua'), files.index('ui/native_gate_chat_core.lua'))
        self.assertIn('<savedvariable name="X4LAN_CHAT_SAVED" storage="userdata" />', extension.ui_xml(['ui/native_gate_probe.lua']))

    def test_a_scripted_test_holds_the_focus_against_never_focus(self):
        from unittest import mock
        from lockstep.launcher import session
        with tempfile.TemporaryDirectory() as d:
            hold = Path(d) / 'focus.hold'
            with mock.patch.dict(session.os.environ, {session.FOCUS_HOLD_ENV: str(hold)}):
                self.assertFalse(session.focus_held())
                hold.write_text('keys', encoding='utf-8')
                self.assertTrue(session.focus_held())
                self.assertFalse(session.yield_focus({1}))       # leaves the focus alone (no window call at all)
            with mock.patch.dict(session.os.environ, {}, clear=True):
                self.assertFalse(session.focus_held())

    def test_chat_log_takes_every_line_once_and_each_clients_own_lines(self):
        with tempfile.TemporaryDirectory() as d:
            log = chatlog.ChatLog(d, clock=lambda: '2026-11-27 10:00:00')
            row = '[=ERROR=] [X4LAN] NATIVE_GATE CHAT tick=2490 slot=2 kind=say name=Vex text=Hello%20%F0%9F%9A%80'
            self.assertIsNotNone(log.line(1, row))
            self.assertIsNone(log.line(2, row))
            log.line(1, '[X4LAN] NATIVE_GATE CHAT tick=2500 slot=3 kind=me name=Lior text=waves')
            log.line(2, '[X4LAN] NATIVE_GATE CHAT tick=2510 slot=3 kind=name name=Kael text=Lior old=Lior')
            log.line(1, '[X4LAN] NATIVE_GATE CHAT_EVENT tick=2600 kind=joined slot=4 name=Player%204')
            log.line(2, '[X4LAN] NATIVE_GATE CHAT_LOCAL kind=left text=Vex%20left%20the%20game.')
            log.line(2, '[X4LAN] NATIVE_GATE CHAT_SENT tick=5 slot=1 id=1 parts=1 kind=say')
            log.line(2, '[X4LAN] NATIVE_GATE ERROR something')
            lines = (Path(d) / 'chat.log').read_text(encoding='utf-8').splitlines()
        self.assertEqual(lines, ['2026-11-27 10:00:00  tick 2490  Vex (player 2): Hello 🚀',
                                 '2026-11-27 10:00:00  tick 2500  * Lior (player 3) waves',
                                 '2026-11-27 10:00:00  tick 2510  Lior (player 3) is now called Kael.',
                                 '2026-11-27 10:00:00  tick 2600  Player 4 (player 4) joined the game.',
                                 '2026-11-27 10:00:00  [client 2, left] Vex left the game.'])

    def test_a_play_session_writes_chat_log_while_it_runs(self):
        from lockstep.launcher import profile, session

        class Proc:
            def __init__(self, pid):
                self.pid, self.returncode, self.alive = pid, None, True

            def poll(self):
                return None if self.alive else self.returncode

        with tempfile.TemporaryDirectory() as tmp:
            run_dir, docs = Path(tmp) / 'run', Path(tmp) / 'docs'
            run_dir.mkdir()
            ids = profile.PROFILES[:2]
            for i in ids:
                (docs / str(i)).mkdir(parents=True)
            clients = [(1, ids[0], Proc(11)), (2, ids[1], Proc(12))]
            logs = {k: docs / str(i) / f'x4ls-c{k}.log' for k, i, _ in clients}
            for path in logs.values():
                path.write_text('')
            (run_dir / 'relay.log').write_text('')
            row = '[X4LAN] NATIVE_GATE CHAT tick=300 slot=2 kind=say name=Lior text=Hello%20there\n'
            script = [
                lambda: [path.write_text(row) for path in logs.values()],
                lambda: logs[1].write_text(row + '[X4LAN] NATIVE_GATE CHAT_LOCAL kind=dropped text=Lior%20dropped%20out%20of%20the%20game.\n'),
                lambda: [setattr(c[2], 'alive', False) or setattr(c[2], 'returncode', 0) for c in clients],
            ]

            def sleep(_):
                self.assertTrue(script, 'monitor_play ran past the end')
                script.pop(0)()
            keep = session.time.sleep, profile.documents, session.tile
            session.time.sleep, profile.documents, session.tile = sleep, (lambda: docs), (lambda *a: 2)
            try:
                o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True)
                result = session.monitor_play(o, run_dir, None, clients, lambda *_: None)
            finally:
                session.time.sleep, profile.documents, session.tile = keep
            lines = (run_dir / 'chat.log').read_text(encoding='utf-8').splitlines()
        self.assertEqual(result['chat_lines'], 2)
        self.assertEqual([line.split('  ', 1)[1] for line in lines],
                         ['tick 300  Lior (player 2): Hello there', '[client 1, dropped] Lior dropped out of the game.'])

    def test_a_full_disk_does_not_end_the_session(self):
        """24 Dec: the collector's error went through monitor_play's loop and the launcher closed. An autosave, a chat row and an
        error row while the disk takes nothing: the loop goes on, the player is told once, then it ends as every session."""
        import errno
        import hashlib
        from unittest import mock
        from lockstep.launcher import profile, saves, session

        class Proc:
            pid, returncode = 11, None

            def poll(self):
                return self.returncode
        with tempfile.TemporaryDirectory() as tmp:
            run_dir, docs = Path(tmp) / 'run', Path(tmp) / 'docs'
            own = docs / str(profile.PROFILES[0])
            (own / 'save/mpsave').mkdir(parents=True)
            run_dir.mkdir()
            log, proc, body, said, seen = own / 'x4ls-c1.log', Proc(), b'a world', [], []
            log.write_text('')
            (own / 'save/mpsave/s18000.xml.gz').write_bytes(body)
            rows = (f'[X4LAN] NATIVE_GATE PERIODIC_SAVE saved tick=18000 file=mpsave/s18000.xml.gz bytes={len(body)} '
                    f'sha256={hashlib.sha256(body).hexdigest()} ms=2800 at=18001\n'
                    '[X4LAN] NATIVE_GATE CHAT tick=300 slot=2 kind=say name=Lior text=Hello%20there\n'
                    '[X4LAN] NATIVE_GATE ERROR SOMETHING tick=301\n')
            script = [lambda: log.write_text(rows), lambda: None, lambda: None, lambda: seen.append(proc.returncode),
                      lambda: setattr(proc, 'returncode', 0)]

            def sleep(_):
                self.assertTrue(script, 'monitor_play ran past the end')
                script.pop(0)()

            def full(*_a, **_k):
                raise OSError(errno.ENOSPC, 'No space left on device')
            with mock.patch.object(session.time, 'sleep', sleep), mock.patch.object(profile, 'documents', lambda: docs), \
                    mock.patch.object(saves, 'write_record', full), mock.patch.object(chatlog, 'Path', lambda _: Path(tmp) / 'gone'):
                o = session.Options(clients=1, overlay=Path(tmp), tick_hz=30, play=True)
                o.save_notice = said.append
                result = session.monitor_play(o, run_dir, None, [(1, profile.PROFILES[0], proc)], lambda *_: None)
        self.assertEqual((result['outcome'], seen, len(said)), ('played', [None], 1))
        self.assertIn('the disk is full', said[0])

    def test_the_probe_arms_the_chat_after_the_join_block(self):
        self.assertLess(PROBE.index("input_section('join','join',join_client)"), PROBE.index("input_section('chat','chat',X4LAN_CHAT.start{"))
        self.assertIn("if X4LAN_CHAT and X4LAN_CHAT.started then pcall(X4LAN_CHAT.update) end", PROBE)
        self.assertIn("pcall(X4LAN_CHAT.session_ended,title,text)", PROBE)



class ReleaseCheckTests(unittest.TestCase):
    """tools/dev/release_check.py chat: the plan compiles with the UI replay core, the verdict reads the rows."""

    def setUp(self):
        import release_check
        self.rc = release_check

    def test_the_plan_compiles_and_names_every_line(self):
        rc = self.rc
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(REPLAY)
        lua.execute(CORE)
        lua.execute(CHAT)
        for players in (2, 3):
            plans = rc.lua([rc.chat_plan(k, players) for k in range(1, players + 1)])
            lua.execute('plans=' + plans)
            for k in range(1, players + 1):
                with self.subTest(players=players, slot=k):
                    by = lua.eval(f'X4LAN_UI_REPLAY_CORE.script(plans[{k}],40,{{}})')
                    ops = sorted({e.op for tick in by.values() for e in tick.values()})
                    self.assertIn('chat', ops)
                    self.assertIn('chat_look', ops)
                    self.assertIn('input', ops)
            said = [row for k in range(1, players + 1) for row in rc.chat_plan(k, players) if row[1] in ('chat', 'chat_me', 'chat_name', 'chat_type')]
            self.assertEqual(len(said), len(rc.chat_lines(players)))
        stages = rc.chat_stages(2)
        self.assertEqual(sorted(stages.values()), ['flight', 'foot', 'menu', 'names', 'typing'])

    def test_the_verdict_from_rows(self):
        rc = self.rc
        with tempfile.TemporaryDirectory() as d:
            run = Path(d)
            log_rows = []
            tick = 300
            for slot, kind, text in rc.chat_lines(2):
                name = rc.CHAT_NAMES[slot - 1]
                if kind == 'name':
                    log_rows.append(f'[X4LAN] NATIVE_GATE CHAT tick={tick} slot={slot} kind=name name={ref.pct(name + " the Second")} '
                                    f'text={ref.pct(text)} old={ref.pct(text)}')
                else:
                    log_rows.append(f'[X4LAN] NATIVE_GATE CHAT tick={tick} slot={slot} kind={kind} name={ref.pct(name)} text={ref.pct(text)}')
                tick += 40
            looks = ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=900 op=chat_look ok=true result=lines=3 rows=3 shown=hud input=false '
                     'name=Vex history=3 firstperson=false menus=- recorded=12 last=x',
                     '[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=1500 op=chat_look ok=true result=lines=3 rows=3 shown=hud input=false '
                     'name=Vex history=3 firstperson=true menus=MapMenu recorded=12 last=x']
            for k in (1, 2):
                folder = run / f'client{k}'
                folder.mkdir()
                shown = ['[X4LAN] NATIVE_GATE CHAT_SHOWN mode=hud rows=7 lines=1 count=1'] + \
                    (['[X4LAN] NATIVE_GATE CHAT_SHOWN mode=input rows=12 lines=2 count=2'] if k == 1 else [])
                (folder / 'engine-output.log').write_text('\n'.join(log_rows + shown + looks) + '\n', encoding='utf-8')
                (folder / 'engine-output.log').write_text((folder / 'engine-output.log').read_text(encoding='utf-8') +
                                                           '[X4LAN] NATIVE_GATE WORLD_HASH tick=600 hash=abc\n', encoding='utf-8')
            (run / 'desync-status.json').write_text('{"first_mismatch": null}', encoding='utf-8')
            chat = chatlog.ChatLog(run)
            for line in log_rows:
                chat.line(1, line)
            report = rc.Report('chat')
            rc.chat_verdict(report, rc.client_logs(run), 2, run)
            self.assertEqual(report.failed, 0, report.text())
            self.assertIn('every planned line arrived', report.text())
            # a client that applied one line less: the same lines everywhere fails
            text = (run / 'client2/engine-output.log').read_text(encoding='utf-8').splitlines()
            (run / 'client2/engine-output.log').write_text('\n'.join(text[1:]) + '\n', encoding='utf-8')
            report = rc.Report('chat')
            rc.chat_verdict(report, rc.client_logs(run), 2, run)
            self.assertGreater(report.failed, 0)

    def test_three_clients_beside_the_users_slot(self):
        rc = self.rc
        locks = rc.Locks('x', 'y', root=tempfile.mkdtemp())
        locks.three = rc.CHAT_THREE
        held, why = locks.try_acquire('three')
        self.assertEqual(sorted(held), ['x4-a', 'x4-b', 'x4-d'])
        self.assertEqual(locks.index, 4)
        self.assertEqual(sorted(rc.profile_of(4, k) for k in (1, 2, 3)), [45855, 45856, 45857])
        locks.done()


# A German keyboard's map (MapVirtualKeyW): scan code -> virtual key (map 1), virtual key -> character (map 2). On it the
# key at scan 0x35 ('/' in the US) types '-', 0x2b types '#', 0x1b '+', 0x1a 'ü', 0x27 'ö', 0x28 'ä', 0x0d the dead '´',
# 0x0c 'ß'. A French one: 0x35 '!', 0x2b '*', 0x1b '$', 0x27 'm'.
LAYOUTS = {
    'de': {0x35: (0xbd, ord('-')), 0x2b: (0xbf, ord('#')), 0x1b: (0xbb, ord('+')), 0x1a: (0xba, 0xfc),
           0x27: (0xc0, 0xf6), 0x28: (0xde, 0xe4), 0x0d: (0xdd, 0x80000000 + 0xb4), 0x0c: (0xdb, 0xdf)},
    'fr': {0x35: (0xdf, ord('!')), 0x2b: (0xdc, ord('*')), 0x1b: (0xba, ord('$')), 0x1a: (0xdd, 0x80000000 + ord('^')),
           0x27: (0x4d, ord('m')), 0x28: (0xc0, 0xf9), 0x0d: (0xbb, ord('=')), 0x0c: (0xdb, ord(')'))},
    'us': {0x35: (0xbf, ord('/')), 0x2b: (0xdc, ord('\\')), 0x1b: (0xdd, ord(']')), 0x1a: (0xdb, ord('[')),
           0x27: (0xba, ord(';')), 0x28: (0xde, ord("'")), 0x0d: (0xbb, ord('=')), 0x0c: (0xbd, ord('-'))},
}


class ChatKeyTests(unittest.TestCase):
    """The two chat keys, the player's own choice (/chatkey, native_gate_chat.keys) and the launcher's switch notice
    (13 Dec, the owner: some players bind / to game controls). Synthetic: a mocked keyboard, not X4's."""

    def x4(self, chat=None, layout=None, saved=None):
        x = FakeX4(self, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': dict({'hint': False}, **(chat or {}))})
        if layout or saved:
            if layout:
                rows = ','.join(f'[{scan}]={{{vk},{char}}}' for scan, (vk, char) in LAYOUTS[layout].items())
                x.run(f'''layout={{{rows}}}
                  gate.ui_key=function(vk) return keystate[vk] or 0 end
                  gate.ui_key_map=function(code,map)
                    for scan,v in pairs(layout) do
                      if map==1 and scan==code then return v[1] end
                      if map==2 and v[1]==code then return v[2] end
                    end
                    return 0
                  end''')
            if saved:
                x.run(f'X4LAN_CHAT_SAVED.keys={lua_value(saved)}')
            x.run('X4LAN_CHAT.started=false section=X4LAN_CHAT.start{cfg=cfg,gate=gate,slot=2,clients=3}')
        return x

    def press(self, x, vk):
        x.g.keystate[vk] = -32768
        x.update()
        x.g.keystate[vk] = 0
        x.update()

    def test_both_default_keys_open_the_box_and_type_inside_it(self):
        x = self.x4()
        self.assertEqual(items(x.M.chat_keys), [0xbf, 0xdc, 0x7a])  # '/', '\' and F11 on a US keyboard
        x.update()                                                  # the first read primes both keys
        self.press(x, 0xdc)
        self.assertTrue(x.M.input)
        self.assertTrue(any('CHAT_INPUT open by=key' in line for line in x.logs()))
        opens = sum('CHAT_INPUT open' in line for line in x.logs())
        self.press(x, 0xbf)                                         # inside the open box: typed there, nothing else
        self.press(x, 0xdc)
        self.assertTrue(x.M.input)
        self.assertEqual(sum('CHAT_INPUT open' in line for line in x.logs()), opens)
        self.assertFalse(any('CHAT_INPUT close' in line for line in x.logs()))
        x.M.close_input('esc')
        self.press(x, 0xbf)
        self.assertTrue(x.M.input)
        self.assertTrue(any('keys=0xbf,0xdc,0x7a names=%2F%2C%20%5C%20or%20F11' in line for line in x.logs()))

    def test_the_slash_that_opens_the_chat_stands_in_its_line(self):
        """26 Dec: /respawn typed straight into the game went out as the talk 'respawn'. A German '/' (Shift+7) is one, too."""
        said = "(function() local o={} for _,p in ipairs(section.pending) do o[#o+1]=p.kind end return table.concat(o,',') end)()"
        x = self.x4()
        x.run("asked={} X4LAN_CHAT.respawn=function(rest) asked[#asked+1]='['..rest..']' return true,'respawn' end")
        x.update()

        def typed(key, line, enter=True):
            self.press(x, key)
            first = x.M.draft
            x.M.deactivated(first + line, enter, False)
            return first
        self.assertEqual(typed(0xbf, 'respawn'), '/')
        self.assertEqual(typed(0xbf, '/respawn'), '/')      # the key held a little long, or the old habit
        self.assertEqual(x.lua.eval("table.concat(asked)"), '[][]')
        self.assertEqual(x.lua.eval(said), '')
        # the same key for talk: no command, or words the command does not take
        lines = []
        x.run("X4LAN_CHAT.say=function(kind,text) lines=(lines or '')..kind..':'..text..';' return true end")
        typed(0xbf, 'hello all')
        typed(0xbf, 'help me please')
        typed(0xbf, 'Respawn soon?')
        typed(0xbf, 'me waves')
        self.assertEqual(x.g.lines, 'say:hello all;say:help me please;say:Respawn soon?;me:waves;')
        # nothing but the '/': nothing is sent; Esc leaves no '/' behind; the other keys open an empty line
        self.assertEqual((typed(0xbf, ''), typed(0xbf, 'x', enter=False)), ('/', '/'))
        self.assertEqual((typed(0xdc, ''), typed(0x7a, '')), ('', ''))
        self.assertEqual(x.g.lines, 'say:hello all;say:help me please;say:Respawn soon?;me:waves;')
        # a '/' left by a click elsewhere is not in the way of the next key
        self.press(x, 0xbf)
        x.M.deactivated('/', True, True)
        self.assertEqual(typed(0x7a, ''), '')
        # a line left by a click comes back as it was
        self.press(x, 0xbf)
        x.M.deactivated('/res', True, True)
        self.press(x, 0xbf)
        self.assertEqual(x.M.draft, '/res')
        x.M.deactivated('/respawn', True, False)
        self.assertEqual(x.lua.eval("table.concat(asked)"), '[][][]')
        # every command the list names is one (one that is none answers 'command')
        x.run("""unknown={} for word in pairs(X4LAN_CHAT.COMMANDS) do
          local ran,_,why=pcall(X4LAN_CHAT.submit,'/'..word)
          if ran and why=='command' then unknown[#unknown+1]=word end end""")
        self.assertEqual(x.lua.eval("table.concat(unknown,',')"), '')

    def test_the_chosen_key_and_the_old_single_key_setting(self):
        x = self.x4({'keys': ['rbracket', 'F7']})
        self.assertEqual(items(x.M.chat_keys), [0xdd, 0x76])
        x.update()
        self.press(x, 0xbf)                                         # '/' is not a chat key now
        self.assertFalse(x.M.input)
        self.press(x, 0x76)
        self.assertTrue(x.M.input)
        self.assertEqual(x.M.keys_text(), '] or F7')
        self.assertEqual(items(self.x4({'key': 'G'}).M.chat_keys), [ord('G')])
        self.assertEqual(items(self.x4({'keys': ['nonsense', 'slash', 'slash', 'INPUT_KEYCODE_BACKSLASH']}).M.chat_keys),
                         [0xbf, 0xdc])
        self.assertEqual(items(self.x4({'keys': ['nonsense']}).M.chat_keys), [0xbf])   # never no key at all

    def test_chatkey_command_shows_sets_keeps_and_resets(self):
        x = self.x4()
        x.update()
        self.assertEqual(x.lua.eval("{X4LAN_CHAT.submit('/chatkey')}")[1], True)
        self.assertEqual(chat_texts(x)[-1], 'The chat opens with /, \\ or F11. /chatkey <key> [<key>] to change it, '
                                            '/chatkey default for /, \\ and F11.')
        x.lua.eval("X4LAN_CHAT.submit('/chatkey ] F8')")
        self.assertEqual(items(x.M.chat_keys), [0xdd, 0x77])
        self.assertEqual(x.g.X4LAN_CHAT_SAVED['keys'], 'rbracket f8')   # X4's key names (chatkeys.py reads them)
        self.assertEqual(chat_texts(x)[-1], 'The chat opens with ] or F8 from now on.')
        x.update()                                                  # the new keys' first read primes them
        self.press(x, 0x77)
        self.assertTrue(x.M.input)
        x.M.close_input('esc')
        self.assertEqual(x.lua.eval("{X4LAN_CHAT.submit('/chatkey nokey')}")[1], False)
        self.assertEqual(items(x.M.chat_keys), [0xdd, 0x77])
        x.lua.eval("X4LAN_CHAT.submit('/chatkey default')")
        self.assertEqual((items(x.M.chat_keys), x.g.X4LAN_CHAT_SAVED['keys']), ([0xbf, 0xdc, 0x7a], None))
        # a later start of this profile without the launcher's keys takes the kept choice
        y = self.x4(saved='F8')
        self.assertEqual(items(y.M.chat_keys), [0x77])
        # the launcher's keys (which already include the kept choice, chatkeys.py) win
        z = self.x4({'keys': ['backslash']}, saved='F8')
        self.assertEqual(items(z.M.chat_keys), [0xdc])

    def test_the_answer_key_is_never_a_chat_key(self):
        x = self.x4({'keys': ['F']})
        self.assertIsNone(x.M.answer_key)
        x = self.x4()
        self.assertEqual(x.M.answer_key, 0x46)
        x.lua.eval("X4LAN_CHAT.submit('/chatkey F')")
        self.assertIsNone(x.M.answer_key)
        x.lua.eval("X4LAN_CHAT.submit('/chatkey default')")
        self.assertEqual(x.M.answer_key, 0x46)

    def test_the_switch_notice_and_the_hint_name_the_real_keys(self):
        x = FakeX4(self, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {
            'keys': ['backslash'], 'switched': [{'key': 'slash', 'action': 'INPUT_ACTION_TOGGLE_MAP'}]}})
        x.update()
        x.apply(1, ['', '', ''])
        x.update(3)
        self.assertEqual(chat_texts(x)[-2:], ['Your controls use / for toggle map: the chat opens with \\ for you.',
                                              'Press \\ to chat with the other players.'])
        # no switch: no notice line, only the hint
        x = FakeX4(self, cfg={'native_gate_tick_hz': 30})
        x.apply(1, ['', '', ''])
        x.update(3)
        self.assertEqual(chat_texts(x), ['Press /, \\ or F11 to chat with the other players.'])

    def test_key_names_on_other_layouts(self):
        names = {}
        for layout in ('us', 'de', 'fr'):
            x = self.x4(layout=layout)
            names[layout] = {k: x.M.key_name(x.M.key_code(k)) for k in
                             ('slash', 'backslash', 'rbracket', 'lbracket', 'semicolon', 'apostrophe', 'equals', 'minus')}
            names[layout]['hint'] = x.M.keys_text()
        self.assertEqual(names['us'], {'slash': '/', 'backslash': '\\', 'rbracket': ']', 'lbracket': '[', 'semicolon': ';',
                                       'apostrophe': "'", 'equals': '=', 'minus': '-', 'hint': '/, \\ or F11'})
        self.assertEqual(names['de'], {'slash': '-', 'backslash': '#', 'rbracket': '+', 'lbracket': 'ü', 'semicolon': 'ö',
                                       'apostrophe': 'ä', 'equals': '´', 'minus': 'ß', 'hint': '-, # or F11'})
        self.assertEqual(names['fr']['hint'], '!, * or F11')
        # /chatkey # on the German board keeps the key's name: the launcher checks it against the player's controls
        x = self.x4(layout='de')
        x.lua.eval("X4LAN_CHAT.submit('/chatkey #')")
        self.assertEqual(x.g.X4LAN_CHAT_SAVED['keys'], 'backslash')
        self.assertEqual((names['fr']['lbracket'], names['fr']['semicolon']), ('^', 'm'))
        # the German board: the default keys are its own virtual keys, and they open the box
        x = self.x4(layout='de')
        self.assertEqual(items(x.M.chat_keys), [0xbd, 0xbf, 0x7a])
        x.update()
        self.press(x, 0xbf)
        self.assertTrue(x.M.input)

    # VkKeyScanW's answers on four layouts (vk + 256 * modifiers: 1 Shift, 6 AltGr = Ctrl+Alt): the gate's
    # gate.ui_char_key. Synthetic: Windows' tables as documented, not a live keyboard.
    CHAR_KEYS = {'us': {0x2f: 0x00bf, 0x5c: 0x00dc}, 'uk': {0x2f: 0x00bf, 0x5c: 0x00dc},
                 'de': {0x2f: 0x0137, 0x5c: 0x06db}, 'fr': {0x2f: 0x01bf, 0x5c: 0x0638}}

    def typed_x4(self, layout, chat=None):
        x = FakeX4(self, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': dict({'hint': False}, **(chat or {}))})
        chars = ','.join(f'[{cp}]={v}' for cp, v in self.CHAR_KEYS[layout].items())
        x.run(f'''chars={{{chars}}}
          gate.ui_key=function(vk) return keystate[vk] or 0 end
          gate.ui_key_map=function(code,map) return 0 end
          gate.ui_char_key=function(cp) return chars[cp] end
          X4LAN_CHAT.started=false section=X4LAN_CHAT.start{{cfg=cfg,gate=gate,slot=2,clients=3}}''')
        x.update()                                                  # the first read primes the keys
        return x

    def chord(self, x, vk, *mods):
        for m in mods:
            x.g.keystate[m] = -32768
        self.press(x, vk)
        for m in mods:
            x.g.keystate[m] = 0

    def test_the_typed_character_opens_the_chat_on_every_layout(self):
        shift, ctrl, alt = 0x10, 0x11, 0x12
        for layout, slash, backslash in (('us', (0xbf,), (0xdc,)), ('uk', (0xbf,), (0xdc,)),
                                         ('de', (0x37, shift), (0xdb, ctrl, alt)),
                                         ('fr', (0xbf, shift), (0x38, ctrl, alt))):
            with self.subTest(layout=layout):
                for keys in (slash, backslash, (0x7a,)):
                    x = self.typed_x4(layout)
                    self.chord(x, *keys)
                    self.assertTrue(x.M.input, keys)
                    self.assertEqual(x.M.draft, '/' if keys == slash else '')   # the '/' of this board's own key
                self.assertEqual(x.M.keys_text(), '/, \\ or F11')     # the hint names the characters on every board

    def test_the_character_key_wants_its_own_modifiers(self):
        shift, ctrl, alt = 0x10, 0x11, 0x12
        x = self.typed_x4('de')
        self.assertEqual(items(x.M.chat_keys), [0x137, 0x6db, 0x7a])
        for keys in ((0x37,), (0xdb,), (0xdb, shift), (0x37, ctrl), (0x37, shift, alt), (0xbd,), (0x7a, ctrl)):
            self.chord(x, *keys)                                    # '7', 'ß', '?', Ctrl+7, Shift+Alt+7, '-', Ctrl+F11
            self.assertFalse(x.M.input, keys)
        self.chord(x, 0xdb, ctrl, alt)                              # AltGr+ß: '\'
        self.assertTrue(x.M.input)
        self.assertTrue(any('keys=0x0137,0x06db,0x7a names=%2F%2C%20%5C%20or%20F11' in line for line in x.logs()))
        # the matcher itself: a plain key takes Shift (as before), never Ctrl or Alt
        m = x.M.key_match
        self.assertEqual([m(0xbf, 0), m(0xbf, 1), m(0xbf, 2), m(0xbf, 6), m(0x137, 1), m(0x137, 0), m(0x6db, 6),
                          m(0x6db, 7), m(0x6db, 2)], [True, True, False, False, True, False, True, False, False])
        # no key types it, or only with Ctrl alone: not a chat key; a chosen character with AltGr ('/chatkey @')
        x = self.typed_x4('de')
        x.run('gate.ui_char_key=function(cp) if cp==0x40 then return 0x0651 end if cp==0x7c then return 0x0251 end '
              'return -1 end')
        self.assertEqual((x.M.key_code('@'), x.M.key_name(x.M.key_code('@'))), (0x651, '@'))
        self.assertIsNone(x.M.char_key(0x7c))
        self.assertIsNone(x.M.char_key(0x2f))

    def test_a_layout_switched_in_the_game_moves_the_keys_and_the_test_op_presses_a_character(self):
        x = self.typed_x4('us')
        self.assertEqual(items(x.M.chat_keys), [0xbf, 0xdc, 0x7a])
        x.run('chars={[0x2f]=0x0137,[0x5c]=0x06db}')                 # Win+Space: now German
        x.update(x.M.LAYOUT_FRAMES)
        self.assertEqual(items(x.M.chat_keys), [0x137, 0x6db, 0x7a])
        self.assertTrue(any('CHAT_KEYS_LAYOUT was=0xbf,0xdc,0x7a keys=0x0137,0x06db,0x7a' in line for line in x.logs()))
        self.assertEqual(x.lua.eval("X4LAN_CHAT.press_char(0x5c)"), 'opened key=0x06db keys=0x0137,0x06db,0x7a')
        self.assertTrue(x.M.input)
        x.M.close_input('esc')
        self.assertEqual(x.lua.eval("X4LAN_CHAT.press_char(0x40)"), 'no_key')
        # chat_vk: '7' without Shift and '\' with Shift added open nothing; F11 opens
        self.assertEqual(x.lua.eval("X4LAN_CHAT.press_key(0x37)"), 'not_opened key=0x0037 keys=0x0137,0x06db,0x7a')
        self.assertEqual(x.lua.eval("X4LAN_CHAT.press_key(0x7db)"), 'not_opened key=0x07db keys=0x0137,0x06db,0x7a')
        self.assertFalse(x.M.input)
        self.assertEqual(x.lua.eval("X4LAN_CHAT.press_key(0x7a)"), 'opened key=0x007a keys=0x0137,0x06db,0x7a')
        self.assertTrue(x.M.input)

    def test_an_older_gate_without_the_character_export_keeps_the_us_keys(self):
        x = self.x4(layout='us')
        self.assertEqual(items(x.M.chat_keys), [0xbf, 0xdc, 0x7a])
        x.update()
        self.chord(x, 0xbf, 0x10)                                   # Shift+/ as before: opens
        self.assertTrue(x.M.input)


if __name__ == '__main__':
    unittest.main()
