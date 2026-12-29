"""The gate's original-byte view knows every module's code patch (core/gate/view.h; its Rust port
src/native/rust/engine/core/gate/c_api.rs PATCHER_CALLS + originals_restore.rs).

A pin hashed in place (hash_ok) reads X4's bytes only where the view undoes the patch in place. A module that
installs its own bytes and defines <prefix>_overlaps / <prefix>_unpatch_copy, but is missing from the view, makes
every OTHER module's start check over those bytes refuse (15 Dec: the background stage's call at 0x9fe29d, installed
through the patch library, made pilot foot's pin refuse the start on both clients; cache prefetch's rows were missing
too). So: every unpatcher defined anywhere in the engine is in both views, and the patch library's registry is too.
The behaviour (a library site read as X4's through fp_patch_view and hash_ok) is the gate's own test (test_x4_patch.c).
Nothing here runs X4.
"""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
ENGINE = ROOT / 'src/native/engine'
RUST = ROOT / 'src/native/rust/engine'

# Unpatchers that are deliberately not rows of the view, and where they are reached instead.
NOT_ROWS = {
    'fp_registry': None,  # the view's own registry row (checked below)
    'rwarm': (ENGINE / 'determinism/scripts/radar/radar_walk/c_kept_copy.h', 'rwarm_unpatch_copy(source, copy, bytes)'),
    # Three more that stand inside another module's row and are called by it:
    'fa': (ENGINE / 'determinism/float/fp_redirect_win.h', 'fa_unpatch_copy(a, (unsigned char *)copy, bytes);',
           'return fa_overlaps(a, b) || fdr_overlaps(a, b);'),
    'fdr': (ENGINE / 'determinism/float/fp_redirect_win.h', 'fdr_unpatch_copy(a, (unsigned char *)copy, bytes);'),
    'nset': (ENGINE / 'determinism/flight/solver_init.h', 'nset_unpatch_copy(s, copy, bytes);',
             'return nset_overlaps(s, bytes);'),
    'cov': None,  # Linux gate only (linux/gate_coverage.h); core/gate.c does not include it (checked below)
}


def text(path):
    return path.read_text(encoding='utf-8', errors='replace')


def body(source, head):
    start = source.index(head)
    return source[start:source.index('\n}', start)]


def defined():
    names = set()
    for path in ENGINE.rglob('*.[ch]'):
        rel = path.relative_to(ENGINE).as_posix()
        if '/tests/' in rel or rel.startswith(('linux/', 'tests/')) or path.name.startswith('test_'):
            continue
        names.update(re.findall(r'static (?:inline )?void (\w+)_unpatch_copy\(', text(path)))
    for path in RUST.rglob('*.rs'):
        names.update(re.findall(r'\bfn (\w+)_unpatch_copy\(', text(path)))
    return names


class GateViewRows(unittest.TestCase):
    def setUp(self):
        view = text(ENGINE / 'core/gate/view.h')
        self.overlaps = body(view, 'static int fp_patch_overlaps(')
        self.unpatch = body(view, 'static void fp_patch_view(')
        self.rust = text(RUST / 'core/gate/c_api.rs')

    def test_every_unpatcher_is_a_row_of_both_views(self):
        names = defined()
        self.assertGreater(len(names), 30)
        missing = []
        for name in sorted(names):
            if name in NOT_ROWS:
                continue
            if '%s_overlaps(source, bytes)' % name not in self.overlaps:
                missing.append('C fp_patch_overlaps: ' + name)
            if '%s_unpatch_copy(source, copy, bytes);' % name not in self.unpatch:
                missing.append('C fp_patch_view: ' + name)
            if '"%s_unpatch_copy(s, c, n)"' % name not in self.rust or '"%s_overlaps(s, n)"' % name not in self.rust:
                missing.append('Rust PATCHER_CALLS: ' + name)
        self.assertEqual(missing, [])

    def test_patch_library_registry_is_a_row(self):
        self.assertIn('fp_registry_overlaps(source, bytes)', self.overlaps)
        self.assertIn('fp_registry_unpatch_copy(source, copy, bytes);', self.unpatch)
        self.assertIn('x4_patches_installed', text(ENGINE / 'core/gate/view.h'))
        self.assertIn('"fp_registry_overlaps(s, n)"', self.rust)
        self.assertIn('"fp_registry_unpatch_copy(s, c, n)"', self.rust)

    def test_rust_list_count(self):
        start = self.rust.index('const PATCHER_CALLS: [Patcher; PATCHERS] = [')
        calls = self.rust[start:self.rust.index('\n];', start)]
        count = int(re.search(r'pub const PATCHERS: usize = (\d+);', self.rust).group(1))
        self.assertEqual(len(re.findall(r'^\s+\(\|s, n\|', calls, re.M)), count)

    def test_not_rows_are_reached_elsewhere(self):
        for name, place in NOT_ROWS.items():
            if place:
                for call in place[1:]:
                    self.assertIn(call, text(place[0]), name)
        self.assertNotIn('census/coverage.h', text(ENGINE / 'core/gate.c'))


if __name__ == '__main__':
    unittest.main()
