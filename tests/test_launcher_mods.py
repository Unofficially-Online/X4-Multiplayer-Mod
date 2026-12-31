"""Other X4 mods in a multiplayer game (src/lockstep/launcher/mods.py, workshop.py; docs/MODS.md): the installed list,
the content hash, the joiner's compare and its lines, the active mods in views, profiles, recipes and session keys, the
page's requests, and the Workshop step with a stand-in for Steam's functions. Synthetic folders only; no Steam call."""
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import dlcs, extension, game, hoststarts, mods, modscripts, netjoin, netkit, netplay, profile, session, workshop  # noqa: E402


def write(path, text):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding='utf-8')
    return path


def extension_folder(folder, ext_id, name='A mod', version='100', extra='', files=('ext_01.cat', 'ext_01.dat')):
    write(Path(folder) / 'content.xml',
          f'<?xml version="1.0" encoding="utf-8"?>\n<content id="{ext_id}" name="{name}" version="{version}" {extra}>'
          '</content>\n')
    for name_ in files:
        write(Path(folder) / name_, f'{ext_id} {name_} data')
    return Path(folder)


class Fixture(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        base = Path(self.tmp.name)
        self.library = base / 'Steam' / 'steamapps'
        self.install = self.library / 'common' / 'X4 Foundations'
        ext = self.install / 'extensions'
        extension_folder(ext / 'ego_dlc_boron', 'ego_dlc_boron', 'Kingdom End', '900')
        extension_folder(ext / 'x4online_menu', 'x4online_menu')
        extension_folder(ext / 'sitemod', 'sitemod', 'Site Mod', '12')
        write(ext / 'ws_111' / 'content.xml', '<content error="6" id="ws_111" name="Gone item"/>')   # X4's stub
        write(ext / 'onlycontent' / 'content.xml', '<content id="onlycontent" name="Empty" version="1"/>')
        self.workshop = self.library / 'workshop' / 'content' / '392160'
        extension_folder(self.workshop / '3306781107', 'atf', 'After the Fall', '7')
        patcher = mock.patch.dict(os.environ, {}, clear=False)
        patcher.start()
        self.addCleanup(patcher.stop)
        os.environ.pop(mods.ENV, None)
        os.environ.pop(game.EXTRA_ENV, None)


class InstalledTest(Fixture):
    def test_lists_folder_mods_and_workshop_items(self):
        found = mods.installed(self.install)
        self.assertEqual(sorted(found), ['sitemod', 'ws_3306781107'])
        atf = found['ws_3306781107']
        self.assertEqual((atf['id'], atf['name'], atf['version'], atf['workshop']), ('atf', 'After the Fall', '7', '3306781107'))
        self.assertEqual(Path(atf['path']), self.workshop / '3306781107')
        self.assertEqual(found['sitemod']['workshop'], '')

    def test_no_workshop_outside_a_steam_library(self):
        gog = Path(self.tmp.name) / 'GOG' / 'X4'
        extension_folder(gog / 'extensions' / 'sitemod', 'sitemod')
        self.assertIsNone(mods.workshop_root(gog))
        self.assertEqual(sorted(mods.installed(gog)), ['sitemod'])

    def test_page_rows(self):
        rows = mods.page_rows(self.install, ['ws_3306781107'])
        self.assertEqual([(r['folder'], r['on']) for r in rows], [('ws_3306781107', True), ('sitemod', False)])
        self.assertEqual(rows[0]['label'], 'After the Fall (version 7)')


class HashTest(Fixture):
    def test_same_files_same_hash_anywhere(self):
        other = extension_folder(Path(self.tmp.name) / 'copy' / '3306781107', 'atf', 'After the Fall', '7')
        self.assertEqual(mods.content_hash(self.workshop / '3306781107'), mods.content_hash(other))

    def test_a_changed_file_changes_the_hash_and_the_cache_sees_it(self):
        folder = self.workshop / '3306781107'
        cache = {}
        before = mods.content_hash(folder, cache)
        self.assertEqual(len(cache), 2)   # content.xml is not part of it (its version is compared by itself)
        self.assertEqual(mods.content_hash(folder, cache), before)
        write(folder / 'ext_01.dat', 'other bytes, other size')
        self.assertNotEqual(mods.content_hash(folder, cache), before)

    def test_hash_cache_file(self):
        path = Path(self.tmp.name) / 'cache' / 'mod-hashes.json'
        cache = mods.HashCache(path)
        mods.content_hash(self.workshop / '3306781107', cache.data)
        cache.save()
        self.assertEqual(len(mods.HashCache(path).data), 2)

    def test_a_hand_placed_copy_is_the_workshop_item(self):
        """The owner's copy: X4's extensions/after_the_fall with id="ws_3306781107"; a joiner with Steam's download (another
        content.xml id) has the same mod: the same view name and content hash."""
        hand = extension_folder(Path(self.tmp.name) / 'other' / 'extensions' / 'after_the_fall', 'ws_3306781107',
                                'After the Fall', '7')
        for name in ('ext_01.cat', 'ext_01.dat'):
            write(hand / name, (self.workshop / '3306781107' / name).read_text(encoding='utf-8'))
        found = mods.installed(Path(self.tmp.name) / 'other')
        self.assertEqual(list(found), ['after_the_fall'])   # the folder's own name (X4's): never renamed in a view
        self.assertEqual(found['after_the_fall']['workshop'], '3306781107')
        self.assertEqual(mods.content_hash(hand), mods.content_hash(self.workshop / '3306781107'))
        problems, entries = mods.compare(mods.record([mods.with_hash(mods.installed(self.install)['ws_3306781107'])]), found)
        # the same item under another folder name: linked under the HOST's name
        self.assertEqual((problems, Path(entries[0]['path']), entries[0]['folder']), ([], hand, 'ws_3306781107'))


class CompareTest(Fixture):
    def host_record(self):
        local = mods.installed(self.install)
        return mods.record([mods.with_hash(local['ws_3306781107'])])

    def test_same_mod_joins(self):
        problems, entries = mods.compare(self.host_record(), mods.installed(self.install))
        self.assertEqual(problems, [])
        self.assertEqual([e['folder'] for e in entries], ['ws_3306781107'])

    def test_missing_mod_names_it_and_where(self):
        record = self.host_record()
        problems, entries = mods.compare(record, {})
        self.assertEqual((problems[0]['kind'], entries), ('missing', []))
        self.assertIn('After the Fall (version 7)', problems[0]['line'])
        self.assertIn('Steam Workshop item 3306781107', problems[0]['line'])

    def test_other_version(self):
        record = self.host_record()
        record[0]['version'] = '8'
        problems, _ = mods.compare(record, mods.installed(self.install))
        self.assertEqual((problems[0]['kind'], problems[0]['older']), ('version', 'here'))
        self.assertIn('version 8', problems[0]['line'])
        self.assertIn('this PC has version 7, the older copy: update it on this PC', problems[0]['line'])
        self.assertIn("Get this game's mods", problems[0]['line'])

    def test_the_host_has_the_older_copy(self):
        """29 Dec: a friend with the newer copy was told to update his own, five times in half an hour."""
        record = self.host_record()
        record[0]['version'] = '6'
        problems, entries = mods.compare(record, mods.installed(self.install))
        line = problems[0]['line']
        self.assertEqual((problems[0]['kind'], problems[0]['older'], entries), ('version', 'host', []))
        for part in ('After the Fall (version 6)', 'this PC has version 7, the newer copy', 'the HOST has to update this mod',
                     'open the game again', 'nothing is to be done on this PC'):
            self.assertIn(part, line)
        for part in ("Get this game's mods", 'join again', "the host's version"):
            self.assertNotIn(part, line)
        self.assertLess(len(line), 480)   # netplay.ERROR_LINE_MAX_CHARS: shown whole

    def test_nobody_can_say_which_is_the_older(self):
        record = self.host_record()
        record[0]['version'] = 'beta'
        problems, _ = mods.compare(record, mods.installed(self.install))
        self.assertEqual((problems[0]['kind'], problems[0]['older']), ('version', ''))
        self.assertIn('host and friend need the same version', problems[0]['line'])

    def test_which_version_is_newer(self):
        for one, other, want in (('102', '101', 1), ('99', '100', -1), ('7', '7', 0), ('1.3', '1.2', 1), ('1.10', '1.9', 0),
                                 ('', '3', 0), (None, '3', 0), ('2a', '1', 0), ('1.2.3', '1.2.4', 0)):
            self.assertEqual(mods.newer(one, other), want, (one, other))
            self.assertEqual(mods.newer(other, one), -want, (other, one))

    def test_a_saved_games_mod_has_no_host(self):
        for version in ('6', 'beta'):
            record = self.host_record()
            record[0]['version'] = version
            problems, _ = mods.compare(record, mods.installed(self.install), saved=True)
            self.assertIn('only with the version it was saved with', problems[0]['line'])
            self.assertNotIn('host', problems[0]['line'].lower())

    def test_other_files(self):
        record = self.host_record()
        write(self.workshop / '3306781107' / 'ext_01.dat', 'changed')
        problems, _ = mods.compare(record, mods.installed(self.install))
        self.assertEqual(problems[0]['kind'], 'files')
        self.assertIn("other files than the host's, under the same version", problems[0]['line'])
        self.assertIn('host and friend need the same copy', problems[0]['line'])
        problems, _ = mods.compare(record, mods.installed(self.install), saved=True)
        self.assertIn('other files than it had when the game was saved', problems[0]['line'])

    def test_site_mod_line_has_the_hosts_link(self):
        local = mods.installed(self.install)
        record = mods.record([dict(mods.with_hash(local['sitemod']), link='a mod site, page 42')])
        problems, _ = mods.compare(record, {})
        self.assertIn('a mod site, page 42', problems[0]['line'])

    def test_valid_record(self):
        record = self.host_record()
        self.assertIs(mods.valid_record(record), record)
        for bad in ([{'folder': '../x', 'sha256': '0' * 64}], [{'folder': 'ego_dlc_boron', 'sha256': '0' * 64}],
                    [{'folder': 'a', 'sha256': 'x'}], 'text', [{'folder': 'a', 'sha256': '0' * 64, 'workshop': '12a'}]):
            with self.assertRaises(mods.ModError):
                mods.valid_record(bad)


class ActiveTest(Fixture):
    def activate_atf(self):
        local = mods.installed(self.install)
        return mods.activate([mods.with_hash(local['ws_3306781107'])])

    def test_none_active_is_as_before(self):
        self.assertEqual((mods.active(), mods.key(), mods.links(), mods.ids()), ([], '', [], []))
        self.assertEqual(extension.content_text(), extension.CONTENT)
        self.assertEqual(extension.content_text(True), extension.CONTENT_STORY)
        self.assertEqual(game.extra_links(self.install), [])
        self.assertNotIn('-mods', netkit.host_session_key(mock.Mock(gate_dll=None), 2, 'coop', 'x4ep1_gamestart_discover'))

    def test_active_mods_reach_views_profiles_and_keys(self):
        record = self.activate_atf()
        self.assertEqual([m['folder'] for m in record], ['ws_3306781107'])
        self.assertNotIn('path', record[0])
        self.assertEqual(game.extra_links(self.install), [('ws_3306781107', self.workshop / '3306781107')])
        self.assertEqual(game.extra_folders(), ['ws_3306781107'])
        view = Path(self.tmp.name) / 'view'
        links = []
        game.create_view(self.install, view, junction=lambda target, link: links.append((Path(target), Path(link).name)))
        self.assertIn((self.workshop / '3306781107', 'ws_3306781107'), links)
        self.assertIn(('ego_dlc_boron'), [name for _, name in links])
        self.assertNotIn('sitemod', [name for _, name in links])   # a mod the game does not use: never linked
        extension_folder(view / 'extensions' / 'ws_3306781107', 'atf')   # the junction's content, for dlc_ids
        self.assertEqual(game.dlc_ids(view)[-2:], ['atf', 'ws_3306781107'])
        self.assertIn('<extension id="atf" enabled="true" />', profile.content_xml(game.dlc_ids(view)))
        self.assertIn('<dependency id="atf" optional="true" />', extension.content_text())
        key = netkit.host_session_key(mock.Mock(gate_dll=None), 2, 'coop', 'x4ep1_gamestart_discover')
        self.assertIn(f'-mods{mods.key()}', key)
        self.assertTrue(mods.same(record))
        self.assertFalse(mods.same([]))
        mods.activate([])
        self.assertEqual(game.extra_links(self.install), [])

    def test_recipe_takes_the_mods(self):
        record = self.activate_atf()
        recipe = {'kind': 'x4ls-play-recipe', 'version': 1, 'players': 2, 'mode': 'coop', 'minutes': 40, 'set': [],
                  'open': [], 'join_mode': 'report', 'lua_block': '', 'full_logs': False, 'gate_dll_sha': '1' * 64,
                  'snapshot_sha': '2' * 64, 'mods': record}
        self.assertIs(netkit.validate_recipe(recipe), recipe)
        recipe['mods'] = [{'folder': '..', 'sha256': '0' * 64}]
        with self.assertRaises(netkit.KitError):
            netkit.validate_recipe(recipe)


SAVE_HEAD = ('<?xml version="1.0"?><savegame><info><patches><patch extension="ego_dlc_boron" version="900" name="x"/>'
             '<patch extension="atf" version="7" name="After the Fall"/><history><patch extension="oldmod"/></history>'
             '</patches></info>')


class SaveTest(unittest.TestCase):
    def test_save_mods(self):
        self.assertEqual(mods.save_mods(SAVE_HEAD), {'atf': '7'})
        self.assertIsNone(mods.save_mods('<savegame/>'))

    def test_save_refusal(self):
        self.assertIsNone(mods.save_refusal(SAVE_HEAD, [{'folder': 'ws_3306781107', 'id': 'atf'}]))
        self.assertIn('atf', mods.save_refusal(SAVE_HEAD, []))


class RequestTest(unittest.TestCase):
    def test_mods_and_getmods(self):
        request = netplay.parse_request('MODS|ws_3306781107, sitemod')
        self.assertEqual((request.kind, request.text), ('MODS', 'ws_3306781107,sitemod'))
        self.assertEqual(netplay.request_text(request), 'MODS|ws_3306781107,sitemod')
        self.assertEqual(netplay.parse_request('MODS|').text, '')
        self.assertIsNone(netplay.parse_request('MODS|../x'))
        self.assertEqual(netplay.parse_request('GETMODS').kind, 'GETMODS')


class JoinCheckTest(Fixture):
    def job(self, local):
        flow = mock.Mock()
        flow.backend.installed_mods.return_value = local
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = flow
        job.show = mock.Mock()
        return job, flow

    def test_a_game_without_mods_turns_every_mod_off(self):
        mods.activate([mods.with_hash(mods.installed(self.install)['sitemod'])])
        job, _ = self.job(mods.installed(self.install))
        job.check_mods({}, Path(self.tmp.name) / 'none.xml.gz')
        self.assertEqual(mods.active(), [])
        self.assertIn('uses no mods', job.flow.log.call_args[0][0])   # the joiner's log says so (a report reads it)

    def test_another_version_of_the_games_mod_stops_the_join(self):
        # 18 Dec: a players' desync game had a joiner with another version of a mod than the host's: a listed mod of
        # another version (or other files) is refused before X4 starts, with a line naming the mod and both versions
        local = mods.installed(self.install)
        record = mods.record([dict(mods.with_hash(local['ws_3306781107']), version='999')])
        job, _ = self.job(local)
        with mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None)), \
                self.assertRaises(netplay.JobFailed) as caught:
            job.check_mods({'mods': record}, Path(self.tmp.name) / 'none.xml.gz')
        self.assertIn('version 999', caught.exception.lines[0])
        self.assertIn('this PC has version', caught.exception.lines[0])
        self.assertEqual(mods.active(), [])

    def test_the_same_mods_become_active(self):
        local = mods.installed(self.install)
        record = mods.record([mods.with_hash(local['ws_3306781107'])])
        job, _ = self.job(local)
        with mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None)):
            job.check_mods({'mods': record}, Path(self.tmp.name) / 'none.xml.gz')
        self.assertEqual([m['folder'] for m in mods.active()], ['ws_3306781107'])

    def unread(self, here, host):
        """A join where this PC cannot read the file HERE of the game's mod and the host's cannot read HOST ('' reads all)."""
        local = mods.installed(self.install)
        mod = mods.with_hash(local['ws_3306781107'])
        record = mods.record([dict(mod, unread=host) if host else mod])
        job, flow = self.job(local)
        real = modscripts.heads

        def heads(folder, most):
            if here and Path(folder) == Path(mod['path']):
                raise PermissionError(13, 'Permission denied', str(Path(folder) / here))
            return real(folder, most)
        with mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None)), \
                mock.patch.multiple(modscripts, heads=heads, WAIT_S=0):
            job.player_no = 2
            job.check_mods_manifest(record)
        return job, flow

    def test_a_mod_no_pc_of_the_game_can_read_is_passed_over(self):
        # main, 30 Dec: all lists alike = the game starts, one row in the log says which mod gives nothing
        _job, flow = self.unread('md/a.xml', 'md/a.xml')
        self.assertEqual([m['folder'] for m in mods.active()], ['ws_3306781107'])
        rows = [call[0][0] for call in flow.log.call_args_list]
        self.assertEqual(len([row for row in rows if 'cannot be read here' in row and 'After the Fall' in row]), 1)
        self.assertEqual(modscripts.scripts(), [])

    def test_a_mod_one_pc_cannot_read_stops_the_join_and_names_the_pc(self):
        for here, host, who, there in (
                ('md/a.xml', '', "Player 2's PC (this one) cannot read", 'cannot read the mod After the Fall'),
                ('', 'md/a.xml', "The host's PC cannot read", "the host's PC cannot read the mod After the Fall")):
            with self.subTest(here=here, host=host), self.assertRaises(netplay.JobFailed) as caught:
                self.unread(here, host)
            self.assertIn(who, caught.exception.lines[0])
            self.assertIn('After the Fall', caught.exception.lines[0])
            self.assertIn('md/a.xml', caught.exception.lines[0])
            self.assertEqual(len(caught.exception.lines), 2)
            self.assertEqual(mods.active(), [])
            self.assertEqual(mods.unread_there([(dict(name='After the Fall', folder='x'), here, host)]), there)
            self.assertLessEqual(len(there), netplay.STEP_WHY_MAX)
        with self.assertRaises(netplay.JobFailed) as caught:   # each misses another file: both are named
            self.unread('md/a.xml', 'md/b.xml')
        self.assertEqual(len(caught.exception.lines), 3)

    def test_a_missing_mod_stops_the_join_with_its_line(self):
        local = mods.installed(self.install)
        record = mods.record([mods.with_hash(local['ws_3306781107'])])
        job, flow = self.job({})
        with mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None)), \
                self.assertRaises(netplay.JobFailed) as caught:
            job.check_mods({'mods': record}, Path(self.tmp.name) / 'none.xml.gz')
        self.assertIn('After the Fall', caught.exception.lines[0])
        self.assertEqual(flow.mods_missing.call_args[0][0][0]['kind'], 'missing')
        self.assertEqual(mods.active(), [])


