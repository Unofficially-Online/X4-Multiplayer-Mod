"""What leaves a PC in hex: the players' inputs of a step (the X4 log's INPUTS rows, the relay's native-barrier.json) and
the Resync's word. The scrubber's patterns read words; a name, a chat line, a join code and an address spelled as hex
digits passed them all until 27 Dec 2026, and so did a chat line in a warning of X4's own and a name spelled otherwise
(JSON's \\u00f6, a file name's dash). These tests read every file a report, a desync report, the whole log and the
host's copy hold the way somebody who looks for them would: every run of hex digits decoded.

Run: python -m unittest tests.test_report_hex (from the repository root)."""
import dataclasses
import gzip
import json
import lzma
import re
import sys
import tempfile
import time
import unittest
import zipfile
from pathlib import Path
from unittest import mock
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / 'src'), str(ROOT / 'tools/dev')]

import native_gate_chat as chat  # noqa: E402
import native_gate_inputs as inputs  # noqa: E402
from lockstep.launcher import hostreports, rejoin, report  # noqa: E402

NAME, LINE, SHIP = 'Bravo2Wing', 'meet me at the gate', 'Bravos Pride'
CODE, ADDRESS = 'K7QM-2XWP', '192.168.77.31'
PILOT = '01' + '00' * 27
UI = '01' + SHIP.encode().hex()


def part(kind, name, text='', number=1):
    """A chat section as the game sends it: version, message, part 1 of 1, and the message's bytes."""
    return f'01{number:02x}0101' + chat.encode_message(kind, name, text)


TOLD = inputs.encode({'chat': part('name', NAME)})                                  # who enters tells the others the name
SAID = inputs.encode({'pilot': PILOT, 'chat': part('say', NAME, LINE)})
TYPED = inputs.encode({'chat': part('say', NAME, LINE), 'ui': UI})                 # a ship's name typed in the same step
WHERE = rejoin.where_word(CODE, 47201, (ADDRESS,))
ACCOUNT = 123456789                # a Steam account's number, nobody's: made up; the 17 digits are this plus a constant
ACCOUNTS = (str(ACCOUNT), str(76561197960265728 + ACCOUNT), f'{ACCOUNT:08x}', f'{ACCOUNT:08X}', bytes.fromhex(f'{ACCOUNT:08x}')[::-1].hex())
TYPED_CODE = f'the page asks JOINCODE|{CODE.lower()}\nnetplay: request JOINCODE text=\'{CODE.replace("-", "").lower()}\'\nJOINCODE|bravos-pc.example.org\njoined bravos-pc.example.org {CODE.lower()}\n'
STEAM = (f'steam: Play starts X4 Online for Steam user {ACCOUNT}\nno such file: /home/x/.config/EgoSoft/X4/{ACCOUNT}/config.xml\n'
         f'account {" ".join(ACCOUNTS)} kept in x_{ACCOUNT}.log\n')
CODES = (CODE.lower(), CODE.replace('-', ''), CODE.replace('-', '').lower())                # as a guest types it
HOST = 'bravos-pc.example.org'
SECRETS = (NAME, LINE, CODE, SHIP, *ACCOUNTS, *CODES, HOST)


def row(tick, *blobs):
    return f'[=ERROR=] 12.50 [X4LAN] NATIVE_GATE INPUTS tick={tick} proposed={tick - 5} blobs={",".join(blobs)}\n'


def found_in(data):
    """The secrets that stand in `data` (bytes): as they are, or in any run of hex digits, from either digit on."""
    data = data.encode() if isinstance(data, str) else data
    out = {word for word in SECRETS if word.encode() in data}
    if ADDRESS.encode() in data:
        out.add(ADDRESS)
    for run in re.findall(rb'[0-9a-fA-F]{8,}', data):
        for start in (0, 1):
            digits = run[start:len(run) - (len(run) - start) % 2]
            raw = bytes.fromhex(digits.decode())
            out |= {word for word in SECRETS if word.encode() in raw or len(word) > 9 and word.encode()[-8:] in raw}
            if bytes(int(n) for n in ADDRESS.split('.')) in raw:
                out.add(ADDRESS)
    return out


def everything_in(path):
    """{name: bytes} of a report's zip (or one file), the xz files unpacked."""
    path = Path(path)
    if not zipfile.is_zipfile(path):
        data = path.read_bytes()
        return {path.name: lzma.decompress(data) if data[:6] == b'\xfd7zXZ\0' else data}
    with zipfile.ZipFile(path) as z:
        return {name: lzma.decompress(z.read(name)) if name.endswith('.xz') else z.read(name) for name in z.namelist()}


