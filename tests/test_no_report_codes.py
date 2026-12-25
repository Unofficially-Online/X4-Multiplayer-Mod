"""No tracked file names a player's report or game by its code. 53 of them stood in comments and tests of 0.29.0.3 and
0.29.1, some in files every player gets."""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools/dev'))
import verify_release_checks as checks  # noqa: E402

REAL = 'R' + '-' + 'ABCD'   # put together here, so that this file holds none


class NoReportCodes(unittest.TestCase):
    def test_no_tracked_file_has_one(self):
        found = []
        for path in checks.list_tracked_files(ROOT):
            raw = path.read_bytes()
            if b'R-' not in raw and b'G-' not in raw:
                continue
            text = raw.decode('latin-1')
            found += [f'{path.relative_to(ROOT).as_posix()}:{text.count(chr(10), 0, hit.start()) + 1}'
                      for hit in checks.REPORT_CODE.finditer(text)]
        self.assertEqual(found, [], 'say what was reported, not the code; an invented one for a test goes into '
                                    'verify_release_checks.INVENTED_REPORT_CODES')

    def test_the_form(self):
        for text in (REAL, f'({REAL}: a crash)', f'`{REAL}`/`{REAL}`', f'{REAL}_1', 'G' + '-' + '00' * 8):
            self.assertRegex(text, checks.REPORT_CODE)
        for text in ('R-7KQ2', 'R-XXXX', 'R-[A-Z]{4}', 'R-1000', 'VR' + REAL, REAL + 'E', '-' + REAL, 'G-0123456789abcdef'):
            self.assertNotRegex(text, checks.REPORT_CODE)


if __name__ == '__main__':
    unittest.main()
