"""Tests for background release update checking (src/lockstep/launcher/updatecheck.py),
lobby state serialization & Flow integration (netplay.py), and the Multiplayer Menu
Version & Live Update-Check Header Card (tools/dev/native_gate_lobby.lua)."""
from pathlib import Path
import os
import sys
import threading
import time
import unittest
from unittest import mock
import urllib.error

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from lockstep.launcher import lobby as launcher_lobby  # noqa: E402
from lockstep.launcher import netplay  # noqa: E402
from lockstep.launcher import updatecheck  # noqa: E402
import test_native_gate_lobby_page as page_tests  # noqa: E402
import test_native_gate_lobby_views as view_tests  # noqa: E402
import x4_widget_fake as fake  # noqa: E402

LuaRuntime = view_tests.LuaRuntime


class VersionComparisonTests(unittest.TestCase):
    def test_normalize_and_channel_detection(self):
        self.assertEqual(updatecheck.normalize_version('v0.29.0'), '0.29.0')
        self.assertEqual(updatecheck.normalize_version('0.28.18.1'), '0.28.18.1')
        self.assertEqual(updatecheck.normalize_version('X4 Online v0.29.0.1-experimental'), '0.29.0.1-experimental')
        self.assertEqual(updatecheck.normalize_version('not-a-version'), '')
        self.assertEqual(updatecheck.normalize_version(''), '')

        self.assertEqual(updatecheck.channel_of('0.29.0'), 'stable')
        self.assertEqual(updatecheck.channel_of('0.28.18.1'), 'stable')
        self.assertEqual(updatecheck.channel_of('0.29.0.1-experimental'), 'experimental')
        self.assertEqual(updatecheck.channel_of('0.28.18.2-experimental'), 'experimental')
        self.assertEqual(updatecheck.channel_of('0.29.0-rc1'), 'experimental')

    def test_stable_vs_stable_comparisons(self):
        self.assertEqual(updatecheck.compare_versions('0.29.0', '0.29.0'), 0)
        self.assertEqual(updatecheck.compare_versions('0.29.0', '0.29.0.0'), 0)
        self.assertEqual(updatecheck.compare_versions('0.28.18.1', '0.29.0'), -1)
        self.assertEqual(updatecheck.compare_versions('0.29.0', '0.28.18.1'), 1)
        self.assertEqual(updatecheck.compare_versions('0.28.18.1', '0.28.18.2'), -1)
        self.assertEqual(updatecheck.compare_versions('0.29.0', '0.29.0.1'), -1)
        self.assertTrue(updatecheck.is_newer('0.29.1', '0.29.0'))
        self.assertFalse(updatecheck.is_newer('0.29.0', '0.29.0'))
        self.assertFalse(updatecheck.is_newer('0.28.18.1', '0.29.0'))

    def test_experimental_and_prerelease_ordering(self):
        # Prerelease of X is older than Stable X
        self.assertEqual(updatecheck.compare_versions('0.29.0-experimental', '0.29.0'), -1)
        self.assertTrue(updatecheck.is_newer('0.29.0', '0.29.0-experimental'))
        # Newer Experimental numeric core is strictly greater than older Stable (never downgrade!)
        self.assertEqual(updatecheck.compare_versions('0.29.0.1-experimental', '0.29.0'), 1)
        self.assertFalse(updatecheck.is_newer('0.29.0', '0.29.0.1-experimental'))
        self.assertFalse(updatecheck.is_newer('0.28.18.1', '0.28.18.2-experimental'))
        # Experimental sees newer Stable
        self.assertTrue(updatecheck.is_newer('0.29.1', '0.29.0.1-experimental'))
        self.assertTrue(updatecheck.is_newer('0.29.0', '0.28.18.2-experimental'))
        # Experimental sees newer Experimental
        self.assertTrue(updatecheck.is_newer('0.28.18.2-experimental', '0.28.18.1-experimental'))
        self.assertTrue(updatecheck.is_newer('0.29.0-experimental.2', '0.29.0-experimental.1'))
        # Numeric prerelease identifiers compare numerically, not lexicographically
        self.assertTrue(updatecheck.is_newer('0.29.0-rc10', '0.29.0-rc2'))
        # Prerelease tag precedence
        ordered = [
            '0.29.0-alpha.1',
            '0.29.0-beta.1',
            '0.29.0-experimental',
            '0.29.0-experimental.1',
            '0.29.0-experimental.2',
            '0.29.0-rc1',
            '0.29.0-rc2',
            '0.29.0',
            '0.29.0.1-experimental',
            '0.29.0.1',
        ]
        for older, newer in zip(ordered, ordered[1:]):
            self.assertEqual(updatecheck.compare_versions(older, newer), -1, (older, newer))
            self.assertEqual(updatecheck.compare_versions(newer, older), 1, (newer, older))

    def test_stable_channel_uses_latest_endpoint_and_ignores_prereleases(self):
        seen_urls = []

        def fetcher(url, timeout_s):
            seen_urls.append((url, timeout_s))
            return {
                'tag_name': 'v0.29.1',
                'prerelease': False,
                'draft': False,
                'html_url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.1',
            }

        snap = updatecheck.check_once('0.29.0', fetcher=fetcher, now=lambda: 1700000100)
        self.assertEqual(seen_urls[0][0], updatecheck.API_LATEST)
        self.assertEqual(snap, {
            'current': '0.29.0',
            'channel': 'stable',
            'status': 'update_available',
            'latest': '0.29.1',
            'url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.1',
            'checked_at': 1700000100,
        })

        # Even if a prerelease appears in payload, stable ignores it
        picked = updatecheck.pick_latest_release('0.28.18.1', [
            {'tag_name': 'v0.28.18.2-experimental', 'prerelease': True, 'draft': False,
             'html_url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.28.18.2-experimental'},
            {'tag_name': 'v0.28.18.1', 'prerelease': False, 'draft': False,
             'html_url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.28.18.1'},
            {'tag_name': 'v0.99.0', 'prerelease': False, 'draft': True,
             'html_url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.99.0'},
        ], channel='stable')
        self.assertEqual(picked[0], '0.28.18.1')

    def test_experimental_channel_sees_newer_exp_and_newer_stable_never_downgrades(self):
        seen_urls = []
        releases = [
            {'tag_name': 'v0.29.0', 'prerelease': False, 'draft': False,
             'html_url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.0'},
            {'tag_name': 'v0.28.18.2-experimental', 'prerelease': True, 'draft': False,
             'html_url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.28.18.2-experimental'},
            {'tag_name': 'v0.30.0-draft', 'prerelease': True, 'draft': True,
             'html_url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.30.0-draft'},
        ]

        def fetcher(url, timeout_s):
            seen_urls.append(url)
            return releases

        # Experimental on older build sees newer Stable (0.29.0)
        snap = updatecheck.check_once('0.28.18.2-experimental', fetcher=fetcher, now=lambda: 1700000200)
        self.assertEqual(seen_urls[-1], updatecheck.API_RELEASES)
        self.assertEqual(snap['channel'], 'experimental')
        self.assertEqual(snap['status'], 'update_available')
        self.assertEqual(snap['latest'], '0.29.0')

        # Experimental on 0.29.0.1-experimental vs older Stable 0.29.0 -> up_to_date (never downgrade!)
        snap2 = updatecheck.check_once('0.29.0.1-experimental', fetcher=fetcher, now=lambda: 1700000201)
        self.assertEqual(snap2['status'], 'up_to_date')
        self.assertEqual(snap2['latest'], '0.29.0')

        # Experimental sees newer Experimental
        releases_with_exp = releases + [
            {'tag_name': 'v0.29.0.2-experimental', 'prerelease': True, 'draft': False,
             'html_url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.0.2-experimental'},
        ]
        snap3 = updatecheck.check_once('0.29.0.1-experimental', fetcher=lambda u, t: releases_with_exp, now=lambda: 1700000202)
        self.assertEqual(snap3['status'], 'update_available')
        self.assertEqual(snap3['latest'], '0.29.0.2-experimental')


