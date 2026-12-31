"""What a player can press that nobody sends (tools/dev/ui_guard_inventory.py REFUSED, LOCAL_CALLS, LOCAL_KEYS).

The guard refuses every function of X4 that changes the world and that no family of ours shares. Until 30 Dec 2026 nothing
said which ones those were: a menu entry that did nothing for anybody (a fleet's lost ships, a formation, Declare war) was
found by a player. Here each one stands in a list with its reason, and a new one is red.

The first class needs our sources alone. The second reads X4's own pages (x4-re/gamelua, X4LAN_X4RE: on the machine that has
them, never in the repository) and is skipped elsewhere: no page may call a function, or offer a key, that no list knows."""
import os
from pathlib import Path
import re
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tests'))
sys.path.insert(0, str(ROOT/'tools/dev'))
from native_text import code  # noqa: E402
import ui_guard_inventory as inv  # noqa: E402

ENGINE = ROOT/'src/native/engine'
X4RE = Path(os.environ.get('X4LAN_X4RE', ROOT.parent/'x4-re'))
PAGES = X4RE/'gamelua/08/ui'
VERDICT = ENGINE/'players/input/pilot_stock/c_kept_verdict.h'


def text(path):
    return code(Path(path).read_text(encoding='utf-8'), True)


def claimed():
    """The names a family claims at its arming, by family, read from the claims' own tables."""
    inventory = [ENGINE/'players/inventory/ui_inventory.h', *sorted((ENGINE/'players/inventory/ui_inventory').glob('*.h'))]
    missions = text(ENGINE/'players/missions/ui_missions/c_shared.h')
    talk = re.search(r'uimis_conv_names\[\w+\]\s*=\s*\{(.*?)\}', missions, re.S).group(1)
    return {
        'faction': re.findall(r'\{\s*"(\w+)",\s*"', text(ENGINE/'players/factions/ui_faction/claims.h')),
        'build': re.findall(r'\{\s*"(\w+)",\s*UIREP_FAMILY_', text(ENGINE/'presentation/ui/menus/ui_build/c_shared.h')),
        'missions': re.findall(r'\{\s*"(\w+)",\s*0x', missions) + re.findall(r'"(\w+)"', talk) + ['RaisePlayerInteractionEvent'],
        'things': re.findall(r'"([A-Z]\w+)"', text(ENGINE/'presentation/ui/menus/ui_compslot/arming.h')),
        'inventory': re.findall(r'\{\s*"([A-Z]\w+)"', ''.join(text(p) for p in inventory)) + ['DropInventory'],
        'foot': re.findall(r'"([A-Z]\w+)"', text(ENGINE/'presentation/ui/replay/pilot_foot_guard.h')),
    }


def unshared():
    """{name: group} of the entries the guard refuses for every player."""
    taken = {name for names in claimed().values() for name in names} | set(inv.TAKEN_BY_LUA.split())
    return {name: group for (_, name), (_, group, covered) in inv.INVENTORY.items()
            if not covered and group != 'reads' and name not in taken}


def key_list(name):
    body = re.search(name + r'\[\]\s*=\s*\{(.*?)\}', text(VERDICT), re.S).group(1)
    return {int(n, 0) for n in re.findall(r'\b0x[0-9a-f]+\b|\b\d+\b', body)}