class StandInSteam:
    """Steam as it was for the players of 30 December: GetItemState never marks an item as subscribed. A subscribe is
    answered after `lag` pumps: OK, the EResult in `says`, or never (`silent`)."""

    def __init__(self, lag=2, says=None, silent=()):
        self.calls, self.lag, self.says, self.silent = [], lag, dict(says or {}), set(silent)
        self.pumps = 0

    def state(self, item):
        return 0

    def subscribe(self, item):
        self.calls.append(item)
        return 1000 + item

    def answer(self, call):
        item = call - 1000
        if self.pumps < self.lag or item in self.silent:
            return None
        said = self.says.get(item, 1)
        return said if isinstance(said, tuple) else (said, '')

    def pump(self):
        self.pumps += 1


def x4_copy(install, folder, item, version, lastupdate='1796512698'):
    """A folder as X4's Workshop sync leaves it: named after the item's file, id ws_<item>, lastupdate."""
    return extension_folder(Path(install) / 'extensions' / folder, f'ws_{item}', 'After the Fall', version,
                            extra=f'lastupdate="{lastupdate}"')


class WorkshopTest(unittest.TestCase):
    def ask(self, steam, items, step=0.2):
        """subscribe_all with a clock that goes on by `step` a look: (its result, its rows, the seconds it took)."""
        now, rows = [0.0], []

        def clock():
            now[0] += step
            return now[0]
        done = workshop.subscribe_all(steam, items, report=rows.append, clock=clock, sleep=lambda s: None)
        return done, rows, now[0]

    def test_steams_answer_to_the_call_counts_not_its_mark(self):
        """Seven presses of players stood until they cancelled: the mark in GetItemState never came."""
        steam = StandInSteam()
        done, rows, took = self.ask(steam, [3306781107, 5])
        self.assertEqual(done, {'subscribed': ['3306781107', '5'], 'refused': {}, 'silent': []})
        self.assertEqual(steam.calls, [3306781107, 5])   # each once
        self.assertEqual([row['step'] for row in rows], ['subscribe', 'subscribe', 'subscribed', 'subscribed'])
        self.assertIn('EResult 1', rows[-1]['why'])
        self.assertLess(took, 5)

    def test_an_item_the_player_has_already_is_only_confirmed(self):
        done, _rows, _took = self.ask(StandInSteam(says={5: 29}), [5])   # DuplicateRequest
        self.assertEqual(done['subscribed'], ['5'])
        self.assertFalse(hasattr(workshop.SteamUGC, 'download'))   # X4 downloads its items itself

    def test_a_refusal_is_named_and_the_others_go_on(self):
        done, rows, _took = self.ask(StandInSteam(says={7: 15}), [7, 8])
        self.assertEqual((done['subscribed'], done['refused']), (['8'], {'7': 15}))
        self.assertIn('EResult 15', next(row for row in rows if row['step'] == 'refused')['why'])
        self.assertIn('does not let this account', workshop.result_words(15))
        self.assertEqual(workshop.result_words(4711), "Steam's error 4711")

    def test_without_an_answer_it_goes_on_after_fifteen_seconds(self):
        done, rows, took = self.ask(StandInSteam(silent={7}, says={8: (None, 'the call failed (0)')}), [7, 8])
        self.assertEqual((done['subscribed'], sorted(done['silent'])), ([], ['7', '8']))
        self.assertEqual({row['why'] for row in rows if row['step'] == 'no answer'},
                         {'no answer within 15 s', 'the call failed (0)'})
        self.assertLess(took, 20)

    def test_the_answer_is_fetched_by_its_handle(self):
        """The wide call: SteamUtils, the call's handle, a buffer of 16 bytes, callback 1313."""
        import ctypes
        api, asked = mock.Mock(), []
        api.SteamInternal_SteamAPI_Init.return_value = 0
        api.SteamAPI_ISteamUGC_SubscribeItem.return_value = 77

        def result(_utils, call, buffer, size, number, _failed):
            asked.append((call, size, number))
            said = ctypes.cast(buffer, ctypes.POINTER(workshop.SubscribeAnswer)).contents
            said.result, said.item = 15, 7
            return True
        api.SteamAPI_ISteamUtils_GetAPICallResult.side_effect = result
        steam = workshop.SteamUGC(api=api)
        steam.start()
        call = steam.subscribe(7)
        api.SteamAPI_ISteamUtils_IsAPICallCompleted.return_value = False
        self.assertIsNone(steam.answer(call))
        api.SteamAPI_ISteamUtils_IsAPICallCompleted.return_value = True
        self.assertEqual(steam.answer(call), (15, ''))
        self.assertEqual(asked, [(77, 16, 1313)])
        api.SteamAPI_ISteamUtils_GetAPICallResult.side_effect = None
        api.SteamAPI_ISteamUtils_GetAPICallResult.return_value = False
        api.SteamAPI_ISteamUtils_GetAPICallFailureReason.return_value = 1
        self.assertEqual(steam.answer(call), (None, 'the call failed (1)'))
        self.assertEqual(steam.answer(0), (None, 'Steam did not take the call'))

    def test_steam_not_running(self):
        api = mock.Mock()
        api.SteamInternal_SteamAPI_Init.return_value = 1
        with self.assertRaises(workshop.WorkshopError):
            workshop.SteamUGC(api=api).start()

    def child(self, lines, **options):
        """run_child with a child that writes these lines and then nothing until it is killed (`hangs`) or ends."""
        hangs, dead = options.pop('hangs', False), threading.Event()

        def out():
            yield from lines
            if hangs:
                dead.wait(20)

        class Proc:
            stdout = out()
            kill = staticmethod(dead.set)

            def wait(self):
                return 0

            def poll(self):
                return 0
        popen = mock.Mock(return_value=Proc())
        seen = []
        return workshop.run_child('C:/X4', [5], on_row=seen.append, popen=popen, **options), seen, popen.call_args

    def test_child_answer(self):
        result = {'result': 'ok', 'subscribed': ['5'], 'refused': {}, 'silent': []}
        done, seen, call = self.child([json.dumps({'item': '5', 'step': 'subscribe'}) + '\n', 'noise\n',
                                       json.dumps(result) + '\n'])
        self.assertEqual((done['subscribed'], done['refused']), (['5'], {}))
        self.assertEqual(seen[0]['step'], 'subscribe')
        self.assertEqual(call[0][0][1:4], ['-m', 'lockstep.launcher.workshop', 'C:/X4'])

    def test_a_child_without_a_result_leaves_it_to_x4(self):
        self.assertEqual(self.child(['Traceback\n'])[0], {'subscribed': [], 'refused': {}, 'silent': ['5']})
        self.assertEqual(self.child([], hangs=True, wait_s=0.3)[0]['silent'], ['5'])   # killed after its time

    def test_cancel_ends_the_child(self):
        stop = threading.Event()
        stop.set()
        with self.assertRaisesRegex(workshop.WorkshopError, 'cancelled'):
            self.child([], hangs=True, cancelled=stop)

    def test_under_proton_the_kits_windows_python_asks(self):
        from lockstep.launcher import linuxplat
        with mock.patch.object(linuxplat, 'proton_here', lambda: True), \
                mock.patch.object(linuxplat, 'setup', lambda: 'setup'), \
                mock.patch.object(linuxplat, 'proton_environment', lambda setup: {'A': '1', linuxplat.PLATFORM_ENV: 'linux-proton'}), \
                mock.patch.object(linuxplat, 'proton_command',
                                  lambda setup, exe, args, verb=None: [verb, Path(exe).as_posix(), *args]):
            command, env = workshop.child_command('/games/X4 Foundations', [5])
        self.assertEqual(command[0], 'run')   # beside the page's X4, which the usual verb would wait for
        self.assertTrue(command[1].endswith('python/python.exe'))
        self.assertEqual(command[2:], ['-m', 'lockstep.launcher.workshop', 'Z:' + chr(92) + 'games' + chr(92) + 'X4 Foundations', '5'])
        self.assertEqual(env, {'A': '1'})

    def test_child_refuses_bad_ids_and_non_steam_copies(self):
        out = io.StringIO()
        with mock.patch('sys.stdout', out):
            self.assertEqual(workshop.child_main(['C:/nowhere', '12a']), 2)
            self.assertEqual(workshop.child_main([tempfile.gettempdir(), '12']), 2)
        self.assertIn('bad Workshop ids', out.getvalue())
        self.assertIn('not a Steam copy', out.getvalue())


