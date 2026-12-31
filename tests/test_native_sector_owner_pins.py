"""What a sector's owner compares byte for byte (src/native/rust/engine/perf/sector_owner: `pin_ok`) is code none of our
other parts writes a jump into: a check of such a function fails in every session in which that part is on. It happened with
X4's PostEvent and the event queues: every test game with owners stopped at step 16. This reads our source; no game runs."""
from pathlib import Path
import re
import unittest

RUST = Path(__file__).resolve().parents[1] / 'src/native/rust'
OWNER = RUST / 'engine/perf/sector_owner'
# The parts that are on beside the owners and take X4's functions at their entries.
HOOKING = ('engine/perf/pipe_events/sites.rs', 'engine/perf/picture/events_lock.rs')
FUNCTION = re.compile(r'(\w+)(?:::proposed)?::(?:function|pin)::(?:\{([^}]*)\}|(\w+))')


def functions():
    """(class, name) -> (first byte, size) of every function among the generated facts."""
    found, inside = {}, []
    text = (RUST / 'x4/src/generated.rs').read_text(encoding='utf-8')
    for token in re.finditer(r'pub mod (\w+) \{|pub const (\w+): Function =\s*Function::new\(0x([0-9a-f]+), 0x([0-9a-f]+)|^( *)\}$',
                             text, re.M):
        module, name, rva, size, end = token.groups()
        if module:
            inside.append((module, len(token.group(0))))
            depth = token.start() - text.rfind('\n', 0, token.start()) - 1
            inside[-1] = (module, depth)
        elif name:
            found[inside[0][0], name] = int(rva, 16), int(size, 16)
        elif inside and inside[-1][1] == len(end):
            inside.pop()
    return found


def named(text, facts):
    """The functions of X4 a file names, by their full names or as it takes them in by `use`."""
    renamed = {new: old for old, new in re.findall(r'\b([a-z]\w*) as ([a-z]\w*)', text)}
    for owner, many, one in FUNCTION.findall(text):
        owner = renamed.get(owner, owner)
        for name in re.findall(r'\w+', many) if many else [one]:
            if (owner, name) in facts:
                yield (owner, name)


def compared(text, facts):
    """The functions a file compares whole: those named where `pin_ok` is, or in a list handed to it."""
    code = text.split('#[cfg(test)]')[0]
    if 'pin_ok' not in code:
        return set()
    short = {name: (owner, name) for owner, name in named(code, facts)}
    return {short[name] for name in re.findall(r'&(?:\w+::)*([A-Z][A-Z0-9_]+)\b', code) if name in short}


def hooked(facts):
    """Where the other parts write their jumps."""
    places = set()
    for file in HOOKING:
        code = (RUST / file).read_text(encoding='utf-8').split('#[cfg(test)]')[0]
        places.update(int(rva, 16) for rva in re.findall(r'\brva: 0x([0-9a-f]+)', code))
        places.update(facts[one][0] for one in named(code, facts))
    return places


class SectorOwnerPins(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.facts = functions()
        cls.places = hooked(cls.facts)

    def clashes(self, text):
        return sorted('%s::%s' % one for one in compared(text, self.facts)
                      if any(self.facts[one][0] <= at < self.facts[one][0] + max(self.facts[one][1], 1) for at in self.places))

    def test_nothing_compared_whole_has_a_jump_of_ours(self):
        seen = 0
        for file in sorted(OWNER.rglob('*.rs')):
            text = file.read_text(encoding='utf-8')
            seen += len(compared(text, self.facts))
            self.assertEqual(self.clashes(text), [], file.name)
        self.assertGreater(seen, 20)

    def test_it_would_have_seen_the_stop_at_step_16(self):
        old = 'use x4::data::event_source::function::POST_EVENT;\nfn install() -> bool { require::pin_ok(&POST_EVENT) }'
        self.assertIn(0x99a3f0, self.places)
        self.assertEqual(self.clashes(old), ['event_source::POST_EVENT'])


if __name__ == '__main__':
    unittest.main()