class RefusedTests(unittest.TestCase):
    def test_every_claims_table_is_read(self):
        # An empty family would call its functions refused: the table moved, and this reader with it.
        counts = {family: len([n for n in names if n in {x for _, x in inv.INVENTORY}]) for family, names in claimed().items()}
        for family, least in {'faction': 40, 'build': 35, 'missions': 14, 'things': 5, 'inventory': 11, 'foot': 1}.items():
            self.assertGreaterEqual(counts[family], least, family)

    def test_what_nobody_sends_stands_in_the_list_with_its_reason(self):
        open_ones = {n: g for n, g in unshared().items() if n not in inv.REFUSED and g not in inv.REFUSED_GROUPS}
        self.assertEqual(open_ones, {}, 'refused for every player, and in no list: share it, or REFUSED with its reason')

    def test_what_is_shared_has_left_the_list(self):
        self.assertEqual(sorted(set(inv.REFUSED) - set(unshared())), [], 'shared by now: take it out of REFUSED')
        for name, reason in inv.REFUSED.items():
            self.assertRegex(reason, r'^(open: |quiet: )\w|^' + re.escape(inv.NO_PAGE) + '$', name)

    def test_what_our_lua_takes_is_really_there(self):
        sources = ''.join((ROOT/f'tools/dev/native_gate_ui_{part}_core.lua').read_text(encoding='utf-8')
                          for part in ('replay', 'build', 'inventory'))
        lines = [re.sub(r'^\s*--.*|\s--\s.*', '', line) for line in sources.splitlines()]
        found = set(re.findall(r"(?:\benv\.|\bC\.|\bstock\.|['{,])([A-Z]\w+)\b", '\n'.join(lines)))
        self.assertEqual(sorted(set(inv.TAKEN_BY_LUA.split()) - found), [])


@unittest.skipUnless(PAGES.is_dir(), "X4's own pages (x4-re/gamelua) not at hand")
class PagesTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.calls, own, cls.options = {}, set(), ''
        for path in sorted(PAGES.rglob('*.lua')):
            page = path.read_text(encoding='utf-8', errors='replace')
            if path.name == 'gameoptions.lua':
                cls.options = page
            page = re.sub(r'--\[\[.*?\]\]|ffi\.cdef\s*\[\[.*?\]\]', '', page, flags=re.S)
            page = re.sub(r'"(?:\\.|[^"\\\n])*"', '""', re.sub(r'--[^\n]*', '', page))
            for m in re.finditer(r'(?<![\w.:])(?:C\.([A-Z]\w+)|([A-Z]\w+)\s*\()', page):
                cls.calls.setdefault(m[1] or m[2], set()).add(path.name)
            own |= set(re.findall(r'\bfunction\s+([A-Z]\w+)\s*\(|\blocal\s+([A-Z]\w+)\b', page))
        cls.own = {name for pair in own for name in pair if name}

    def test_the_reasons_agree_with_the_pages(self):
        for name, reason in inv.REFUSED.items():
            self.assertEqual(reason != inv.NO_PAGE, name in self.calls, name)
        for name in inv.MODS_FFI.split() + inv.MODS_LUA.split():
            self.assertNotIn(name, self.calls)

    def test_no_page_calls_a_function_nobody_looked_at(self):
        known = {name for _, name in inv.INVENTORY} | set(inv.LOCAL_OPEN) | self.own
        new = {name: sorted(pages) for name, pages in self.calls.items()
               if name not in known and not re.fullmatch(inv.READS, name)
               and not any(re.fullmatch(pattern, name) for _, pattern in inv.LOCAL_CALLS)}
        self.assertEqual(new, {}, "X4's pages call it, and no list knows it: one PC's own, or a deed for everybody?")

    def test_every_key_of_the_options_page_is_sorted(self):
        several, order = self.options.split('controlsorder = {', 1)   # one entry for several keys, then the page's own order
        found = re.findall(r'\{ *"(actions|states|ranges)", *(\d+)', order[:order.index('\n}')])
        self.assertGreater(len(found), 200)
        for kind, keys in re.findall(r'\["(actions|states|ranges)"\]\s*=\s*\{([^}]*)\}', several):
            found += [(kind, key) for key in re.findall(r'\b\d+\b', keys)]
        for kind in ('actions', 'states', 'ranges'):
            sorted_ones = key_list('pstk_replay_' + kind) | key_list('pstk_refuse_' + kind)
            local = {int(n) for n in inv.LOCAL_KEYS[kind].split()}
            self.assertEqual({int(n) for k, n in found if k == kind} - sorted_ones - local, set(), kind)
            self.assertEqual(local & sorted_ones, set(), kind)


if __name__ == '__main__':
    unittest.main()