class SafetyAndOfflineTests(unittest.TestCase):
    def test_url_allowlist_validation(self):
        good = [
            'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases',
            'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.1',
            'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/latest',
            # the repository's names until 1 January 2027
            'https://github.com/Unofficially-Online/X4-Multiplayer-Mod/releases/tag/v0.29.8',
            'https://github.com/Unofficially-Online/X4-Online/releases',
        ]
        for url in good:
            self.assertEqual(updatecheck.validate_release_url(url), url)

        bad = [
            '',
            None,
            'http://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases',
            'https://evil.example/Unofficially-Online/Silvers-Multiplayer-Mod/releases',
            'https://github.com/OtherOrg/Silvers-Multiplayer-Mod/releases',
            'https://github.com/OtherOrg/X4-Multiplayer-Mod/releases',
            'https://github.com/Unofficially-Online/Another-Mod/releases',
            'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod-2/releases',
            'https://github.com/Unofficially-Online/X4-Multiplayer-Mod/../../Other/Repo',
            'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/../../Other/Repo',
            'https://user@github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases',
            'https://github.com:8443/Unofficially-Online/Silvers-Multiplayer-Mod/releases',
            'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases\\evil',
            'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases\nhttps://evil.example',
            'javascript:alert(1)',
            'file:///C:/Windows/System32/calc.exe',
        ]
        for url in bad:
            self.assertIsNone(updatecheck.validate_release_url(url), repr(url))

    def test_spoofed_html_url_falls_back_to_safe_releases_page(self):
        payload = {
            'tag_name': 'v0.29.1',
            'prerelease': False,
            'draft': False,
            'html_url': 'https://evil.example/phish.exe',
        }
        snap = updatecheck.check_once('0.29.0', fetcher=lambda u, t: payload, now=lambda: 1700000300)
        self.assertEqual(snap['status'], 'update_available')
        self.assertEqual(snap['url'], updatecheck.RELEASES_URL)

    def test_open_release_url_validates_before_opening(self):
        opened = []
        self.assertFalse(updatecheck.open_release_url('https://evil.example/bad', opener=opened.append))
        self.assertEqual(opened, [])
        safe = 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.1'
        self.assertTrue(updatecheck.open_release_url(safe, opener=opened.append))
        self.assertEqual(opened, [safe])

    def test_fetch_github_json_rejects_disallowed_api_url(self):
        with self.assertRaises(ValueError):
            updatecheck.fetch_github_json('https://evil.example/releases')

    def test_offline_and_http_errors_return_unknown_never_raise(self):
        errors = [
            urllib.error.URLError('offline'),
            urllib.error.HTTPError(updatecheck.API_LATEST, 403, 'rate limited', {}, None),
            urllib.error.HTTPError(updatecheck.API_LATEST, 500, 'server error', {}, None),
            TimeoutError('timed out'),
            ValueError('bad json'),
            OSError('network unreachable'),
        ]
        for err in errors:
            def failing(url, timeout_s, e=err):
                raise e
            snap = updatecheck.check_once('0.29.0', fetcher=failing, now=lambda: 1700000400)
            self.assertEqual(snap['status'], 'unknown', repr(err))
            self.assertEqual(snap['current'], '0.29.0')
            self.assertEqual(snap['latest'], '')
            self.assertEqual(snap['url'], '')
            self.assertEqual(snap['checked_at'], 1700000400)


