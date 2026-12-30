"""Check a list of mods with known problems before it goes anywhere (src/lockstep/launcher/known_mods.json; knownmods.py).

    python tools/mods_list.py [FILE]

Says every fault of FILE (default: this version's list), then the lines players would read. For another FILE its number must be
above this version's, or no launcher would take it. Exit code 1 with a fault. It sends nothing anywhere: a list on the release
page is a publication like any other.

The release entry 'mods-list' that holds the file must be marked as a PRE-RELEASE from its first second and stay one. Every
launcher asks GitHub for its 'latest' release (updatecheck.py): were it this entry, whose name is no version, nobody would hear
of a new version any more."""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))
from lockstep.launcher import knownmods  # noqa: E402


def faults(raw, above=0):
    """What is wrong with these bytes as a list, one sentence each ([]: fine)."""
    found = knownmods.read(raw)
    if found is None:
        return ['not a list: not plain JSON, too long, or its number is no day up to now (knownmods.read)']
    out = [f'entry {index + 1} ({entry.get("name") if isinstance(entry, dict) else entry!r}): {why}'
           for index, entry in enumerate(json.loads(raw)['mods']) for why in [knownmods.fault(entry)] if why]
    if found['left_out'] > len(out):
        out.append('a mod stands in it twice, or it has too many entries')
    if above and found['number'] <= above:
        out.append(f'number {found["number"]} is not above {above}, the list that players have')
    return out


def main(argv):
    path = Path(argv[0]) if argv else knownmods.FILE
    raw = path.read_bytes()
    wrong = faults(raw, 0 if path.resolve() == knownmods.FILE.resolve() else knownmods.packaged()['number'])
    for text in wrong:
        print('WRONG: ' + text)
    for entry in (knownmods.read(raw) or {'mods': []})['mods']:
        print(f'{entry["name"]} [{entry["id"]}]: ' + knownmods.line({'id': entry['id']}, {'mods': [entry]}))
    return 1 if wrong else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