class X4SyncTest(Fixture):
    """Step 2: X4's own Workshop sync (stand-ins for X4: folders written as X4 writes them)."""
    WANTED = [{'workshop': '3306781107', 'name': 'After the Fall (version 315)', 'version': '315'}]

    def setUp(self):
        super().setUp()
        self.x4 = Path(self.tmp.name) / 'Steam2' / 'steamapps' / 'common' / 'X4 Foundations'
        write(self.x4 / 'X4.exe', 'stand-in')

    def test_own_x4_starts_from_its_folder_without_switches(self):
        popen = mock.Mock()
        workshop.start_own_x4(self.x4, popen=popen)
        command, kw = popen.call_args[0][0], popen.call_args[1]
        self.assertEqual(command, [str(self.x4 / 'X4.exe')])   # no -noworkshopsync, no profile: as Steam's Play
        self.assertEqual(kw['cwd'], str(self.x4))             # X4 writes extensions/ of the folder it runs in
        self.assertEqual(kw['env']['SteamAppId'], '392160')

    def test_missing_until_x4_wrote_the_host_version(self):
        self.assertEqual(workshop.missing_items(self.x4, self.WANTED), self.WANTED)
        write(self.x4 / 'extensions' / 'ws_3306781107' / 'content.xml', '<content error="6" id="ws_3306781107" name="x"/>')
        self.assertEqual(workshop.missing_items(self.x4, self.WANTED), self.WANTED)   # a stub is no install
        x4_copy(self.x4, 'after_the_fall', '3306781107', '314')
        self.assertEqual(workshop.missing_items(self.x4, self.WANTED), self.WANTED)   # an older version
        x4_copy(self.x4, 'after_the_fall', '3306781107', '315')
        self.assertEqual(workshop.missing_items(self.x4, self.WANTED), [])

    def test_wait_installed(self):
        rounds = []

        def sleep(_s):
            if len(rounds) == 2:
                x4_copy(self.x4, 'after_the_fall', '3306781107', '315')
        proc = mock.Mock(**{'poll.return_value': None})
        workshop.wait_installed(self.x4, self.WANTED, process=proc, on_wait=rounds.append, sleep=sleep)
        self.assertEqual(len(rounds), 2)

    def test_a_newer_download_than_the_hosts_ends_the_wait(self):
        x4_copy(self.x4, 'after_the_fall', '3306781107', '314', lastupdate='100')

        def sleep(_s):
            x4_copy(self.x4, 'after_the_fall', '3306781107', '316', lastupdate='200')   # X4 downloaded Steam's newest
        workshop.wait_installed(self.x4, self.WANTED, sleep=sleep)

    def test_with_an_end_of_the_sync_the_wait_lasts_until_then(self):
        """The own X4 is closed after it: never while it may still be fetching another item."""
        x4_copy(self.x4, 'after_the_fall', '3306781107', '315')
        looks = []

        def over():
            looks.append(1)
            return len(looks) == 3
        workshop.wait_installed(self.x4, self.WANTED, sleep=lambda s: None, over=over)
        self.assertEqual(len(looks), 3)
        wanted = [*self.WANTED, {'workshop': '9', 'name': 'Another Mod (version 2)', 'version': '2'}]
        with self.assertRaisesRegex(workshop.WorkshopError, 'still missing.*Another Mod') as caught:
            workshop.wait_installed(self.x4, wanted, sleep=lambda s: None, over=lambda: True)
        self.assertEqual([item['workshop'] for item in caught.exception.items], ['9'])   # the other one lies there

    def test_the_own_x4s_log_tells_when_its_sync_is_over(self):
        root = Path(self.tmp.name) / 'profiles'
        log = write(root / '1234' / workshop.SYNC_LOG, 'Init\n')
        began = log.stat().st_mtime
        self.assertFalse(workshop.in_start_menu(began, root))
        write(log, 'Init\n[Init   ] 0.00 Entering startmenu in 9.00 (634655)\n')
        self.assertTrue(workshop.in_start_menu(began, root))
        self.assertFalse(workshop.in_start_menu(began + 3600, root))   # an earlier press's
        workshop.forget_sync_logs(root)
        self.assertFalse(log.exists())
        popen = mock.Mock()
        workshop.start_own_x4(self.x4, popen=popen, log=True)
        command = popen.call_args[0][0]
        self.assertEqual(command[-2:], ['-logfile', workshop.SYNC_LOG])
        self.assertNotIn('-noworkshopsync', command)

    def test_the_own_x4_is_closed_as_by_its_player(self):
        process = mock.Mock(pid=4711, **{'poll.side_effect': [None, 0, 0]})
        with mock.patch.object(workshop.sys, 'platform', 'win32'), \
                mock.patch.object(workshop, 'close_windows', return_value=1) as closed, \
                mock.patch.object(session, 'kill') as kill:
            workshop.close_own_x4(process)
            closed.assert_called_once_with(4711)
            kill.assert_not_called()
            stays = mock.Mock(pid=4712, **{'poll.return_value': None})
            stays.wait.side_effect = [subprocess.TimeoutExpired('X4', 20), 0]
            workshop.close_own_x4(stays)
            kill.assert_called_once_with(4712)

    def test_wait_ends_when_x4_ends_or_takes_too_long(self):
        proc = mock.Mock(**{'poll.return_value': 0})
        with self.assertRaisesRegex(workshop.WorkshopError, 'X4 closed before'):
            workshop.wait_installed(self.x4, self.WANTED, process=proc, sleep=lambda s: None)
        now = [0.0]

        def clock():
            now[0] += 100
            return now[0]
        with self.assertRaisesRegex(workshop.WorkshopError, 'did not bring'):
            workshop.wait_installed(self.x4, self.WANTED, clock=clock, sleep=lambda s: None, wait_s=600)


