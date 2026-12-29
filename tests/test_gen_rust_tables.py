"""Check conversion of the committed C data without the game or its symbols."""
import contextlib
import io
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools/dev'))
import gen_rust_tables as tables  # noqa: E402


class RustTableTests(unittest.TestCase):
    def converted(self, header, record, expected, c_key, rust_key):
        text = header.read_text(encoding='utf-8')
        rust = tables.render(header, text)
        records = rust.split(f'    {record} {{\n')[1:]
        self.assertEqual(len(records), expected)
        keys = re.findall(c_key, text, re.MULTILINE)
        self.assertEqual(len(keys), expected)
        self.assertEqual(re.findall(rust_key, rust), keys)
        return records

    def test_solver_sites(self):
        sites = self.converted(tables.SOLVER, 'Site', 2299, r'^    \{(0x\w+)u,', r'call: (0x\w+),')
        self.assertIn('call: 0xb7eab, alloc: 0xb7e8f, ctor: 0x19f0540, size: 0xf0,', sites[0])
        self.assertIn('window: 0xb7e8a, wsize: 38, cat: 3,', sites[0])
        self.assertIn('call: 0xd837a5, alloc: 0x0, ctor: 0xd47ac0, size: 0x18f60,', sites[1862])
        self.assertIn('call: 0x1b2829a, alloc: 0x1b2829a, ctor: 0x0, size: 0xe0,', sites[-1])
        self.assertIn('c"3149ea2f0821fce88fc4b7f07594b17db25b6661d0caba1999dd84043864627b"', sites[-1])

    def test_reciprocal_windows(self):
        windows = self.converted(tables.RECIPROCAL, 'Window', 859, r'^    \{(0x\w+)u,', r'rva: (0x\w+),')
        self.assertIn('rva: 0x7f22f, length: 8, count: 2, digest: 0xf023547fe87036ce,', windows[0])
        self.assertIn('offset: 4, length: 8, kind: 0, rip: 4', windows[770])
        self.assertEqual(windows[429].count('Instruction::EMPTY'), 3)
        self.assertIn('rva: 0x14f70b9, length: 8, count: 2, digest: 0x01b8390d302a9424,', windows[-1])

    def test_ui_entries(self):
        entries = self.converted(tables.GUARD, 'Entry', 315, r'^    \{"(\w+)"', r'name: CText::of\(c"(\w+)"')
        self.assertIn('kind: 0, group: 0, covered: 512, ret: 0,', entries[0])
        self.assertIn('checkonly: -1, prefix: 5, tail: 0x0,', entries[0])
        self.assertIn('bytes: [0x48, 0x89, 0x5c, 0x24, 0x08, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]', entries[0])
        self.assertIn('kind: 0, group: 2, covered: 0, ret: 2,', entries[101])
        self.assertIn('size: 40, strings: 3, checkonly: -1,', entries[101])
        self.assertIn('kind: 1, group: 3,', entries[144])
        self.assertIn('rip: [0x07, 0]', entries[144])
        self.assertIn('kind: 0, group: 13,', entries[284])
        self.assertIn('kind: 0, group: 14, covered: 0, ret: 0,', entries[308])
        self.assertIn('kind: 0, group: 15, covered: 0, ret: 0,', entries[-1])

    def test_check_reports_stale_and_missing_files_without_writing(self):
        self.assertEqual(tables.main(['--check']), 0)
        with tempfile.TemporaryDirectory() as tmp, patch.object(tables, 'RUST', Path(tmp)):
            self.assertEqual(tables.main([]), 0)
            self.assertEqual(tables.main(['--check']), 0)
            first, second, _ = sorted(Path(tmp).rglob('table.rs'))
            first.write_text('stale', encoding='utf-8')
            second.unlink()
            with contextlib.redirect_stderr(io.StringIO()) as errors:
                self.assertEqual(tables.main(['--check']), 1)
            self.assertEqual(errors.getvalue().count('is stale'), 2)
            self.assertEqual(first.read_text(encoding='utf-8'), 'stale')
            self.assertFalse(second.exists())

    def test_reject_truncated_table(self):
        text = tables.RECIPROCAL.read_text(encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'XRCP_WINDOWS'):
            tables.render(tables.RECIPROCAL, '\n'.join(text.splitlines()[:-2] + ['};']))


if __name__ == '__main__':
    unittest.main()