class Rows(unittest.TestCase):
    def off(self, **kw):
        return report.Scrubber(players={NAME: 2}, **kw)

    def test_the_test_itself_finds_them(self):
        self.assertEqual(found_in(row(8, TOLD, '')), {NAME})
        self.assertEqual(found_in(row(90, '', SAID)), {NAME, LINE})
        self.assertEqual(found_in(row(91, '', TYPED)), {NAME, LINE, SHIP})
        self.assertEqual(found_in(f'word={WHERE}'), {CODE, ADDRESS})

    def test_without_names_nothing_of_the_inputs_goes(self):
        s = self.off()
        text = s.apply(row(8, TOLD, '') + row(90, PILOT, SAID) + row(91, TYPED, '') + 'NATIVE_GATE WORLD_HASH tick=91 hash=0a1b2c3d\n')
        self.assertEqual(found_in(text), set())
        self.assertEqual(re.findall(r'INPUTS tick=(\d+) proposed=(\d+) blobs=(\S*)', text),
                         [('8', '3', '-'), ('90', '85', '-'), ('91', '86', '-')])
        self.assertIn('WORLD_HASH tick=91 hash=0a1b2c3d', text)
        self.assertEqual(s.counts['input'], 3)
        self.assertEqual(s.apply(text), text)                                    # cleaned twice: the same

    def test_with_names_the_chat_goes_out_and_the_rest_stays_readable(self):
        for scrubber in (self.off(keep_usernames=True), self.off(names=True)):   # 'Include username in reports'; the old form
            text = scrubber.apply(row(8, TOLD, '') + row(90, PILOT, SAID) + row(91, TYPED, PILOT))
            values = [v.split(',') for v in re.findall(r'blobs=(\S*)', text)]
            self.assertEqual(values[0], ['', ''])
            self.assertEqual(values[1], [PILOT, PILOT])
            self.assertEqual(inputs.decode(values[2][0]), {'ui': UI})
            self.assertFalse(found_in(text) & {NAME, LINE})

    def test_every_kind_of_section_keeps_its_bytes(self):
        """Against the reference decoder: what is left is what the game would have sent without the chat."""
        rest = {'pilot': PILOT, 'navmesh': '01020304', 'octree': '05' * 20, 'orders': '50010203', 'stock': '05aabb', 'ui': UI,
                'ffi': '010203', 'hybrid': '01ff', 'save': '01' + '00' * 8}
        said = part('say', 'Al', 'hi')
        for names in ((), ('pilot',), ('orders',), ('ui',), ('pilot', 'orders'), tuple(rest)):
            with self.subTest(names=names):
                sections = {name: rest[name] for name in names}
                left = report.blob_without_chat(inputs.encode({**sections, 'chat': said}))
                self.assertEqual(left, inputs.encode(sections))
                self.assertEqual(inputs.decode(left), sections)
        self.assertEqual({kind for kind in inputs.KIND.values()}, set(report.BLOB_KINDS))   # a new kind is told here too

    def test_what_is_no_whole_blob_does_not_go(self):
        whole = SAID
        for broken in (whole[:-2], whole[:-1], whole[:30], whole + '00', '4d01', '4d', '4d02' + whole[4:], '4d01' + '42' + '0101',
                       '02' + whole[2:], PILOT[:-2], 'zz' + whole[2:], '4d01' + '5503010203' + '0100', NAME.encode().hex()):
            with self.subTest(broken=broken[:12], length=len(broken)):
                text = self.off(keep_usernames=True).apply(row(7, broken, PILOT))
                self.assertEqual(text, row(7, '-', PILOT))

    def test_the_relays_file_of_the_last_steps(self):
        states = {'90': {'1': {'digest': 'ab' * 20, 'blob': PILOT}, '2': {'digest': 'ab' * 20, 'blob': SAID}},
                  '91': {'1': {'digest': 'cd' * 20, 'blob': TYPED}, '2': {'digest': 'cd' * 20, 'blob': ''}}}
        for spelled in (json.dumps({'states': states}, indent=2), json.dumps({'states': states}, separators=(',', ':'))):
            self.assertEqual(found_in(spelled), {NAME, LINE, SHIP})
            off = json.loads(self.off().apply(spelled))['states']
            self.assertEqual([off[t][s]['blob'] for t in ('90', '91') for s in ('1', '2')], ['-', '-', '-', ''])
            self.assertEqual(off['91']['2']['digest'], 'cd' * 20)
            on = json.loads(self.off(keep_usernames=True).apply(spelled))['states']
            self.assertEqual([on['90'][s]['blob'] for s in ('1', '2')], [PILOT, PILOT])
            self.assertEqual(found_in(json.dumps(on)), {SHIP})

    def test_a_code_as_it_was_typed(self):
        """v3-cuts, 27 Dec: in 6 of 14 real reports the game's own code stood in small letters, as the guest had typed it."""
        rows = ('[X4LAN] LOBBY REQUEST JOINCODE|%s', '12:00 netplay: the page asks JOINCODE|%s|start=x4ep1_gamestart_discover|fresh=1', '12:00 JOINCODE|%s asked for: waiting for X4 to close',
                "12:00 netplay: request JOINCODE text='%s'", 'netplay: request JOINCODE text="%s"')
        for typed in (CODE, *CODES, 'k7qm 2xWP', ' K7QM - 2xwp ', HOST, HOST + ':47000', "bravo's game", 'k7qm-2xw', 'x|y'):
            for row in rows:
                for end in ('', '\n', '\r\n'):
                    for keep in (False, True):
                        with self.subTest(typed=typed, row=row, end=end, keep=keep):
                            self.assertEqual(report.Scrubber(keep_usernames=keep).apply(row % typed + end), row % '<code>' + end)
        for row in rows[:4]:                                                      # in a JSON file, two in one row
            whole = json.dumps({'first': row % CODES[2], 'n': 1, 'then': row % HOST})
            self.assertEqual(json.loads(report.Scrubber().apply(whole)), {'first': row % '<code>', 'n': 1, 'then': row % '<code>'})
        invite = f'JOINCODE|X4MP-10.9.8.7-47000-{"a" * 32}\n'
        for cut in (0, 1, 17, 32, 33, 38):                                          # a row cut short keeps nothing of it either
            self.assertEqual(report.Scrubber().apply(invite[:len(invite) - 1 - cut]), 'JOINCODE|<invite>', cut)
        same = 'JOINCODE|10.9.8.7:47000,fd00::1\nJOINCODE|\nJOINCODE text=\'\'\n'
        self.assertNotIn('10.9.8.7', report.Scrubber().apply(same))
        self.assertEqual(report.Scrubber().apply('JOINCODE|10.9.8.7:47000,10.9.8.6\nJOINCODE|\nJOINCODE|-\n'), 'JOINCODE|lan-1:47000,lan-2\nJOINCODE|\nJOINCODE|-\n')

    def test_a_code_the_text_told_goes_everywhere(self):
        rest = f'x {CODES[0]} {CODES[1]}, "{CODES[2]}" a_{CODE}_b K7qm_2xwp k7qm 2xwp\n'
        for told in (f'JOINCODE|{CODES[2]}', f"JOINCODE text='{CODES[0]}'", f'the code is {CODE}', f'RESYNC_WORD word={WHERE}', f'RESYNC_END_SEEN slot=2 where={WHERE[2:]} at=9'):
            for keep in (False, True):
                for text in (f'{told}\n{rest}', f'{rest}{told}\n'):
                    with self.subTest(told=told, keep=keep):
                        out = report.Scrubber(keep_usernames=keep).apply(text)
                        self.assertEqual([word for word in (CODE, *CODES, 'K7qm_2xwp', 'k7qm 2xwp') if word in out], [])
        self.assertEqual(report.Scrubber().apply(f'JOINCODE|{HOST}:47000\njoined {HOST} as player 2, {HOST.upper()}\n'),
                         'JOINCODE|<code>\njoined <code> as player 2, <code>\n')
        for why in (f'{NAME} Lind is neither a join code, an invite code nor an address.', 'k7qi-2x0p is not a join code (codes use 2-9 and A-Z without I and O).'):
            for before in ('', 'netplay: error: ', 'why="', '{"text": "'):
                out = report.Scrubber(keep_usernames=True).apply(f'a\n{before}{why}\n')
                self.assertEqual(out, f'a\n{before}<code>{why[why.index(" is n"):]}\n')
        other = 'sk7qm2xwp k7qm2xwps HULL-DATA hull data hulldata\n'                # (two words in capitals teach nothing)
        self.assertEqual(report.Scrubber().apply(f'the code is {CODE}\n{other}'), f'the code is <code>\n{other.replace("HULL-DATA", "<code>")}')

    def test_a_long_log_tells_its_codes_first(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(report, 'LEARN_WHOLE', 64):
            path = Path(folder) / 'x4.log'
            for told in (f'the page asks JOINCODE|{CODES[2]}', f'RESYNC_WORD slot=1 word={WHERE}', f'RESYNC_END_SEEN slot=2 where={WHERE[2:]} at=9'):
                path.write_text('a row\n' * 100 + told + '\n')
                for keep in (False, True):
                    s = report.Scrubber(keep_usernames=keep)
                    report.learn_file(s, path)
                    self.assertEqual(s.apply(f'x {CODES[2]} {CODES[0]}\n'), 'x <code> <code>\n', told)

    def test_a_short_file_tells_a_written_code_first(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'launcher.log'
            path.write_text(f'the game {CODE} is open\n')
            for keep in (False, True):
                s = report.Scrubber(keep_usernames=keep)
                report.learn_file(s, path)
                self.assertEqual(s.apply(f'x {CODES[2]} {CODES[0]}\n'), 'x <code> <code>\n')

    def test_the_resyncs_word_without_its_mark(self):
        """A joiner's X4 tells it so at every Resync (tx-build-resync, 27 Dec: in 174 rows of 186 real reports)."""
        kept = rejoin.kept_word(WHERE)[2:]
        for word, clean in ((WHERE[2:], '-:-:-'), (kept, '-:-:0'), (rejoin.where_word(CODE)[2:], '-:-:-'), (rejoin.where_word('', 0, (ADDRESS,))[2:], '-:-:-'),
                            (WHERE[2:12], '-:-:-'), ('-', '-'), ('-:-:-', '-:-:-'), ('-:-:0', '-:-:0')):
            for row, end in (('NATIVE_GATE RESYNC_END_SEEN slot=2 where=%s', ' at=9990\n'), ('NATIVE_GATE RESYNC_END_SEEN slot=2 where=%s', '')):
                for keep in (False, True):
                    with self.subTest(word=word, end=end, keep=keep):
                        text = report.Scrubber(keep_usernames=keep).apply(row % word + end)
                        self.assertEqual(text, row % clean + end)
                        self.assertEqual(found_in(text), set())
            if word.count(':') == 2:                                             # and in any other row
                self.assertEqual(report.Scrubber().apply(f'the joiner goes where={word}, x'), f'the joiner goes where={clean}, x')
        self.assertIsNotNone(rejoin.END_SEEN.search('RESYNC_END_SEEN slot=2 where=-:-:- at=9'))
        for other in ('where=sector_1 at=9\n', 'x where=12:30:45x\n', 'somewhere=4b37:b861:c0a84d1f\n', 'where=- at=1\n'):
            self.assertEqual(report.Scrubber().apply(other), other.replace('12:30:45', '-:-:-'))

    def test_the_resyncs_word(self):
        rows = (f'NATIVE_GATE RESYNC_WORD slot=2 word={WHERE}\nNATIVE_GATE RESYNC_ENDING tick=9990 word={WHERE} at=12:30:45\n'
                f'NATIVE_GATE RELAY CONTROL resync word={WHERE}\nresync {WHERE}\nresync-slot 3 {rejoin.kept_word(WHERE)}\n'
                f'resync {WHERE[:14]}\nresync 1\nword=1 at 2:30:45\n')
        for scrubber in (self.off(), self.off(keep_usernames=True), self.off(names=True)):
            text = scrubber.apply(rows)
            self.assertEqual(found_in(text), set())
            self.assertEqual(text, 'NATIVE_GATE RESYNC_WORD slot=2 word=2:-:-:-\nNATIVE_GATE RESYNC_ENDING tick=9990 word=2:-:-:- at=12:30:45\n'
                                   'NATIVE_GATE RELAY CONTROL resync word=2:-:-:-\nresync 2:-:-:-\nresync-slot 3 2:-:-:0\n'
                                   'resync 2:-:-:-\nresync 1\nword=1 at 2:30:45\n')
            self.assertEqual(scrubber.counts['code'], 6)
            self.assertEqual(scrubber.apply(text), text)
            self.assertEqual(scrubber.counts['code'], 6)


class ShownTexts(unittest.TestCase):
    """X4 warns of a text it makes invisible, and spells it: the box of the chat among them (soak's game of 27 Dec, two
    launchers, a line typed by the real keys)."""
    WARN = ("[=ERROR=] 74.86 Widget system warning. Changing the alpha to 0 of a fontstring element with a text. Text '%s' will not be "
            'visible. To prevent this warning call SetText(fontstring, "") prior to SetTextColor()\n')
    OTHER = ("[=ERROR=] 9.01 Widget system warning. Changing the text of a fontstring element with an alpha of 0. Text '%s' will not be "
             'visible. To prevent this warning call SetTextColor() prior to SetText()\n')

    def test_no_text_of_a_menu_goes(self):
        esc = chr(27)
        shown = f'{esc}#02a555eb#{NAME}{esc}#02ffffff#: {esc}#02ffffff#{LINE}{esc}X'
        for warning in (self.WARN, self.OTHER):
            for text in (shown, LINE, "it's 'ok'", "say ' will not be visible. twice", LINE + '\n' + LINE, f'{LINE}\n\n{esc}X', ''):
                for scrubber in (report.Scrubber(), report.Scrubber(keep_usernames=True), report.Scrubber(names=True)):
                    with self.subTest(text=text):
                        windows = 'before\r\n' + (warning % text).replace('\n', '\r\n') + '[General] 75.00 after\r\n'
                        self.assertEqual(scrubber.apply(windows), 'before\r\n' + (warning % '-').replace('\n', '\r\n') + '[General] 75.00 after\r\n')
                        out = scrubber.apply('before\n' + warning % text + '[General] 75.00 after\n')
                        self.assertEqual(out, 'before\n' + warning % '-' + '[General] 75.00 after\n')
                        self.assertEqual(scrubber.apply(out), out)

    def test_a_warning_cut_off_takes_no_other_row_along(self):
        cut = (self.WARN % LINE).partition(LINE)[0] + LINE
        out = report.Scrubber().apply(cut + '\n[X4LAN] kept\n' + self.WARN % LINE)
        self.assertEqual(out, cut.replace(LINE, '-') + '\n[X4LAN] kept\n' + self.WARN % '-')
        self.assertEqual(report.Scrubber().apply(cut + '\r\n[X4LAN] kept\r\n'), cut.replace(LINE, '-') + '\r\n[X4LAN] kept\r\n')
        self.assertEqual(report.Scrubber().apply(f'[=ERROR=] 1 Too many icons in text {LINE}\nnext'), '[=ERROR=] 1 Too many icons in text -\nnext')


class Spelled(unittest.TestCase):
    """One name, spelled as the launcher and the gate spell it: not plain letters only (soak's Moorfr\u00f6schlein)."""
    ODD = ('Moorfr\u00f6schlein', 'Zed Q', "D'Arc & Co", '\u041a\u0430\u043f\u0438\u0442\u0430\u043d', '[GER] J\u00fcrgen', 'Mara_1', '\U0001f680 Rocketeer',
           'The pilot of more than twenty-four letters')

    def forms(self, name):
        pct = ''.join(chr(b) if re.fullmatch(rb'[A-Za-z0-9._~-]', bytes([b])) else f'%{b:02X}' for b in name.encode())
        return {
            'plain': f'join row: {name} took slot 2',
            'json': json.dumps({'players': {'2': name}, 'log': f'a\n{name}\n{name} left'}),
            'json in json': json.dumps({'row': json.dumps({'who': name})}),
            'the gate': f'NATIVE_GATE SAVE_SLOT name=s1 tick=5 slot=2 chat={pct} post=-',
            'inside a gate text': f'NATIVE_GATE CHAT_QUIET kind=join text=Player%20{pct}%20is%20here',
            'a file': f'end record sent to the host (20261227-164723-end/slot2-{hostreports.name_key(name, 2)}.zip)',
            'a second file': f'stored: 20261227-164723-end/slot2-{hostreports.name_key(name, 2)}-2.zip (5 KB)',
            'a wrong code page': name.encode('cp1252', 'replace').decode('utf-8', 'replace').replace('?', '\ufffd') if name.isascii() is False else name,
            'python': ascii(name),
        }

    def parts(self, name):
        """What of the name anybody could still read: its runs of three plain letters and more."""
        return [run for run in re.findall(r'[A-Za-z]{3,}', name)] or [name]

    def test_every_spelling_is_the_slot(self):
        for name in self.ODD:
            for what, text in self.forms(name).items():
                with self.subTest(name=name, what=what):
                    out = report.Scrubber(players={name: 2}).apply(text)
                    for part in self.parts(name):
                        self.assertNotIn(part, out)
                    if 'file' in what:
                        self.assertIn('/slot2-player2', out)
                    elif name[0] != '\u041a' or what != 'a wrong code page':          # (nothing of that one is left there)
                        self.assertIn('slot-2', out)
                    self.assertEqual(report.Scrubber(players={name: 2}, keep_usernames=True).apply(text), text)

    def test_a_plain_name_and_other_words_are_as_before(self):
        s = report.Scrubber(players={'Bravo2Wing': 2, 'Zed Q': 3, '\u00e9 1': 4})
        text = 'Bravo2Winger, xBravo2Wing, Bravo2Wing_x, zed, Zed, Q, Zed-Quarter, 1, --1, tick=1 %41Bravo'
        self.assertEqual(s.apply(text), text)
        self.assertEqual(s.apply('Bravo2Wing (Zed Q)'), 'slot-2 (slot-3)')
        self.assertEqual(report.spellings('Bravo2Wing'), {'Bravo2Wing'})
        many = report.Scrubber(players={'Zed Q': None, 'Mara Lind': None})
        self.assertEqual(many.apply('Zed Q, Mara Lind, Zed%20Q, Mara-Lind'), 'name-1, name-2, name-1, name-2')

    def test_the_windows_user_the_pc_and_the_game(self):
        s = report.Scrubber(user_names=['J\u00f6rg M'], pc_names=['J\u00d6RG-PC'], home='C:\\Users\\J\u00f6rg M', games=["Zed Q's evening"])
        for text in (json.dumps({'path': 'C:\\Users\\J\u00f6rg M\\AppData\\x.log', 'pc': 'J\u00d6RG-PC', 'user': 'J\u00f6rg M'}),
                     'owner=J%C3%B6rg%20M host=J%C3%96RG-PC', 'mpsave/Zed_Q_s_evening-autosave_003.xml.gz', json.dumps({'game': "Zed Q's evening"})):
            out = s.apply(text)
            for word in ('rg M', 'RG-PC', 'Zed', 'evening', 'J\\u00'):
                self.assertNotIn(word, out)
class Renames(unittest.TestCase):
    """Beside the hex: the row of a rename at its step spells the typed name in plain letters, X4's own rows call the ship by it."""
    START = '[X4LAN] NATIVE_GATE UI_BUILD_APPLIED tick=77 slot=2 what='
    ENTITY = "* player.entity == component.{0x1035d6L} (name='%s', class=player)"   # X4's own rows name the player's character

    def renamed(self, name):
        return f'{self.START}SetComponentName(904245,{name})\n'

    def test_a_typed_name_stays_here(self):
        for typed in (SHIP, 'A (B), C', ') result=error', 'nil', 'x'):
            for after in ('', ' scope', ' result=error', ' scope result=error'):
                for end in ('\n', '\r\n', ''):
                    text = f'{self.START}SetComponentName(904245,{typed}){after}{end}'
                    self.assertEqual(report.Scrubber().apply(text), f'{self.START}SetComponentName(904245,typed-1){after}{end}')
                    self.assertEqual(report.Scrubber(keep_usernames=True).apply(text), text)   # names on: as before
        for typed in ('Val Selton', "D'Arc (2)", 'Bo'):
            self.assertEqual(report.Scrubber().apply(self.ENTITY % typed + '\n'), self.ENTITY % 'typed-1' + '\n')
            self.assertEqual(report.Scrubber(keep_usernames=True).apply(self.ENTITY % typed), self.ENTITY % typed)
            row = '[X4LAN] REPAIR_EVENT name=event_player_repaired_object player=%s suit=null param=ABC-123'
            self.assertEqual(report.Scrubber().apply(row % typed), row % 'typed-1')
        npc = "* $NPC == component.{0x1L} (name='Brant Dehaan', class=npc)"
        self.assertEqual(report.Scrubber().apply(npc), npc)
        other = f'{self.START}ReserveBuildPlot=1234\n{self.START}SetComponentName skipped=other_slot_ship\n{self.START}SignalObject(1,2)\n'
        self.assertEqual(report.Scrubber().apply(other), other)

    def test_one_stand_in_through_the_whole_text(self):
        s = report.Scrubber()
        text = self.renamed(SHIP) + self.renamed('Miner') + self.renamed('Bo') + self.renamed(SHIP) + self.ENTITY % 'Val Selton' + '\n'
        self.assertEqual([m for m in re.findall(r'typed-\d+', s.apply(text))], ['typed-1', 'typed-2', 'typed-3', 'typed-1', 'typed-4'])
        rows = ("child of: component: {0} (ID: 71)", "child of: component: Mercury - {0} (ID: 71)", "x == component.{{0x1L}} (name='{0}', class=ship_s)",
                'Guidance set to component: 0xdccc9 {0} of size: 9.9', '0xdccc9 {0}')
        for name, token in ((SHIP, 'typed-1'), ('Miner', 'typed-2'), ('Bo', 'typed-3'), ('Val Selton', 'typed-4')):
            for row in rows:
                for end in ('', '\n', '\r\n'):
                    self.assertEqual(s.apply(row.format(name) + end), row.format(token) + end)
        self.assertEqual(s.apply(f'{SHIP} came home, Val Selton too: {quote(SHIP)} "{SHIP}"\n'), 'typed-1 came home, typed-4 too: typed-1 "typed-1"\n')
        log = 'Miner orders: Bo Miner=2 trade=Miner Bravos Prides ship_Val Selton_x 0x1 Minerals\n'    # (a plain word at an object's place alone)
        self.assertEqual(s.apply(log), log)

    def test_a_players_name_keeps_the_players(self):
        s = report.Scrubber()
        s.learn('Quinn of Mars', 2)
        self.assertEqual(s.apply(self.renamed('Quinn of Mars')), self.renamed('slot-2'))
        self.assertEqual(s.apply(self.renamed("Quinn of Mars's ship")), self.renamed('typed-1'))

    def test_cleaned_twice_is_cleaned_once(self):
        once = report.Scrubber().apply(self.renamed('Miner') + self.renamed(SHIP) + self.ENTITY % 'Val Selton')
        self.assertEqual(report.Scrubber().apply(once), once)
        later = self.renamed('typed-2') + self.ENTITY % 'slot-2'
        self.assertEqual(report.Scrubber().apply(later), later)

    def test_names_that_come_one_after_the_other(self):
        s = report.Scrubber()
        for k, name in enumerate(('Miner', 'Miner 2', 'Miner 2 b', 'Bo'), 1):
            self.assertEqual(s.apply(self.renamed(name) + f"0xdccc9 {name} of size, (name='{name}', class=ship_s)\n"),
                             self.renamed(f'typed-{k}') + f"0xdccc9 typed-{k} of size, (name='typed-{k}', class=ship_s)\n")

    def test_the_later_logs_and_pieces_go_on_with_it(self):
        first = report.Scrubber()
        first.apply(self.renamed(SHIP) + self.renamed('Miner'))
        later = report.seeded(report.Scrubber(), json.loads(json.dumps(report.scrubbed_ips(first))))
        self.assertEqual(later.apply(f"(name='Miner', class=ship_m)\n{SHIP}\n" + self.renamed('Third One')),
                         "(name='typed-2', class=ship_m)\ntyped-1\n" + self.renamed('typed-3'))

    def test_a_long_log_tells_them_before_it_is_cleaned(self):
        with tempfile.TemporaryDirectory() as folder:
            log = Path(folder) / 'x.log'
            log.write_bytes(('q' * 70 + '\n').encode() * 130000 + self.renamed(SHIP).encode() + (self.ENTITY % 'Val Selton').encode() + b'\r\n' + b'z\n' * 999)
            s = report.Scrubber()
            report.learn_file(s, log)
            self.assertEqual(s.apply(f'{SHIP} and Val Selton'), 'typed-1 and typed-2')


class FriendsOfEarlierGames(unittest.TestCase):
    """The launcher started again since those games: its lobby knows none of their names. The helper's log goes over many
    games, a kept game folder's small files stand before its X4 log (share-audit, 27 Dec)."""
    OLD, OLDER, STEAM, SHORT = 'Quinn of Mars', 'J\u00f6rgen', 'mars_quinn_77', 'Bo'
    END = '\n'

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.local = Path(self.tmp.name) / '.local'
        self.run_dir = self.local / 'runs' / '20261226-120000-lobby1'
        (self.run_dir / 'client1').mkdir(parents=True)
        self.write('helper.log', f'helper: identity steam={self.STEAM} name={self.OLD}\nhelper: identity steam=- name={self.SHORT}\n'
                   f'2026-12-20 host reports: end record sent to the host (20261220-1-end/slot2-{hostreports.name_key(self.OLDER, 2)}-2.zip)\n'
                   f"netplay: request HOST players=2 name='{self.OLD} and friends'\nrejoin: told the page: {self.OLDER} left\n"
                   "netplay: CONTINUE: autosave of Red evening (2 players)\nnetplay: request HOST players=2 name='Red evening'\n"
                   'Zora Vex never came in\ncargo drill=5\n')
        self.write('helper-lobby.log', f'lobby: the page asks HOST|1|2|{self.OLD} and friends|x\nlobby: the page asks LEAVE\nlobby: {self.OLD} waits\n'
                   f'lobby: the page asks NAME|{self.SHORT}\nhost reports: end record of player 3 stored: 20261220-1-end/slot3-{self.SHORT}.zip (1.0 MB)\n')
        run = 'runs/20261226-120000-lobby1/'
        self.write(run + 'summary.json', json.dumps({'outcome': 'played', 'rejoin_info': {'names': {'1': self.OLD, '2': self.OLDER, '3': self.SHORT, '4': 'Zora Vex'},
                                                     'seated': {'2': self.OLDER.casefold(), '3': 'bo', '4': 'drill'}}}, indent=2))
        self.write(run + 'launcher.log', f'netplay: identity steam={self.STEAM} name={self.OLD} slot=1 role=host\n{self.OLDER} took slot 2\n'
                   'save of tick 300, client 1: Quinn_of_Mars_and_friends-c1-t300.xml.gz, 9.9 MB\nsave c1-t600.xml.gz\n')
        self.rows = (f'NATIVE_GATE CHAT_NAME_TOLD slot=3 name={self.SHORT} ok=true\nNATIVE_GATE CHAT tick=8 slot=1 kind=name name=Quinn%20of%20Mars text=\n'
                     f'NATIVE_GATE CHAT tick=8 slot=2 kind=name name=J%C3%B6rgen text=\nNATIVE_GATE SAVE_SLOT name=s1 tick=5 slot=3 chat={self.SHORT} post=-\n')
        self.write(run + 'client1/engine-output.log', f'the menu greets {self.OLDER}\n' + self.rows)
        self.sources = report.Sources(local=self.local, runs=self.local / 'runs')

    def write(self, name, text):
        (self.local / name).write_bytes(text.replace('\n', self.END).encode())

    def named(self, files):
        forms = {spelled for name in (self.OLD, self.OLDER, self.STEAM, self.OLDER.casefold()) for spelled in report.spellings(name)}
        return {(name, spelled) for name, data in files.items() for spelled in forms | {'Quinn', self.SHORT, '"bo"'}
                if re.search(r'(?<![A-Za-z])' + re.escape(spelled) + r'(?![A-Za-z])', data.decode('utf-8'))}

    def test_a_report_after_a_new_start(self):
        out = Path(self.tmp.name) / 'r.zip'
        with mock.patch.dict(report.KNOWN_PLAYERS, clear=True):
            report.collect(self.sources, out, {'kind': 'manual', 'slot': 1}, report.Scrubber())
        files = everything_in(out)
        self.assertEqual(self.named(files), set())
        self.assertEqual(files['helper.log'].count(b'\r\n'), files['helper.log'].count(b'\n') if self.END == '\r\n' else 0)
        text = {name.rsplit('/', 1)[-1]: data.decode().replace('\r\n', '\n') for name, data in files.items()}
        self.assertIn('helper: identity steam=slot-1 name=slot-1\nhelper: identity steam=- name=-\n', text['helper.log'])
        self.assertIn('20261220-1-end/slot2-player2-2.zip', text['helper.log'])
        self.assertIn('told the page: slot-2 left', text['helper.log'])
        self.assertIn('autosave of <game name> (2 players)', text['helper.log'])    # told by the row behind it
        self.assertIn('slot-4 never came in\ncargo drill=5\n', text['helper.log'])  # (seated: names in small letters, not looked for)
        self.assertIn('the page asks HOST|-\nlobby: the page asks LEAVE\nlobby: slot-1 waits\nlobby: the page asks NAME|-\n', text['helper-lobby.log'])
        run = 'runs/20261226-120000-lobby1/'
        self.assertEqual(json.loads(files[run + 'summary.json'])['rejoin_info'],
                         {'names': {str(k): f'slot-{k}' for k in (1, 2, 3, 4)}, 'seated': {str(k): f'slot-{k}' for k in (2, 3, 4)}})
        self.assertIn('identity steam=slot-1 name=slot-1 slot=1 role=host\nslot-2 took slot 2\n', text['launcher.log'])
        self.assertIn('client 1: <game name>-c1-t300.xml.gz, 9.9 MB\nsave c1-t600.xml.gz\n', text['launcher.log'])
        self.assertIn('the menu greets slot-2\n', text['engine-output.log'])
        self.assertIn('SAVE_SLOT name=s1 tick=5 slot=3 chat=slot-3 post=-', text['engine-output.log'])

    def test_with_names_on_they_stay(self):
        out = Path(self.tmp.name) / 'r.zip'
        report.collect(self.sources, out, {'kind': 'manual', 'slot': 1}, report.Scrubber(keep_usernames=True))
        files = everything_in(out)
        self.assertIn(f'identity steam={self.STEAM} name={self.OLD}{self.END}', files['helper.log'].decode())
        self.assertEqual(json.loads(files['runs/20261226-120000-lobby1/summary.json'])['rejoin_info']['names']['2'], self.OLDER)

    def test_a_desync_report_and_the_whole_log(self):
        with mock.patch.object(report, 'LEARN_WHOLE', 4096):                     # a long log: its few rows with a name are looked for
            filler = ''.join(f'NATIVE_GATE WORLD_HASH tick={n} hash={n:016x}\n' for n in range(4000))
            log = self.run_dir / 'client1' / 'engine-output.log'
            asked = f'[X4LAN] LOBBY REQUEST HOST|0|2|Blue morning|x\n[X4LAN] LOBBY REQUEST NAME|Former Me\n[X4LAN] LOBBY REQUEST START\n'
            log.write_bytes((f'the menu greets {self.OLDER}, Former Me, a Blue morning\n' + filler + self.rows + asked + filler)
                            .replace('\n', self.END).encode())
            sources = dataclasses.replace(self.sources, current=self.run_dir, live=(('client1/engine-output.log', log),))
            report.collect_desync(sources, Path(self.tmp.name) / 'd.zip', {'kind': 'desync'}, report.Scrubber(), 200)
            files = everything_in(Path(self.tmp.name) / 'd.zip')
            self.assertIn('live/client1/engine-output.log', files)
            self.assertEqual(self.named(files), set())
            report.pack_log(log, Path(self.tmp.name) / 'log.xz', report.Scrubber(), block=4096, pause=0)
            files = everything_in(Path(self.tmp.name) / 'log.xz')
            self.assertEqual(self.named(files), set())
            text = files['log.xz'].decode().replace('\r\n', '\n')
            self.assertTrue(text.startswith('the menu greets slot-2, name-1, a <game name>\n'), text[:80])
            self.assertIn('LOBBY REQUEST HOST|-\n[X4LAN] LOBBY REQUEST NAME|-\n[X4LAN] LOBBY REQUEST START\n', text)

    def test_a_name_on_the_edge_of_two_blocks(self):
        log = Path(self.tmp.name) / 'edge.log'
        for shift in range(0, 60, 7):
            with mock.patch.object(report, 'MIB', 256), mock.patch.object(report, 'LEARN_WHOLE', 64):
                log.write_bytes(('x' * 200 + '\n' + 'y' * shift + '\n' + self.rows + 'z' * 700 + '\nNATIVE_GATE CHAT tick=9 slot=4 kind=name '
                                 'name=Zed%20Q text=').replace('\n', self.END).encode())
                s = report.Scrubber()
                report.learn_file(s, log)
                self.assertEqual({s.players.get(name) for name in (self.OLD, self.OLDER, 'Zed Q')}, {'slot-1', 'slot-2', 'slot-4'})

    def test_other_files_and_rows_are_as_before(self):
        text = ('slot1-start.zip x\nsave autosave_01.xml.gz\nrun c1-t300\nX4 game is up\n"names": 5\nNATIVE_GATE SAVE_SLOT name=s1 tick=5 slot=2 chat=- post=-\n'
                "netplay: request HOST players=2 name='X4 game'\n")
        out = report.Scrubber().apply(text)
        self.assertEqual(out, text.replace('slot1-start.zip', 'slot1-player1.zip').replace("name='X4 game'", "name='<game name>'"))


class AGameByAFriendsName(unittest.TestCase):
    """'<name> and friends' is what many call their game: its name is a player's (share-audit's rows, 27 Dec)."""
    GAME = 'Quinnofmars_and_friends'
    ROWS = ('[X4LAN] LOBBY REQUEST CONTINUE|2|0123456789abcdef|{G}', '[X4LAN] LOBBY REQUEST HOST|2|0|{G}|x', '[X4LAN] LOBBY REQUEST NAME|Quinnofmars',
            '[X4LAN] LOBBY REQUEST REPORT|0|manual|Quinnofmars was here', '12:00:01 lobby: first request CONTINUE|2|0123456789abcdef|{G}|slot=1',
            '12:00:01 lobby: first request HOST|2|0|{G}|x', '12:00:01 lobby: the page asks HOST|2|0|{G}|x',
            '12:00:01 netplay: CONTINUE: desync of {G} (2 players, factions, start x4ep1_gamestart_terran1, saved {G}-desync-t900.xml.gz)',
            '12:00:01 netplay: CONTINUE: autosave of {G} (2 players)', '12:00:01 save host-left-t900 (tick 900), client 1: kept as {G}-host-left-t900.xml.gz',
            '12:00:01 lobby: the game continues from C:\\x\\saves\\player\\{G}-desync-t900.xml.gz', 'x/{G}-long-session-t5.xml.gz',
            '12:00:01 save of tick 900 (minute 1), client 1: {G}-c1-t900.xml.gz, 9.9 MB', '  "game_name": "{G}",')

    def test_each_row_alone(self):
        for row in self.ROWS:
            for end in ('', '\n', '\r\n'):
                with self.subTest(row=row[:60], end=end):
                    out = report.Scrubber().apply(row.replace('{G}', self.GAME) + end)
                    self.assertNotIn('uinnof', out)
                    self.assertTrue(out.endswith(end))

    def test_a_name_too_short_to_be_looked_for_goes_by_the_row(self):
        for game in ('Bo', 'Q'):
            for row in self.ROWS:
                if 'NAME|' in row or 'REPORT|' in row:
                    continue
                with self.subTest(game=game, row=row[:60]):
                    out = report.Scrubber().apply(row.replace('{G}', game) + '\n')
                    self.assertNotRegex(out, rf'(?<![A-Za-z]){game}(?![A-Za-z])')

    def test_a_request_wherever_it_stands(self):
        for before, after in (('12:00:01 ', ' asked for: waiting for X4 to close'), ('12:00:01 netplay: ', ' while a game runs (ignored)'),
                              ("12:00:01 netplay: not a request: '", "'"), ('x --request ', ''), ('[X4LAN] LOBBY REQUEST ', '')):
            for request in ('HOST|0|2|{G}|x4_start|company=own', 'HOST|0|2|{G}', 'CONTINUE|1|0123456789abcdef|{G}|slot=1', 'NAME|Quinnofmars', 'REPORT|1|manual|Quinnofmars', 'CARD|Quinnofmars'):
                for end in ('', '\n', '\r\n'):
                    with self.subTest(before=before, request=request, end=end):
                        out = report.Scrubber().apply(before + request.replace('{G}', self.GAME) + after + end)
                        self.assertEqual(out, before + request.split('|')[0] + '|-' + (after if 'X4' in after or 'game' in after else '') + end)
        text = 'lobby: the page asks CARD|\nlobby: the page asks CARDRULES|creative|1000|on\nlobby: the page asks MODS|x\n'
        self.assertEqual(report.Scrubber().apply(text), text)
        s = report.Scrubber()
        s.learn_text(f'12:00:01 HOST|0|2|{self.GAME} asked for: waiting for X4 to close\n')
        self.assertEqual(s.apply(f'{self.GAME} is up'), '<game name> is up')

    def test_a_request_in_a_json_file(self):
        data = {'rows': [f'12:00:01 HOST|0|2|{self.GAME} asked for: waiting for X4 to close', 'the page asks NAME|Quinnofmars\nnext row', 'REPORT|0|x|a "b" \\ c'], 'n': 1}
        for indent in (None, 1):
            out = json.loads(report.Scrubber().apply(json.dumps(data, indent=indent)))
            self.assertEqual(out, {'rows': ['12:00:01 HOST|- asked for: waiting for X4 to close', 'the page asks NAME|-\nnext row', 'REPORT|-'], 'n': 1})

    def test_a_custom_starts_name(self):
        rows = ("netplay: custom start {r} chosen", "netplay: the host plays its own custom start '{n}' as player 1", "netjoin: custom start {r} sent with the ready (sha256 0123)",
                "slot 1: the host's own custom start '{n}' (custom_budgeted, worth 9,999 Cr): X4's own", "refused: the custom start '{n}' of player 2 is a creative start: the host",
                "the custom start '{n}' of player 2: the host allows none", 'custom start {r} is not in x', 'custom start {r}: no own X4 profile found',
                "netplay: the session is made again with the players' own custom starts (player 1: '{n}', player 2: the host's start, player 3: '{n}')",
                "netplay: lobby-first Start: building session once (player 2: '{n}')")
        for name in ('Quinnofmars', "Quinnofmars' trader", "Quinn's o'mars, player 2", 'Quinn "Q" mars', 'Bo'):
            for row in rows:
                for end in ('', '\n', '\r\n'):
                    with self.subTest(name=name, row=row, end=end):
                        out = report.Scrubber().apply('12:00:01 ' + row.replace('{n}', name).replace('{r}', repr(name)) + end)
                        self.assertEqual(out, '12:00:01 ' + re.sub(r"'?\{[nr]\}'?", '<start name>', row) + end)
                        cleaned = json.loads(report.Scrubber().apply(json.dumps({'a': [row.replace('{n}', name).replace('{r}', repr(name)), 'b "c"']}, indent=1)))
                        self.assertEqual(cleaned, {'a': [re.sub(r"'?\{[nr]\}'?", '<start name>', row), 'b "c"']})
        text = "netplay: custom start none: the host's start\nthe players' own custom starts (none)\nplayer 2: the host's start\ncustom start not sent: x\n"
        self.assertEqual(report.Scrubber().apply(text), text)

    def test_a_save_request_nobody_understood(self):
        row = '[X4LAN] NATIVE_GATE ERROR PLAYER_SAVE_FAILED why=request text=2|save|%s at=870'
        for end in ('', '\n', '\r\n'):
            self.assertEqual(report.Scrubber().apply(row % 'Quinn of|Mars' + end), (row % '').replace('2|save|', '-') + end)

    def test_any_row_tells_the_others(self):
        for row in self.ROWS:
            if re.search(r'(?:HOST|CONTINUE)\|| of \{G\}|game_name', row):
                s = report.Scrubber()
                s.learn_text(row.replace('{G}', "Red's evening"))
                self.assertEqual(s.apply("they play Red's evening, Red_s_evening-my_base-t900"), 'they play <game name>, <save name>-t900', row)

    def test_a_request_without_a_name_hides_nothing(self):
        s = report.Scrubber()
        s.learn_text('LOBBY REQUEST CONTINUE|1|0123456789abcdef|slot=1\nlobby: first request CONTINUE|1|0123456789abcdef|players=3|slot=1\nLOBBY REQUEST HOST|1|2||x4_start\n')
        text = 'NATIVE_GATE X slot=1 players=3 x4_start save host-left-t900 desync-t300 c1-t5\nLOBBY REQUEST REPORTNAME|1\nCONTINUE: this PC plays player 1 of 2 (x)\n'
        self.assertEqual(s.apply(text), text)


class ASteamAccount(unittest.TestCase):
    """The privacy page: a Steam ID is taken out first. The account's short number is the same person's (share-audit and main, 27 Dec)."""
    ACCOUNT = ACCOUNT
    LONG = 76561197960265728 + ACCOUNT
    HEX, TURNED = f'{ACCOUNT:08x}', bytes.fromhex(f'{ACCOUNT:08x}')[::-1].hex()

    def test_at_its_places(self):
        for place in ("X4\'s Play starts X4 Online for Steam user %s", 'C:\\Steam\\userdata\\%s\\config', '/data/Egosoft/X4/%s/save',
                      '"C:\\\\Egosoft\\\\X4\\\\%s\\\\x"', 'Egosoft%%5CX4%%5C%s%%5Cx', 'C%%3A%%5CEgosoft%%5CX4%%5C%s', 'z%%2Fuserdata%%2F%s', 'Egosoft%%2FX4%%2F%s', 'userdata%%2F%s%%2Fconfig', 'userdata%%5C%s',
                      'custom start x is not in /home/<user>/.config/EgoSoft/X4/%s/customgamestart.xml', '~/.config/egosoft/x4/%s'):
            for keep in (False, True):
                for end in ('', '\n', '\r\n'):                                # each alone: a known account goes everywhere
                    with self.subTest(place=place, keep=keep, end=end):
                        self.assertEqual(report.Scrubber(keep_usernames=keep).apply(place % self.ACCOUNT + end), place % '<steamid>' + end)
        text = 'for every Steam user: launch options\nEgosoft\\X4\\45851\\x.log userdata_view 123456789\n'       # (a test lane's folder)
        self.assertEqual(report.Scrubber().apply(text), text)

    def test_the_number_of_a_gog_account(self):
        row = '[=ERROR=] 12.50 Failed to get Galaxy user nickname for user ID %s: no connection'                # GOG's X4, in its log
        for number in (str(self.ACCOUNT), '4698765432', '46987654321098765', '18446744073709551615'):
            for place in (row, 'C:\\Users\\<user>\\Documents\\Egosoft\\X4\\%s\\x4.log', '/data/Egosoft/X4/%s/save'):
                for keep in (False, True):
                    for end in ('', '\n', '\r\n'):
                        with self.subTest(place=place, number=number, keep=keep, end=end):
                            self.assertEqual(report.Scrubber(keep_usernames=keep).apply(place % number + end), place % '<steamid>' + end)
        for text in ('Failed to get Galaxy user nickname: no connection\n', 'a trade offer for user ID 1234567\n'):
            self.assertEqual(report.Scrubber().apply(text), text)

    def test_the_long_number_in_hex_and_the_older_forms(self):
        for spelled in (str(self.LONG), f'{self.LONG:x}', f'{self.LONG:016x}', f'0x{self.LONG:X}', f'{self.LONG:016X}',
                        self.LONG.to_bytes(8, 'little').hex(), f'U:1:{self.ACCOUNT}', f'STEAM_0:{self.ACCOUNT % 2}:{self.ACCOUNT // 2}'):
            for keep in (False, True):
                self.assertEqual(report.Scrubber(keep_usernames=keep).apply(f'a={spelled} b\n'), 'a=<steamid> b\n', spelled)
        for other in ('0110000100000000 1111000001001001 0110000111111111', 'a1100001123456780b', f'{self.LONG:x}00aa', 'STEAM_API ok U:2:5'):
            self.assertEqual(report.Scrubber().apply(other), other)

    def test_a_known_account_wherever_it_stands(self):
        text = f'x {self.ACCOUNT} "{self.ACCOUNT}" save_{self.ACCOUNT}.log id=0x{self.HEX} {self.HEX.upper()} {self.TURNED} 0x{self.ACCOUNT:x}\n'
        clean = 'x <steamid> "<steamid>" save_<steamid>.log id=<steamid> <steamid> <steamid> <steamid>\n'
        self.assertEqual(report.Scrubber(accounts=[self.ACCOUNT]).apply(text), clean)
        self.assertEqual(report.Scrubber(accounts=[str(self.ACCOUNT)], keep_usernames=True).apply(text), clean)
        for alone in text.split()[1:]:
            self.assertRegex(report.Scrubber(accounts=[self.ACCOUNT]).apply(alone), '<steamid>', alone)
        for told in (f'Steam user {self.ACCOUNT}', f'id {self.LONG}', f'[U:1:{self.ACCOUNT}]', f'STEAM_1:{self.ACCOUNT % 2}:{self.ACCOUNT // 2}'):
            self.assertTrue(report.Scrubber().apply(f'{told}\n{text}').endswith(clean), told)      # the text tells it itself
        other = f'1{self.ACCOUNT} {self.ACCOUNT}0 a{self.HEX} {self.HEX}0 0x1{self.HEX}\n'
        self.assertEqual(report.Scrubber(accounts=[self.ACCOUNT]).apply(other), other)
        small = '0x1e240 1e240 45851 0 123456\n'                      # 123456 is 0x1e240, and X4's own IDs look like that
        self.assertEqual(report.Scrubber(accounts=[123456, 45851, 0]).apply(small), small.replace(' 123456', ' <steamid>'))

    def test_this_pcs_accounts_are_known(self):
        from lockstep.launcher import ownsettings, steamlib
        with mock.patch.object(ownsettings, 'steam_user', lambda: str(self.ACCOUNT)), \
                mock.patch.object(steamlib, 'user_configs', lambda: [Path('Steam/userdata/234567891/config')]):
            for keep in (False, True):
                self.assertEqual(report.this_pc_scrubber(keep_usernames=keep).apply(f'a {self.ACCOUNT} b 234567891\n'), 'a <steamid> b <steamid>\n')
        with mock.patch.object(ownsettings, 'steam_user', side_effect=OSError), mock.patch.object(steamlib, 'user_configs', side_effect=OSError):
            self.assertEqual(report.this_pc_scrubber().apply(f'a {self.ACCOUNT}\n'), f'a {self.ACCOUNT}\n')


class AFolderOfHisOwn(unittest.TestCase):
    """A folder outside the Windows user's own goes by <folder> as far as its words are the player's (0.29.6)."""
    ROWS = ('netplay: saves folder set to %s (moved 2 save group(s))\n', 'netplay: saves folder not writable (%s): [Errno 13]\n', 'netplay: moving saves to %s failed: x\r\n',
            'Saves folder set to %s.\n', 'Some saved games could not be moved and are still in %s.')

    def test_the_rows_that_tell_it(self):
        for folder in ("D:\\Quinn O'Mars\\X4 saves", '/mnt/Quinnofmars/x4', '\\\\QUINNS-NAS\\share (2)'):
            for row in self.ROWS:
                with self.subTest(folder=folder, row=row):
                    self.assertEqual(report.Scrubber().apply(row % folder), row % '<folder>')
                    self.assertEqual(report.Scrubber(keep_usernames=True).apply(row % folder), row % folder)
            self.assertEqual(report.Scrubber().apply(f'lobby: the page asks CHANGESAVESDIR|{folder}\n'), 'lobby: the page asks CHANGESAVESDIR|-\n')
        for text in ('lobby: the page asks CHANGESAVESDIR\n', 'saves folder set to default\n', 'the ship is still in the zone.\n'):
            self.assertEqual(report.Scrubber().apply(text), text)

    def test_the_players_own_words_of_a_path(self):
        home = 'C:\\Users\\Quinn'
        for folder, part in (('D:\\Quinn\\SteamLibrary\\steamapps\\common\\X4 Foundations', 'D:\\Quinn'), ('D:\\Quinn\\X4 saves\\', 'D:\\Quinn\\X4 saves'),
                             ('/run/media/quinn/Games', '/run/media/quinn'), ('C:\\Users\\Quinn\\saves', 'C:\\Users\\Quinn\\saves'),
                             ('C:\\Program Files (x86)\\Steam\\steamapps\\common\\X4 Foundations', None), ('C:\\Users\\Quinn', None), ('c:/users/quinn/Games', None), ('D:\\', None)):
            self.assertEqual(report.own_part(folder, home), part, folder)

    def test_a_known_folder_wherever_it_stands(self):
        s = report.Scrubber(folders=["D:\\Quinn O'Mars"])
        for spelled in ("D:\\Quinn O'Mars", "d:/quinn o'mars", json.dumps("D:\\Quinn O'Mars")[1:-1], 'D:%5CQuinn%20O%27Mars'):
            for after in ('', '\\SteamLibrary\\x', '/x', '"', ')', '\n'):
                self.assertEqual(s.apply(f'vro ({spelled}{after}'), f'vro (<folder>{after}')
        other = "AD:\\Quinn O'Mars E:\\Quinn O'Mars D:\\Quinn O'Marsden\n"
        self.assertEqual(s.apply(other), other)
        self.assertEqual(report.Scrubber(folders=['/mnt/quinn']).apply('a /mnt/quinn/x4 /mnt/quinns'), 'a <folder>/x4 /mnt/quinns')
        self.assertEqual(report.Scrubber(folders=['D:\\Quinnofmars'], keep_usernames=True).apply('D:\\Quinnofmars\\x'), 'D:\\Quinnofmars\\x')

    def test_this_pcs_folders_are_known(self):
        from lockstep.launcher import game
        with mock.patch.object(game, 'chosen_saves_folder', lambda: Path('D:/Quinnofmars/X4 saves')), mock.patch.object(game, 'chosen_folder', side_effect=OSError), \
                mock.patch.object(game, 'steam_install', lambda: Path('E:/Marsquinn/SteamLibrary/steamapps/common/X4 Foundations')), \
                mock.patch.object(game, 'gog_install', lambda: Path('F:/Annofmars/GOG Games/X4 Foundations'), create=True):
            text = report.this_pc_scrubber().apply('a D:\\Quinnofmars\\X4 saves\\g-1 b E:/Marsquinn/SteamLibrary/steamapps F:\\Annofmars\\GOG Games\n')
        self.assertEqual(text, 'a <folder>\\g-1 b <folder>/SteamLibrary/steamapps <folder>\\GOG Games\n')


class ASaveNamedByHand(unittest.TestCase):
    """What a player types for a save may be a name too (main, 27 Dec): the file of a kept save goes by its shape, the step stays."""
    GAME = 'Quinnofmars_and_friends'
    WORDS = ('before_the_fight', 'Zedekiah', 'Zed-and-Bo', 'Bo', 'save_for_Bo', 'c1Bo')
    FILES = ('12:00:01 save {W}-t900 (tick 900), client 1: kept as {F}.xml.gz', '12:00:01 save {W}-t900 (tick 900), client 1: kept as {F}.xml',
             '12:00:01 save {W}-t900: gzipped to {F}.xml.gz, 9.9 MB', '      "{F}.xml.gz",', '  {"name": "{W}-t900", "file": "{F}.xml.gz"}',
             '12:00:01 lobby: the game continues from C:\\x\\saves\\player\\{F}.xml.gz', '12:00:01 {F}.json: not updated for {F}.xml.gz (x)',
             '12:00:01 continue: {W}-t900 (-), tick 900, 9.9 MB', '12:00:01 netplay: CONTINUE: {F}.xml.gz cannot be continued (x)')
    ROWS = ('[X4LAN] NATIVE_GATE PLAYER_SAVE asked from=menu file=save name={W} slot=1 ok=true at=870',
            '[X4LAN] NATIVE_GATE PLAYER_SAVE reached name={W}-t900 slot=1 file=save due=870', '[X4LAN] NATIVE_GATE PLAYER_SAVE dropped name={W} slot=1 why=x at=870',
            '[X4LAN] NATIVE_GATE PLAYER_SAVE dropped name={W}-t900 slot=1 why=x at=870', '[X4LAN] NATIVE_GATE MP_MENU_SAVE name={W} ok=true',
            '[X4LAN] NATIVE_GATE LOCAL_SAVE written name={W}-t900 tick=900 file=x.xml.gz slot=1', '[X4LAN] NATIVE_GATE SAVE_SLOT name={W}-t900 tick=900 slot=2 chat=-',
            '[=ERROR=] 9.12 [X4LAN] NATIVE_GATE SAVE_OWNERS match name={W}-t900 asked=1',
            '[X4LAN] NATIVE_GATE PLAYER_SAVE reached name={W} slot=1 file=save_3 age=29.0 due=870', '[X4LAN] NATIVE_GATE SAVE_AGAIN name={W} tick=900 to=990 slot=2',
            '[X4LAN] NATIVE_GATE WARN PLAYER_SAVE name={W}-t900 why=player1_dead waits=3', '[X4LAN] NATIVE_GATE WARN PLAYER_SAVE postponed name={W} tick=900',
            '[Scripts] 29.0 *** Context:md.X4LAN_Saves.SaveRequest<inst:1d18b4>: [X4LAN] SAVE_REQUEST_MD request=2|save_3|{W} time=29.0333',
            '[X4LAN] NATIVE_GATE NOTICE_LOG text=Saved for everyone: {W} (Multiplayer page, Continue a game)',
            '[X4LAN] NATIVE_GATE NOTICE_LOG text=slot-2 saved the game for everyone: {W} (Multiplayer page, Continue a game)',
            '[X4LAN] NATIVE_GATE NOTICE_LOG text=slot-2 saved the game for everyone: {W} (your save is this one) (Multiplayer page, Continue a game)',
            '[X4LAN] NATIVE_GATE NOTICE_LOG text=Saving the game for everyone ({W})...', '[X4LAN] NATIVE_GATE NOTICE_LOG text=game saved ({W})')

    def test_every_row_and_file(self):
        for word in self.WORDS:
            for game in ('', self.GAME + '-'):
                for row in self.FILES + self.ROWS:
                    for end in ('', '\n', '\r\n'):
                        with self.subTest(word=word, game=game, row=row[:70], end=end):
                            text = row.replace('{F}', f'{game}{word}-t900').replace('{W}', word) + end
                            shape = row.replace('{F}', '<save name>-t900').replace('{W}', '<save name>') + end
                            if not game and word[0] in 'bfnrtu':      # (could be a row's end in a JSON text)
                                shape = shape.replace('player\\<', 'player/<')
                            self.assertEqual(report.Scrubber().apply(text), shape)

    def test_a_name_that_ends_like_a_step(self):
        for row in self.FILES + self.ROWS:
            for game in ('', self.GAME + '-'):
                out = report.Scrubber().apply(row.replace('{F}', f'{game}Zed-t5-Bo-t900').replace('{W}', 'Zed-t5-Bo'))
                self.assertNotRegex(out, 'Zed|Bo|uinnof', row)

    def test_in_a_list_of_saves(self):
        for word in ('before the fight', 'Zedekiah', 'battle of Bo'):
            row = f'12:00:01 netplay: CONTINUE: {word} of Mars (2 players, factions, start x4_start, saved Mars-x_y-t900.xml.gz)\n'
            out = report.Scrubber().apply(row)
            self.assertEqual(out, '12:00:01 netplay: CONTINUE: <save name> of <game name> (2 players, factions, start x4_start, saved <save name>-t900.xml.gz)\n')

    def test_the_games_own_words_stay(self):
        for word in ('c1', '001', '10', 'desync', 'host-left', 'long-session', 'save', 'quicksave', 'restart', 'stop'):
            for row in self.FILES + self.ROWS:
                with self.subTest(word=word, row=row[:70]):
                    text = row.replace('{F}', word + '-t900').replace('{W}', word)
                    self.assertEqual(report.Scrubber().apply(text), text)
                    text = row.replace('{F}', f'{self.GAME}-{word}-t900').replace('{W}', word)
                    shape = row.replace('{F}', f'<game name>-{word}-t900').replace('{W}', word)
                    self.assertEqual(report.Scrubber().apply(text), shape)
        for label in ('Autosave', 'autosave', 'desync', 'Saved game', 'quicksave'):
            self.assertIn(f'CONTINUE: {label} of <game name> (2 players', report.Scrubber().apply(f'CONTINUE: {label} of Mars (2 players, x)'))
        for row in ('[X4LAN] SAVE_REQUEST_MD request=2|autosave|m15 time=9.1\n', '[X4LAN] SAVE_REQUEST_MD request=2|autosave|off time=9.1\n',
                    'NATIVE_GATE SAVE_AGAIN name=x4ep1_gamestart_terran1-M10-slot2 tick=900 to=990\n', 'NATIVE_GATE PERIODIC_SAVE saved tick=900 file=x.xml\n',
                    'NATIVE_GATE NOTICE_LOG text=Autosave every 15 minutes (slot-2)\n', 'restarts the game for everyone from the last save\n'):
            self.assertEqual(report.Scrubber().apply(row), row)
        text = 'x4lan-census-t900.txt periodic-t900 resync-t900\\c1-t900.xml.gz a-t9b -t900 t900 x-tick\n'
        self.assertEqual(report.Scrubber().apply(text), text)

    def test_cleaned_twice_is_cleaned_once(self):
        once = report.Scrubber().apply(''.join(row.replace('{F}', f'{self.GAME}-{word}-t900').replace('{W}', word) + '\n'
                                               for word in ('desync', 'c1', 'Zedekiah') for row in self.FILES + self.ROWS))
        self.assertEqual(report.Scrubber().apply(once), once)

    def test_a_json_text_stays_one(self):
        rows = ['x\nnobody-t900.xml.gz\nc1-t900\nMars-desync-t900\rrest-t5\tto-t6', 'C:\\saves\\player\\nobody-t900.xml.gz', 'C:\\saves\\c1-t900.xml.gz', 'a "nobody-t900"']
        out = json.loads(report.Scrubber().apply(json.dumps(rows)))
        self.assertEqual(out, ['x/<save name>-t900.xml.gz\nc1-t900/<game name>-desync-t900/<save name>-t5/<save name>-t6',
                               'C:\\saves\\player\\<save name>-t900.xml.gz', 'C:\\saves\\c1-t900.xml.gz', 'a "<save name>-t900"'])

    def test_with_names_on_they_stay(self):
        text = ''.join(row.replace('{F}', f'{self.GAME}-Zedekiah-t900').replace('{W}', 'Zedekiah') + '\n' for row in self.FILES + self.ROWS)
        self.assertEqual(report.Scrubber(keep_usernames=True).apply(text), text)


class ACompanyIsCalledAsItsPlayer(unittest.TestCase):
    ROW = ('[Scripts] 8.16 *** Context:md.X4LAN_UiReplay.CompanyName<inst:1d18b4>: [X4LAN] COMPANY_NAME slot=2 faction=x4lan_player2 '
           'name={} short={} now={} time=8.15533')

    def test_the_script_logs_row_goes_by_the_slot(self):
        for name, short in (('Zwerg & Kranich', 'ZWE'), ('J\u00f6rgen F\u00fcnf', 'JRG'), ('Bob', 'BOB'), ('Bo', 'BO'), ('Q', 'Q')):
            for end in ('', '\n', '\r\n'):
                for told in ('', f'NATIVE_GATE CHAT_ARMED slot=2 name={quote(name)}\n'):
                    with self.subTest(name=name, end=end, told=bool(told)):
                        out = report.Scrubber().apply(told + self.ROW.format(name, short, name) + end)
                        self.assertTrue(out.endswith(self.ROW.format('company-2', '-', 'company-2') + end), out)

    def test_a_name_made_like_the_row_itself(self):
        out = report.Scrubber().apply(self.ROW.format('a short=b now=c time=', 'ASH', 'a short=b now=c time='))
        self.assertRegex(out, r' name=company-2 short=- now=(?:company-2|other) time=8\.15533$')

    def test_a_name_x4_did_not_take_is_told(self):
        out = report.Scrubber().apply(self.ROW.format('Bob', 'BOB', 'Older'))
        self.assertEqual(out, self.ROW.format('company-2', '-', 'other'))

    def test_with_names_on_it_stays(self):
        row = self.ROW.format('Bob', 'BOB', 'Bob') + '\n'
        self.assertEqual(report.Scrubber(keep_usernames=True).apply(row), row)

    def test_the_refused_row_stays(self):
        row = '[X4LAN] COMPANY_NAME slot=2 faction=x4lan_player2 refused=no_faction\n'
        self.assertEqual(report.Scrubber().apply(row), row)


class FriendsOfEarlierGamesOnWindows(FriendsOfEarlierGames):
    """The same with the line ends a player's PC writes."""
    END = '\r\n'


class Cuts(unittest.TestCase):
    """A long file keeps its start and its end, a desync report the rows around a step: a row cut in two there has lost
    the word in front of its hex."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.log = Path(self.tmp.name) / 'engine-output.log'
        self.rows = [row(tick, SAID, TYPED) for tick in range(1, 60)]
        self.log.write_bytes(''.join(self.rows).encode())
        self.size = self.log.stat().st_size

    def test_a_long_file_is_cut_between_its_rows(self):
        s = report.Scrubber(players={NAME: 2}, keep_usernames=True)
        for limit in range(4000, 4000 + len(self.rows[20]) + 3, 7):              # the cuts at every place of a row
            text, cut = report.read_text(self.log, 1 << 20, file_max=limit, file_head=limit // 3)
            self.assertTrue(cut)
            head, mark, tail = text.partition('\n[...')
            self.assertTrue(set(filter(None, head.split('\n'))) <= {r.rstrip('\n') for r in self.rows})
            tail = tail.partition('...]\n')[2]
            self.assertTrue(set(tail.splitlines(True)) <= set(self.rows))
            left = int(re.search(r'report: (\d+) bytes', text)[1])
            self.assertEqual(left + len(head) + len(tail), self.size)
            self.assertFalse(found_in(s.apply(text)) & {NAME, LINE})

    def test_the_window_around_a_step(self):
        s = report.Scrubber(players={NAME: 2}, keep_usernames=True)
        for head in range(900, 900 + len(self.rows[20]) + 3, 7):
            for tick in (1, 6, 30, 58):
                text, info = report.log_window(self.log, tick, budget=3000, head=head, block=512)
                self.assertFalse(info.get('whole'))
                for line in text.splitlines(True):
                    self.assertTrue(line in self.rows or line == '\n' or line.startswith('[... X4 Online report'), line[:60])
                self.assertFalse(found_in(s.apply(text)) & {NAME, LINE})


class EveryWay(unittest.TestCase):
    """One game folder with all of it, through every way a log leaves the PC."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.local = self.root / '.local'
        self.run_dir = self.local / 'runs' / '20261227-120000-lobby1'
        client = self.run_dir / 'client1'
        client.mkdir(parents=True)
        self.x4 = self.root / 'profile' / 'x4ls-c1.log'
        self.x4.parent.mkdir()
        rows = [row(8, TOLD, '')] + [row(t, SAID if t % 9 == 0 else PILOT, TYPED if t % 7 == 0 else '') +
                                     f'[=ERROR=] 13.0 [X4LAN] NATIVE_GATE WORLD_HASH tick={t} hash={t:016x}\n' for t in range(9, 400)]
        rows.append(f'[=ERROR=] 99.0 [X4LAN] NATIVE_GATE RESYNC_WORD slot=1 word={WHERE}\n[X4LAN] NATIVE_GATE RESYNC_END_SEEN slot=2 where={WHERE[2:]} at=399\n')
        rows = [STEAM, *rows, TYPED_CODE, STEAM]
        self.x4.write_text(''.join(rows))
        (client / 'engine-output.log').write_text(''.join(rows))
        (self.run_dir / 'launcher.log').write_text('a game\n' + STEAM + TYPED_CODE)
        (self.run_dir / 'relay.log').write_text(f'NATIVE_GATE RESYNC_ENDING tick=399 word={WHERE} at=1\n'
                                                f'NATIVE_GATE RELAY CONTROL resync word={WHERE}\n')
        (self.run_dir / 'relay-control.txt').write_text(f'resync 1\nresync {WHERE}\n')
        (self.run_dir / 'errors.log').write_text(f'ERROR RESYNC_WORD word={WHERE}\nRESYNC_END_SEEN slot=2 where={rejoin.kept_word(WHERE)[2:]} at=9\n')
        (self.run_dir / 'native-barrier.json').write_text(json.dumps({'states': {'399': {'1': {'blob': SAID}, '2': {'blob': TYPED}}}}, indent=1))
        (client / 'x4lan-crash.txt').write_text('CRASH last ' + row(399, SAID))
        self.sources = report.Sources(local=self.local, runs=self.local / 'runs', current=self.run_dir,
                                      live=(('client1/engine-output.log', self.x4),))
        self.meta = {'release': 'r', 'game': 'g1', 'slot': 1}

    def clean(self, files, allowed=frozenset()):
        self.assertTrue(files)
        for name, data in files.items():
            self.assertEqual(found_in(data) - allowed, set(), name)

    def scrubbers(self):
        yield report.Scrubber(players={NAME: 2}), frozenset()
        yield report.Scrubber(players={NAME: 2}, keep_usernames=True), frozenset((SHIP,))   # a typed ship's name may stay then

    def test_a_report(self):
        for scrubber, allowed in self.scrubbers():
            out = self.root / 'r.zip'
            report.collect(self.sources, out, {**self.meta, 'kind': 'ended'}, scrubber)
            files = everything_in(out)
            for name in ('client1/engine-output.log', 'relay.log', 'relay-control.txt', 'native-barrier.json', 'client1/x4lan-crash.txt'):
                self.assertIn(f'runs/{self.run_dir.name}/{name}', files)
            self.assertIn('live/client1/engine-output.log', files)
            self.clean(files, allowed)
            self.assertEqual(json.loads(files['report.json'])['clean'], report.CLEAN)

    def test_a_files_name_with_the_account(self):
        out = self.root / 'n.zip'
        sources = dataclasses.replace(self.sources, live=((f'client1/engine-{ACCOUNT}.log', self.x4),))
        report.collect(sources, out, {**self.meta, 'kind': 'ended'}, report.Scrubber(accounts=[ACCOUNT]))
        files = everything_in(out)
        self.assertIn('live/client1/engine-steamid.log', files)
        self.assertEqual(found_in('\n'.join(files)), set())
        self.clean(files)

    def test_a_desync_report(self):
        for scrubber, allowed in self.scrubbers():
            out = self.root / 'd.zip'
            report.collect_desync(self.sources, out, {**self.meta, 'kind': 'desync'}, scrubber, 200)
            self.clean(everything_in(out), allowed)

    def test_the_whole_log_and_the_relays(self):
        for scrubber, allowed in self.scrubbers():
            for block in (300, 4096, 256 * 1024):                                # a row on the edge of two blocks
                info = report.pack_log(self.x4, self.root / 'log.xz', scrubber, block=block, pause=0)
                self.assertEqual(info['mode'], 'full')
                self.clean(everything_in(self.root / 'log.xz'), allowed)
            report.pack_replay_xz(self.run_dir / 'relay.log', self.root / 'relay.xz', scrubber=scrubber, pause=0)
            self.clean(everything_in(self.root / 'relay.xz'), allowed)

    def test_the_hosts_copy(self):
        for scrubber, allowed in self.scrubbers():
            out = self.root / 'h.zip'
            report.collect(self.sources, out, {**self.meta, 'kind': 'end', 'to': 'host'}, scrubber)
            hostreports.add_log_rows(out, report.report_logs(self.sources), scrubber, log=lambda text: None)
            files = everything_in(out)
            self.assertTrue([name for name in files if name.endswith('.rows.log.xz')])
            self.clean(files, allowed)

    def test_the_queue_and_a_report_by_hand(self):
        report.queue_report(self.sources, {**self.meta, 'kind': 'ended'}, log=lambda text: None)
        [(path, entry)] = report.queued(self.local)
        self.assertEqual(entry['clean'], report.CLEAN)
        self.clean(everything_in(path))
        desktop = self.root / 'desktop'
        desktop.mkdir()
        with mock.patch.object(report, 'desktop_folder', lambda: desktop):
            outcome = report.make_and_send(self.sources, {**self.meta, 'kind': 'manual'}, master=None, work=self.root / 'work',
                                           log=lambda text: None)
        self.assertEqual(Path(outcome.path).parent, desktop)
        self.clean(everything_in(outcome.path))

    def test_what_an_older_launcher_packed_is_not_sent(self):
        """The queue outlives an update: a report packed before it holds the names still."""
        report.queue_report(self.sources, {**self.meta, 'kind': 'ended'}, log=lambda text: None)
        [(path, entry)] = report.queued(self.local)
        for older in ({key: value for key, value in entry.items() if key != 'clean'}, {**entry, 'clean': 1}):
            path.write_bytes(path.read_bytes() if path.exists() else b'PK')
            report.write_entry(path, older)
            self.assertEqual(report.queued(self.local), [])
            self.assertFalse(path.exists() or path.with_suffix('.json').exists())

    def test_nor_what_waits_for_the_host_or_came_from_an_older_player(self):
        made = self.root / 'made.zip'
        report.collect(self.sources, made, {**self.meta, 'kind': 'end'}, report.Scrubber())
        keep = made.read_bytes()
        target = type('Target', (), {'as_json': lambda self: {'game': 'g1'}})()
        outbox = hostreports.Outbox(self.local, log=lambda text: None)
        path = outbox.add(target, made, 'end')
        self.assertEqual([p for p, _entry in outbox.entries()], [path])
        entry = json.loads(path.with_suffix('.json').read_text())
        del entry['clean']
        hostreports.write_json(path.with_suffix('.json'), entry)
        self.assertEqual(outbox.entries(), [])
        self.assertFalse(path.exists())
        new, old, other = (self.root / f'{name}.zip' for name in ('new', 'old', 'other'))
        new.write_bytes(keep)
        with zipfile.ZipFile(old, 'w') as z:
            z.writestr('report.json', json.dumps({'kind': 'x4online-report', 'version': 1}))
            z.writestr('live/x.log', row(8, TOLD))
        other.write_bytes(b'no zip')
        out = self.root / 'with.zip'
        report.collect(dataclasses.replace(self.sources, attach=(('players/new.zip', new), ('players/old.zip', old), ('players/other.zip', other))),
                       out, {**self.meta, 'kind': 'manual'}, report.Scrubber())
        files = everything_in(out)
        self.assertEqual([name for name in files if name.startswith('players/')], ['players/new.zip'])
        named = tuple((f'players/20261227-164723-end/slot{k}-{name}.zip', new) for k, name in ((2, 'Zed-Q'), (3, NAME), (3, NAME + '-2')))
        for scrubber, want in ((report.Scrubber(), ['slot2-player2.zip', 'slot3-player3.zip', 'slot3-player3-2.zip']),
                               (report.Scrubber(keep_usernames=True), [Path(name).name for name, _path in named])):
            report.collect(dataclasses.replace(self.sources, attach=named), out, {**self.meta, 'kind': 'manual'}, scrubber)
            files = everything_in(out)
            self.assertEqual([Path(name).name for name in files if name.startswith('players/')], want)
            self.assertEqual(NAME in files['report.json'].decode(), scrubber.keep_usernames)
        report.collect(dataclasses.replace(self.sources, attach=(('players/old.zip', old), ('players/other.zip', other), ('players/new.zip', new))),
                       out, {**self.meta, 'kind': 'manual'}, report.Scrubber())
        files = everything_in(out)
        self.assertEqual([item['name'] for item in json.loads(files['report.json'])['left_out'] if item['name'].startswith('players/')],
                         ['players/old.zip', 'players/other.zip'])


class OnlyWhatWentThroughTheCleaner(unittest.TestCase):
    """Until 27 Dec 2026 play-recipe.json and session.json went beside the save as they were, with the folder of the PC's user in
    them. A file leaves through the cleaner, or it is of a kind report.RAW_KINDS names; anything else stays and is named."""
    USER, OTHER, START = 'J\u00f6rg Quelle', 'Alice', 'Reds evening'

    class Master:
        def __init__(self):
            self.sent = {}

        def send_report(self, path, *args, **more):
            self.sent['report.zip'] = Path(path).read_bytes()
            return {'code': 'R-AAAA', 'log_token': 't' * 32, 'others': []}

        def send_log_part(self, code, token, name, index, count, path, offset, length, *args, **more):
            self.put(name, path, offset, length)

        def has_report_save(self, *args, **more):
            return {'have': False}

        def send_save_part(self, code, token, kind, index, count, path, offset, length, total, sha, **more):
            self.put(kind, path, offset, length)
            return {}

        def put(self, name, path, offset, length):
            self.sent[name] = self.sent.get(name, b'') + Path(path).read_bytes()[offset:offset + length]

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.local, home = self.root / '.local', f'C:\\Users\\{self.USER}'
        self.run_dir = self.local / 'runs' / '20261227-120000-lobby1'
        overlay = self.root / 'play' / 'overlay'
        for folder in (self.run_dir / 'client1' / 'saves', overlay):
            folder.mkdir(parents=True)
        patch = mock.patch.dict('os.environ', {'USERPROFILE': home, 'USERNAME': self.USER, 'X4LS_STEAM_NAME': '0'})
        patch.start()
        self.addCleanup(patch.stop)
        self.session = {'format': 'x4ls-session-1', 'mode': 'coop', 'players': 2, 'seed': 77, 'share': 0.1,
                        'snapshot': {'path': home + '\\AppData\\Local\\X4 Online\\play\\session-save.xml.gz', 'sha256': 'ab' * 32},
                        'made_in': f'D:/Users/{self.OTHER}/x', 'kept_in': f'D:/Users/{self.USER}/y', 'continue': {'name': self.START, 'from': {'file': 'Reds_evening-t900.xml.gz'}}}
        self.recipe = {'kind': 'x4ls-play-recipe', 'version': 1, 'minutes': 40.0, 'set': ['a=1'], 'session': self.session}
        self.save = b'\x1f\x8b' + bytes(range(256)) * 9
        (overlay.parent / 'session-save.xml.gz').write_bytes(self.save)
        (overlay.parent / 'session.json').write_text(json.dumps(self.session), encoding='utf-8')          # (with \\u00f6, as it is written)
        (overlay / 'play-recipe.json').write_text(json.dumps(self.recipe), encoding='utf-8')
        self.inputs = json.dumps({'tick': 1, 'rows': {'1': {'blob': SAID}}}) + '\n'
        (self.run_dir / 'native-inputs.jsonl').write_bytes(self.inputs.encode())
        told = f'a file of C:\\Users\\{self.OTHER}\\x and of {home}\\y\n'
        (self.run_dir / 'relay.log').write_text(told, encoding='utf-8')
        (self.run_dir / 'notes.json').write_text(json.dumps({'at': f'C:\\Users\\{self.OTHER}\\x', 'home': home}), encoding='utf-8')
        (self.run_dir / 'launcher.log').write_text(told, encoding='utf-8')
        (self.run_dir / 'client1' / 'saves' / f'{self.OTHER}.xml.gz').write_bytes(self.save)
        for name, data in (('mystery.bin', told.encode()), ('wide.txt', told.encode('utf-16')), ('wide2.txt', told.encode('utf-16-le')),
                           ('wide3.txt', '\u7528\u6237'.encode('utf-16')), ('wide4.txt', b'\xfe\xff' + '\u7528\u6237'.encode('utf-16-be')),
                           ('slot2-Zed-Q.zip', self.save), ('packed.log', gzip.compress(told.encode())), ('packed2.log', lzma.compress(told.encode()))):
            (self.run_dir / name).write_bytes(data)
        self.mystery = self.run_dir / 'mystery.bin'
        self.sources = report.Sources(local=self.local, runs=self.local / 'runs', current=self.run_dir,
                                      live=(('client1/engine-output.log', self.run_dir / 'launcher.log'),),
                                      session=(overlay, overlay.parent / 'session-save.xml.gz'), replay=(('mystery', self.mystery),))

    def sent(self, **more):
        master, lines = self.Master(), []
        with mock.patch.object(report, 'LOG_PAUSE_S', 0):
            report.queue_report(self.sources, {'release': 'r', 'game': 'g1', 'slot': 1, 'kind': 'ended'}, log=lines.append,
                                save_enabled=True, **more)
            report.send_queue(self.local, master, log=lines.append)
        self.assertEqual(report.queued(self.local), [], lines)
        self.assertEqual(list(report.queue_folder(self.local).glob('*')), [])              # (no cleaned copy stays behind)
        packed = self.root / 'sent.zip'
        packed.write_bytes(master.sent.pop('report.zip'))
        return everything_in(packed), {name: lzma.decompress(data) if data[:6] == b'\xfd7zXZ\0' else data for name, data in master.sent.items()}

    def test_every_file_that_leaves(self):
        for names, start in ((False, False), (True, True)):
            inside, beside = self.sent(keep_usernames=names)
            self.assertEqual(set(beside), {'live/client1/engine-output.log.xz', *report.REPLAY_ORDER})
            self.assertEqual((beside['save'], beside['journal']), (self.save, self.inputs.encode()))
            self.assertEqual(report.RAW_KINDS, ('save', 'journal'))
            for name, data in {**inside, **{name: data for name, data in beside.items() if name not in report.RAW_KINDS}}.items():
                text = data.decode('utf-8')
                for word in (self.OTHER, 'Quelle', 'rg Quelle', 'J\u00f6rg', 'J\\u00f6rg'):
                    self.assertNotIn(word, text, name)
            for kind, was in (('session', self.session), ('recipe', self.recipe['session'])):
                got = json.loads(beside[kind])
                got = got if kind == 'session' else got['session']
                self.assertEqual(got['snapshot'], {'path': 'session-save.xml.gz', 'sha256': 'ab' * 32})
                self.assertEqual((got['made_in'], got['kept_in']), ('D:/Users/<user>/x', 'D:/Users/<user>/y') if names else ('<text>', '<text>'))
                self.assertEqual((got['players'], got['seed'], got['share']), (2, 77, 0.1))
                self.assertEqual(got['continue'] == was['continue'], start, got['continue'])
            self.assertEqual({key: value for key, value in json.loads(beside['recipe']).items() if key != 'session'},
                             {key: value for key, value in self.recipe.items() if key != 'session'})
            told = json.loads(inside['report.json'])
            self.assertEqual({item['name']: item['way'] for item in told['beside']},
                             {'session-save.xml.gz': 'as it is', 'play-recipe.json': 'cleaned', 'session.json': 'cleaned',
                              'native-inputs.jsonl': 'as it is', 'relay.log': 'cleaned'})
            run = f'runs/{self.run_dir.name}/'
            self.assertIn(run + 'notes.json', inside)
            left = {item['name']: item['why'] for item in told['left_out']}
            for name in ('mystery.bin', 'client1/saves', 'native-inputs.jsonl'):
                self.assertEqual(left.get(run + name), 'not a kind of file a report takes', left)
            for name in ('wide.txt', 'wide2.txt', 'wide3.txt', 'wide4.txt', 'packed.log', 'packed2.log'):
                self.assertEqual(left.get(run + name), 'not a text the cleaner can read', left)
            self.assertIn('mystery', left)
            self.assertFalse([name for name in inside if name.rpartition('/')[2] in ('mystery.bin', 'wide.txt', 'packed.log')])
        self.assertEqual(json.loads((self.root / 'play' / 'session.json').read_text()), self.session)     # (this PC's own stays)

    def test_only_texts_at_known_places_leave(self):
        """With the names' switch off no word a player typed is asked for by its name: a text leaves the two small files when its
        place is on the list, whatever key came to them since. A launcher started again has learnt nobody's names."""
        known = {'build': '611', 'base_start': 'x4_start', 'dlcs': {'ego_dlc_mini_01': '1.2'}, 'slots': {'2': {'ship': 'a_macro', 'plots': [
                     {'links': {'GS_Terran2': 'md.a'}, 'sources': [['a', 'b']]}]}}, 'hulls': {'1': 'ab'}, 'saved_game': {'id': 's-1'},
                 'continue': {'mission_keys': [['Find the Lost Ship', 'x']]}, 'cards': {'1': {'start': 'player_7'}}, 'set': ['a=1'],
                 'n': 3, 'x': None, 'on': True, 'share': 0.1, 'list': [1, 2.5], 'findings': {'removed:md': 2},
                 'own_plots': [{'before': ['$TerranVariant'], 'set': {'$story_hq_boso': 'false'}, 'copy': 'X_P1'}],
                 'terran_way': {'station': {'macro': 'm', 'owner': 'pioneers', 'plan': 'p', 'sector': 's'}}}
        typed = {'saved_game': {'name': 'Al', 'id': 's-1'}, 'cards': {'1': {'name': 'Blaue Stunde', 'start': 'player_7'}},
                 'continue': {'name': 'Al', 'from': {'file': 'Al-t9.xml.gz', 'sha256': 'ab'}}, 'nobody_knows': 'Blaue Stunde', 'name': 'Al',
                 'slots': {'2': {'pilot': 'Blaue Stunde', 'ship': 'a_macro', 'plots': [{'word': ['Blaue Stunde', 7]}]}},
                 'mods': [{'name': 'A Mod', 'by': 'Blaue Stunde'}], 'Blaue Stunde': 4, 'deep': [{'er': [{'still': 'Al'}]}]}
        gone = {'saved_game': {'name': '<game name>', 'id': 's-1'}, 'cards': {'1': {'name': '<start name>', 'start': 'player_7'}},
                'continue': {'name': '<save name>', 'from': {'file': '<save name>', 'sha256': 'ab'}}, 'nobody_knows': '<text>', 'name': '<text>',
                'slots': {'2': {'pilot': '<text>', 'ship': 'a_macro', 'plots': [{'word': ['<text>', 7]}]}},
                'mods': [{'name': 'A Mod', 'by': '<text>'}], '<key>': 4, 'deep': [{'er': [{'still': '<text>'}]}]}
        for wrap in (lambda data: data, lambda data: {'session': data, 'role': 'session'}, lambda data: {**data, 'session': data}):
            for keep in (False, True):
                def clean(data):
                    return json.loads(report.clean_sidecar(json.dumps(wrap(data)), report.Scrubber(keep_usernames=keep)))
                self.assertEqual(clean(known), wrap(known))
                self.assertEqual(clean(typed), wrap(typed if keep else gone))
        for odd in ([1, 'Al'], 'Al', {'session': None, 'cards': 'Al'}, {'slots': [{'ship': 'Al'}]}):
            self.assertNotIn('Al', report.clean_sidecar(json.dumps(odd), report.Scrubber()))
        for name in ('session.json', 'overlay/play-recipe.json'):
            path = self.root / 'play' / name
            data = json.loads(path.read_text(encoding='utf-8'))
            (data if name == 'session.json' else data['session']).update(typed)
            path.write_text(json.dumps(data), encoding='utf-8')
        for keep in (False, True):
            inside, beside = self.sent(keep_usernames=keep)
            for kind in ('session', 'recipe'):
                self.assertEqual('Blaue Stunde' in beside[kind].decode(), keep)
            self.assertEqual('Zed' in inside['report.json'].decode(), keep)               # (a guest's record that stays: by its slot)

    def test_the_zip_takes_nothing_else(self):
        writer = report.ZipWriter(self.root / 'z.zip', 1 << 20)
        self.addCleanup(writer.close)
        with self.assertRaises(TypeError):
            writer.add('a.log', f'C:\\Users\\{self.OTHER}\\x')
        with self.assertRaises(TypeError):
            writer.put('a.log', 'x')
        self.assertTrue(writer.add('a.log', report.Scrubber().apply('x')))

    def test_a_kind_nobody_named_stays(self):
        entry = {'keep_usernames': False}
        with self.assertRaises(OSError):
            report.prepare_replay_item(self.root / 'q.zip', {'kind': 'mystery', 'src': str(self.mystery)}, entry)
        (self.root / 'play' / 'session.json').write_text(f'no json of C:\\Users\\{self.OTHER}')
        _inside, beside = self.sent()
        self.assertNotIn('session', beside)
        self.assertIn('recipe', beside)

    def test_many_strange_files_are_counted(self):
        for k in range(report.LEFT_NAMED + 5):
            (self.run_dir / f'odd{k}.bin').write_bytes(b'x')
        inside, _beside = self.sent()
        left = [item for item in json.loads(inside['report.json'])['left_out'] if item['why'] == 'not a kind of file a report takes']
        self.assertEqual(len(left), report.LEFT_NAMED + 2)              # (the count, and the replay kind)
        self.assertTrue(any(item['name'].endswith(' more') for item in left))


class Speed(unittest.TestCase):
    def test_a_long_log_is_not_slowed_down(self):
        """The row stands in the log at every step with an input: 20,000 of them, eight players."""
        text = ''.join(row(t, *[SAID] * 8) for t in range(20000))
        for scrubber, most in ((report.Scrubber(), 20.0), (report.Scrubber(keep_usernames=True), 20.0)):
            began = time.process_time()
            for at in range(0, len(text), 256 * 1024):
                scrubber.apply(text[at:at + 256 * 1024])
            self.assertLess(time.process_time() - began, most)


if __name__ == '__main__':
    unittest.main()
