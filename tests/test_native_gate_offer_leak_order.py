"""Players 2..N's generic offers come after the players are named (tools/dev/native_gate_ui_replay_core.lua
S.player_groups, S.slot_offers_due). The signal leak manager (native_gate_leak_spaces.xml) and the NPC spaces learn
the sectors of players 2..N from the 'Players' naming alone, and X4 posts that UI event deferred; slot k's offers
(S.slot_offers) must not run on a player space that still holds slot k's old sector, or the signal leak repair offer
picks an untracked station by a guessed leak count and its mission can end at once as all repaired.

Mocked: the core runs under LuaJIT with a mocked gate and mocked X4 exports (tests/test_mission_sweep.py's harness): the
ticks and the order of the calls, not the game."""
import unittest

from mission_bot_harness import base

# The probe's real periods (tools/dev/native_gate_probe.lua): offers first=window+450, every 5400, stagger 90; namings
# first=window+90, every 150. Window start 0 here.
OFFERS = dict(first=450, every=5400, stagger=90)
GROUPS = dict(first=90, every=150)


def session(slots, offers=True, groups=True, mpp=True, join_t1=None):
    lua, g = base.lua_client()
    lua.execute('''
      gate.mpp_status=function() return '-' end
      gate.ui_replay_lua=function() return nil end
      function player(k) return env.ConvertStringToLuaID(tostring(1000+k)) end
    ''')
    lua.execute('''
      S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,
        mpp=%s,slots=%d,galaxy=function() return 'galaxy' end,
        offers=%s,
        groups=%s})
    ''' % ('true' if mpp else 'nil', slots,
           "{first=%(first)d,every=%(every)d,stagger=%(stagger)d,galaxy=function() return 'galaxy' end}" % OFFERS
           if offers else 'nil',
           ('{first=%(first)d,every=%(every)d,player=player' % GROUPS +
            (',join_t1=' + join_t1 if join_t1 else '') + '}') if groups else 'nil'))
    return lua, g


def run(lua, g, ticks):
    """The probe's frame at each tick: (tick, what) for the namings and the offer signals."""
    seen = []
    for tick in ticks:
        lua.execute('calls={}')
        lua.eval('S.apply(%d)' % tick)
        for call in base.values(g.calls):
            if call == 'ui:X4LAN_PlayerGroups/Players':
                seen.append((tick, 'named'))
            elif call.startswith('signal:galaxy:x4lan_slot_offers:'):
                seen.append((tick, 'offers %s' % call.split(':')[3]))
    return seen


def offer_ticks(k, rounds=2):
    at = OFFERS['first'] + (k - 2) * OFFERS['stagger']
    return [at + n * OFFERS['every'] for n in range(rounds)]


