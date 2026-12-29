"""A voiced article of the encyclopedia's timeline in a session (28 Dec): native_gate_ui_replay_core.lua K.article_page, the
cue Article of native_gate_ui_replay.xml and native_gate_envoy_article.xml. X4's page starts the film and the voice on the PC
where it is open, and the Envoy Pack's story goes on at either: on one PC alone. The page is mocked under LuaJIT with the
stock functions' shape, driven through the session's own frame; with X4LAN_GAMEDATA the change is applied to X4's script and
the titles are compared with X4's own lists. The game itself is not run here (games: md-*-article-*, md-*-envoy-*)."""
import os
import sys
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path[:0] = [str(DEV), str(ROOT / 'tests')]
import native_gate_defaults as defaults  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402
import test_native_gate_ui_replay as uirep  # noqa: E402

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
PATCH = DEV / 'native_gate_envoy_article.xml'
TARGET = 'extensions/ego_dlc_mini_02/md/story_unbihexium.xml'
SEEN = "/mdscript/cues/cue[@name='Start']/cues/cue[@name='Setup']/cues/cue[@name='Data_Vault_Seen']"

STOCK = r'''
  NOW,voices,stops,drawn=100,{},0,0
  env.getElapsedTime=function() return NOW end
  env.IsKnownItem=function(library,id) return library=='timeline' and id~='unknown' end
  -- X4's page: its start one second behind the drawing, its stops, the drawing again
  TL={name='TimelineMenu'}
  function TL.show(entry) TL.selectedEntry=entry;TL.activatecutscene=NOW end
  function TL.onUpdate()
    if TL.fails then error('page',0) end
    if TL.activatecutscene and TL.activatecutscene+1<NOW then
      if env.IsKnownItem('timeline',TL.selectedEntry.id) and TL.selectedEntry.voice~='' then voices[#voices+1]=TL.selectedEntry.voice end
      if not TL.nofilm then TL.activatecutscene=nil end   -- the film's place on the screen is there
    end
    if TL.refresh then TL.refresh=nil;TL.activatecutscene=nil;drawn=drawn+1 end
    return 'updated'
  end
  function TL.onRowChanged(row,data) if TL.selectedEntry~=data then TL.selectedEntry=data;stops=stops+1;TL.refresh=true end end
  function TL.cleanupHelper() stops=stops+1 end
  function TL.cleanup() TL.cleanupHelper();TL.activatecutscene=nil end
  function article_session(slot,events)
    return X4LAN_UI_REPLAY_CORE.session{gate=gate,C=C,env=env,log=log,mask=events==false and 7 or 263,slot_ships=function() return SLOT_SHIPS end,
      own_slot=slot,slots=8,mpp=true,menus=function() return {TL} end,galaxy=function() return 'galaxy' end}
  end
  said={}
  function listen() env.SignalObject=function(object,name,what,slot) said[#said+1]=tostring(object)..'/'..name..'/'..tostring(what)..'/'..tostring(slot) end end
  VAULT={id='unbihexium',voice='timeline_unbihexium'}
  WAR={id='terran_conflict',voice='timeline_terran_conflict'}
'''


def page(slot, events=True):
    lua, g = uirep.client()
    lua.execute(STOCK)
    lua.execute(f"S=article_session({slot},{'true' if events else 'false'});S.frame(10);listen()")
    return lua, g


def article_cue():
    root = ET.parse(DEV / 'native_gate_ui_replay.xml').getroot()
    (cue,) = [c for c in root.iter('cue') if c.get('name') == 'Article']
    return cue


def titles(cue):
    (table,) = [e.get('exact') for e in cue.iter('set_value') if e.get('name') == '$titles']
    return dict((k.strip()[1:], int(v)) for k, v in (cell.split('=') for cell in ' '.join(table.split())[len('table['):-1].split(',')))


def spoken(cue, title):
    """What the cue speaks for a title: [(page, line, pause before it in seconds)]."""
    special, usual = cue.iter('speak')
    value = {'$title': title, '$title + 1': title + 1}
    return [(int(t.get('page')), value.get(t.get('line')) or int(t.get('line')), float((t.get('delay') or '0s')[:-1]))
            for t in (special if title == 1281 else usual)]


