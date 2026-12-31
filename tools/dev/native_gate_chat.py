"""Chat between the players: Python reference of the text rules and the wire codec of tools/dev/native_gate_chat_core.lua.

The game runs the Lua; tests compare the two (tests/test_native_gate_chat.py). The section is presentation only and
travels in the input blobs (kind 0x43 of tools/dev/native_gate_inputs.py); see the Lua file's head for the layout.

    python tools/dev/native_gate_chat.py clean "text"
    python tools/dev/native_gate_chat.py encode say NAME TEXT [--id N]      # the parts (section payloads) of one line
    python tools/dev/native_gate_chat.py decode PART [PART ...]             # one line back from its parts
"""
import argparse
import re
import sys

VERSION = 1
WIRE = {'say': 1, 'me': 2, 'name': 3, 'respawn': 4, 'home': 5, 'color': 6}
BODYLESS = ('name', 'respawn', 'home')
WIRE_NAMES = {v: k for k, v in WIRE.items()}
TEXT_CHARS, TEXT_BYTES = 200, 400
NAME_CHARS, NAME_BYTES = 24, 64
PART_HEAD, PART_DATA, PARTS_MAX = 4, 48, 12
HISTORY_KIND = {'say': 1, 'me': 2, 'name': 3, 'joined': 4, 'died': 5, 'respawn': 6, 'color': 7}
HISTORY_NAMES = {v: k for k, v in HISTORY_KIND.items()}
HEX = re.compile(r'(?:[0-9a-f]{2})*')
SPACE = {9, 10, 11, 12, 13, 0x85, 0xa0, 0x2028, 0x2029}
NAME_OUT = {ord(c) for c in ':*[]<>{}()'}
REFERENCE = re.compile(r'\{( *-?[0-9]+ *, *-?[0-9]+ *)\}')   # ASCII digits and spaces, as Lua's %d and the cleaned text


class Refused(ValueError):
    """A refusal; str(error) is the reason token shared with the Lua."""


def codepoints(data):
    """The code points of UTF-8 bytes; a byte that starts no valid sequence is skipped (the Lua's rule, byte by byte)."""
    out, i, n = [], 0, len(data)
    while i < n:
        c = data[i]
        if c < 0x80:
            length, cp = 1, c
        elif 0xc2 <= c <= 0xdf:
            length, cp = 2, c - 0xc0
        elif 0xe0 <= c <= 0xef:
            length, cp = 3, c - 0xe0
        elif 0xf0 <= c <= 0xf4:
            length, cp = 4, c - 0xf0
        else:
            length = None
        ok = length is not None and i + length <= n
        if ok:
            for j in range(1, length):
                b = data[i + j]
                if b < 0x80 or b > 0xbf:
                    ok = False
                    break
                cp = cp * 64 + (b - 0x80)
        if ok and ((length == 3 and (cp < 0x800 or 0xd800 <= cp <= 0xdfff)) or (length == 4 and (cp < 0x10000 or cp > 0x10ffff))):
            ok = False
        if ok:
            out.append(cp)
            i += length
        else:
            i += 1
    return out


def _dropped(cp):
    return (cp < 0x20 or cp == 0x7f or 0x80 <= cp <= 0x9f or 0x200b <= cp <= 0x200f or 0x2028 <= cp <= 0x202e or
            0x2060 <= cp <= 0x206f or cp == 0xfeff or 0xfff9 <= cp <= 0xfffb or 0xe000 <= cp <= 0xf8ff or cp >= 0xf0000 or
            cp % 65536 >= 0xfffe or 0xfdd0 <= cp <= 0xfdef)


def clean(text, chars=TEXT_CHARS, size=TEXT_BYTES, name=False):
    """A line as every client shows it ('' when nothing is left); bytes are read as UTF-8, a str is taken as is."""
    data = text.encode('utf-8', 'surrogatepass') if isinstance(text, str) else bytes(text)
    kept, space = [], True
    for cp in codepoints(data):
        if cp in SPACE or cp == 0x20:
            if not space:
                kept.append(0x20)
                space = True
        elif not _dropped(cp) and not (name and cp in NAME_OUT):
            kept.append(cp)
            space = False
    while kept and kept[-1] == 0x20:
        kept.pop()
    out, used = [], 0
    for cp in kept[:chars]:
        c = chr(cp).encode('utf-8')
        if used + len(c) > size:
            break
        out.append(chr(cp))
        used += len(c)
    s = ''.join(out).rstrip(' ')
    return REFERENCE.sub(r'(\1)', s)


def clean_name(name):
    return clean(name, NAME_CHARS, NAME_BYTES, name=True)


def default_name(slot):
    return f'Player {slot}'


def pct(text):
    """A log row's field as the Lua writes it (bytes outside A-Z a-z 0-9 . _ ~ - as %XX)."""
    return ''.join(chr(b) if re.fullmatch(rb'[A-Za-z0-9._~-]', bytes([b])) else f'%{b:02X}' for b in str(text).encode('utf-8'))


