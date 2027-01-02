"""The report's words on a picture that does not fit its window (reportsummary.picture_words; the gate's PICTURE_FIT rows)."""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import reportsummary  # noqa: E402


def row(at, step, answer, since=0, pictures=0):
    return (f'[X4LAN] NATIVE_GATE PICTURE_FIT at={at} step={step} wanted=2560x1440 images=2560x1440 surface=1x1 answer={answer} code=0'
            f' since={since} pictures={pictures} told=0 kept=0 makes=1 failed=0 left=0 mode=2 full=1 sync=2 maker=0x106b driver=MoltenVK'
            f' number=10401 card=Apple_M2 lost=0 gamma=1.00\n')


class PictureWords(unittest.TestCase):
    def test_a_picture_that_fits_says_nothing(self):
        self.assertEqual(reportsummary.picture_words(row('start', 1, 'fits') + row('left', 50, 'fits') + row('before', 60, 'fits')), [])

    def test_one_sentence_a_stretch_and_a_round(self):
        text = (row('start', 1, 'fits') + row('answer', 6280, 'no_longer_fits', 6280, 1) + row('minute', 9000, 'no_longer_fits', 6280, 2700)
                + row('start', 1, 'no_longer_fits', 1, 1) + row('minute', 1800, 'no_longer_fits', 1, 1799)
                + row('answer', 2000, 'fits', 1, 1999))
        words = reportsummary.picture_words(text)
        self.assertEqual(len(words), 2)
        self.assertTrue(words[0].startswith('the picture did not fit the window from step 6280 on, 2700 pictures (MoltenVK 10401, Apple_M2;'), words[0])
        self.assertTrue(words[1].startswith('the picture did not fit the window from step 1 to step 2000, 1999 pictures'), words[1])
        self.assertIn('surface 1x1, full screen)', words[0])

    def test_the_analysts_lines_carry_them(self):
        summary = {'x4': {}, 'mod': {}, 'session': {}, 'picture': ['the picture did not fit the window from step 7 on, 9 pictures']}
        self.assertTrue(any(line.startswith('slot 2: the picture did not fit') for line in reportsummary.game_lines({2: summary})))


if __name__ == '__main__':
    unittest.main()