class HelperSyncTest(unittest.TestCase):
    """The helper's step 2 (steamplay.NetHelper.workshop_sync) with stand-ins: X4 running, closing, starting."""

    def helper(self, closes_after):
        from lockstep.launcher import steamplay
        polls = [0]

        def running():
            polls[0] += 1
            return polls[0] <= closes_after
        fake = mock.Mock(running=running, log=lambda *a: None)
        fake.flow.state = netplay.State()
        return steamplay, fake

    def test_page_x4_closes_then_own_x4_syncs(self):
        steamplay, fake = self.helper(closes_after=3)
        started, said, phases = [], [], []

        def sleep(_s):
            phases.append(fake.flow.state.phase)
        items = [{'workshop': '5', 'name': 'Mod', 'version': '1'}]
        with mock.patch.object(workshop, 'sync_logs', lambda root=None: []):
            steamplay.NetHelper.workshop_sync(fake, 'C:/X4', items, said.append,
                                              start=lambda i, log: started.append(i) or 'proc',
                                              wait=lambda i, w, process, on_wait, over: on_wait(w), sleep=sleep)
        self.assertEqual(phases[0], 'restart')                 # the page says why X4 closes, then X4 quits
        self.assertEqual(fake.flow.state.view()[3].get('quit_after'), steamplay.WORKSHOP_QUIT_S)
        self.assertEqual(started, ['C:/X4'])                   # only after the page's X4 closed
        self.assertIn("Waiting for X4's Workshop sync: Mod", said[-1])

    def test_cancel_keeps_x4(self):
        steamplay, fake = self.helper(closes_after=10 ** 6)

        def sleep(_s):
            fake.flow.state.set('idle', ())
        with self.assertRaisesRegex(workshop.WorkshopError, 'cancelled'):
            steamplay.NetHelper.workshop_sync(fake, 'C:/X4', [{'workshop': '5'}], lambda line: None,
                                              start=mock.Mock(), wait=mock.Mock(), sleep=sleep)

    def test_x4_that_does_not_close(self):
        steamplay, fake = self.helper(closes_after=10 ** 6)
        now = [0.0]

        def clock():
            now[0] += 10
            return now[0]
        start = mock.Mock()
        with self.assertRaisesRegex(workshop.WorkshopError, 'did not close'):
            steamplay.NetHelper.workshop_sync(fake, 'C:/X4', [{'workshop': '5'}], lambda line: None, start=start,
                                              wait=mock.Mock(), clock=clock, sleep=lambda s: None)
        start.assert_not_called()