def encode_message(kind, name, text=''):
    if kind not in WIRE:
        raise Refused('kind')
    bodyless = kind in BODYLESS
    name, text = clean_name(name), ('' if bodyless else clean(text))
    if not name:
        raise Refused('name')
    if not bodyless and not text:
        raise Refused('empty')
    n = name.encode('utf-8')
    return bytes([WIRE[kind], len(n)]).hex() + n.hex() + text.encode('utf-8').hex()


def decode_message(text):
    if not isinstance(text, str) or not HEX.fullmatch(text) or len(text) < 4:
        raise Refused('message_length')
    b = bytes.fromhex(text)
    kind = WIRE_NAMES.get(b[0])
    if kind is None:
        raise Refused('message_kind')
    n = b[1]
    if 2 + n > len(b):
        raise Refused('message_length')
    bodyless = kind in BODYLESS
    name, body = clean_name(b[2:2 + n]), clean(b[2 + n:])
    if not name:
        raise Refused('message_name')
    if not bodyless and not body:
        raise Refused('message_empty')
    if bodyless and body:
        raise Refused('message_text')
    return {'kind': kind, 'name': name, 'text': body}


def parts(message_id, message):
    if not isinstance(message_id, int) or not 1 <= message_id <= 255 or not HEX.fullmatch(message) or not message:
        raise Refused('part_field')
    data = 2 * PART_DATA
    count = -(-len(message) // data)
    if count > PARTS_MAX:
        raise Refused('too_long')
    return [f'{VERSION:02x}{message_id:02x}{i:02x}{count:02x}' + message[(i - 1) * data:i * data] for i in range(1, count + 1)]


def decode_part(text):
    if not isinstance(text, str) or not HEX.fullmatch(text):
        raise Refused('encoding')
    b = bytes.fromhex(text)
    if not PART_HEAD + 1 <= len(b) <= PART_HEAD + PART_DATA:
        raise Refused('part_length')
    if b[0] != VERSION:
        raise Refused('chat_version')
    message_id, index, count = b[1], b[2], b[3]
    if message_id < 1 or count < 1 or count > PARTS_MAX or index < 1 or index > count:
        raise Refused('part_field')
    return {'id': message_id, 'index': index, 'count': count, 'data': b[4:].hex()}


def join_parts(payloads):
    """One message's parts (in order) back to the message: {kind, name, text}."""
    first = [decode_part(p) for p in payloads]
    if not first or [p['index'] for p in first] != list(range(1, first[0]['count'] + 1)) or \
            len({(p['id'], p['count']) for p in first}) != 1:
        raise Refused('part_order')
    return decode_message(''.join(p['data'] for p in first))


# Death lines: the Python reference of native_gate_chat_core.lua's K.death_cause / K.death_line (see the Lua for the facts
# and the codes). X4's kill methods in X4.exe's killmethod table order.
KILL = dict(unknown=0, collected=1, collided=2, contextkilled=3, detached=4, dismantled=5, hitbyareadamage=6, hitbybomb=7,
            hitbybullet=8, hitbymine=9, hitbymissile=10, lowattentionattack=11, recycling=12, removed=13, selfdestructed=14,
            suffocated=15, targetpointdiscarded=16, timedout=17, venturecaptured=18, venturekilled=19, weaponswap=20)
DEATH_CODES = ('player', 'pcrash', 'ship', 'crash', 'tide', 'hazard', 'collision', 'air', 'sd', 'killed', 'died')
DEATH_NAME_CHARS, DEATH_NAME_BYTES = 48, 144
TIDE_CLUSTER = 'cluster_500_'
_DEATH_TEXT = re.compile(r'([a-z]+)\|([0-9]?)\|([A-Za-z0-9._~%-]*)\|([A-Za-z0-9._~%-]*)\|([A-Za-z0-9._~%-]*)\|([a-z]+)')


def death_name(text):
    return clean(text or '', DEATH_NAME_CHARS, DEATH_NAME_BYTES)


def tide_name(text):
    text = death_name(text)
    if not text:
        return 'the Tide'
    return 'the ' + text[4:] if text.startswith('The ') and len(text) > 4 else text


def death_cause(f):
    """facts (dict) -> the cause {code, lost, by?, who?, of?, at?}, as K.death_cause."""
    m = f.get('method')
    lost = f.get('lost') is True
    d = {'code': 'died', 'lost': lost}
    by = f.get('by')
    by = by if isinstance(by, int) and not isinstance(by, bool) and 1 <= by <= 8 and not f.get('self') else None
    if m == KILL['selfdestructed']:
        d['code'] = 'sd'
    elif by:
        d['code'], d['by'] = ('pcrash' if m == KILL['collided'] else 'player'), by
    elif f.get('killer') == 'known' and not f.get('self') and death_name(f.get('who')):
        d['code'] = 'crash' if m == KILL['collided'] else 'ship'
        d['who'], d['of'] = death_name(f.get('who')), death_name(f.get('of'))
        short = death_name(f.get('short'))
        if short and d['of'] and len(d['who'].encode()) > len(short.encode()) + 1 and d['who'].startswith(short + ' '):
            rest = d['who'].encode()[len(short.encode()) + 1:].decode()
            d['who'], d['of'] = death_name(d['of'] + ' ' + rest), ''
    elif f.get('killer') == 'gone' and not f.get('self'):
        d['code'] = 'killed'
    elif f.get('tide') and f.get('killer') != 'known' and m in (KILL['hitbyareadamage'], KILL['unknown']):
        d['code'], d['who'] = 'tide', tide_name(f.get('tide_name'))
    elif m == KILL['hitbyareadamage']:
        d['code'], d['at'] = 'hazard', death_name(f.get('at'))
    elif m == KILL['collided']:
        d['code'] = 'collision'
    elif m == KILL['suffocated']:
        d['code'] = 'air'
    return {k: v for k, v in d.items() if v != ''}


def death_line(d, victim, by_name=None):
    """The line as [(text, role)] (role victim, player, name, plain), as K.death_line."""
    s = [(victim, 'victim')]
    code = d['code']

    def killer():
        if code in ('player', 'pcrash'):
            s.append((by_name or default_name(d.get('by') or 0), 'player'))
        else:
            s.append((d.get('who') or '?', 'name'))
            if code == 'ship' and d.get('of'):
                s.extend([(' of ', 'plain'), (d['of'], 'name')])
    if d.get('lost'):
        s.append(("'s ship was destroyed", 'plain'))
        if code in ('player', 'pcrash', 'ship', 'crash', 'tide'):
            s.append((' by ', 'plain'))
            killer()
        return s
    if code in ('player', 'ship', 'tide'):
        s.append((' was killed by ', 'plain'))
        killer()
    elif code in ('pcrash', 'crash'):
        s.append((' crashed into ', 'plain'))
        killer()
    elif code == 'hazard':
        s.append((' was killed by a hazard', 'plain'))
        if d.get('at'):
            s.extend([(' in ', 'plain'), (d['at'], 'name')])
    else:
        s.append(({'collision': ' died in a collision', 'air': ' ran out of air', 'sd': ' was destroyed with their ship',
                   'killed': ' was killed'}.get(code, ' died'), 'plain'))
    return s


def death_plain(segments):
    return ''.join(text for text, _ in segments)


def death_text(d):
    return '|'.join([d['code'], str(d.get('by') or ''), pct(d.get('who') or ''), pct(d.get('of') or ''), pct(d.get('at') or ''),
                     'lost' if d.get('lost') else 'die'])


def death_read(text):
    """K.death_read: the cause back from the history's text, or None."""
    from urllib.parse import unquote_to_bytes
    m = _DEATH_TEXT.fullmatch(text) if isinstance(text, str) else None
    if not m or m[1] not in DEATH_CODES or m[6] not in ('die', 'lost'):
        return None
    d = {'code': m[1], 'lost': m[6] == 'lost'}
    if m[1] in ('player', 'pcrash'):
        if not m[2] or not 1 <= int(m[2]) <= 8:
            return None
        d['by'] = int(m[2])
    elif m[2]:
        return None
    for key, value in (('who', m[3]), ('of', m[4]), ('at', m[5])):
        value = death_name(unquote_to_bytes(value))
        if value:
            d[key] = value
    return d


def history_text(history, names, slots, claims=None):
    """The join package's 'chat' provider text (the Lua's K.history_text); claims: {slot: (colour, strength)}."""
    def le(v, n):
        return v.to_bytes(n, 'little').hex()
    out = [f'{len(history):02x}']
    for e in history:
        text = death_text(e['death']) if e['kind'] == 'died' else e['text']
        name, text = e['name'].encode('utf-8'), text.encode('utf-8')
        out.append(le(e['tick'], 4) + f"{e['slot']:02x}{HISTORY_KIND[e['kind']]:02x}{len(name):02x}" + name.hex() + le(len(text), 2) + text.hex())
    out.append(f'{slots:02x}')
    for k in range(1, slots + 1):
        name = (names.get(k) or '').encode('utf-8')
        out.append(f'{len(name):02x}' + name.hex())
    out.append(f'{slots:02x}')
    for k in range(1, slots + 1):
        out.append('%02x%02x' % ((claims or {}).get(k) or (0, 0)))
    return ''.join(out)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest='command', required=True)
    c = sub.add_parser('clean')
    c.add_argument('text')
    e = sub.add_parser('encode')
    e.add_argument('kind', choices=sorted(WIRE))
    e.add_argument('name')
    e.add_argument('text', nargs='?', default='')
    e.add_argument('--id', type=int, default=1)
    d = sub.add_parser('decode')
    d.add_argument('parts', nargs='+')
    args = parser.parse_args(argv)
    try:
        if args.command == 'clean':
            print(clean(args.text))
        elif args.command == 'encode':
            print('\n'.join(parts(args.id, encode_message(args.kind, args.name, args.text))))
        else:
            print(join_parts(args.parts))
    except Refused as error:
        print('refused', error)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
