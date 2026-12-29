"""X4 refuses an operand with both '@' (no error when it is not there) and '?' (is it there): "'@' cannot be combined with
'?'". The clause is dropped with one line in the log, and what it guards never runs (md-0296m7-hull-1, 27 Dec 2026: "Hull
damaged." was said to nobody of players 2 to 8 for one such guard). Every script of ours is read here for it."""
from pathlib import Path
import re
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
CLOSES = {'{': '}', '(': ')', '[': ']'}


def operand_end(text, i):
    """The place behind the operand that begins at i: names, dots and what stands in brackets."""
    first = i
    while i < len(text):
        c = text[i]
        if c.isalnum() or c in '_.$':
            i += 1
        elif c == '{' or (c in '([' and i == first):
            depth, close = 0, CLOSES[c]
            while i < len(text):
                depth += (text[i] == c) - (text[i] == close)
                i += 1
                if not depth:
                    break
        else:
            break
    return i


def refused(expression):
    """The operands of an expression that X4 would refuse."""
    bare = re.sub(r"'[^']*'", lambda m: ' ' * len(m.group()), expression)   # not inside a text, but in its {...} keys nothing counts
    ends = [(m.start(), operand_end(bare, m.end())) for m in re.finditer('@', bare)]
    return [expression[a:b + 1] for a, b in ends if bare[b:b + 1] == '?']


class ExpressionTests(unittest.TestCase):
    def test_the_reader_knows_them(self):
        for bad in ('@event.param.$Level?', "not @$a.{$b.{1}}.$c? and $d", "@player.entity.$t.{'$k'}?", '@($a.$b)?', '@$list.{$i}?'):
            self.assertEqual(len(refused(bad)), 1, bad)
        for good in ('@event.param.exists and event.param.$Level?', 'md.$a? and @global.$b.{2}.exists', "@$t.{'$k'} == true", "'what @$a? means'",
                     'not $a.$b? or @$c', '@$a.$b and ($c.$d?)', 'if $a? then @$b else $c'):
            self.assertEqual(refused(good), [], good)

    def test_no_script_of_ours_has_one(self):
        read, found = 0, []
        for path in sorted((ROOT / 'tools/dev').rglob('*.xml')):
            try:
                root = ET.parse(path).getroot()
            except ET.ParseError:
                continue
            read += 1
            for element in root.iter():
                for text in [*element.attrib.values(), element.text or '']:
                    if '@' in text and '?' in text and not text.lstrip().startswith('//'):
                        found += [f'{path.name}: {bad}' for bad in refused(text)]
        self.assertGreater(read, 40)
        self.assertEqual(found, [])


if __name__ == '__main__':
    unittest.main()
