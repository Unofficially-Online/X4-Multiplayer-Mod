"""The list of mods with a known problem, new from the release page (src/lockstep/launcher/knownmodsnews.py): when it is asked for,
what goes out, which answers are refused, which list counts. Synthetic: GitHub's side is a stand-in under urllib's own opener, so
the redirects and refusals are the real ones; no network."""
import datetime
import email.message
import io
import json
import os
from pathlib import Path
import ssl
import sys
import tempfile
import unittest
from unittest import mock
import urllib.error
import urllib.request
import urllib.response

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))
import mods_list  # noqa: E402
from lockstep.launcher import knownmods, knownmodsnews as news, netplay  # noqa: E402

DAY = 86400.0
NOW = datetime.datetime(2026, 12, 31, 12, tzinfo=datetime.timezone.utc).timestamp()
ENTRY = {'id': 'sitemod', 'name': 'Site Mod', 'class': 'breaks', 'text': 'its button puts the game out of sync'}
FILES = 'https://release-assets.githubusercontent.com/github-production-release-asset/1/2?sig=abc'


def raw(number, *entries):
    return json.dumps({'number': number, 'mods': list(entries or (ENTRY,))}).encode('ascii')


def number_of(days):
    """The number of the last list `days` after this PC's day (the reader measures against the real clock)."""
    day = datetime.date.today() + datetime.timedelta(days=days)
    return int(day.strftime('%Y%m%d')) * 100 + 99


class GitHub(urllib.request.BaseHandler):
    """https as the opener's own handler would open it: answers {address: (code, headers, body)}, and who was asked for what."""

    def __init__(self, answers):
        self.answers, self.asked = answers, []

    def https_open(self, req):
        self.asked.append((req.get_method(), req.full_url, dict(req.header_items()), req.data))
        code, headers, body = self.answers[req.full_url]
        head = email.message.Message()
        for key, value in headers.items():
            head[key] = value
        answer = urllib.response.addinfourl(io.BytesIO(body) if isinstance(body, bytes) else body, head, req.full_url, code)
        answer.msg = 'said so'
        return answer


class Drip(io.RawIOBase):
    """A sender that never ends."""

    def __init__(self, part):
        self.part, self.reads = part, 0

    def read1(self, _most=-1):
        self.reads += 1
        return self.part

    read = read1


