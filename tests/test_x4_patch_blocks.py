"""Places of ours in X4's code that are written one block of 16 bytes at a time lie in one block.

patch::swap_block exchanges one aligned block and refuses what leaves it. A part with such a place does not go in, and a
session that needs the part ends in its first steps. No unit test has X4's code to write into, so none of them sees it.
This reads the sources of every part that uses swap_block: each address of X4's code named there needs room for a call or
a jump (5 bytes) in its block, or for as many bytes as its row says. An address that is only read, or that another writer
takes over (patch::cas_bytes, patch::Set: both write several blocks), stands below with the reason.
"""
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUST = ROOT / 'src/native/rust'
ENGINE = RUST / 'engine'
BLOCK, CALL = 16, 5
CODE = range(0x1000, 0x1500000)   # X4's code on 9.00
NOT_WRITTEN = {
    'perf/pipe_walk/sites.rs': {0x77ae9c: 'one of the five calls that go in through patch::Set'},
    'perf/sector_owner/numbers.rs': {
        0xffff: 'no address: the lowest 16 bits of a handle',
        0xffffff: 'no address: the lowest 24 bits X4 makes a code of'},
    'perf/space_guard/mod.rs': {
        0x97af4d: 'read: the code around a climb', 0x97b58d: 'read: the code around a climb',
        0x97b90c: 'read: the code around a climb', 0x983c2d: 'where a jump goes'},
    'players/factions/company_accounts/sites_install.rs': {0x4123cf: 'write_site: several blocks'},
    'presentation/ui/menus/order_drag/entry_install.rs': {
        0xded1ae: 'read: a caller of the entry', 0xdbf08f: 'read: a caller of the entry'},
}


def plain(text):
    """Rust without comments and without the unit tests at its end."""
    text = re.sub(r'/\*.*?\*/', '', re.sub(r'//[^\n]*', '', text), flags=re.S)
    tests = re.search(r'#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*mod \w+ \{', text)
    return text[:tests.start()] if tests else text


def named(generated):
    """X4's addresses by name: name -> [(the modules around it, address)]."""
    found, around = {}, []
    pattern = (r'pub mod (\w+) \{|pub const (\w+): (?:Site|Function|u32)\s*=\s*(?:(?:Site|Function)::new\(\s*)?'
               r'(0x[0-9a-f]+|\d+)|\{|\}')
    for m in re.finditer(pattern, plain(generated)):
        if m[1] or m[0] == '{':
            around.append(m[1] or '')
        elif m[2]:
            found.setdefault(m[2], []).append((tuple(filter(None, around)), int(m[3], 0)))
        else:
            around.pop()
    return found


def places(source, names):
    """The addresses of X4's code in a source, with the bytes each needs."""
    text, found = plain(source), {}
    number = r'(0x[0-9a-fA-F_]+|\d+)'
    for m in re.finditer(rf'\brva: {number},\s*(?:offset: {number},\s*)?len: {number}', text):
        rva, offset, size = (int((x or '0').replace('_', ''), 0) for x in m.groups())
        found[rva + offset] = size
    for m in re.finditer(r'\b0x[0-9a-fA-F_]{4,}\b', text):
        found.setdefault(int(m[0].replace('_', ''), 16), CALL)
    for m in re.finditer(r'((?:\w+::)+)([A-Z][A-Z0-9_]+)\b', text):
        path = [x for x in m[1].split('::') if x]
        for around, rva in names.get(m[2], ()):
            if around[-1:] == (path[-1],) and (len(path) == 1 or set(path[:-1]) & set(around)):
                found.setdefault(rva, CALL)
    return {rva: size for rva, size in found.items() if rva in CODE}


def leaves_its_block(rva, size):
    return rva % BLOCK + size > BLOCK


class PatchBlocks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.names = named((RUST / 'x4/src/generated.rs').read_text(encoding='utf8'))
        cls.parts = {}
        for path in sorted(ENGINE.rglob('*.rs')):
            source = path.read_text(encoding='utf8')
            if 'swap_block(' in plain(source):
                cls.parts[path.relative_to(ENGINE).as_posix()] = places(source, cls.names)

    def test_no_place_leaves_its_block(self):
        for part, found in self.parts.items():
            for rva, size in found.items():
                if leaves_its_block(rva, size) and rva not in NOT_WRITTEN.get(part, {}):
                    self.fail(f'{part}: {rva:#x} needs {size} bytes and leaves its block of 16: patch::swap_block '
                              'refuses it. Write it with patch::cas_bytes (other threads stopped) or patch::Set; if '
                              'it is only read, say so in NOT_WRITTEN')

    def test_every_exception_is_still_there(self):
        for part, reasons in NOT_WRITTEN.items():
            for rva in reasons:
                self.assertIn(rva, self.parts.get(part, {}), f'{part}: {rva:#x} is gone: take it out of NOT_WRITTEN')

    def test_the_parts_and_the_names_are_read(self):
        self.assertGreater(len(self.parts), 40)
        self.assertGreater(len(self.names), 3000)
        self.assertGreater(sum(map(len, self.parts.values())), 200)

    def test_the_fault_of_24_december_is_seen(self):
        """Two calls of the yards' actions; no place of the trade door went in, and no session with owners ran."""
        table = '(0xb9_ae69, yards::REMOVE), (0xb9_dbde, yards::ABORT), (0xc2_958d, yards::MAKE),'
        rows = 'Spec { rva: 0x41_2d40, offset: 9, len: 5 }, Spec { rva: 0x41_28c0, offset: 9, len: 8 },'
        found = places(table + rows + '// 0x41_000f', {})
        self.assertEqual({rva for rva, size in found.items() if leaves_its_block(rva, size)},
                         {0xb9dbde, 0xc2958d, 0x4128c9})


if __name__ == '__main__':
    unittest.main()
