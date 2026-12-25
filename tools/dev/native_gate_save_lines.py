"""A save's component tags at C speed: the passes of a continue that only follow the component tree.

X4 writes one element per line, so a component is its <component ...> line through the matching </component> line (the
continue's copy relies on it: launcher/milestone.one_player). A pass that needs only that tree (which component sits in
which zone and sector, where the players are) need not walk all of a save's lines in Python, nor build ElementTree
elements of all of them: a 54 MB save is 400 MB of XML in 9.8 M lines and about a million component lines (11 Dec: the
ElementTree pass of session_start.components took 11.8 s of the owner's continue, the lines of one_player's first pass
about as long). Here the save is read in large blocks cut at line ends and one regular expression finds the component
lines in each block; only those come to Python.

A line counts as the lines' passes count it: a component starts on a line that begins (after its indent) with
'<component' and the line's own end tells an empty one ('/>'); a component ends on a line that begins with
'</component>'."""
import gzip
import html
import io
import re

BLOCK = 16 << 20
# a component line: a line end, the indent, the tag (each block of blocks() starts with the line end before its first
# line, so the expression starts with a literal and runs at C speed: '^' with re.M tries every byte, four times slower)
LINE = re.compile(rb'\n[ \t]*<(/?)component\b([^>]*)>([^\n]*)')
ATTR = re.compile(rb'(?<![\w:.-])([\w:.-]+)="([^"]*)"')


def opened(path):
    """The save's bytes: a gzipped save (.gz) through one C buffer (GzipFile's own reads are Python per call)."""
    if str(path).endswith('.gz'):
        return io.BufferedReader(gzip.GzipFile(path, 'rb'), 1 << 20)
    return open(path, 'rb')


def blocks(path, size=BLOCK):
    """The save's bytes in blocks of whole lines, each block led by the line end before its first line (the first one by
    a b'\\n' of its own): LINE finds every line of a block, the first one too."""
    with opened(path) as source:
        rest = b'\n'
        while True:
            data = source.read(size)
            if not data:
                if rest != b'\n':
                    yield rest
                return
            cut = data.rfind(b'\n')
            if cut < 0:
                rest += data
                continue
            yield rest + data[:cut]
            rest = data[cut:]


def shaped(block):
    """The block (a save's first one) is as X4 writes a save: one tag per line (its one exception, the signature line,
    holds two). A save written otherwise (a test's, all on one line) is read with ElementTree by the passes here."""
    return block.count(b'<') <= block.count(b'\n') + 2


def component_lines(path):
    """(closing, attributes, empty) per component line in file order: closing True for a '</component>' line; attributes
    the bytes between '<component' and the tag's '>'; empty True for a component on one line ('/>' at the line's end)."""
    for block in blocks(path):
        for m in LINE.finditer(block):
            if m.group(1):
                if not m.group(2):   # '</component>' itself ('</component x>' is no line of a save)
                    yield True, b'', False
                continue
            yield False, m.group(2), m.group(0).rstrip().endswith(b'/>')


def value(raw):
    """An attribute's value bytes as ElementTree gives it (entities read); None for None."""
    if raw is None:
        return None
    text = raw.decode('utf-8', 'replace')
    return html.unescape(text) if '&' in text else text


def attributes(raw):
    """{name: value} of a tag's attribute bytes, the values as ElementTree gives them."""
    return {k.decode(): value(v) for k, v in ATTR.findall(raw)}


def holder(above):
    """{'in': {id, class, macro, owner}} of the ship or station nearest around a component, {} when none is; above: the
    attributes of the components around it, the outermost first."""
    held = lambda c: c.get('class') == 'station' or (c.get('class') or '').startswith('ship_')
    return next(({'in': {key: c.get(key) for key in ('id', 'class', 'macro', 'owner')}} for c in reversed(above) if held(c)), {})