class StubTest(Fixture):
    def test_x4_copy_and_stubs(self):
        """As on a player's PC: X4's named copy (id ws_<item>, lastupdate) is the mod; ws_<item> stubs with error="6" are
        unsubscribed dependencies of another mod; Steam's content folder (empty for X4) never beats X4's copy."""
        ext = self.install / 'extensions'
        x4_copy(self.install, 'after_the_fall', '3306781107', '315')
        write(ext / 'ws_222' / 'content.xml', '<?xml version="1.0"?>\n<content error="6" id="ws_222" name="PS XL"/>')
        found = mods.installed(self.install)
        self.assertNotIn('ws_3306781107', found)   # Steam's content folder (the fixture's) only fills gaps
        self.assertEqual((found['after_the_fall']['workshop'], found['after_the_fall']['version']), ('3306781107', '315'))
        self.assertEqual(mods.workshop_stubs(self.install), {'111': '6', '222': '6'})
        line = mods.missing_line({'folder': 'ws_222', 'name': 'PS XL', 'version': '1', 'workshop': '222'},
                                 mods.workshop_stubs(self.install))
        self.assertIn('missing dependency of another of your mods', line)
        self.assertIn("Get this game's mods", line)
        line = mods.missing_line({'folder': 'ws_9', 'name': 'Z', 'version': '1', 'workshop': '9'}, {'9': '53'})
        self.assertIn("X4's error 53", line)

    def test_x4_copy_wins_over_a_hand_copy(self):
        extension_folder(self.install / 'extensions' / 'aaa_hand', 'ws_3306781107', 'After the Fall', '300')
        x4_copy(self.install, 'zzz_x4', '3306781107', '315')
        found = mods.installed(self.install)
        self.assertEqual((sorted(n for n in found if n != 'sitemod'), found['zzz_x4']['version']), (['zzz_x4'], '315'))
        # the host's choice kept as ws_<item> (before views kept X4's names) still picks it
        entries, missing = mods.host_entries(self.install, ['ws_3306781107'])
        self.assertEqual(([e['folder'] for e in entries], missing), (['zzz_x4'], []))
        self.assertTrue([r for r in mods.page_rows(self.install, ['ws_3306781107']) if r['folder'] == 'zzz_x4'][0]['on'])

    def test_a_long_steam_description_in_the_tag(self):
        """X4 copies the item's Steam description (up to 8000 characters, escaped) into the tag."""
        description = '&#13;&#10;'.join(['A line of the description'] * 700)
        folder = extension_folder(self.install / 'extensions' / 'longmod', 'ws_42', 'Long', '3',
                                  extra=f'description="{description}" lastupdate="1"')
        self.assertGreater((folder / 'content.xml').stat().st_size, 16384)
        self.assertEqual(mods.installed(self.install)['longmod']['version'], '3')


class InPlaceTest(Fixture):
    def test_a_waiting_x4_started_without_the_games_mods_starts_again(self):
        from lockstep.launcher import netlobby
        lines = []
        game = mock.Mock(lock=threading.RLock(), proc=mock.Mock(**{'poll.return_value': None}), target=Path('t'), leave=(),
                         log=lines.append, mods_key='')
        game.refusal.return_value = None
        game.leave_out.return_value = ()
        game.take_refusal.side_effect = lambda f: netlobby.LobbyGame.take_refusal(game, f)
        mods.activate([mods.with_hash(mods.installed(self.install)['ws_3306781107'])])
        form = mock.Mock(overlay='overlay', snapshot=None)
        form.seed.return_value = 1
        self.assertFalse(netlobby.LobbyGame.take(game, form))
        self.assertIn('mods are not the ones this X4 started with', lines[-1])
        game.install_in_place.assert_not_called()


