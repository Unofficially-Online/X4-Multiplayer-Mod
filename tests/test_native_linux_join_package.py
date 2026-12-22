"""Tests for Native Linux ELF64 hot-join save + X4MPJN01 v13 join package output.

Verifies:
1. Source & contract invariants: X4JP stub removed, X4MPJN01 v13 (102 sections) with atomic
   mpjoin/j<T>.x4join + mpjoin/j<T>.xml.gz output matching JoinSender (netdropin.py), and
   LP64 volatile LONG types for created_armed, nav_cadence_active, and world_portable_created.
2. End-to-end binary compatibility: runs the compiled Linux C test harness (test_gate_linux)
   to emit mpjoin/j400.xml.gz + mpjoin/j400.x4join and validates the binary package directly
   with tools/dev/native_gate_join.py:read_package() and native_gate_join_overlays.py checks.
"""
import gzip
import hashlib
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
LINUX = ROOT / 'src/native/engine/linux'
UNIT_BINS = (
    ROOT / '.local/linux-gate/zig/test_gate_linux',
    ROOT / '.local/linux-gate/gcc/test_gate_linux',
)


def _load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _to_wsl(path):
    p = Path(path).resolve()
    return '/mnt/' + p.drive[0].lower() + p.as_posix()[2:]


def _find_unit_bin():
    for p in UNIT_BINS:
        if p.is_file():
            return p
    return None


class NativeLinuxJoinPackageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.ngj = _load_module('ngj_linux_join_test', DEV / 'native_gate_join.py')
        cls.ngjo = _load_module('ngjo_linux_join_test', DEV / 'native_gate_join_overlays.py')

    def test_x4jp_stub_replaced_with_x4mpjn01_v13(self):
        join_h = (LINUX / 'gate_join.h').read_text(encoding='utf-8')
        life_h = (LINUX / 'gate_pilot_lifecycle.h').read_text(encoding='utf-8')
        gate_c = (LINUX / 'gate_linux.c').read_text(encoding='utf-8')

        self.assertNotIn('X4JP', life_h)
        self.assertNotIn('.x4jp', life_h)
        self.assertIn('#include "gate_join.h"', gate_c)
        self.assertIn('#define LX_JOIN_MAGIC "X4MPJN01"', join_h)
        self.assertIn('#define LX_JOIN_PKG_VERSION 13u', join_h)
        self.assertIn('#define LX_JOIN_SECTIONS_V13 102u', join_h)
        self.assertIn('"%s%s%s.xml.gz"', join_h)
        self.assertIn('"%s%s%s.x4join"', join_h)
        self.assertIn('fsync(fd)', join_h)
        self.assertIn('rename(tmp, path)', join_h)

    def test_lp64_interlocked_flags_use_32bit_long(self):
        gate_c = (LINUX / 'gate_linux.c').read_text(encoding='utf-8')
        nav_h = (LINUX / 'gate_nav.h').read_text(encoding='utf-8')
        created_h = (LINUX / 'gate_world_created.h').read_text(encoding='utf-8')

        self.assertIn('static volatile LONG created_armed;', gate_c)
        self.assertNotIn('static volatile long created_armed;', gate_c)
        self.assertIn('static volatile LONG nav_cadence_active;', nav_h)
        self.assertNotIn('static volatile long nav_cadence_active;', nav_h)
        self.assertIn('static volatile LONG world_portable_created;', created_h)
        self.assertNotIn('static volatile long world_portable_created;', created_h)
        self.assertNotIn('#define LONG long', created_h)

    def test_linux_emitted_x4mpjn01_v13_parsed_by_python_validator(self):
        unit = _find_unit_bin()
        if unit is None:
            self.skipTest('built test_gate_linux binary not present under .local/linux-gate/')
        golden = LINUX / 'test_gate_world_golden.txt'
        with tempfile.TemporaryDirectory() as td:
            dump = Path(td)
            if os.name == 'posix':
                env = dict(os.environ, GATE_WORLD_GOLDEN=str(golden), X4_JOIN_TEST_DUMP_DIR=str(dump))
                res = subprocess.run([str(unit)], capture_output=True, text=True, timeout=180, env=env)
            elif os.name == 'nt' and shutil.which('wsl'):
                wsl_unit = _to_wsl(unit)
                wsl_golden = _to_wsl(golden)
                wsl_dump = _to_wsl(dump)
                cmd = [
                    'wsl', '-d', 'Ubuntu-24.04', '-e', 'env',
                    f'GATE_WORLD_GOLDEN={wsl_golden}',
                    f'X4_JOIN_TEST_DUMP_DIR={wsl_dump}',
                    wsl_unit,
                ]
                res = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
            else:
                self.skipTest('Linux or WSL environment required to execute ELF64 test_gate_linux')
            self.assertEqual(res.returncode, 0, f'test_gate_linux failed:\n{res.stdout}\n{res.stderr}')

            mpjoin = dump / 'mpjoin'
            gz_path = mpjoin / 'j400.xml.gz'
            pkg_path = mpjoin / 'j400.x4join'
            self.assertTrue(gz_path.is_file(), f'missing {gz_path}')
            self.assertTrue(pkg_path.is_file(), f'missing {pkg_path}')
            self.assertFalse((mpjoin / 'j400.x4join.tmp').exists(), 'leftover .tmp file')

            gz_bytes = gz_path.read_bytes()
            self.assertEqual(gzip.decompress(gz_bytes), b'<savegame/>')

            parsed = self.ngj.read_package(pkg_path)
            hdr = parsed['header']
            secs = parsed['sections']
            self.assertEqual(hdr['version'], 13)
            self.assertEqual(hdr['sections'], 102)
            self.assertEqual(hdr['tick'], 400)
            self.assertEqual(hdr['slot'], 1)
            self.assertEqual(hdr['save_bytes'], len(gz_bytes))
            self.assertEqual(hdr['save_sha'], hashlib.sha256(gz_bytes).hexdigest())
            self.assertEqual(len(secs['ids']), 2)
            self.assertEqual(len(secs['health']), 1)
            self.assertEqual(len(secs['pose']), 1)
            self.assertEqual(len(secs['attn']), 1)
            self.assertEqual(len(secs['keys']), 1)
            self.assertEqual(len(secs['path']), 2)
            self.assertEqual(secs['lua'], ['grants=v1|-', 'pilot_absent=v1|2|0|2:0:0:0'])
            self.assertEqual(secs['gate']['portable'], self.ngj.portable_digest(secs))

            # Windows/Python joiner overlay checks must all accept the Linux-emitted package cleanly.
            self.ngjo.check_world_table(parsed, 'report')
            self.ngjo.check_world_table(parsed, 'strict')
            cfg_text = (
                'X4LAN_CONFIG.native_gate_pilot_ships = {"0000000000176a13", "0000000000176a74"}\n'
                'X4LAN_CONFIG.native_gate_join = {absent = {2}}\n'
            )
            self.assertEqual(self.ngjo.check_saved_ids(cfg_text, parsed), {'native_gate_pilot_ships': 2})
            self.ngjo.check_lua_state(cfg_text, parsed)


if __name__ == '__main__':
    unittest.main()