class PageTests(unittest.TestCase):
    def said(self, g):
        return uirep.values(g.said)

    def test_an_article_is_its_players_signal_and_never_the_pages_own_voice(self):
        for slot in (1, 2, 3, 8):
            lua, g = page(slot)
            self.assertIn('UI_ARTICLE_PAGE menu=TimelineMenu', uirep.values(g.logs))
            lua.execute("TL.show(VAULT);TL.onUpdate()")   # not yet a second
            self.assertEqual(self.said(g), [], slot)
            lua.execute("NOW=101.5;a=TL.onUpdate();TL.onUpdate()")
            self.assertEqual(g.a, 'updated')
            self.assertEqual(self.said(g), [f'galaxy/x4lan_article/timeline_unbihexium/{slot}'])
            self.assertEqual(uirep.values(g.voices), [], slot)
            self.assertEqual(lua.eval('VAULT.voice'), 'timeline_unbihexium')   # the entry is X4's own again
            lua.execute("TL.cleanup();TL.cleanup()")
            self.assertEqual(self.said(g)[1:], [f'galaxy/x4lan_article/stop/{slot}'])   # once
            self.assertEqual(g.stops, 2)                                                 # X4's own calls stay

    def test_another_article_stops_the_first(self):
        lua, g = page(2)
        lua.execute("TL.show(VAULT);NOW=102;TL.onUpdate();TL.onRowChanged(5,VAULT)")
        self.assertEqual(len(self.said(g)), 1)   # the same row again
        lua.execute("TL.onRowChanged(6,WAR);TL.onUpdate();TL.show(WAR);NOW=104;TL.onUpdate()")
        self.assertEqual([s.split('/')[2] for s in self.said(g)], ['timeline_unbihexium', 'stop', 'timeline_terran_conflict'])

    def test_a_page_whose_films_place_never_comes_says_it_once(self):
        """X4 asks for the voice in every update until the film has its place on the screen; without a picture it never has."""
        lua, g = page(2)
        lua.execute("TL.nofilm=true;TL.show(VAULT);for i=1,5 do NOW=NOW+1;TL.onUpdate() end;TL.cleanup()")
        self.assertEqual([s.split('/')[2] for s in self.said(g)], ['timeline_unbihexium', 'stop'])
        self.assertEqual(uirep.values(g.voices), [])

    def test_a_page_drawn_again_an_unknown_and_a_silent_entry_start_nothing(self):
        lua, g = page(1)
        lua.execute("TL.show(VAULT);TL.refresh=true;NOW=100.5;TL.onUpdate()")   # drawn again before the second is over
        lua.execute("TL.show({id='unknown',voice='timeline_x'});NOW=103;TL.onUpdate();TL.show({id='mute',voice=''});NOW=106;TL.onUpdate();TL.cleanup()")
        self.assertEqual(self.said(g), [])
        self.assertEqual(uirep.values(g.voices), [])

    def test_an_error_of_the_page_leaves_the_entry_whole(self):
        lua, g = page(2)
        lua.execute("TL.show(VAULT);TL.fails=true;ok,why=pcall(TL.onUpdate)")
        self.assertFalse(g.ok)
        self.assertEqual(g.why, 'page')
        self.assertEqual(lua.eval('VAULT.voice'), 'timeline_unbihexium')

    def test_wrapped_once_and_only_with_the_events_family(self):
        lua, g = page(2)
        lua.execute("first=TL.onUpdate;S2=article_session(2);S2.frame(10);listen()")
        self.assertTrue(lua.eval('first==TL.onUpdate'))
        lua, g = page(2, events=False)
        self.assertIsNone(lua.eval('TL.x4lan_article'))

    def test_the_signal_is_applied_as_its_player(self):
        lua, g = uirep.client()
        self.assertTrue(lua.eval("X4LAN_UI_REPLAY_CORE.SLOT_SIGNALS.x4lan_article"))


class FormTests(unittest.TestCase):
    def test_the_story_hears_player_ones_article(self):
        self.assertEqual(defaults.MD_PATCHES[TARGET], PATCH.name)
        diff = ET.parse(PATCH).getroot()
        self.assertEqual([(op.tag, op.get('sel')) for op in diff], [
            ('replace', SEEN + '/conditions'), ('remove', SEEN + "/cues/cue[@name='Data_Vault_Seen_Complete']/conditions")])
        heard, mine = list(diff[0][0])
        self.assertEqual(heard.attrib, {'object': 'player.galaxy', 'param': "'x4lan_article'", 'param2': "'timeline_unbihexium'"})
        self.assertEqual(mine.get('value'), 'event.param3 == 1')

    def test_the_article_is_spoken_by_a_cue_of_its_reader(self):
        cue = article_cue()
        self.assertEqual(cue.get('instantiate'), 'true')
        (heard,) = cue.find('conditions')
        self.assertEqual(heard.attrib, {'object': 'player.galaxy', 'param': "'x4lan_article'"})
        self.assertEqual([s.attrib for s in cue.iter('speak')], [{'actor': 'player.computer', 'priority': '1'}] * 2)
        (end,) = [c for c in cue.iter('cue') if c.get('name') == 'ArticleEnd']
        self.assertEqual(end.find('conditions/event_speak_finished').attrib, {'actor': 'player.computer', 'page': '20299', 'line': '$title'})
        self.assertEqual(titles(cue)['timeline_unbihexium'], 1281)


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class StockTests(unittest.TestCase):
    def test_the_change_fits_x4s_script_and_no_film_or_voice_is_left(self):
        root = ET.parse(Path(GAMEDATA) / 'ego_dlc_mini_02/md/story_unbihexium.xml').getroot()
        gamestarts.apply_diff(root, ET.parse(PATCH).getroot(), PATCH.name)
        left = [e.tag for e in root.iter() if e.tag in ('event_cutscene_started', 'event_cutscene_stopped') and 'timeline_' in (e.get('key') or '')]
        left += [e.tag for e in root.iter('event_speak_finished') if e.get('line') == '1281']
        self.assertEqual(left, [])
        seen = [e.get('name') for c in root.iter('cue') if c.get('name') == 'Data_Vault_Seen' for e in c.find('actions').iter('set_value')]
        self.assertEqual(seen, ['$PlayerSeenTimeline'])

    def test_every_article_is_spoken_piece_by_piece_as_x4s_own_list_has_it(self):
        found = [p for p in (Path(GAMEDATA) / 'libraries/voicesequences.xml', Path(GAMEDATA) / 'base/libraries/voicesequences.xml') if p.is_file()]
        if not found:
            self.skipTest('no libraries/voicesequences.xml in the game data')
        cue, stock = article_cue(), {}
        for v in ET.parse(found[0]).getroot().iter('voicesequence'):
            if v.get('id', '').startswith('timeline_'):
                pieces, pause = [], 0.0
                for e in v:
                    if e.tag == 'delay':
                        pause += float(e.get('time'))
                    else:
                        pieces.append((int(e.get('page') or v.get('page')), int(e.get('line')), pause))
                        pause = 0.0
                stock[v.get('id')] = pieces
        self.assertEqual({name: spoken(cue, title) for name, title in titles(cue).items()}, stock)


if __name__ == '__main__':
    unittest.main()