class TheWay(unittest.TestCase):
    def fetch(self, answers, **more):
        self.site = GitHub(answers)
        with mock.patch.dict(os.environ, {'https_proxy': '', 'http_proxy': '', 'no_proxy': '*'}):
            return news.fetch(self.site, **more)

    def test_the_file_comes_by_way_of_githubs_own_place(self):
        self.assertEqual(self.fetch({news.URL: (302, {'Location': FILES}, b''), FILES: (200, {}, b'the list')}), b'the list')
        self.assertEqual(news.URL, 'https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/releases/download/'
                                   'mods-list/known_mods.json')

    def test_nothing_of_the_player_goes_out(self):
        self.fetch({news.URL: (302, {'Location': FILES}, b''), FILES: (200, {}, b'x')})
        for method, _url, headers, data in self.site.asked:
            self.assertEqual((method, data), ('GET', None))
            self.assertEqual({key.lower(): value for key, value in headers.items() if key.lower() != 'host'},
                             {'user-agent': 'X4-Online-Launcher', 'accept': 'application/octet-stream'})
        self.assertNotIn('?', news.URL)

    def test_no_other_place_and_nothing_unencrypted(self):
        for url in ('http://github.com/x', 'http://release-assets.githubusercontent.com/x', 'https://example.com/x',
                    'https://github.com.example.com/x', 'https://github.com:444/x', 'https://me@github.com/x',
                    'https://raw.githubusercontent.com/x', 'https://10.1.example/x', 'ftp://github.com/x', 'file:///c:/x',
                    '//example.com/x'):
            self.assertFalse(news.allowed(url), url)
            with self.assertRaises((urllib.error.URLError, ValueError), msg=url):
                self.fetch({news.URL: (302, {'Location': url}, b''), url: (200, {}, b'the list')})
            self.assertEqual([asked[1] for asked in self.site.asked], [news.URL], url)   # that place was never asked
        self.assertFalse(news.allowed(None) or news.allowed('https:///x') or news.allowed(''))

    def test_no_wandering_from_place_to_place(self):
        places = [news.URL] + [f'https://github.com/{number}' for number in range(6)]
        answers = {here: (302, {'Location': there}, b'') for here, there in zip(places, places[1:])}
        with self.assertRaises(urllib.error.HTTPError):
            self.fetch({**answers, places[-1]: (200, {}, b'x')})
        self.assertLessEqual(len(self.site.asked), news.HOPS + 1)
        with self.assertRaises(urllib.error.HTTPError):
            self.fetch({news.URL: (302, {'Location': news.URL}, b'')})

    def test_an_answer_too_long_is_not_read_to_its_end(self):
        body = Drip(b'x' * 8192)
        with self.assertRaises(ValueError):
            self.fetch({news.URL: (200, {}, body)})
        self.assertLessEqual(body.reads, knownmods.BYTES_MAX // 8192 + 1)

    def test_a_sender_that_drips_is_cut_off(self):
        ticks = iter(range(100))
        body = Drip(b'x')
        with self.assertRaises(TimeoutError):
            self.fetch({news.URL: (200, {}, body)}, clock=lambda: next(ticks))
        self.assertLessEqual(body.reads, news.TIME_S + 1)

    def test_no_such_entry_is_an_error_not_a_list(self):
        with self.assertRaises(urllib.error.HTTPError):
            self.fetch({news.URL: (404, {}, raw(number_of(0)))})

    def test_the_certificate_is_checked_and_only_https_can_be_opened(self):
        made = news.opener()
        https = next(h for h in made.handlers if isinstance(h, urllib.request.HTTPSHandler))
        self.assertEqual((https._context.verify_mode, https._context.check_hostname), (ssl.CERT_REQUIRED, True))
        for kind in (urllib.request.HTTPHandler, urllib.request.FTPHandler, urllib.request.FileHandler, urllib.request.DataHandler):
            self.assertFalse([h for h in made.handlers if type(h) is kind], kind)
        for url in ('http://github.com/', 'file:///c:/windows/win.ini', 'data:,x'):
            with self.assertRaises(urllib.error.URLError):
                made.open(url, timeout=1)


class TheList(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / 'x4ls' / news.KEPT_NAME
        self.said, self.asked, self.told, self.clock = [], [], [], [NOW]
        self.answer = raw(number_of(0))

    def fetcher(self):
        self.asked.append(self.clock[0])
        if isinstance(self.answer, Exception):
            raise self.answer
        return self.answer

    def launcher(self, on=True, start=True):
        """A launcher that starts: (its News, did it ask)."""
        made = news.News(self.said.append, lambda: self.told.append(1), self.path, self.fetcher,
                         {'X4MP_UPDATE_CHECK': '1' if on else '0'}, lambda: self.clock[0])
        asks = made.start() if start else None
        if asks:
            made.thread.join(5)
        return made, asks

    def test_a_newer_list_counts_from_then_on_and_at_the_next_start(self):
        made, asks = self.launcher()
        self.assertTrue(asks)
        self.assertEqual((made.newest()['number'], made.newest()['mods'], self.told), (number_of(0), [ENTRY], [1]))
        self.assertIn('came new from the release page (1 mod(s))', self.said[-1])
        again, asks = self.launcher()
        self.assertFalse(asks)
        self.assertEqual(again.newest()['number'], number_of(0))

    def test_at_most_once_a_day_whatever_came_of_it(self):
        for answer in (raw(number_of(0)), OSError('no network'), b'not a list'):
            self.answer, self.asked = answer, []
            self.clock[0] += 3 * DAY
            for hours in (0, 1, 12, 23.9):
                start = self.clock[0]
                self.clock[0] = start + hours * 3600
                self.launcher()
                self.clock[0] = start
            self.assertEqual(len(self.asked), 1, answer)
            self.clock[0] += DAY
            self.launcher()
            self.assertEqual(len(self.asked), 2, answer)

    def test_a_clock_put_back_does_not_hold_it_up(self):
        self.launcher()
        self.clock[0] -= 400 * DAY
        self.assertTrue(self.launcher()[1])

    def test_off_with_the_question_for_a_new_version(self):
        self.assertFalse(self.launcher(on=False)[1])
        self.assertEqual((self.asked, self.said, self.path.exists()), ([], [], False))

    def test_a_folder_that_cannot_be_written_asks_nothing(self):
        self.path.parent.parent.joinpath('x4ls').write_text('a file where the folder should be')
        self.assertFalse(self.launcher()[1])
        self.assertEqual(self.asked, [])

    def test_an_older_or_the_same_list_changes_nothing(self):
        ours = knownmods.packaged()
        for number in (ours['number'], ours['number'] - 1):
            self.answer = raw(number)
            self.clock[0] += 2 * DAY
            made, _asks = self.launcher()
            self.assertEqual((made.newest(), self.told), (ours, []))
            self.assertIn('is the newest', self.said[-1])
        self.answer = raw(number_of(0))
        self.clock[0] += 2 * DAY
        self.launcher()
        self.answer = raw(number_of(-1), dict(ENTRY, name='Older'))     # behind a newer one that is kept here
        self.clock[0] += 2 * DAY
        self.assertEqual(self.launcher()[0].newest()['number'], number_of(0))

    def test_a_list_from_the_days_to_come_cannot_shut_out_the_right_ones(self):
        for number in (2099123101, number_of(5)):
            self.answer = raw(number)
            self.clock[0] += 2 * DAY
            made, _asks = self.launcher()
            self.assertEqual(made.newest(), knownmods.packaged())
            self.assertIn('cannot be used', self.said[-1])

    def test_a_malformed_list_leaves_the_one_that_is_here(self):
        self.launcher()
        for answer in (b'', b'\x1f\x8b\x08 packed', b'<html>', b'[' * 60000, raw(number_of(1)).replace(b'Site', '\u00e9'.encode()),
                       OSError('gone'), urllib.error.HTTPError('x', 404, 'none', {}, None), TimeoutError()):
            self.answer = answer
            self.clock[0] += 2 * DAY
            made, asks = self.launcher()
            self.assertTrue(asks)
            self.assertEqual(made.newest()['number'], number_of(0), answer)
        self.assertEqual(self.told, [1])
        self.assertIn('no list from the release page (HTTPError 404)', ' '.join(self.said))

    def test_one_malformed_entry_is_left_out(self):
        self.answer = raw(number_of(0), dict(ENTRY, text='see https://example.com'), dict(ENTRY, id='other'))
        self.assertEqual([e['id'] for e in self.launcher()[0].newest()['mods']], ['other'])

    def test_the_kept_file_is_not_trusted_either(self):
        self.path.parent.mkdir(parents=True)
        for text in ('', 'x', '[]', '{}', '{"asked": "x"}', '{"asked": NaN, "list": 7}', '{"asked": 1e999, "list": null}',
                     json.dumps({'asked': 5, 'list': raw(2099123101).decode()}), json.dumps({'asked': 5, 'list': '\u00e9'}),
                     '{"asked": 1, "list": "' + 'x' * 300000 + '"}', '[' * 100000):
            self.path.write_text(text, encoding='utf-8')
            made = self.launcher(start=False)[0]
            self.assertEqual(made.newest(), knownmods.packaged(), text[:60])
            self.assertTrue(made.due(), text[:60])


class TheFlow(unittest.TestCase):
    def test_a_new_list_reaches_the_form_and_the_lobby(self):
        flow = netplay.Flow.__new__(netplay.Flow)
        shown = []
        flow.show_host_mods = lambda: shown.append(1)
        flow.known_mods = knownmods.Known(lambda *_a: None)
        before = flow.known_mods
        before.seen = ('a game', ['an old line'])
        flow.new_known_mods()
        self.assertEqual((flow.known_mods.seen, flow.known_mods.load, shown), (None, before.load, [1]))
        self.assertEqual(before.seen, ('a game', ['an old line']))     # a lobby that reads it just now reads on

    def test_the_launcher_asks_with_the_question_for_a_new_version_and_never_without_a_version(self):
        for release_info, starts in (({'version': '0.29.7'}, 1), ({}, 0)):
            kit = type('Kit', (), {'release_info': release_info, 'release': '', 'root': None})
            config = netplay.FlowConfig(kit=kit, release='')
            config.update_fetcher = lambda url, timeout: {}
            config.mods_list = mock.Mock()
            config.mods_list.newest.return_value = {'number': 1, 'mods': [], 'left_out': 0}
            with mock.patch('lockstep.launcher.netkit.kit_version', return_value=release_info.get('version', '')):
                netplay.Flow(config, object(), log=lambda *_a: None)
            self.assertEqual(config.mods_list.start.call_count, starts)


class TheCheck(unittest.TestCase):
    """tools/mods_list.py, for whoever writes a list."""

    def test_it_says_every_fault(self):
        self.assertEqual(mods_list.faults(knownmods.FILE.read_bytes()), [])
        self.assertEqual(mods_list.faults(raw(number_of(0)), above=number_of(-1)), [])
        self.assertIn('is not above', mods_list.faults(raw(number_of(0)), above=number_of(0))[0])
        self.assertEqual(len(mods_list.faults(raw(number_of(0), dict(ENTRY, text='www'), ENTRY, 'x'))), 2)
        self.assertIn('twice', mods_list.faults(raw(number_of(0), ENTRY, ENTRY))[0])
        self.assertIn('not a list', mods_list.faults(b'x')[0])


if __name__ == '__main__':
    unittest.main()