class OfferNamingOrderTests(unittest.TestCase):
    def test_join_refreshes_the_player_list_once_before_the_next_plot_check(self):
        # Between periodic updates, on the next one, and just before a slot offer.
        ticks = [89, 90, 92, 93, 94, 240, 449, 450]
        regular = [(90, 'named'), (240, 'named'), (449, 'named'), (450, 'offers 2')]
        plain, p = session(2)
        self.assertEqual(run(plain, p, ticks), regular)
        joined, j = session(2, join_t1='function(t) return t==93 or t==240 or t==449 end')
        self.assertEqual(run(joined, j, ticks), regular[:1] + [(93, 'named')] + regular[1:])

    def test_room_arrival_refreshes_interiors_once_without_moving_the_naming_schedule(self):
        lua, g = session(3)
        for tick, expected in ((24, 'Arrival'), (90, 'Players'), (156, 'Arrival'), (240, 'Players')):
            with self.subTest(tick=tick):
                lua.execute('calls={}; S.room_arrival=true; S.apply(%d); S.apply(%d)' % (tick, tick + 1))
                self.assertEqual([c for c in base.values(g.calls) if c.startswith('ui:X4LAN_PlayerGroups/')],
                                 ['ui:X4LAN_PlayerGroups/' + expected])
                self.assertIsNone(g.S.room_arrival)

    def test_the_players_numbers_come_first_when_one_is_missing(self):
        """What the scripts keep per player goes by the player's number (native_gate_player_waiting.xml), the list of the
        players has no place for one who left: then, and only then, the numbers come before the list."""
        for missing, expected in ((None, ['Players']), (4, ['Players']), (2, ['Slots', 'Players']), (3, ['Slots', 'Players'])):
            with self.subTest(missing=missing):
                lua, g = session(4)
                if missing:
                    lua.execute('here=player; function player(k) if k==%d then return nil end return here(k) end' % missing)
                    lua.execute('''S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,
                      slot_ships=function() return {} end,mpp=true,slots=4,galaxy=function() return 'galaxy' end,
                      groups={first=90,every=150,player=player}})''')
                lua.execute('calls={}; S.apply(90)')
                self.assertEqual([c for c in base.values(g.calls) if c.startswith('ui:X4LAN_PlayerGroups/')],
                                 ['ui:X4LAN_PlayerGroups/' + e for e in expected])

    def test_a_players_waiting_settings_come_before_the_naming_when_one_is_off(self):
        """X4's 'ships wait for me' per player, out of the gate's row of the settings (test_player_settings.h has its
        form): ships / ship. A player without values of its own has player 1's."""
        row = 'slot=1 wait=%s reserve=1 loadout=0.500 illegal=5 slot=2 %s slot=3 %s'
        on, own = 'wait=1/1 reserve=1', 'x'
        for one, two, three, expected in (('1/1', on, on, None), ('1/1', own, own, None), ('0/1', on, on, None),
                                          ('1/1', 'wait=1/0 reserve=1', on, [3, 2, 3, 3]),
                                          ('1/1', on, 'wait=0/1 reserve=1', [3, 3, 1, 3]),
                                          ('0/0', own, on, [0, 0, 3, 0])):
            with self.subTest(one=one, two=two, three=three):
                lua, g = session(3)
                lua.execute('''gate.player_settings_state=function() return '%s' end; sent=nil
                  local add=env.AddUITriggeredEvent
                  env.AddUITriggeredEvent=function(screen,control,what) if control=='Waits' then sent=what end
                   return add(screen,control,what) end''' % (row % (one, two, three)))
                lua.execute('calls={}; S.apply(90)')
                events = [c for c in base.values(g.calls) if c.startswith('ui:X4LAN_PlayerGroups/')]
                self.assertEqual(events, ['ui:X4LAN_PlayerGroups/' + e for e in (['Waits'] if expected else []) + ['Players']])
                if expected:
                    self.assertEqual(base.values(g.sent), (expected + [expected[3]] * 8)[:8])

    def test_arrival_without_player_groups_has_no_effect(self):
        lua, g = session(2, groups=False)
        lua.execute('calls={}; S.room_arrival=true; S.apply(135)')
        self.assertFalse(any(c.startswith('ui:X4LAN_PlayerGroups/') for c in base.values(g.calls)))
        self.assertIsNone(g.S.room_arrival)

    def test_each_slots_offers_have_a_naming_the_tick_before(self):
        for slots in (2, 3, 8):
            lua, g = session(slots)
            for k in range(2, slots + 1):
                for t in offer_ticks(k):
                    seen = run(lua, g, [t - 1, t])
                    with self.subTest(slots=slots, k=k, tick=t):
                        self.assertIn((t - 1, 'named'), seen)
                        self.assertIn((t, 'offers %d' % k), seen)

    def test_slot_twos_offers_before_the_change_came_sixty_ticks_after_a_naming(self):
        # the evidence game's pattern: offers at 5890, namings at 5830 and 5980; without the extra naming the last one
        # before the offers was 60 ticks old (a player 2 that entered a sector at 5875 was still in its old one)
        t = offer_ticks(2)[1]
        self.assertEqual((t - GROUPS['first']) % GROUPS['every'], 60)
        lua, g = session(2)
        seen = run(lua, g, range(t - 70, t + 1))
        namings = [tick for tick, what in seen if what == 'named']
        self.assertEqual(namings, [t - 60, t - 1])
        self.assertEqual(seen[-1], (t, 'offers 2'))

    def test_a_naming_already_due_is_not_doubled(self):
        # one 'Players' event at the tick before, however many slots' offers follow
        lua, g = session(3)
        for t in offer_ticks(3):
            seen = run(lua, g, [t - 1, t])
            with self.subTest(tick=t):
                self.assertEqual(sum(1 for tick, what in seen if what == 'named' and tick == t - 1), 1)

    def test_other_ticks_name_only_on_the_period(self):
        lua, g = session(8)
        due = {t - 1 for k in range(2, 9) for t in offer_ticks(k)}
        ticks = range(0, 6200)
        seen = run(lua, g, ticks)
        namings = {tick for tick, what in seen if what == 'named'}
        period = {t for t in ticks if t >= GROUPS['first'] and (t - GROUPS['first']) % GROUPS['every'] == 0}
        self.assertEqual(namings, period | {t for t in due if t < 6200})
        offers = [(tick, what) for tick, what in seen if what.startswith('offers')]
        self.assertEqual(offers, sorted((t, 'offers %d' % k) for k in range(2, 9) for t in offer_ticks(k) if t < 6200))

    def test_slot_one_alone_and_without_offers_nothing_changes(self):
        lua, g = session(1)
        seen = run(lua, g, range(0, 600))
        self.assertEqual({tick for tick, what in seen}, {t for t in range(90, 600, 150)})
        lua, g = session(4, offers=False)
        seen = run(lua, g, range(0, 600))
        self.assertEqual({tick for tick, what in seen}, {t for t in range(90, 600, 150)})
        lua, g = session(4, mpp=False)
        seen = run(lua, g, range(0, 600))
        self.assertEqual({tick for tick, what in seen}, {t for t in range(90, 600, 150)})

    def test_without_namings_the_offers_still_run(self):
        lua, g = session(2, groups=False)
        t = offer_ticks(2)[0]
        self.assertEqual(run(lua, g, [t - 1, t]), [(t, 'offers 2')])


if __name__ == '__main__':
    unittest.main()