class BackgroundCachingAndFlowTests(unittest.TestCase):
    def test_env_switch_disables_network_checks(self):
        calls = []
        checker = updatecheck.UpdateChecker(
            '0.29.0',
            fetcher=lambda u, t: calls.append(u) or {},
            environ={'X4MP_UPDATE_CHECK': '0'},
        )
        self.assertFalse(checker.start())
        self.assertEqual(calls, [])
        self.assertEqual(checker.snapshot()['status'], 'unknown')
        self.assertEqual(checker.snapshot()['current'], '0.29.0')

    def test_background_thread_caches_and_manual_refresh_bypasses_cache(self):
        calls = []
        updates = []
        clock = [1000.0]
        gate = threading.Event()

        def fetcher(url, timeout_s):
            calls.append(url)
            gate.wait(2.0)
            return {
                'tag_name': f'v0.29.{len(calls)}',
                'prerelease': False,
                'draft': False,
                'html_url': f'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.{len(calls)}',
            }

        checker = updatecheck.UpdateChecker(
            '0.29.0',
            on_update=updates.append,
            fetcher=fetcher,
            cache_ttl_s=900.0,
            environ={'X4MP_UPDATE_CHECK': '1'},
            now=lambda: int(clock[0]),
            monotonic=lambda: clock[0],
        )
        # Non-blocking start enters 'checking' immediately
        self.assertTrue(checker.start(force=False))
        self.assertEqual(checker.snapshot()['status'], 'checking')
        # Duplicate start while in-flight is ignored
        self.assertFalse(checker.start(force=True))
        gate.set()
        self.assertTrue(checker.wait(3.0))
        self.assertEqual(len(calls), 1)
        self.assertEqual(checker.snapshot()['status'], 'update_available')
        self.assertEqual(checker.snapshot()['latest'], '0.29.1')

        # Within 15-minute TTL: start(force=False) uses cache (no second fetch)
        clock[0] += 300.0
        self.assertFalse(checker.start(force=False))
        self.assertEqual(len(calls), 1)

        # Manual refresh (force=True) re-fetches immediately
        self.assertTrue(checker.refresh())
        self.assertTrue(checker.wait(3.0))
        self.assertEqual(len(calls), 2)
        self.assertEqual(checker.snapshot()['latest'], '0.29.2')

        # After TTL expires: automatic start(force=False) re-fetches
        clock[0] += 901.0
        self.assertTrue(checker.start(force=False))
        self.assertTrue(checker.wait(3.0))
        self.assertEqual(len(calls), 3)
        self.assertEqual(checker.snapshot()['latest'], '0.29.3')

    def test_flow_integration_state_serialization_and_requests(self):
        req_open = netplay.parse_request('OPENUPDATE')
        req_check = netplay.parse_request('CHECKUPDATE')
        self.assertIsNotNone(req_open)
        self.assertEqual(req_open.kind, 'OPENUPDATE')
        self.assertIsNotNone(req_check)
        self.assertEqual(req_check.kind, 'CHECKUPDATE')

        opened_urls = []
        fetch_count = [0]

        def fake_fetcher(url, timeout_s):
            fetch_count[0] += 1
            return {
                'tag_name': 'v0.29.1',
                'prerelease': False,
                'draft': False,
                'html_url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.1',
            }

        class FakeBackend:
            def open_url(self, url):
                opened_urls.append(url)

        class FakeKit:
            release_info = {'release': 'abcdef123456-0123456789ab', 'version': '0.29.0'}
            release = 'abcdef123456-0123456789ab'
            root = None

        cfg = netplay.FlowConfig(kit=FakeKit(), release=FakeKit.release)
        cfg.update_fetcher = fake_fetcher
        cfg.mods_list = mock.Mock()   # knownmodsnews.py has its own tests
        with mock.patch.dict(os.environ, {'X4MP_UPDATE_CHECK': '1'}, clear=False):
            flow = netplay.Flow(cfg, FakeBackend(), log=lambda *a: None)
            self.assertIsNotNone(flow.update_checker)
            self.assertTrue(flow.update_checker.wait(3.0))

            stamp, phase, lines, fields = flow.state.view()
            self.assertIn('update_check', fields)
            uc = fields['update_check']
            self.assertEqual(uc['current'], '0.29.0')
            self.assertEqual(uc['channel'], 'stable')
            self.assertEqual(uc['status'], 'update_available')
            self.assertEqual(uc['latest'], '0.29.1')
            self.assertEqual(uc['url'], 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.1')

            # Serializes to valid Lua state table readable by native_gate_lobby.lua
            lua_text = launcher_lobby.state_text(stamp, phase, lines, **fields)
            if LuaRuntime is not None:
                rt = LuaRuntime()
                parsed = rt.eval('(function() ' + lua_text + ' end)()')
                self.assertEqual(parsed.update_check.current, '0.29.0')
                self.assertEqual(parsed.update_check.channel, 'stable')
                self.assertEqual(parsed.update_check.status, 'update_available')
                self.assertEqual(parsed.update_check.latest, '0.29.1')
                self.assertEqual(parsed.update_check.url, uc['url'])

            # OPENUPDATE opens validated URL via backend
            self.assertIsNotNone(flow.request('OPENUPDATE'))
            self.assertEqual(opened_urls, [uc['url']])

            # CHECKUPDATE forces a re-check
            before = fetch_count[0]
            self.assertIsNotNone(flow.request('CHECKUPDATE'))
            self.assertTrue(flow.update_checker.wait(3.0))
            self.assertEqual(fetch_count[0], before + 1)

        # With X4MP_UPDATE_CHECK=0, Flow does not call the fetcher at all
        disabled_calls = []
        cfg2 = netplay.FlowConfig(kit=FakeKit(), release=FakeKit.release)
        cfg2.update_fetcher = lambda u, t: disabled_calls.append(u) or {}
        cfg2.mods_list = mock.Mock()   # knownmodsnews.py has its own tests
        with mock.patch.dict(os.environ, {'X4MP_UPDATE_CHECK': '0'}, clear=False):
            flow2 = netplay.Flow(cfg2, FakeBackend(), log=lambda *a: None)
            self.assertEqual(disabled_calls, [])
            self.assertEqual(flow2.state.view()[3]['update_check']['status'], 'unknown')


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class NativeLobbyVersionHeaderCardTests(view_tests.Views):
    def _state(self, uc=None, **extra):
        row = {'name': 'update_card', 'phase': 'idle', 'lines': ['Ready.'], **extra}
        if uc is not None:
            row['update_check'] = uc
        return view_tests.state_of(row, stamp=1)

    def test_checking_state_header_card(self):
        lua, g = self.start()
        uc = {'current': '0.29.0', 'channel': 'stable', 'status': 'checking', 'latest': '', 'url': '', 'checked_at': 0}
        drawn = self.show(lua, g, self._state(uc))
        self.clean(g)
        head, games, forms = drawn.tables
        self.assertEqual(head.properties.width, 1130)   # full-width spanning Games + Forms
        texts = drawn.texts(1)
        self.assertEqual(texts[0], 'Multiplayer')
        self.assertEqual(texts[1], 'X4 Online v0.29.0')
        self.assertIn('Checking for updates...', texts)

    def test_up_to_date_state_header_card_green_badge(self):
        lua, g = self.start()
        uc = {'current': '0.29.0', 'channel': 'stable', 'status': 'up_to_date', 'latest': '0.29.0',
              'url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.0', 'checked_at': 1700000000}
        drawn = self.show(lua, g, self._state(uc))
        self.clean(g)
        texts = drawn.texts(1)
        self.assertIn('X4 Online v0.29.0', texts)
        self.assertIn('Up to date', texts)
        badge = next(c for c in drawn.cells(1) if c.type == 'text' and c.text == 'Up to date')
        self.assertEqual(g.props_of(badge.properties).color.name, 'text_positive')

    def test_update_available_header_card_and_download_button(self):
        lua, g = self.start()
        url = 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.1'
        uc = {'current': '0.29.0', 'channel': 'stable', 'status': 'update_available', 'latest': '0.29.1',
              'url': url, 'checked_at': 1700000000}
        drawn = self.show(lua, g, self._state(uc))
        self.clean(g)
        texts = drawn.texts(1)
        self.assertIn('X4 Online v0.29.0', texts)
        self.assertIn('New version available: v0.29.1', texts)
        notice = next(c for c in drawn.cells(1) if c.type == 'text' and c.text == 'New version available: v0.29.1')
        self.assertEqual(g.props_of(notice.properties).color.name, 'text_warning')
        self.assertIn('Download v0.29.1', drawn.buttons(1))
        drawn.press('Download v0.29.1', 1)
        self.assertEqual(self.requests(g)[-1], 'OPENUPDATE')

    def test_experimental_channel_formatting(self):
        lua, g = self.start()
        url = 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.1'
        uc = {'current': '0.29.0.1-experimental', 'channel': 'experimental', 'status': 'update_available',
              'latest': '0.29.1', 'url': url, 'checked_at': 1700000000}
        drawn = self.show(lua, g, self._state(uc))
        self.clean(g)
        texts = drawn.texts(1)
        self.assertIn('X4 Online v0.29.0.1 (Experimental)', texts)
        self.assertIn('New version available: v0.29.1', texts)
        drawn.press('Download v0.29.1', 1)
        self.assertEqual(self.requests(g)[-1], 'OPENUPDATE')

    def test_unknown_state_offers_check_for_updates_button(self):
        lua, g = self.start()
        uc = {'current': '0.29.0', 'channel': 'stable', 'status': 'unknown', 'latest': '', 'url': '', 'checked_at': 1700000000}
        drawn = self.show(lua, g, self._state(uc))
        self.clean(g)
        self.assertIn('X4 Online v0.29.0', drawn.texts(1))
        self.assertIn('Check for updates', drawn.buttons(1))
        drawn.press('Check for updates', 1)
        self.assertEqual(self.requests(g)[-1], 'CHECKUPDATE')

    def test_native_gate_lobby_top_level_locals_within_luajit_limit(self):
        rt = LuaRuntime()
        comp = rt.eval('function(s) local f, e = loadstring(s) return f ~= nil, e end')
        src = (ROOT / 'tools/dev/native_gate_lobby.lua').read_text(encoding='utf-8')
        ok, err = comp(src)
        self.assertTrue(ok, err)
        # Measure exact top-level local count by probing LuaJIT's 200-local limit
        top_locals = None
        for extra in range(1, 205):
            pad = '\n' + '\n'.join(f'local __probe_{i} = {i}' for i in range(extra))
            ok2, _ = comp(src + pad)
            if not ok2:
                top_locals = 201 - extra
                break
        self.assertIsNotNone(top_locals)
        self.assertLessEqual(top_locals, 200)


for _name in [n for n in dir(view_tests.Views) if n.startswith('test_')]:
    setattr(NativeLobbyVersionHeaderCardTests, _name, None)


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class FallbackRowsUpdateTests(page_tests.Page):
    def test_fallback_rows_show_update_and_check_buttons(self):
        lua, g = self.start()
        uc = {'current': '0.29.0', 'channel': 'stable', 'status': 'update_available', 'latest': '0.29.1',
              'url': 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/tag/v0.29.1', 'checked_at': 1700000000}
        self.state(lua, '(function() ' + launcher_lobby.state_text(1, 'idle', ['Ready.'], update_check=uc) + ' end)()')
        self.open(g)
        row = self.row(g, 'x4lan_lobby_update')
        self.assertIn('X4 Online v0.29.0', row.name)
        self.assertIn('New version available: v0.29.1', row.name)
        self.assertEqual(row.value, 'Download v0.29.1')
        row.callback()
        self.assertEqual(self.requests(g)[-1], 'OPENUPDATE')

        uc_off = {'current': '0.29.0', 'channel': 'stable', 'status': 'unknown', 'latest': '', 'url': '', 'checked_at': 0}
        self.state(lua, '(function() ' + launcher_lobby.state_text(2, 'idle', ['Ready.'], update_check=uc_off) + ' end)()')
        self.open(g)
        row2 = self.row(g, 'x4lan_lobby_checkupdate')
        self.assertEqual(row2.value, 'Check for updates')
        row2.callback()
        self.assertEqual(self.requests(g)[-1], 'CHECKUPDATE')


for _name in [n for n in dir(page_tests.Page) if n.startswith('test_')]:
    setattr(FallbackRowsUpdateTests, _name, None)


if __name__ == '__main__':
    unittest.main()