class NeedsTest(Fixture):
    """A mod that needs another one (content.xml <dependency>): X4 loads neither it nor its scripts without that one."""
    def setUp(self):
        super().setUp()
        ext = self.install / 'extensions'

        def mod(folder, ext_id, name, version='100', needs=''):
            extension_folder(ext / folder, ext_id, name, version)
            path = ext / folder / 'content.xml'
            path.write_text(path.read_text().replace('</content>', '\n<dependency version="900"/>\n' + needs + '</content>'))
        mod('api', 'ws_2042', 'The API', '195')
        mod('helper', 'ws_3715', 'Helper', '110', '<dependency id="ws_2042" optional="false" name="The API" version="193"/>')
        mod('trader', 'trader_id', 'Trader', '9', '<dependency id="ws_3715" name="Helper"/><dependency optional="true" id="sitemod" name="Site Mod"/>')
        mod('newer', 'newer', 'Newer', '1', '<!-- <dependency id="gone" name="Gone"/> --><dependency id="ws_2042" name="The API" version="196"/>')
        mod('lonely', 'lonely', 'Lonely', '1', '<dependency id="nowhere" name="Nowhere Lib"/>')
        mod('dlc', 'dlc', 'Needs a DLC', '1', '<dependency id="ego_dlc_split" optional="false" name="Split Vendetta"/>'
            '<dependency id="ego_dlc_boron" optional="false" name="Kingdom End"/>')
        self.local = mods.installed(self.install)
        self.dlcs = game.installed_dlcs(self.install)

    def choice(self, names, folder, on):
        return mods.choice(names, folder, on, self.local, self.dlcs)

    def test_what_a_mod_needs_comes_with_it_at_any_depth(self):
        self.assertEqual(self.choice(['sitemod'], 'helper', True), (['sitemod', 'helper', 'api'], ['Also on, Helper needs it: The API']))
        names, lines = self.choice([], 'trader', True)
        self.assertEqual(names, ['trader', 'helper', 'api'])
        self.assertEqual(lines, ['Also on, Trader needs it: Helper', 'Also on, Trader needs it: The API', 'Trader can also use Site Mod (off)'])
        self.assertEqual(self.choice(['api'], 'helper', True), (['api', 'helper'], []))
        self.assertEqual(self.choice(['ws_2042'], 'helper', True), (['api', 'helper'], []))   # chosen by its Workshop item

    def test_what_needs_a_mod_goes_with_it(self):
        names, lines = self.choice(['trader', 'helper', 'api', 'sitemod'], 'api', False)
        self.assertEqual(names, ['sitemod'])
        self.assertEqual(lines, ['Also off, it needs The API: Helper', 'Also off, it needs The API: Trader'])
        self.assertEqual(self.choice(['trader', 'sitemod', 'helper', 'api'], 'sitemod', False), (['trader', 'helper', 'api'], []))   # only of use
        # what came along stays: it may have been the host's own choice too; the line says so, unless another mod needs it
        self.assertEqual(self.choice(['helper', 'api'], 'helper', False), (['api'], ['Still on: The API']))
        self.assertEqual(self.choice(['trader', 'helper', 'api'], 'trader', False), (['helper', 'api'], ['Still on: Helper']))

    def test_a_mod_whose_need_is_not_here_stays_off_and_says_why(self):
        self.assertEqual(self.choice(['sitemod'], 'lonely', True),
                         (['sitemod'], ['Lonely stays off. It needs Nowhere Lib, which this PC does not have']))
        self.assertEqual(self.choice([], 'newer', True), ([], ['Newer stays off. It needs The API version 196, this PC has 195']))
        self.assertEqual(self.choice([], 'dlc', True), ([], ['Needs a DLC stays off. It needs Split Vendetta, which this PC does not have']))
        # one that is on already without its need (an older choice) does not stop another mod
        self.assertEqual(self.choice(['lonely'], 'api', True), (['lonely', 'api'], []))

    def test_never_more_mods_than_a_game_takes(self):
        full = [f'm{n}' for n in range(31)]
        self.assertEqual(self.choice(full, 'helper', True), (full, ['Helper stays off: a game takes 32 mods at most.']))
        self.assertEqual(self.choice(full, 'api', True), (full + ['api'], []))

    def test_two_mods_that_replace_the_same_file_of_x4(self):
        ext = self.install / 'extensions'
        for name, files in (('menus', ['ui/a b.xpl', 'ui/map.xpl']), ('menus2', ['UI/Map.xpl']), ('other', ['ui/other.xpl'])):
            extension_folder(ext / name, name, name.title())
            write(ext / name / 'subst_01.cat', ''.join(f'{f} 4 1700000000 {"0" * 32}\n' for f in files))
        self.local = mods.installed(self.install)
        said = 'Only one of these two can work, they replace the same 1 file of X4: Menus / Menus2'
        self.assertEqual(self.choice(['menus'], 'menus2', True), (['menus', 'menus2'], [said]))
        self.assertEqual(self.choice(['menus', 'menus2'], 'other', True)[1], [said])   # for as long as both are on
        self.assertEqual(self.choice(['menus', 'menus2'], 'menus', False), (['menus2'], []))
        self.assertLess(len(said) + 70, netplay.LINE_MAX_CHARS)

    def test_two_mods_that_need_each_other(self):
        for a, b in (('left', 'right'), ('right', 'left')):
            folder = extension_folder(self.install / 'extensions' / a, a, a.title())
            text = (folder / 'content.xml').read_text()
            (folder / 'content.xml').write_text(text.replace('</content>', f'<dependency id="{b}" name="{b.title()}"/></content>'))
        self.local = mods.installed(self.install)
        self.assertEqual(self.choice([], 'left', True)[0], ['left', 'right'])
        self.assertEqual(self.choice(['left', 'right'], 'left', False)[0], [])

    def test_the_click_keeps_both_and_tells_the_page(self):
        flow = netplay.Flow.__new__(netplay.Flow)
        said, kept = [], []
        flow.state, flow.log = netplay.State(), said.append
        flow.backend = mock.Mock()
        flow.backend.x4_install.return_value = self.install
        flow.chosen_mods = lambda: ['sitemod']
        flow.set_host_mods = kept.append
        flow.toggle_host_mod('helper', True)
        self.assertEqual(kept, [['sitemod', 'helper', 'api']])
        self.assertEqual(flow.state.view()[3]['host_mods_note'], ['Also on, Helper needs it: The API'])
        flow.toggle_host_mod('api', True)
        self.assertNotIn('host_mods_note', flow.state.view()[3])   # the last click's word only
        flow.backend.x4_install.return_value = None                 # no X4 found: the choice alone, as before
        flow.toggle_host_mod('helper', True)
        self.assertEqual(kept[-1], ['sitemod', 'helper'])


