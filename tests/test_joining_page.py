"""The page's rows of the safe way to join: the Host form's Joining, and the friends who wait on the host's session page."""
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'src'), str(HERE.parent)]

import test_loading_choice as loading  # noqa: E402
import test_native_gate_lobby_views as views  # noqa: E402
import x4_widget_fake as fake  # noqa: E402


def sent(g, rows='logs'):
    prefix = '[X4LAN] LOBBY REQUEST '
    return [t[len(prefix):] for t in fake.lua_list(g[rows]) if t.startswith(prefix)]


@unittest.skipUnless(loading.LuaRuntime, 'needs lupa (LuaJIT)')
class Form(unittest.TestCase):
    def view(self, way, drop_in=False):
        lua = loading.LuaRuntime()
        lua.execute(views.BASE + fake.WIDGETS + fake.MENU + '\nX4LAN_CONFIG = {enabled = false, lobby = {netplay = true}}\n')
        lua.execute(views.LOBBY)
        lua.execute(f'X4LAN_LOBBY.SECOND_CLICK_S = 0; X4LAN_LOBBY.TAKEN_HOLD_S = 0; X4LAN_LOBBY.drop_in = {str(drop_in).lower()}')
        g = lua.globals()
        g.scripts.onUpdate()
        row = views.preview('idle-host-starts')
        lua.execute('X4LAN_LOBBY.state = ' + views.state_of(dict(row, join_way=way) if way else row))
        lua.execute('X4LAN_LOBBY.form.more_open = true')
        g.menu.submenuHandler('x4lan_lobby_host')
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        return g, drawn, [box for box in drawn.of_type('dropdown') if [o.id for o in fake.lua_list(box.options)] == ['safe', 'fast']]

    def test_the_choice(self):
        g, drawn, boxes = self.view({'way': 'safe', 'fixed': ''})
        self.assertIn('Joining', drawn.texts())
        self.assertEqual(g.props_of(boxes[0].properties).startOption, 'safe')
        self.assertTrue(any(t.startswith('A friend who joins the running game waits') for t in drawn.texts()))
        for choice in ('safe', 'maybe', 'fast', 'safe'):
            boxes[0].handlers.onDropDownConfirmed(None, choice)
        self.assertEqual(sent(g), ['JOINWAY|fast', 'JOINWAY|safe'])

    def test_set_on_this_pc_and_an_older_launcher(self):
        g, drawn, boxes = self.view({'way': 'fast', 'fixed': 'X4MP_JOIN_WAY=fast'})
        self.assertIs(g.props_of(boxes[0].properties).active, False)
        boxes[0].handlers.onDropDownConfirmed(None, 'safe')
        self.assertEqual(sent(g), [])
        self.assertTrue(any('From the third player on everybody reloads' in t for t in drawn.texts()), drawn.texts())
        _, drawn, _ = self.view({'way': 'fast', 'fixed': '', 'every': True})
        self.assertTrue(any('while a friend loads' in t for t in drawn.texts()), drawn.texts())
        self.assertFalse(any('third player' in t for t in drawn.texts()), drawn.texts())
        _, drawn, boxes = self.view(None)
        self.assertEqual((boxes, 'Joining' in drawn.texts()), ([], False))


    def test_without_the_choice_the_page_promises_no_fast_way(self):
        g, drawn, boxes = self.view(None, True)   # joinchoice.FAST_OFFERED is off: the launcher sends no join_way
        texts = ' '.join([*drawn.texts(), *self.tips(g, drawn), *(str(o.text) for box in drawn.of_type('dropdown') for o in fake.lua_list(box.options))])
        self.assertEqual(boxes, [])
        self.assertIn('saved and loaded again for everybody', texts)
        for word in ('hot-joining', 'stay open', 'drop in)', 'plays on the lobby server', 'Only the friend', 'experimental)'):
            self.assertNotIn(word, texts)
        _, drawn, _ = self.view({'way': 'fast', 'fixed': 'X4MP_JOIN_WAY=second'}, True)
        self.assertIn('stay open', ' '.join(drawn.texts()))

    @staticmethod
    def tips(g, drawn):
        return [str(g.props_of(cell.properties).mouseOverText) for kind in ('text', 'dropdown', 'button') for cell in drawn.of_type(kind)
                if cell.properties is not None and g.props_of(cell.properties).mouseOverText]


@unittest.skipUnless(loading.LuaRuntime, 'needs lupa (LuaJIT)')
class SessionPage(unittest.TestCase):
    def page(self, room, slot=1):
        lua = loading.LuaRuntime()
        lua.execute(views.SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
        lua.execute('X4LAN_CONFIG = {lobby = {files = {}, session = true}}')
        lua.execute(views.LOBBY)
        g = lua.globals()
        g.files['./extensions/x4_lan_lab/lobby/state.lua'] = views.launcher_lobby.state_text(
            3, 'session', [], code='K7QX-3FNA', players=[{'slot': 1, 'host': True}, {'slot': 2}], room=room)
        lua.execute(f"cfg = {{slot = 'p{slot}', native_gate_tick_hz = 30, host = '127.0.0.1', port = 47000, lobby = {{files = {{}}, "
                    'session = true}}; ticklog = {save_clock = function(tick) return tick end}')
        lua.execute(views.MP_BLOCK + '\nreturn mp_menu.install')()
        g.menu.submenuHandler('x4lan_mp')
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        return g, drawn

    def test_with_a_code_the_time_left_and_one_button(self):
        g, drawn = self.page({'friends': [{'slot': 3, 'name': 'Tom', 'ready': True, 'ask': False}], 'left': 240, 'under_way': False})
        for text in ('Tom waits at the door', 'Ready', 'Hotjoin: the game reloads for everybody in 4 minutes.'):
            self.assertIn(text, drawn.texts())
        self.assertNotIn('LET IN', drawn.buttons())
        drawn.press('Let them in now')
        self.assertEqual(sent(g, 'requests'), ['LETIN'])

    def test_a_public_game_asks_for_each(self):
        g, drawn = self.page({'friends': [{'slot': 3, 'name': 'Tom', 'ready': True, 'ask': True}], 'under_way': False})
        self.assertNotIn('Let them in now', drawn.buttons())
        drawn.press('LET IN')
        self.assertEqual(sent(g, 'requests'), ['LETIN|3'])

    def test_nobody_waits(self):
        for room in (None, {'friends': [], 'under_way': False}):
            self.assertFalse([text for text in self.page(room)[1].texts() if 'waits at the door' in text])


if __name__ == '__main__':
    unittest.main()
