"""Timelines rewards per player (native_gate_timelines): the probe's announce (tools/dev/native_gate_timelines.lua, LuaJIT
under lupa), the wire through the UI replay's real call codec, the MD it feeds (tools/dev/native_gate_timelines.py: the
generated scripts' structure and its Python reference of the records across a new game, a continue and a hot join) and
the probe's wiring. Synthetic: this proves the code paths and the data, not X4's MD at run time (that is the live run)."""
import os
import re
import sys
import unittest
from native_text import code, module  # noqa: E402
from pathlib import Path
from xml.etree import ElementTree as ET

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
sys.path.insert(0, str(ROOT / 'src'))
import native_gate_defaults as defaults  # noqa: E402
import native_gate_timelines as tl  # noqa: E402
from lockstep.launcher import timelines as launcher  # noqa: E402

LUA = (DEV / 'native_gate_timelines.lua').read_text(encoding='utf-8')
REPLAY = (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
PROBE = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
ENGINE = ROOT / 'src/native/engine'


def fnv64(data):
    h = 0xcbf29ce484222325
    for b in data:
        h = ((h ^ b) * 0x100000001b3) & (2 ** 64 - 1)
    return f'{h:016x}'


def items(t):
    return [t[i] for i in range(1, len(t) + 1)]


class Announce(unittest.TestCase):
    def setUp(self):
        self.lua = LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute(LUA)
        self.M = self.lua.globals().X4LAN_TIMELINES
        self.rows, self.sent = [], []

    def start(self, slot=2, own=None, joiner=False, ready=True, signal_ok=True, plan=None, name=None):
        lua = self.lua
        cfg = lua.table_from({'token': 'abc123', 'native_gate_timelines_own': lua.table_from({'ratings': lua.table_from(own or {})}),
                              'native_gate_player_identity_plan': plan})
        answers = iter(signal_ok if isinstance(signal_ok, list) else [signal_ok] * 1000)

        def signal(ident, payload):
            self.sent.append((ident, items(payload)))
            ok = next(answers)
            return (True, None) if ok else (False, 'not_local')
        return self.M.start(lua.table_from({'cfg': cfg, 'slot': slot, 'window': lua.table_from([30, 600]),
                                            'joiner': joiner, 'ready': ready, 'name': name,
                                            'default_name': f'Player {slot}', 'signal': signal, 'log': self.rows.append}))

    def test_keys_are_the_launchers_and_the_mds(self):
        self.assertEqual(items(self.M.KEYS), [launcher.short(k) for k in launcher.KEYS])
        self.assertEqual(tuple(items(self.M.KEYS)), tl.KEYS)

    def test_identity_and_epoch(self):
        self.assertEqual(self.M.fnv64('Ann'), fnv64(b'Ann'))
        self.assertEqual(self.M.identity('Ann', 'Player 2', 2), 'n' + fnv64(b'ann'))
        self.assertEqual(self.M.identity('ANN', 'Player 2', 2), self.M.identity('ann', 'Player 3', 3))   # case does not count
        self.assertEqual(self.M.identity('Player 2', 'Player 2', 2), 's2')
        self.assertEqual(self.M.identity('', 'Player 4', 4), 's4')
        self.assertEqual(self.M.epoch('abc123'), fnv64(b'x4lan-timelines|abc123')[:8])

    def test_faction_from_the_plan(self):
        lua = self.lua
        plan = lua.table_from({'slots': lua.table_from([lua.table_from({'faction': 'player'}),
                                                         lua.table_from({'faction': 'x4lan_player2'}), lua.table_from({})])})
        self.assertEqual([self.M.faction_index(plan, k) for k in (1, 2, 3, 4)], [0, 2, 0, 0])

    def test_payload_round_trip(self):
        ratings = self.lua.table_from([3, 0, 5, 1, 0, 2, 9, 0, 4, 1, 1, 7])
        p = self.M.payload(2, 2, 'deadbeef', ratings)
        self.assertEqual(items(p), [202, 305102, 904117, 'deadbeef'])
        slot, faction, epoch, back = self.M.unpack(p)
        self.assertEqual((slot, faction, epoch, items(back)), (2, 2, 'deadbeef', [3, 0, 5, 1, 0, 2, 9, 0, 4, 1, 1, 7]))
        clamped = self.M.ratings(self.lua.table_from({'ratings': self.lua.table_from({'race_1': 99, 'escort_1': -3, 'dragonfyre': 2.7})}))
        self.assertEqual(items(clamped), [0, 2, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0])

    def test_the_md_decodes_the_same_digits(self):
        """The MD's digit expressions (native_gate_timelines.py digit) evaluated the way MD does: truncating casts."""
        ratings = [3, 0, 5, 1, 0, 2, 9, 0, 4, 1, 1, 7]
        p = items(self.M.payload(2, 0, 'e', self.lua.table_from(ratings)))
        for key, want in zip(tl.KEYS, ratings):
            expr = tl.digit(key).replace('$P.{2}', str(float(p[1]))).replace('$P.{3}', str(float(p[2])))
            expr = re.sub(r'\)i', ')//1', expr)
            self.assertEqual(int(eval(expr)), want, key)

    def test_the_call_fits_one_event_of_the_real_codec(self):
        lua = self.lua
        lua.execute(REPLAY)
        K = lua.globals().X4LAN_UI_REPLAY_CORE
        ctx = lua.eval("{ref=function(v) return string.rep('ab',12) end, resolve=function(h) return 'galaxy' end}")
        ident = 'n' + 'f' * 16
        args = lua.table_from([lua.eval('newproxy(false)'), 'x4lan_timelines', ident,
                               self.M.payload(8, 16, 'ffffffff', lua.table_from([9] * 12))])
        result = K.encode_call(args, 4, ctx)
        hexed = result[0] if isinstance(result, tuple) else result
        self.assertIsNotNone(hexed, result)
        self.assertLessEqual(len(hexed) // 2, 200)
        back, n = K.decode_call(hexed, ctx)
        self.assertEqual(n, 4)
        self.assertEqual((back[2], back[3]), ('x4lan_timelines', ident))
        self.assertEqual([back[4][i] for i in range(1, 5)], [816, 999999, 999999, 'ffffffff'])

    def test_sent_once_at_the_window(self):
        self.start(own={'race_1': 3, 'hub_a6s4': 1}, name='Ann')
        for tick in range(1, 200):
            self.M.frame(tick)
        self.assertEqual(len(self.sent), 1)
        ident, payload = self.sent[0]
        self.assertEqual(ident, 'n' + fnv64(b'ann'))
        self.assertEqual(payload, [200, 3000, 1, fnv64(b'x4lan-timelines|abc123')[:8]])   # race_1=3, hub_a6s4=1
        self.assertTrue(any('TIMELINES_ANNOUNCE_SENT slot=2 tick=75 ' in r for r in self.rows), self.rows)

    def test_a_joiner_waits_for_its_handover(self):
        self.start(slot=3, joiner=True)
        for tick in range(1, 400):
            self.M.frame(tick)
        self.assertEqual(self.sent, [])
        self.M.handover(2, 500)              # another slot's join: not this one's
        self.M.handover(3, 600)
        for tick in range(400, 700):
            self.M.frame(tick)
        self.assertEqual(len(self.sent), 1)
        self.assertTrue(any('tick=645 ' in r for r in self.rows), self.rows)

    def test_a_click_the_replay_cannot_take_is_tried_again(self):
        self.start(signal_ok=[False, False, True])
        for tick in range(1, 200):
            self.M.frame(tick)
        self.assertEqual(len(self.sent), 3)
        self.assertTrue(any('TIMELINES_ANNOUNCE_SENT slot=2 tick=77 ' in r for r in self.rows), self.rows)

    def test_the_test_claim_is_raised_once_on_every_client(self):
        lua, raised = self.lua, []
        cfg = lua.table_from({'token': 't', 'native_gate_timelines_test_claim': lua.table_from({'slot': 2, 'reward': 'elite_sport', 'tick': 300})})
        self.M.start(lua.table_from({'cfg': cfg, 'slot': 1, 'window': lua.table_from([30, 600]), 'ready': False,
                                     'raise': lambda screen, control, t: raised.append((screen, control, t['slot'], t['reward'])),
                                     'log': self.rows.append, 'signal': lambda *a: (True, None)}))
        for tick in range(1, 400):
            self.M.frame(tick)
        self.assertEqual(raised, [('X4LAN_Timelines', 'TestClaim', 2, '$elite_sport')])
        self.assertIn('''<event_ui_triggered screen="'X4LAN_Timelines'" control="'TestClaim'"/>''', tl.shared_md())

    def test_test_claims_of_two_slots(self):
        lua, raised = self.lua, []
        claims = lua.table_from([lua.table_from({'slot': 1, 'reward': 'cutlass', 'tick': 300}),
                                 lua.table_from({'slot': 2, 'reward': 'odachi', 'tick': 300}),
                                 lua.table_from({'slot': 2, 'reward': 'bad'})])
        cfg = lua.table_from({'token': 't', 'native_gate_timelines_test_claim': claims})
        self.M.start(lua.table_from({'cfg': cfg, 'slot': 2, 'window': lua.table_from([30, 600]), 'ready': False,
                                     'raise': lambda screen, control, t: raised.append((screen, control, t['slot'], t['reward'])),
                                     'log': self.rows.append, 'signal': lambda *a: (True, None)}))
        for tick in range(1, 400):
            self.M.frame(tick)
        self.assertEqual(raised, [('X4LAN_Timelines', 'TestClaim', 1, '$cutlass'), ('X4LAN_Timelines', 'TestClaim', 2, '$odachi')])

    def test_nothing_local_without_the_replay(self):
        self.start(ready=False)
        for tick in range(1, 200):
            self.M.frame(tick)
        self.assertEqual(self.sent, [])
        self.assertTrue(any('TIMELINES_ANNOUNCE_SKIPPED' in r for r in self.rows), self.rows)


class Md(unittest.TestCase):
    def test_files(self):
        files = tl.files()
        self.assertEqual(sorted(files), ['md/x4lan_timelines.xml'] + [f'md/x4lan_timelines_p{k}.xml' for k in range(1, 9)])
        for name, text in files.items():
            root = ET.fromstring(text.encode('utf-8'))
            self.assertEqual(root.tag, 'mdscript')
        self.assertEqual(ET.fromstring(files['md/x4lan_timelines_p3.xml'].encode()).get('name'), 'X4LAN_TimelinesP3')

    def test_each_slot_script_is_its_own(self):
        for k in range(1, 9):
            text = tl.slot_md(k)
            others = set(int(m) for m in re.findall(r'X4LAN_TimelinesP(\d)', text)) - {k}
            # another slot's script is only told to let go (Release), never begun
            self.assertEqual(others, set(range(1, 9)) - {k})
            for j in others:
                self.assertIn(f'md.X4LAN_TimelinesP{j}.Release', text)
                self.assertNotIn(f'md.X4LAN_TimelinesP{j}.Begin', text)
            self.assertIn(f'<set_value name="$Slot" exact="{k}"/>', text)

    def test_spawns_are_once_per_identity_and_rating(self):
        text = tl.slot_md(2)
        for s in tl.SHIPS:
            self.assertIn(f"{tl.rating(s['key'])} ge 1 and not $Rec.$ships.{{'${s['id']}'}}?", text)
            self.assertIn(f"macro.{s['macro']}", text)
            self.assertIn(f"macro.{s['sector']}", text)
        self.assertIn('<owner exact="faction.ownerless"/>', text)
        self.assertEqual(text.count('<create_ship name="$Ship"'), len(tl.SHIPS))
        self.assertIn(f"{tl.rating('khaak_boss_battle')} ge 1 and not $Rec.$ships.{{'$khaak_cache'}}?", text)

    def test_the_claim_is_x4s_rule_for_the_players_faction(self):
        text = tl.slot_md(4)
        self.assertIn('<event_object_changed_owner group="$Unclaimed" owner="$Faction"/>', text)
        self.assertIn('<add_inventory entity="player.entity"', text)
        self.assertEqual(text.count('exact="5"/>'), len(tl.SHIPS))       # five paint mods per ship
        for s in tl.SHIPS:
            if s['limited']:
                self.assertIn(f"<set_userdata name=\"'{s['limited']}'\" value=\"1\" signed=\"true\"/>", text)
        # factions: the slot's own company; a script's faction.player is the player faction
        self.assertIn('<do_if value="$Rec.$faction == 4"><set_value name="$Faction" exact="faction.x4lan_player4"/></do_if>', text)

    def test_research_waits_for_the_slots_headquarters(self):
        self.assertIn('@md.X4Ep1_Mentor_Subscriptions_P3.UnlockResearch.state == cuestate.complete', tl.slot_md(3))
        self.assertNotIn('X4Ep1_Mentor_Subscriptions_P', tl.slot_md(1))
        self.assertIn('<add_blueprints wares="$Blueprints"/>', tl.slot_md(1))

    def test_a_slot_without_its_own_headquarters_plot_has_the_games_research(self):
        """The owner, 19 Dec ('timelines ships'): in a hosted session nobody makes a slot's copy of the headquarters plot,
        so slot k's research opened only by a copy never opened: its claimed ship's research never showed. Without a copy,
        the game's research unlock (what opens slot k's research menu) is slot k's."""
        text = tl.slot_md(2)
        # ...and so it is in one shared company in which every player has a copy (test_two_headquarters.py)
        self.assertIn('((not @md.X4Ep1_Mentor_Subscriptions_P2.UnlockResearch or @md.X4Ep1_Mentor_Subscriptions.Start.$X4LAN_Copies) and '
                      'md.X4Ep1_Mentor_Subscriptions.UnlockResearch.state == cuestate.complete)', text)
        self.assertIn(tl.research_open(2), text)
        cond = text[text.index('<cue name="ResearchShown"'):text.index('<add_encyclopedia_entry type="researchables" item="$Item"/>')]
        self.assertIn(tl.research_open(2), cond)
        self.assertIn('Begin.$Faction == faction.player', cond)       # coop and player 1: the shared research as before
        ET.fromstring(text.encode())

    def test_notifications_only(self):
        """Owner-only: show_notification in an owned frame shows on the owner's client (presentation/ui/menus/md_presentation.h);
        an incoming message is in the save and would reach every player."""
        for text in tl.files().values():
            self.assertNotIn('write_incoming_message', text)
        self.assertIn('show_notification', tl.slot_md(1))

    def test_world_unlocks_force_x4s_own_cues(self):
        text = tl.shared_md()
        for name, _parent, cue, _keys, _least in tl.WORLD:
            self.assertIn(f'<force_cue cue="md.Setup_DLC_Timelines.{cue}"/>', text)
            self.assertIn(f'@md.Setup_DLC_Timelines.{cue}.state == cuestate.waiting', text)
        self.assertNotIn('create_god_station', text)      # X4's actions run in X4's cue, none copied

    def test_the_slots_copies_stand_apart(self):
        """Players, 24 Dec: two abandoned Xenon H in one spot. Slot 1's stands at X4's place, every other slot's 4 km on."""
        places = {}
        for k in tl.SLOTS:
            found = re.findall(r'<get_safe_pos sector="\$Sector" x="(-?\d+)m" y="(-?\d+)m" z="(-?\d+)m"', tl.slot_md(k))
            self.assertEqual(len(found), len(tl.SHIPS) + 1)
            places[k] = [tuple(map(int, p)) for p in found]
        self.assertEqual(places[1], [r['pos'] for r in tl.SHIPS + (tl.CACHE,)])
        for i in range(len(tl.SHIPS) + 1):
            x = sorted(places[k][i][0] for k in tl.SLOTS)
            self.assertEqual([b - a for a, b in zip(x, x[1:])], [4000] * 7)
            self.assertEqual({places[k][i][1:] for k in tl.SLOTS}, {places[1][i][1:]})

    def test_the_database_mail_is_for_ships_with_a_research(self):
        """Players, 24 Dec: 'ship database transfer ...' flashed at the claim of a Xenon H. X4 sends that mail only for the
        ships that open a research."""
        root = ET.fromstring(tl.slot_md(2).encode())
        claimed = next(c for c in root.iter('cue') if c.get('name') == 'Claimed')
        mail = [n.get('text') for n in claimed.iter('show_notification')]
        self.assertEqual(len(mail), sum(1 for s in tl.SHIPS if s['research']))
        for branch in claimed.iter('do_if'):
            for s in tl.SHIPS:
                if branch.get('value') == f"$Reward == '${s['id']}'":
                    self.assertEqual(len(list(branch.iter('show_notification'))), 1 if s['research'] else 0, s['id'])

    def test_what_x4_made_in_single_player_is_not_made_again(self):
        """A session begun from a single-player save: X4's own cue is complete there. Slot 1's record takes it over before
        its own copies are made; no other slot's script asks."""
        text = tl.slot_md(1)
        rewards = [s['id'] for s in tl.SHIPS] + [tl.CACHE['id']]
        self.assertEqual(sorted(tl.STOCK), sorted(s['id'] for s in tl.SHIPS))
        for reward in rewards:
            kept = f"<set_value name=\"$Rec.$ships.{{'${reward}'}}\" exact=\"'x4'\"/>"
            self.assertIn(f'<do_if value="@{tl.stock_cue(reward)}.state == cuestate.complete and not ', text)
            self.assertLess(text.index(kept), text.index(f"TIMELINES_SPAWN slot=%s id=%s reward={reward} "))
            for part in ('claimed', 'researched'):      # neither watched nor its research shown: X4's own cues do both
                self.assertIn(f"<set_value name=\"$Rec.${part}.{{'${reward}'}}\" exact=\"player.age\"/>", tl.stock_kept(1))
        for k in range(2, 9):
            self.assertNotIn('Story_Research_Abandoned_Ships', tl.slot_md(k))
            self.assertNotIn('TIMELINES_KEPT', tl.slot_md(k))

    def test_no_egosoft_script_text(self):
        for text in tl.files().values():
            self.assertNotIn('Create_Abandoned_Ship', text)
            self.assertNotIn('$HereticsEnd', text)

    def test_the_overlay_ships_them(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            defaults.ship_cover_slots(tmp)
            self.assertTrue((Path(tmp) / 'md/x4lan_timelines.xml').is_file())
            self.assertTrue((Path(tmp) / 'md/x4lan_timelines_p8.xml').is_file())
        self.assertIn('ui/native_gate_timelines.lua', defaults.UI_FILES)
        on = {k: (v, needs) for k, v, needs, _ in defaults.TABLE['on']}
        self.assertEqual(on['native_gate_timelines'][0], 'true')
        self.assertIn('native_gate_missions_per_player', on['native_gate_timelines'][1])

    @unittest.skipUnless(os.environ.get('X4LAN_MD_XSD') == '1', "X4's md.xsd takes about 90 s to compile: X4LAN_MD_XSD=1")
    def test_the_schema(self):
        from lxml import etree
        xsd = Path(os.environ.get('X4LAN_MD_XSD_FILE', ''))
        if not xsd.is_file():
            self.skipTest('X4LAN_MD_XSD_FILE names no md.xsd')
        schema = etree.XMLSchema(etree.parse(str(xsd)))
        for name, text in tl.files().items():
            self.assertTrue(schema.validate(etree.fromstring(text.encode())), (name, str(schema.error_log)[:500]))


class RecordsModel(unittest.TestCase):
    """The MD's bookkeeping (its Python reference, tl.Records) across a game, a continue and a hot join."""
    R = {k: i for i, k in enumerate(tl.KEYS)}

    def ratings(self, **given):
        out = [0] * len(tl.KEYS)
        for k, v in given.items():
            out[self.R[k]] = v
        return out

    def test_two_players_each_their_own(self):
        rec = tl.Records()
        _, a = rec.announce(1, 'nann', self.ratings(race_1=3, dragonfyre=5), 'e1')
        _, b = rec.announce(2, 'nbob', self.ratings(race_1=1, escort_1=2, khaak_boss_battle=1), 'e1')
        self.assertEqual(a, ['odachi', 'sapporo', 'elite_sport'])
        self.assertEqual(b, ['elite_sport', 'xenon_f', 'khaak_cache'])   # one copy per entitled player, as X4 for player 1

    def test_continue_spawns_only_what_is_new(self):
        rec = tl.Records()
        rec.announce(1, 'nann', self.ratings(race_1=3), 'e1')
        rec.announce(2, 'nbob', self.ratings(escort_1=2), 'e1')
        rec.claim('$nann', 'elite_sport')
        # the continued game: a new epoch, the players in other slots, Ann finished another scenario since
        _, a = rec.announce(2, 'nann', self.ratings(race_1=3, race_2=1), 'e2')
        _, b = rec.announce(1, 'nbob', self.ratings(escort_1=2), 'e2')
        self.assertEqual((a, b), (['theseus_sport'], []))
        self.assertTrue(rec.records['$nann']['claimed']['elite_sport'])

    def test_a_hot_joiner_without_a_record_gets_its_copies(self):
        rec = tl.Records()
        rec.announce(1, 'nann', self.ratings(race_1=3), 'e1')
        _, c = rec.announce(3, 'ncid', self.ratings(race_1=2), 'e1')
        self.assertEqual(c, ['elite_sport'])
        _, again = rec.announce(3, 'ncid', self.ratings(race_1=2), 'e1')   # a second announce of the same join
        self.assertEqual(again, [])

    def test_two_players_with_one_name_never_share(self):
        rec = tl.Records()
        first, _ = rec.announce(1, 'nann', self.ratings(race_1=3), 'e1')
        second, made = rec.announce(2, 'nann', self.ratings(race_1=4), 'e1')
        self.assertEqual((first, second), ('$nann', '$d2e1'))
        self.assertEqual(made, ['elite_sport'])
        self.assertIsNot(rec.records['$nann'], rec.records['$d2e1'])
        # the next session: the first one to announce the name holds it
        third, made = rec.announce(2, 'nann', self.ratings(race_1=3), 'e2')
        self.assertEqual((third, made), ('$nann', []))

    def test_world_unlocks_by_any_player(self):
        rec = tl.Records()
        rec.announce(1, 'nann', self.ratings(race_1=4), 'e1')
        self.assertEqual(rec.forced, {})
        rec.announce(2, 'nbob', self.ratings(presidents_end_1=1, race_2=5), 'e1')
        self.assertEqual(rec.forced, {'presidents_end': 2, 'racing_trophy': 2})

    def test_the_md_has_the_models_guards(self):
        text = tl.shared_md()
        self.assertIn('<do_if value="$P.{4} != State.$Epoch">', text)
        self.assertIn('<do_if value="State.$Holders.{$Id}? and State.$Holders.{$Id} != $Slot">', text)
        self.assertIn('''<set_value name="$Id" exact="'$d' + $Slot + $P.{4}"/>''', text)
        self.assertIn('''<set_value name="$Id" exact="'$' + $Id"/>''', text)   # MD's text keys start with '$'
        self.assertIn('<do_if value="not State.$Records.{$Id}?">', text)


class Wiring(unittest.TestCase):
    def test_the_probe_arms_the_slot_scripts_and_announces(self):
        self.assertIn("gate.mpp_first('X4LAN_TimelinesP'..k,k)", PROBE)
        at = PROBE.index("gate.mpp_first('X4LAN_TimelinesP'..k,k)")
        self.assertLess(at, PROBE.index("log('UI_REPLAY_ARMED"))
        self.assertIn('return S.click(function() return SignalObject(galaxy,X4LAN_TIMELINES.SIGNAL,id,payload) end)', PROBE)
        self.assertIn('X4LAN_TIMELINES.handover(k,h)', PROBE)
        self.assertIn('X4LAN_TIMELINES.start{cfg=cfg,slot=slot,window=window,joiner=join_joiner~=nil,', PROBE)
        self.assertIn('X4LAN_TIMELINES.frame(tick)', PROBE)
        self.assertIn("math.floor(mask/core.FAMILY.events)%2==1 and cfg.native_gate_missions_per_player==true", PROBE)

    def test_the_userdata_view_is_armed_before_the_load_with_its_join_state(self):
        at = PROBE.index("assert(gate.userdata_view(1)==1")
        self.assertLess(at, PROBE.index("gate.ui_exports_relay and gate.ui_exports(mode)==1"))
        self.assertIn("X4LAN_JOIN_CORE.provide('userdata',", PROBE)
        self.assertIn('gate.userdata_restore(text)==1', PROBE)
        ux = (ENGINE / 'presentation/ui/replay/ui_exports.h').read_text(encoding='utf-8')
        self.assertIn(code('if(!strcmp(name,"SetUserData")) continue;'), code(ux))    # the UI exports leave it to the view
        gate = module(ENGINE / 'core/gate.c')
        self.assertIn(code('if(udv_installed && !udv_check()) {finish(UDV_STOP_REASON);'), code(gate))
        self.assertIn('udv_restore();', gate)
        on = {k: v for k, v, _, _ in defaults.TABLE['on']}
        self.assertEqual(on['native_gate_userdata_view'], 'true')
        registry = (ROOT / 'docs/LOCKSTEP-REGISTRY.txt').read_text(encoding='utf-8')
        self.assertIn('  147 UDV_STOP_REASON           session/userdata.h', registry)
        self.assertIn('#define UDV_STOP_REASON 147u', (ENGINE / 'session/userdata/types.h').read_text(encoding='utf-8'))

    def test_the_gate_holds_every_name(self):
        text = module(ENGINE / 'players/missions/mission_owners.h')
        first = int(re.search(r'#define MPP_FIRST (\d+)u', text).group(1))
        self.assertGreaterEqual(first, 2 * 8 + len(defaults.COVER_SLOTS) + len(defaults.SLOT_RELAYS) + len(tl.SLOTS))


GAMEDATA = os.environ.get('X4LAN_GAMEDATA')   # an unpacked tree (gamedata.py's layout: <tree>/<ext>/md/...), read only
STORY = Path(GAMEDATA) / 'ego_dlc_timelines/md/story_research_abandoned_ships.xml' if GAMEDATA else None


@unittest.skipUnless(STORY and STORY.is_file(), 'needs the installed Timelines md read only: X4LAN_GAMEDATA')
class StockFacts(unittest.TestCase):
    """The table names X4 9.00's facts; a game update that moves a ship, a sector or a ware shows here (read only)."""

    def test_the_ships_are_x4s(self):
        root = ET.parse(STORY).getroot()
        sectors = {'Start.' + f.get('name'): f.get('macro').replace('macro.', '') for f in root.iter('find_sector')}
        found = {}
        for cue in root.iter('cue'):
            if not cue.get('name', '').endswith('_Setup'):
                continue
            key = re.search(r'scenario_([a-z0-9_]+)_best_rating', ''.join(c.get('value') for c in cue.iter('check_value'))).group(1)
            pos = cue.find('actions/get_safe_pos')
            params = {q.get('name'): q.get('value') for q in cue.find('actions/run_actions').findall('param')}
            research = [c for c in cue.iter('cue') if c.get('ref') == 'Research_Unlock']
            rp = {q.get('name'): q.get('value') for q in research[0].findall('param')} if research else {}
            found[params['Macro'].replace('macro.', '')] = dict(
                key=key, sector=sectors[pos.get('sector')], paint=params['Paintmod'].replace('ware.', ''),
                pos=tuple(int(float(pos.get(a).rstrip('m'))) for a in 'xyz'),
                research=rp.get('ResearchWare', '').replace('ware.', '') or None,
                blueprints=tuple(w.strip().replace('ware.', '') for w in rp.get('Blueprints', '[]').strip('[]').split(',') if w.strip()))
        self.assertEqual(sorted(found), sorted(s['macro'] for s in tl.SHIPS))
        for s in tl.SHIPS:
            want = found[s['macro']]
            got = dict(key=s['key'], sector=s['sector'], paint=s['paint'], pos=s['pos'], research=s['research'],
                       blueprints=s['blueprints'] if s['id'] != 'sapporo' else want['blueprints'])
            self.assertEqual(got, want, s['id'])


if __name__ == '__main__':
    unittest.main()