class FlowModsTest(Fixture):
    def flow(self):
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.state = netplay.State()
        flow.log = lambda *a: None
        flow.backend = mock.Mock()
        flow.backend.x4_install.return_value = self.install
        flow.mods_wanted, flow.mods_busy, flow.mods_stop = [], False, threading.Event()
        flow.host_starts = None   # Flow.__init__ has a Starts there before any click can come
        return flow

    def test_missing_workshop_items_offer_the_button(self):
        flow = self.flow()
        write(self.install / 'steam_api64.dll', 'stand-in')
        mod = {'folder': 'ws_3306781107', 'name': 'After the Fall', 'version': '7', 'workshop': '3306781107'}
        flow.mods_missing([{'mod': mod, 'kind': 'missing', 'line': 'x'}])
        fields = flow.state.view()[3]
        self.assertEqual(fields['mods_get']['items'][0]['workshop'], '3306781107')
        self.assertIn('Subscribes you to these Workshop items in Steam', fields['mods_get']['text'])
        self.assertEqual(fields['mods_get']['items'][0]['version'], '7')

    def run_get_mods(self, flow, sync=None, child=None):
        flow.backend = mock.Mock(spec=['x4_install', 'workshop_sync'] if sync else ['x4_install'])
        flow.backend.x4_install.return_value = self.install
        if sync:
            flow.backend.workshop_sync.side_effect = sync
        flow.retry_text = 'JOINCODE|ABCD-EFGH'
        flow.mods_wanted = [{'workshop': '3306781107', 'name': 'After the Fall (version 7)', 'version': '7'}]

        class Inline:
            def __init__(self, target, **_kw):
                self.target = target

            def start(self):
                self.target()
        answer = {'subscribed': ['3306781107'], 'refused': {}, 'silent': []}
        with mock.patch.object(workshop, 'run_child', child or (lambda install, ids, on_row=None, cancelled=None: answer)), \
                mock.patch.object(netplay.threading, 'Thread', Inline):
            flow.get_mods()
        return flow.state.view()

    def test_get_mods_subscribes_then_x4_syncs_then_try_again(self):
        flow = self.flow()
        said = []
        _stamp, phase, lines, fields = self.run_get_mods(flow, sync=lambda install, items, say, cancelled: said.append(items))
        self.assertEqual(said[0][0]['workshop'], '3306781107')
        self.assertEqual(phase, 'error')
        self.assertIn("The game's mods are installed", lines[0])
        self.assertEqual(fields.get('retry'), 'JOINCODE|ABCD-EFGH')   # the page's Try again
        self.assertIsNone(fields.get('mods_get'))
        self.assertFalse(flow.mods_busy)

    def test_get_mods_without_a_sync_backend_tells_the_player(self):
        flow = self.flow()
        _stamp, phase, lines, fields = self.run_get_mods(flow)
        self.assertEqual(phase, 'error')
        self.assertIn('Steam was asked for After the Fall', lines[0])
        self.assertIn('X4 fetches Workshop mods itself when it starts', lines[1])

    def refused(self, flow, code=15):
        return self.run_get_mods(flow, sync=mock.Mock(), child=lambda install, ids, on_row=None, cancelled=None: {
            'subscribed': [], 'refused': {'3306781107': code}, 'silent': []})

    def test_a_refusal_is_one_line_and_the_mods_page(self):
        flow, log = self.flow(), []
        flow.log = log.append
        _stamp, phase, lines, fields = self.refused(flow)
        self.assertEqual((phase, len(lines)), ('error', 1))
        self.assertIn('After the Fall (version 7): Steam does not let this account subscribe to it', lines[0])
        self.assertNotIn('steam://', lines[0] + fields['mods_get']['text'])
        self.assertEqual(fields['mods_get']['page'], 'After the Fall (version 7)')
        self.assertEqual(len(flow.mods_wanted), 1)          # the button stays
        flow.backend.workshop_sync.assert_not_called()      # X4 does not start for an item it cannot get
        self.assertTrue(any('did not subscribe' in line for line in log))
        opened = []
        with mock.patch('webbrowser.open', lambda url: opened.append(url) or True):
            flow.open_mod_page()
        self.assertEqual(opened, ['steam://url/CommunityFilePage/3306781107'])

    def test_steam_that_does_not_start(self):
        flow = self.flow()

        def child(install, ids, on_row=None, cancelled=None):
            raise workshop.WorkshopError('Steam did not start for X4')
        _stamp, phase, lines, fields = self.run_get_mods(flow, child=child)
        self.assertEqual((phase, len(lines)), ('error', 1))
        self.assertIn('Steam did not start for X4', lines[0])
        self.assertIn('page', fields['mods_get'])

    def test_no_answer_goes_on_to_x4(self):
        flow, synced = self.flow(), []
        _stamp, _phase, lines, _fields = self.run_get_mods(
            flow, sync=lambda install, items, say, cancelled: synced.append(items),
            child=lambda install, ids, on_row=None, cancelled=None: {'subscribed': [], 'refused': {}, 'silent': ids})
        self.assertEqual(len(synced), 1)
        self.assertIn("The game's mods are installed", lines[0])

    def test_what_x4_did_not_bring_is_named_and_stays_wanted(self):
        flow, left = self.flow(), [{'workshop': '9', 'name': 'Another Mod (version 2)', 'version': '2'}]

        def sync(install, items, say, cancelled):
            raise workshop.WorkshopError("still missing after X4's Workshop sync: Another Mod (version 2)", left)
        _stamp, _phase, lines, fields = self.run_get_mods(flow, sync=sync)
        self.assertIn('still missing', lines[0])
        self.assertEqual((flow.mods_wanted, fields['mods_get']['page']), (left, 'Another Mod (version 2)'))
        self.assertEqual(fields.get('retry'), 'JOINCODE|ABCD-EFGH')

    def test_a_step_that_only_wants_another_try_has_no_workshop_page(self):
        flow = self.flow()

        def sync(install, items, say, cancelled):
            raise workshop.WorkshopError('your own X4 is open: close it first')
        _stamp, _phase, lines, fields = self.run_get_mods(flow, sync=sync)
        self.assertIn('close it first', lines[0])
        self.assertIsNone(fields['mods_get'].get('page'))
        self.assertEqual(len(flow.mods_wanted), 1)

    def test_a_fault_of_the_launcher_ends_the_wait_with_its_words(self):
        flow = self.flow()

        def sync(install, items, say, cancelled):
            raise subprocess.TimeoutExpired('X4', 30)
        _stamp, phase, lines, fields = self.run_get_mods(flow, sync=sync)
        self.assertEqual(phase, 'error')
        self.assertIn('TimeoutExpired', lines[0])
        self.assertEqual(fields.get('retry'), 'JOINCODE|ABCD-EFGH')
        self.assertFalse(flow.mods_busy)

    def test_cancel_leaves_the_page_as_it_is(self):
        flow = self.flow()

        def child(install, ids, on_row=None, cancelled=None):
            flow.state.set('idle', ())
            cancelled.set()                                 # as Flow.cancel does
            raise workshop.WorkshopError('cancelled')
        _stamp, phase, _lines, _fields = self.run_get_mods(flow, child=child)
        self.assertEqual(phase, 'idle')
        self.assertFalse(flow.mods_busy)

    def test_no_button_without_steam(self):
        flow = self.flow()
        mod = {'folder': 'ws_1', 'name': 'X', 'version': '1', 'workshop': '1'}
        flow.mods_missing([{'mod': mod, 'kind': 'missing', 'line': 'x'}])   # no steam_api64.dll in the X4 folder
        self.assertEqual(flow.state.view()[3]['mods_get']['items'], [])

    def test_no_button_for_a_mod_whose_older_copy_is_the_hosts(self):
        """This PC could only fetch the copy it has: the button stays for the other mods."""
        flow = self.flow()
        behind = {'mod': {'folder': 'ws_1', 'name': 'X', 'version': '1', 'workshop': '1'}, 'kind': 'version', 'older': 'host',
                  'line': 'x'}
        flow.mods_missing([behind])
        self.assertIsNone(flow.state.view()[3].get('mods_get'))
        here = dict(behind, mod=dict(behind['mod'], folder='ws_2', workshop='2'), older='here')
        with mock.patch.object(mods, 'workshop_root', lambda install: install), \
                mock.patch.object(workshop, 'dll_path', lambda install: install):
            flow.mods_missing([behind, here])
        self.assertEqual([item['workshop'] for item in flow.state.view()[3]['mods_get']['items']], ['2'])

    def test_host_choice_activates_hashes(self):
        flow = self.flow()
        with mock.patch.object(mods, 'chosen', lambda local=None: ['ws_3306781107']), \
                mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None)):
            record = flow.activate_host_mods()
        self.assertEqual([m['folder'] for m in record], ['ws_3306781107'])
        with mock.patch.object(mods, 'chosen', lambda local=None: ['ws_3306781107']), \
                mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None)), \
                mock.patch.object(game, 'installed_dlcs', side_effect=OSError('Steam is at work there')):
            self.assertEqual(len(flow.activate_host_mods()), 1)   # a row of the log is no reason not to start
        with mock.patch.object(mods, 'chosen', lambda local=None: []):
            self.assertEqual(flow.activate_host_mods(), [])
        self.assertEqual(mods.active(), [])

    def late_ticked_mods(self, saved):
        """The Host form's thread is still reading the ticked mod when a game goes on from `saved`, and ends after it."""
        flow = self.flow()
        lines, reads = [], []
        flow.log = lines.append
        flow.read_host_starts = lambda: reads.append([m['folder'] for m in mods.active()]) or ([], {})
        flow.show_host_mods = lambda: None
        flow.show_host_starts = lambda rows=None, expected=None: None
        entered, go_on = threading.Event(), threading.Event()
        real = mods.host_entries

        def slow(*args):
            entered.set()
            go_on.wait(5)
            return real(*args)

        mods.no_game()   # as Flow.__init__
        with mock.patch.object(mods, 'chosen', lambda local=None: ['sitemod']), \
                mock.patch.object(mods, 'choose', lambda names, local=None: names), \
                mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None)), \
                mock.patch.object(mods, 'host_entries', slow):
            flow.first_host_mods()
            self.assertTrue(entered.wait(5))
            worker = flow._mods_worker
            flow.activate_saved_mods(saved)
            go_on.set()
            worker.join(5)
            self.assertFalse(worker.is_alive())
        return flow, lines, reads

    def save_starts(self, saved, ticked=(), read=None):
        """What the page is told of the starts of this save's own mods (SAVESTARTS), with these mods ticked on the Host form."""
        flow, read_as = self.flow(), []

        def rows(mode):
            read_as.append((mode, [m['folder'] for m in mods.active()], dlcs.off()))
            return hoststarts.Table([{'id': 'eod_x', 'label': 'X', 'story': False}], {'lesson': 'a tutorial'}, {'lesson': 'L'}, ['lesson'])
        flow.config = mock.Mock(base_start='')
        flow.backend.host_starts.side_effect = read or rows
        flow.backend.installed_dlcs.return_value = {}
        flow.save_starts_asked, flow.save_starts_read = 'a' * 16, {}
        flow.saved_game = lambda save_id: saved
        cache = mods.HashCache(None)
        local = mods.installed(self.install)
        mods.activate([mods.with_hash(local[name], cache) for name in ticked])
        with mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None)):
            flow._read_save_starts('a' * 16)
            flow._read_save_starts('a' * 16)                    # shown again: not read again
            flow._read_save_starts('b' * 16)                    # another save was asked for meanwhile: nothing said
        self.assertEqual([m['folder'] for m in mods.active()], list(ticked))   # the Host form's stay as they are
        return flow.state.view()[3].get('save_starts'), read_as

    def test_the_starts_for_a_saved_games_new_players_are_its_own_mods(self):
        made_with = mods.record([mods.with_hash(mods.installed(self.install)['ws_3306781107'], mods.HashCache(None))])
        saved = {'mods': made_with, 'mode': 'factions'}
        own = {'save': 'a' * 16, 'starts': [{'id': 'eod_x', 'label': 'X', 'story': False}],
               'greyed': [{'id': 'lesson', 'label': 'L', 'why': 'a tutorial'}]}
        for ticked in ((), ('sitemod',)):
            with self.subTest(ticked=ticked):
                self.assertEqual(self.save_starts(saved, ticked), (own, [('factions', ['ws_3306781107'], ())]))
        self.assertEqual(self.save_starts(saved, ('ws_3306781107',)), ({'save': 'a' * 16, 'same': True}, []))
        self.assertEqual(self.save_starts({'mods': []}, ('sitemod',)), (own, [('coop', [], ())]))   # a save without mods
        gone = [dict(made_with[0], folder='ws_1', id='ws_1', workshop='1', name='Gone')]
        shown, read_as = self.save_starts({'mods': gone})
        self.assertEqual((set(shown), read_as), ({'save', 'why'}, []))
        self.assertIn('Gone', shown['why'])
        shown, _ = self.save_starts(saved, read=OSError('no catalogs'))
        self.assertIn('no catalogs', shown['why'])
        self.assertIn('not on this PC', self.save_starts(None)[0]['why'])

    def test_a_save_asked_for_is_answered_at_once_and_two_read_beside_each_other(self):
        flow, go_on, seen = self.flow(), threading.Event(), []
        flow.config = mock.Mock(base_start='')
        flow.save_starts_read, flow.backend.installed_dlcs.return_value = {}, {}
        made_with = mods.record([mods.with_hash(mods.installed(self.install)['sitemod'], mods.HashCache(None))])
        flow.saved_game = lambda save_id: {'mods': made_with, 'mode': 'coop' if save_id[0] == 'a' else 'factions'}

        def rows(mode):
            if mode == 'coop':
                go_on.wait(5)
            seen.append(mode)
            return hoststarts.Table([{'id': 'x_' + mode, 'label': 'X', 'story': False}], {}, {}, [])
        flow.backend.host_starts.side_effect = rows
        with mock.patch.object(mods, 'default_cache', lambda: mods.HashCache(None)):
            flow.show_save_starts('a' * 16)
            self.assertEqual(flow.state.view()[3]['save_starts'], {'save': 'a' * 16, 'reading': True})
            slow = next(t for t in threading.enumerate() if t.name == 'netplay-save-starts')
            flow.show_save_starts('b' * 16)
            for thread in [t for t in threading.enumerate() if t.name == 'netplay-save-starts' and t is not slow]:
                thread.join(5)
            self.assertEqual(flow.state.view()[3]['save_starts']['starts'][0]['id'], 'x_factions')
            flow.save_starts_asked = 'a' * 16                    # and back to the first, whose list comes only now
            go_on.set()
            slow.join(5)
        self.assertEqual(flow.state.view()[3]['save_starts']['starts'][0]['id'], 'x_coop')
        self.assertEqual(seen, ['factions', 'coop'])

    def test_only_the_reading_thread_sees_the_other_mods(self):
        entry = mods.with_hash(mods.installed(self.install)['sitemod'], mods.HashCache(None))
        seen = []
        with mods.reading_as([entry], ('ego_dlc_boron',)):
            self.assertEqual(([m['folder'] for m in mods.active()], dlcs.off(), mods.borrowed()), (['sitemod'], ('ego_dlc_boron',), True))
            other = threading.Thread(target=lambda: seen.append((mods.active(), dlcs.off())))
            other.start()
            other.join(5)
            with mods.reading_as([]):
                self.assertEqual((mods.active(), dlcs.off()), ([], ()))
            self.assertEqual(dlcs.off(), ('ego_dlc_boron',))
        self.assertEqual((seen, mods.active(), dlcs.off()), ([([], ())], [], ()))

    def test_the_request_for_a_saves_starts(self):
        request = netplay.parse_request('SAVESTARTS|' + '0a' * 8)
        self.assertEqual((request.kind, request.text, netplay.request_text(request)), ('SAVESTARTS', '0a' * 8, 'SAVESTARTS|' + '0a' * 8))
        for bad in ('SAVESTARTS|', 'SAVESTARTS|../x', 'SAVESTARTS|' + '0A' * 8):
            self.assertIsNone(netplay.parse_request(bad))

    def test_a_continued_game_keeps_the_mods_of_its_save(self):
        cache = mods.HashCache(None)
        saved = mods.record([mods.with_hash(mods.installed(self.install)['ws_3306781107'], cache)])
        _flow, lines, reads = self.late_ticked_mods({'mods': saved})
        self.assertEqual([m['folder'] for m in mods.active()], ['ws_3306781107'])
        self.assertTrue([line for line in lines if 'wait for the next game' in line])
        self.assertNotIn(['sitemod'], reads)   # nor does the list of starts come from them

    def test_a_continued_game_without_mods_stays_without(self):
        self.late_ticked_mods({'mods': [], 'save': None})
        self.assertEqual(mods.active(), [])

    def test_a_joined_game_keeps_the_hosts_mods_and_a_tick_after_it_counts_again(self):
        entry = mods.with_hash(mods.installed(self.install)['sitemod'], mods.HashCache(None))
        other = mods.with_hash(mods.installed(self.install)['ws_3306781107'], mods.HashCache(None))
        mods.activate([entry])
        self.assertIsNone(mods.activate_ticked([other]))
        self.assertEqual([m['folder'] for m in mods.active()], ['sitemod'])
        flow = self.flow()
        said = []
        flow.set_host_mods = said.append
        flow.job = mock.Mock(replaceable=False)   # a game is being made: the tick is only kept
        flow.dispatch(netplay.parse_request('MODS|ws_3306781107'))
        self.assertIsNone(mods.activate_ticked([other]))
        flow.job = None
        flow.dispatch(netplay.parse_request('MODS|ws_3306781107'))
        self.assertEqual(said, [['ws_3306781107']] * 2)
        self.assertEqual([m['folder'] for m in mods.activate_ticked([other])], ['ws_3306781107'])

    def test_rapid_set_host_mods_coalesces_and_serializes_without_races(self):
        import threading
        flow = self.flow()
        chosen_store = []
        active_now = 0
        max_concurrent = 0
        activate_calls = []
        read_starts_calls = []
        first_entered = threading.Event()
        release_first = threading.Event()
        guard = threading.Lock()

        def fake_choose(names, local=None):
            chosen_store[:] = list(names)

        def fake_chosen(local=None):
            return list(chosen_store)

        def fake_activate(beside=False):
            nonlocal active_now, max_concurrent
            with guard:
                active_now += 1
                max_concurrent = max(max_concurrent, active_now)
                snap = list(chosen_store)
                activate_calls.append(snap)
                is_first = len(activate_calls) == 1
            if is_first:
                first_entered.set()
                release_first.wait(5)
            with guard:
                active_now -= 1
            return []

        def fake_read_starts():
            snap = list(chosen_store)
            read_starts_calls.append(snap)
            return ([{'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'story': False, 'default': True}], {})

        flow.activate_host_mods = fake_activate
        flow.read_host_starts = fake_read_starts
        flow.show_host_mods = lambda: None
        flow.show_host_starts = lambda rows=None: None

        with mock.patch.object(mods, 'choose', fake_choose), mock.patch.object(mods, 'chosen', fake_chosen):
            flow.toggle_host_mod('mod_a', True)
            self.assertTrue(first_entered.wait(5))
            # Rapidly fire 4 more toggles while the first activate_host_mods() is running
            flow.toggle_host_mod('mod_b', True)
            flow.toggle_host_mod('mod_c', True)
            flow.toggle_host_mod('mod_b', False)
            flow.toggle_host_mod('mod_d', True)
            final_starts = flow.host_starts
            release_first.set()
            self.assertIsNotNone(final_starts.wait(5))
            worker = flow._mods_worker
            if worker is not None:
                worker.join(5)

        self.assertEqual(max_concurrent, 1)
        self.assertEqual(chosen_store, ['mod_a', 'mod_c', 'mod_d'])
        # Intermediate superseded toggles were coalesced: activate ran at most twice (first + latest),
        # and read_host_starts ran only ONCE for the final set!
        self.assertLessEqual(len(activate_calls), 2)
        self.assertEqual(activate_calls[-1], ['mod_a', 'mod_c', 'mod_d'])
        self.assertEqual(read_starts_calls, [['mod_a', 'mod_c', 'mod_d']])


# host-fast (18 Dec): these tests keep the older behaviour they were written for: two load orders (a story session's
# and the plain one: X4MP_HOST_ONE_ORDER=0) and a capture beside X4 tried once more with X4 closed after any failure
# (X4MP_HOST_KEEP_OPEN=0). The new defaults are tests/test_launcher_host_fast.py's.
_HOST_FAST_ENV = {'X4MP_HOST_ONE_ORDER': '0', 'X4MP_HOST_KEEP_OPEN': '0', 'X4MP_HOST_PREPARE_LAST': '0'}
_HOST_FAST_SAVED = {}


def setUpModule():
    import os
    for name, value in _HOST_FAST_ENV.items():
        _HOST_FAST_SAVED[name] = os.environ.get(name)
        os.environ[name] = value


def tearDownModule():
    import os
    for name, value in _HOST_FAST_SAVED.items():
        if value is None:
            os.environ.pop(name, None)
        else:
            os.environ[name] = value


if __name__ == '__main__':
    unittest.main()
