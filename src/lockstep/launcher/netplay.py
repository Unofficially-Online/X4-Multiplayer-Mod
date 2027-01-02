"""Netplay on the launcher's side: the Multiplayer page's requests, the state table it draws, and the flow that hosts,
joins or lists games (docs/NETPLAY.md: "The page and the launcher: requests and state", "Starting a game", "VLANs").

Both backends share this module:
- x4ls lobby (netlobby.py): the page runs in the launcher's own X4 (a disposable profile). A request is a row of the
  game's log ([X4LAN] LOBBY REQUEST <text>); the state is lobby/state.lua in the installed extension.
- the Steam-start helper (steamplay.py): the page runs in an X4 Steam started (the player's own profile, where no
  session may run). A request is spelled through named pipes (<pipe>-tbegin, one <pipe>-t<hex digit> per digit of its
  UTF-8 bytes, <pipe>-tend); the state is the answer to every open. A game is hosted or joined there by starting X4 again
  in the disposable profile with the request already chosen (x4ls lobby --request <text>), so the flow below runs in
  x4ls lobby in both cases.

The flow talks to the network through package 2's modules (masterclient, nat, netifs, landisco), imported when first
used and replaced by fakes in the tests, and to its X4 through a backend: make and install the session, the clipboard.
It never runs what another player sent: a joiner gets the session's data and builds its overlay here, with its own
release (netkit.py)."""
from dataclasses import dataclass, field, replace
import importlib
import json
import math
import os
from pathlib import Path
import queue
import random
import re
import socket
import subprocess
import sys
import threading
import time

from . import (armclock, autosavechoice, chatlook, homecode, hoststarts, hostswitches, joinchoice, lastgame, loadingchoice, lobby, mapchoice,
               savereport, session, shop)
from .modname import MOD_NAME

PLAYERS_MIN = 2
PLAYERS_MAX = 8
GAME_NAME_MAX_BYTES = 40      # the LAN announcement's limit for a name (NETPLAY.md, "LAN discovery")
REQUEST_MAX_BYTES = 512       # a longer row is not a request of the page
JOIN_TEXT_MAX = 400           # a pasted join code, invite code or list of addresses
LINES_MAX = 6                 # the page's header has six rows
SAVE_MODS_WAIT_S = 60         # a CONTINUE waits so long for the presses before it (the first look at a mod reads its files)
LINE_MAX_CHARS = 160
ERROR_LINE_MAX_CHARS = 480    # a refusal is shown whole: its end says what to do (the error view breaks it into rows)
GAMES_SHOWN_MAX = 20          # public games the state carries (the master lists up to 100; the page shows a screenful)
LAN_SHOWN_MAX = 10
RELAY_UDP_PORT = 47000        # the host's relay; its TCP lobby listens on the same number (one port since 21 Dec)
LOBBY_TCP_PORT = RELAY_UDP_PORT
GAME_ID = re.compile(r'[A-Za-z0-9_-]{1,64}')
SAVE_ID = re.compile(r'[0-9a-f]{16}')   # CONTINUE: a saved game's save (savedgames.SAVE_ID)
HEX32 = re.compile(r'[0-9a-f]{32}')
KEY_PART = 8   # so much of a name's key tells a friend's launcher whose place he was given (nethost.kept_places)
RETRY_KINDS = ('HOST', 'JOIN', 'JOINCODE', 'JOINGAME', 'JOINLAN')   # a failed one's Try again sends it again (the page's RETRIED)
# Requests without fields. JOIN takes the code from the clipboard; HOST alone is the older page's Host (the kit's own
# session, an invite code); JOIN<k> is a kit server's start picker (lobby.py, steamplay.py).
SIMPLE_REQUESTS = ('BROWSE', 'START', 'READY', 'CANCEL', 'COPY', 'LEAVE', 'JOIN', 'HOST', 'FIREWALL', 'SINGLEPLAYER',
                   'STEAMRESTART', 'OPENLOG', 'OPENSAVES', 'CHANGESAVESDIR', 'RESETSAVESDIR', 'COPYREPORT',
                   'REPORTNOTICE', 'RESTART', 'OPENHOSTREPORTS', 'GETMODS', 'MODPAGE', 'MPPROFILE', 'OPENUPDATE',
                   'CHECKUPDATE', 'CLIP')
SWITCH_REQUESTS = ('SENDALL', 'AUTOREPORT', 'HOSTREPORT', 'REPORTNAME', 'SAVEREPORT', 'LOADING', 'FRAMEGEN', 'WEBMAP', 'NAMETAGS')   # KIND|<0/1>
# CLIP: the page's Join with code was opened: what the clipboard holds (Flow.show_clip, state clip).
# MPPROFILE: the Steam-started X4's 'Restart in the multiplayer profile' (host-norestart): X4 starts again once, on the
# Multiplayer page of its multiplayer profile, with no request: hosting and joining need no restart from there.
# MODS|<folder>,<folder>: the Host form's mods (mods.py): the ones ticked, kept for the next games; MODS| none.
# MOD|<folder>|on or MOD|<folder>|off: one mod turned on or off (the page's form: short, so that a spelled request of a
# Steam-started X4, at most 200 bytes, carries it whatever the number of mods on).
# DLC|<DLC id>|on or DLC|<DLC id>|off: a DLC pack of the next new game hosted here (dlcs.py), kept as the mods are.
# GETMODS|<key>: a joiner's "Accept and join" for the list with that key (state mods_ask, netjoin.mods_accepted). GETMODS alone: the button of a join that ended for its mods: it begins again and asks.
# MODPAGE: the Workshop page, in Steam, of the first mod that is still missing; MODPAGE|<item>: of one on the list a joiner is
# asked about (state mods_ask).
MOD_FOLDER = re.compile(r'[A-Za-z0-9_][A-Za-z0-9_.\- ]{0,79}')
# RESTART: the host's /restart after the session ended or Restart from the last save (rejoin.Watch.restart): every
# player back in the newest save; RESTART|back=N (parse_request): /restart -N, the N-th save of the game, newest first
# REPORT|<names 0/1>|<why>|<note>: the page's Send report (report.py; docs/NETPLAY.md "Problem reports"): names 1 keeps
# the players' chat names in it, why is what prompted it (REPORT_KINDS), note the player's few words. COPYREPORT puts
# the report's code on the clipboard. AUTOREPORT|<0/1>: the page's "Send logs automatically" (after every game; on
# unless the player turns it off, since 0.27.0); REPORTNOTICE: the player has read the page's line about it (no line is
# shown any more: kept for older pages). HOSTREPORT|<0/1>: the page's "Send problem data to the host" (hostreports.py: on
# unless the player turns it off); OPENHOSTREPORTS: the host's folder of the players' records (Explorer).
# LOADING|<0/1>: the Host form's "Dynamic Sector Loading" for the games made or continued here (loadingchoice.py).
# FRAMEGEN|<0/1>: AMD FSR Frame Generation in multiplayer, on again or off, from a page before 0.30 (framegen.py).
# WEBMAP|<0/1>: the page's "Map in the browser", this PC's alone, off unless the player turns it on (mapchoice.py).
# REPORTNAME|<0/1>: the page's "Include username in reports" (on unless the player turns it off: attaches the player's
# display / Steam username to problem reports and preserves usernames in reported logs).
REPORT_KINDS = ('manual', 'error', 'ended', 'desync', 'session')
REPORT_NOTE_MAX_BYTES = 150
AUTO_REPORTS_VARIABLE = 'X4MP_AUTO_REPORTS'   # 0: no automatic reports in this launcher (test rigs), whatever the page says
# 1: on in a test launcher too (a rig that tests reporting, against a test master); unset: installed_launcher decides
TEST_REFUSED_LINE = 'test launcher: automatic report not sent'
RESYNC_LATER_LINE = 'a resync runs: the ended round\'s report has it'   # desync_part (rejoin.resync_running)


def installed_launcher(root=None):
    """Whether this launcher is the players' installed one: its code is a release kit's repo/ folder (release.json
    beside it, no git checkout): the installer's helper.pyw, the Linux and Mac packages. Every other one (a development
    checkout, a tree pushed to a test PC, a playtest kit) is a test launcher: no automatic report by itself
    (X4MP_AUTO_REPORTS=1 turns them on) and never one to a master a release kit's master.json names (auto_refused)."""
    root = Path(root or session.ROOT)
    return root.name == 'repo' and (root.parent / 'release.json').is_file() and not (root / '.git').exists()


def auto_reports_override(environ=None):
    """X4MP_AUTO_REPORTS: False ('0'), True ('1'), None (unset or anything else)."""
    value = (os.environ if environ is None else environ).get(AUTO_REPORTS_VARIABLE, '').strip()
    return {'0': False, '1': True}.get(value)
# The sync view's row for the relay's first differing step in this client's X4 log (native_gate_syncview.lua M.note_out):
# every player's launcher hears of a desync within seconds this way, a joiner's too (Flow.client_line).
SYNCVIEW_OUT = re.compile(r'SYNCVIEW_OUT first=(\d+)(?: compared=(\S+))?(?: mismatches=(\d+))?(?: diverged=(\w+))?'
                          r'(?: digests=(\S+))?')
# The host's own relay (direct and LAN games): its DESYNC notice in relay.log (session.monitor_play's relay_hook).
RELAY_DESYNC = re.compile(r'NATIVE_GATE DESYNC tick=(\d+) .*?first=(\d+)')
# Its peer-to-peer row (native_gate_p2p.py P2pBook.row, every change and 30 s): <i>-<j>=<direct ms or ->/<relayed ms>.
RELAY_P2P_PAIR = re.compile(r' (\d+)-(\d+)=(-|\d+(?:\.\d+)?)/(-|\d+(?:\.\d+)?)(?= )')


def p2p_paths(line, host=1):
    """The relay's NATIVE_GATE P2P row as the page's one word per pair of players (the host's own pairs left out: its
    relay is on its PC): [{'pair': '2-3', 'way': 'direct' | 'via host'}]; direct = a fresh direct path no longer than
    the one through the host. None: not such a row."""
    head = line.find('NATIVE_GATE P2P pairs=')
    if head < 0:
        return None
    out = []
    for i, j, direct, relayed in RELAY_P2P_PAIR.findall(line[head:].split(' first=')[0] + ' '):
        if host in (int(i), int(j)):
            continue
        way = 'direct' if direct != '-' and (relayed == '-' or float(direct) <= float(relayed)) else 'via host'
        out.append({'pair': f'{int(i)}-{int(j)}', 'way': way})
    return out
# The split rule's verdict in this client's X4 log (native_gate_syncview.lua M.note_split, 11 Dec): a split that matched
# again ('healed': the game is in sync) or a real desync ('apart'). The desync report's part 2 (the whole X4 log and the
# census after the split) waits for 'apart'; a healed split keeps part 1 only (the log window with the parts that differed).
SYNCVIEW_SPLIT = re.compile(r'SYNCVIEW_SPLIT kind=(checking|healed|apart|back) start=(\d+) last=(\d+) steps=(\S+)(?: why=(\w+))?')


@dataclass
class DesyncJob:
    """The automatic desync report of one game on this PC (Flow.desync_main): its parts' codes, the census records
    they took, whether the log window around the desync went with them."""
    tick: int
    source: str
    game: dict
    row: dict = field(default_factory=dict)          # the SYNCVIEW_OUT row's fields (compared, mismatches, digests)
    seen_at: float = 0.0
    codes: list = field(default_factory=list)        # the codes of the parts the master took
    queued: list = field(default_factory=list)       # the parts made (queue names), sent or waiting
    census_sent: set = field(default_factory=set)    # the census ticks the parts took
    window_sent: bool = False
    log_sent: dict = field(default_factory=dict)     # client folder -> byte: the whole X4 log a part took up to there
    ips: list = field(default_factory=list)          # the address pseudonyms the parts gave (the game-end report's too)
    state: str = 'waiting'                           # waiting, part1, sent, later, final, off
    verdict: str = ''                                # the split rule's word: '', checking, healed, apart (Flow.split_seen)
    cancel: threading.Event = field(default_factory=threading.Event)   # the game ended: no part made from now on
    idle: threading.Event = field(default_factory=threading.Event)     # no part is being made or sent
# OPENLOG: the page's "Open log folder" (the folder of the launcher's log opens in Explorer: the backend's open_log).
# Requests about how this PC's Steam starts X4 (steamlib.py): STEAMPLAY|1 / STEAMPLAY|0 (the page's switch "Steam's Play
# starts X4 Online"), STEAMRESTART (Steam closes and starts again, so the switch takes effect now), SINGLEPLAYER (X4
# started by Steam's Play through X4 Online starts again in the player's own profile, for single-player).
# X4COPY|steam / X4COPY|gog: which shop's X4 X4 Online plays on a PC that has both (state field x4_copy), from its next
# start on (game.choose_copy).
JOIN_KINDS = ('JOIN', 'JOINCODE', 'JOINGAME', 'JOINLAN')
# What an 8-character join code looks like (NETPLAY.md: XXXX-XXXX, case and dash insensitive). Text of this shape that
# nat.normalize_code refuses is a mistyped code, not a host name.
CODE_SHAPE = re.compile(r'[A-Za-z0-9]{4}-?[A-Za-z0-9]{4}')
# HOST's optional last field: the game's start, a gamestart id (hoststarts.py; without it the launcher's default start).
START_ID = hoststarts.START_ID
X4_PAGE_EVERY_S = 1.0     # how often it is asked whether X4's own Extensions page was used (Flow.watch_x4_page)
HOST_STARTS_WAIT_S = 60   # a HOST waits this long at most for this PC's table of hostable starts (read in a thread)
HOST_LABEL = r'[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?'
HOST_NAME = re.compile(rf'(?=.{{1,253}}$){HOST_LABEL}(?:\.{HOST_LABEL})*\.?')


# ---- requests ----
@dataclass(frozen=True)
class Request:
    """One request of the page: kind is its first field, the others its arguments."""
    kind: str
    public: bool = False
    players: int = 0        # HOST|...: 2..8 (1..7 with drop-in slots); 0 is the older page's HOST (the kit's own session)
    open: int = 0           # HOST|...: drop-in slots, joined while the game runs (players + open <= 8)
    name: str = ''          # HOST|...: the game's name as the host typed it
    start: str = ''         # HOST|...: the game's start (a gamestart id), every player's; '' the launcher's default
    mode: str = ''          # HOST|...: 'coop' (one shared company), 'factions' (every player's own); '' the launcher's default
    seta: str = ''          # HOST|...: SETA by vote, the session's rule ('all', 'majority', 'host', 'off'); '' the default (all)
    others: str = ''        # HOST|...: a galaxy start's other players' start (others=<gamestart>; hoststarts.py); '' its default
    slots: str = ''         # HOST|...: each slot's own start (slots=<k>:<id|host>,...; hoststarts.slot_starts); '' as the others
    relations: str = ''     # HOST|...: own companies' relations ('friendly', 'neutral', 'hostile'); '' the default (friendly)
    p2p: str = ''           # HOST|...: direct connections between players ('on', 'off'); '' the default (netkit.P2P_DEFAULT)
    autosave: str = ''      # HOST|..., CONTINUE: autosave=<off|minutes> (autosavechoice.WORDS); '' as it stood on the page
    text: str = ''          # JOINCODE: what was typed or pasted (a join code, an invite code, addresses)
    game_id: str = ''       # JOINGAME
    index: int = 0          # JOINLAN: the row of the state's lan list, from 1; RESTART: /restart -N's N (0: the newest)
    slot: int = 0           # JOINSLOT (the page sends JOIN<k>): a start of a kit server's running game; KICK: the player;
                            # SLOT: the free slot a joiner takes before the start (9 Dec, slot select);
                            # CONTINUE: the player this PC plays (0: its own in that game, savedgames.own_slot)
    on: bool = False        # STEAMPLAY: the switch's new value; REPORT: the chat names go in
    about: str = ''         # REPORT: what prompted it (REPORT_KINDS)
    save: str = ''          # CONTINUE: the saved game's save (savedgames.py: 16 hex of its SHA-256)
    starts: tuple = ()      # CONTINUE: ((slot, gamestart), ...) each new player's own start (add-player 3, 9 Dec)
    open_slots: tuple = ()  # CONTINUE: the new players' slots joined while the game runs (drop-in), sorted
    mods: bool = False      # CONTINUE: with the mods the host ticked for this save (savemods.py)
    to: int = 0             # MOVE|<slot>|<to>: the host puts the joiner of slot into slot `to` (swap when taken; slotui-1)
    fresh: bool = False     # JOIN*: rejoiner opted to start fresh instead of resuming previous ship/slot (Step 5)
    word: str = field(default='', repr=False)   # LEAVE of the ended page behind a Resync: the host's word (lobby.Request.word)

    @property
    def joins(self):
        return self.kind in JOIN_KINDS


def mod_choice(names, folder, on):
    """The host's mods after MOD|<folder>|on|off: folder added at the end or taken out (at most 32; the rest kept)."""
    kept = [name for name in names if name != folder]
    return (kept + [folder])[:32] if on else kept


def clean_name(text):
    """A game name as the master and the LAN announcement may carry it: printable, no field separator, at most 40 bytes
    of UTF-8 (cut at a character boundary); no braces, backslash or double quote (as player names)."""
    kept = ''.join(ch for ch in str(text) if ch.isprintable() and ch not in '|{}\\"').strip()
    data = kept.encode('utf-8')[:GAME_NAME_MAX_BYTES]
    return data.decode('utf-8', 'ignore').strip()


COMPANY_FIELDS = {'company=shared': 'coop', 'company=own': 'factions'}   # HOST's last field: the session's mode
COMPANY_FIELD = {mode: text for text, mode in COMPANY_FIELDS.items()}
SETA_RULES = ('all', 'majority', 'host', 'off')   # HOST's seta=<rule>: who votes SETA in (session/seta.h, docs/SETA.md)
SETA_FIELDS = {f'seta={rule}': rule for rule in SETA_RULES}
OTHERS_FIELD = re.compile(r'others=([a-z0-9_]{1,64})')   # HOST's others=<gamestart>: a galaxy start's other players' start
SLOTS_FIELD = re.compile(r'slots=([2-8]:(?:[a-z0-9_]{1,64})(?:,[2-8]:[a-z0-9_]{1,64}){0,6})')   # HOST's own start per slot
RELATION_WORDS = ('friendly', 'neutral', 'hostile')   # HOST's relations=<word>: between the own companies (factions)
RELATION_FIELDS = {f'relations={word}': word for word in RELATION_WORDS}
P2P_WORDS = ('on', 'off')   # HOST's p2p=on|off: direct connections between players (netkit.session_with_p2p)
P2P_FIELDS = {f'p2p={word}': word for word in P2P_WORDS}
AUTOSAVE_FIELDS = {f'autosave={word}': word for word in autosavechoice.WORDS}   # HOST's and CONTINUE's


def parse_host(fields):
    """HOST|<public 0/1>|<players>[+<drop-in slots>]|<name>[|<start>][|company=shared|own][|seta=<rule>][|others=<start>]
    [|relations=<word>][|p2p=on|off][|autosave=off|<minutes>] without its kind (others: the other players' start of a galaxy start, a game mod's own: hoststarts.py);
    None when a field is wrong. company: one shared company for the players (coop) or a company of each player's own
    (factions mode: own money, ships, stations, research and relations); without it the launcher's default (coop).
    seta: SETA by vote, the session's rule (all players, a majority, the host alone, or off); without it all.
    relations=friendly|neutral|hostile: between the players' own companies (with company=own; without it friendly).
    p2p=on|off: direct connections between players (each player's inputs also go straight to the others; without it the
    default, netkit.P2P_DEFAULT). The key fields may come in any order.
    Without drop-in slots players is 2..8; with them (1..7 more slots, joined while the game runs) the game may start
    with the host alone, and players + slots is at most 8. start: the gamestart every player starts in (hoststarts.py);
    a request without it (an older page's) hosts the launcher's default start. The page's names have no '|' (typed
    fields lose it), so a last field of a gamestart id's shape is the start; any other text after the players is the
    name, '|' and all (cleaned, as before the start was added)."""
    parts = fields.split('|', 2)
    if len(parts) != 3:
        return None
    mode = seta = others = relations = slots = p2p = autosave = ''
    for _ in range(7):   # the key fields at the end, in any order
        head, bar, last = parts[2].rpartition('|')
        if bar and last.strip() in COMPANY_FIELDS and not mode:
            mode, parts[2] = COMPANY_FIELDS[last.strip()], head
        elif bar and last.strip() in SETA_FIELDS and not seta:
            seta, parts[2] = SETA_FIELDS[last.strip()], head
        elif bar and OTHERS_FIELD.fullmatch(last.strip()) and not others:
            others, parts[2] = OTHERS_FIELD.fullmatch(last.strip()).group(1), head
        elif bar and SLOTS_FIELD.fullmatch(last.strip()) and not slots:
            slots, parts[2] = SLOTS_FIELD.fullmatch(last.strip()).group(1), head
        elif bar and last.strip() in RELATION_FIELDS and not relations:
            relations, parts[2] = RELATION_FIELDS[last.strip()], head
        elif bar and last.strip() in P2P_FIELDS and not p2p:
            p2p, parts[2] = P2P_FIELDS[last.strip()], head
        elif bar and last.strip() in AUTOSAVE_FIELDS and not autosave:
            autosave, parts[2] = AUTOSAVE_FIELDS[last.strip()], head
    if relations and mode != 'factions':
        return None   # relations between companies: own companies only
    named, bar, last = parts[2].rpartition('|')
    start = last.strip() if bar and START_ID.fullmatch(last.strip()) else ''
    name = named if start else parts[2]
    public_text = parts[0]
    players_text, plus, open_text = parts[1].partition('+')
    if public_text not in ('0', '1') or not players_text.isdigit() or (plus and not open_text.isdigit()):
        return None
    players = int(players_text)
    extra = int(open_text) if plus else 0
    if not host_counts_valid(players, extra):
        return None
    return Request('HOST', public=public_text == '1', players=players, open=extra, name=clean_name(name), start=start, mode=mode,
                   seta=seta, others=others, relations=relations, slots=slots, p2p=p2p, autosave=autosave)


CONTINUE_KEYS = {'slot': re.compile(r'slot=([1-8])'), 'players': re.compile(r'players=([2-8])'),
                 'start': re.compile(r'start=([a-z][a-z0-9_]{0,63})'),
                 'starts': re.compile(r'starts=([2-8]:[a-z][a-z0-9_]{0,63}(?:,[2-8]:[a-z][a-z0-9_]{0,63}){0,6})'),
                 'open': re.compile(r'open=([2-8](?:,[2-8]){0,6})'), 'mods': re.compile(r'mods=(1)'),
                 'autosave': re.compile('autosave=(' + '|'.join(autosavechoice.WORDS) + ')')}


def continue_starts(text):
    """CONTINUE's starts=3:GAMESTART,4:GAMESTART as ((3, GAMESTART), (4, GAMESTART)) sorted by slot; None when a slot is
    named twice."""
    pairs = [part.split(':', 1) for part in str(text or '').split(',') if part]
    out = {int(slot): start for slot, start in pairs}
    return tuple(sorted(out.items())) if len(out) == len(pairs) else None


def continue_open(text):
    """CONTINUE's open=3,4 as (3, 4); None when a slot is named twice."""
    slots = [int(part) for part in str(text or '').split(',') if part]
    return tuple(sorted(set(slots))) if len(set(slots)) == len(slots) else None


def parse_continue(fields):
    """CONTINUE|<public 0/1>|<save id>|<name>[|slot=K][|players=N][|start=S][|starts=K:S,..][|open=K,..][|mods=1][|autosave=off|M] without its kind (the page's "Continue a game":
    the game goes on from this PC's save, savedgames.py); None when a field is wrong. This PC plays its own player of that
    game (savedgames.own_slot), or player K with slot=K (x4ls host --continue ID --slot K: a save whose sidecar does not
    say, a test rig). The players are the save's, or N with players=N: more than the save has, and slots past the save's
    are new players (add-player, 9 Dec), who start with start=S (default: the game's own start), or each with its own:
    starts=3:S,4:T (a new slot not named: start=S, else the game's own); open=3,4: those new players join while the game
    runs (a drop-in slot), the others load with everyone. mods=1: with the mods the host ticked for this save
    (savemods.py). The page's names have no '|', so the last fields of key=value
    shape are the key fields (each at most once, in any order)."""
    parts = fields.split('|', 2)
    if len(parts) < 2 or parts[0] not in ('0', '1') or not SAVE_ID.fullmatch(parts[1].strip()):
        return None
    name, given = parts[2] if len(parts) > 2 else '', {}
    while name:
        head, bar, last = name.rpartition('|')
        key = last.strip().split('=', 1)[0]
        found = CONTINUE_KEYS[key].fullmatch(last.strip()) if key in CONTINUE_KEYS and key not in given else None
        if not found:
            break
        given[key] = found.group(1)
        name = head if bar else ''
    starts, opened = continue_starts(given.get('starts')), continue_open(given.get('open'))
    if starts is None or opened is None:
        return None
    return Request('CONTINUE', public=parts[0] == '1', save=parts[1].strip(), name=clean_name(name), slot=int(given.get('slot', 0)),
                   players=int(given.get('players', 0)), start=given.get('start', ''), starts=starts, open_slots=opened,
                   mods='mods' in given, autosave=given.get('autosave', ''))


def continue_starts_text(starts):
    return ','.join(f'{slot}:{start}' for slot, start in starts)


def game_save_head(save):
    """The first MB of an X4 save as text (game.save_head), None when it is none."""
    from . import game
    return game.save_head(save) if save else None


def host_counts_valid(players, extra):
    """players at the start and drop-in slots of a hosted game (parse_host's rule)."""
    if extra == 0:
        return PLAYERS_MIN <= players <= PLAYERS_MAX
    return 1 <= players and 1 <= extra and players + extra <= PLAYERS_MAX


def drop_in_slots(players, extra):
    """The session's open slots for `players` at the start and `extra` drop-in slots: the last ones."""
    return tuple(range(players + 1, players + extra + 1))


def parse_request(text):
    """The page's request text as a Request, or None when it is not one (a request with a bad field is none)."""
    if not isinstance(text, str):
        return None
    text = text.strip()
    if not text or len(text.encode('utf-8')) > REQUEST_MAX_BYTES:
        return None
    if text in ('RESYNC', 'RESYNC|cancel'):   # the host's Resync and Cancel on the session page (rejoin.py)
        return Request('RESYNC', on=text == 'RESYNC')
    if text == 'RESYNC|offer':   # the host's 'Restart from that save' while X4 refuses the resync's save (rejoin.py)
        return Request('RESYNC', on=True, text='offer')
    if text == 'RESYNC|restart':   # the host's bare /restart in a running game: the resync's steps, told as a restart
        return Request('RESYNC', on=True, text='restart')
    if text == 'RESYNC|join':   # the same steps for the friends in the waiting room (letin.py), told as a Hotjoin (joinwords.py)
        return Request('RESYNC', on=True, text='join')
    back = re.fullmatch(r'RESTART\|back=([1-9][0-9]{0,3})', text)   # the host's /restart -N: the N-th save, newest first
    if back:
        return Request('RESTART', index=int(back.group(1)))
    if text in SIMPLE_REQUESTS:
        return Request(text)
    kick = re.fullmatch(r'KICK\|([1-8])', text)   # the host's Remove of a player (its page: lobby or session; never its own slot)
    if kick:
        return Request('KICK', slot=int(kick.group(1)))
    if text.startswith('NAME|'):   # the page's "Your name" (names-1): the name kept for this install; empty: Steam's
        return Request('NAME', text=text[5:])
    if text.startswith('COLOR|'):   # the settings page's "Your colour" (chatlook.py); empty: the one of the player's number
        return Request('COLOR', text=text[6:]) if text[6:] in ('', *chatlook.COLORS) else None
    if text.startswith('CHATKEY|'):   # the page's "Chat key" (chatkeys.py): the keys kept for this install; empty: / and \
        return Request('CHATKEY', text=text[8:])
    if text.startswith('CARD|'):   # the page's "My custom starts": the start this player brings (customstarts.py); empty: none
        raw = text[5:].strip()
        if raw.startswith('start:') and START_ID.fullmatch(raw[6:]):
            return Request('CARD', text=raw)
        return Request('CARD', text=clean_name(raw))
    # the Host form's custom start rules; |on / |off: a player's own faction relations (own companies) allowed or not
    rules = re.fullmatch(r'CARDRULES\|(off|budget|creative)\|(\d{0,12})(?:\|(on|off))?', text)
    if rules:
        return Request('CARDRULES', text=rules.group(1), slot=int(rules.group(2) or 0), relations=rules.group(3) or '')
    move = re.fullmatch(r'MOVE\|([1-8])\|([1-8])', text)   # the host's Move: the joiner of slot 1 into slot 2 (swap; slotui-1)
    if move:
        return Request('MOVE', slot=int(move.group(1)), to=int(move.group(2)))
    allow = re.fullmatch(r'ALLOW\|([1-8])', text)   # the host lets a player take another's company (factions, names-1)
    if allow:
        return Request('ALLOW', slot=int(allow.group(1)))
    letin = re.fullmatch(r'LETIN(?:\|([1-8]))?', text)   # the waiting room (letin.py): now, or this friend of a public game
    if letin:
        return Request('LETIN', slot=int(letin.group(1) or 0))
    way = re.fullmatch(r'JOINWAY\|(safe|fast)', text)   # the Host form's Joining (joinchoice.py)
    if way:
        return Request('JOINWAY', text=way.group(1))
    take = re.fullmatch(r'SLOT\|([1-8])', text)   # a joiner's "Take this slot" before the start (slot select, 9 Dec)
    if take:
        return Request('SLOT', slot=int(take.group(1)))
    legacy_slot = re.fullmatch(r'JOIN([2-8])', text)
    if legacy_slot:
        return Request('JOINSLOT', slot=int(legacy_slot.group(1)))
    kind, _, fields = text.partition('|')
    if kind == 'MODS':
        names = [name.strip() for name in fields.split(',') if name.strip()]
        if len(names) > 32 or not all(MOD_FOLDER.fullmatch(name) for name in names):
            return None
        return Request('MODS', text=','.join(names))
    if kind == 'MOD':
        folder, _, value = fields.rpartition('|')
        if not MOD_FOLDER.fullmatch(folder) or value not in ('on', 'off'):
            return None
        return Request('MOD', text=folder, on=value == 'on')
    if kind == 'DLC':
        from . import dlcs
        name, _, value = fields.partition('|')
        if not dlcs.DLC_ID.fullmatch(name) or value not in ('on', 'off'):
            return None
        return Request('DLC', text=name, on=value == 'on')
    if kind == 'HASDLC':
        from . import dlcs
        return Request('HASDLC', text=fields) if dlcs.said(fields) is not None else None
    if kind == 'SAVESTARTS':
        return Request('SAVESTARTS', text=fields) if SAVE_ID.fullmatch(fields) else None
    if kind == 'SAVEMODS':   # the Continue form asks for the mods of the save it shows
        return Request('SAVEMODS', save=fields) if SAVE_ID.fullmatch(fields) else None
    if kind == 'SAVEMOD':    # SAVEMOD|<save id>|<folder>|on or off: one more mod for the game that goes on from it
        save_id, _, rest = fields.partition('|')
        folder, _, value = rest.rpartition('|')
        if not SAVE_ID.fullmatch(save_id) or not MOD_FOLDER.fullmatch(folder) or value not in ('on', 'off'):
            return None
        return Request('SAVEMOD', save=save_id, text=folder, on=value == 'on')
    if kind == 'HOST':
        return parse_host(fields)
    if kind == 'CONTINUE':
        return parse_continue(fields)
    if kind == 'JOIN':
        start_pick, fresh, ok = parse_join_modifiers(fields)
        if not ok:
            return None
        return Request('JOIN', start=start_pick, fresh=fresh)
    if kind == 'JOINCODE':
        head, start_pick, fresh, ok = split_join_modifiers(fields)
        code = head.strip()
        if not ok or not code or len(code) > JOIN_TEXT_MAX:
            return None
        return Request('JOINCODE', text=code, start=start_pick, fresh=fresh)
    if kind == 'JOINGAME':
        head, start_pick, fresh, ok = split_join_modifiers(fields)
        game_id = head.strip()
        if not ok or not GAME_ID.fullmatch(game_id):
            return None
        return Request('JOINGAME', game_id=game_id, start=start_pick, fresh=fresh)
    if kind == 'STEAMPLAY':
        if fields.strip() not in ('0', '1'):
            return None
        return Request('STEAMPLAY', on=fields.strip() == '1')
    if kind == 'X4COPY':
        return Request('X4COPY', text=fields.strip()) if fields.strip() in shop.NAMES else None
    if kind == 'REPORT':
        names, _, rest = fields.partition('|')
        about, _, note = rest.partition('|')
        if names.strip() not in ('0', '1') or about.strip() not in REPORT_KINDS:
            return None
        if len(note.encode('utf-8')) > 3 * REPORT_NOTE_MAX_BYTES:
            return None
        return Request('REPORT', on=names.strip() == '1', about=about.strip(), text=note.strip())
    if kind in SWITCH_REQUESTS:
        if fields.strip() not in ('0', '1'):
            return None
        return Request(kind, on=fields.strip() == '1')
    if kind == 'GETMODS':   # "Accept and join": for the list with this key (state mods_ask)
        return Request(kind, text=fields) if re.fullmatch(r'[0-9a-f]{12}', fields) else None
    if kind == 'MODPAGE':   # one on the list a joiner is asked about
        return Request(kind, text=fields) if re.fullmatch(r'[0-9]{1,20}', fields) else None
    if kind == 'OPENSAVES':
        save_id = fields.strip()
        if not save_id:
            return Request('OPENSAVES')
        if SAVE_ID.fullmatch(save_id):
            return Request('OPENSAVES', save=save_id)
        return None
    if kind == 'CHANGESAVESDIR':
        chosen = fields.strip()
        if len(chosen) > 512 or any(ord(c) < 32 for c in chosen):
            return None
        return Request('CHANGESAVESDIR', text=chosen)
    if kind == 'JOINLAN':
        head, start_pick, fresh, ok = split_join_modifiers(fields)
        index_text = head.strip()
        if not ok or not index_text.isdigit() or not 1 <= int(index_text) <= LAN_SHOWN_MAX:
            return None
        return Request('JOINLAN', index=int(index_text), start=start_pick, fresh=fresh)
    return None


def parse_join_modifiers(raw):
    """Parse trailing join modifiers 'start=<id>|fresh=1' -> (start, fresh, ok). Fail-closed on bad start/flags."""
    start, fresh = '', False
    parts = [p.strip() for p in str(raw or '').split('|') if p.strip()]
    if not parts:
        return '', False, False
    for part in parts:
        if part.startswith('start='):
            val = part[6:].strip()
            if not START_ID.fullmatch(val):
                return '', False, False
            start = val
        elif part in ('fresh=1', 'fresh=0'):
            fresh = part == 'fresh=1'
        else:
            return '', False, False
    return start, fresh, True


def split_join_modifiers(fields):
    """Split '<head>[|start=<id>][|fresh=1]' -> (head, start, fresh, ok). Plain text without modifiers is unchanged."""
    parts = str(fields or '').split('|')
    head = parts[0]
    if len(parts) == 1:
        return head, '', False, True
    start, fresh, ok = parse_join_modifiers('|'.join(parts[1:]))
    return head, start, fresh, ok


def join_modifier_suffix(request):
    out = ''
    if getattr(request, 'start', ''):
        out += f'|start={request.start}'
    if getattr(request, 'fresh', False):
        out += '|fresh=1'
    return out


def restart_fields(kind, game, seconds):
    """The state fields of a restart notice with Restart now and Cancel (the page's restart view)."""
    if kind not in RESTART_KINDS:
        raise ValueError(f'not a restart kind: {kind!r}')
    return {'quit_after': seconds, 'restart_for': kind, 'restart_game': str(game or '')[:LINE_MAX_CHARS] or None,
            'restart_cancel': True}


def request_text(request):
    """The text of a Request, as the page sends it (parse_request's inverse)."""
    if request.kind == 'HOST' and request.players:
        public = '1' if request.public else '0'
        extra = f'+{request.open}' if request.open else ''
        start = f'|{request.start}' if request.start else ''
        company = f'|{COMPANY_FIELD[request.mode]}' if request.mode in COMPANY_FIELD else ''
        seta = f'|seta={request.seta}' if request.seta in SETA_RULES else ''
        relations = f'|relations={request.relations}' if request.relations in RELATION_WORDS and request.mode == 'factions' else ''
        p2p = f'|p2p={request.p2p}' if request.p2p in P2P_WORDS else ''
        autosave = f'|autosave={request.autosave}' if request.autosave in autosavechoice.WORDS else ''
        return f'HOST|{public}|{request.players}{extra}|{clean_name(request.name)}{start}{company}{seta}{relations}{p2p}{autosave}'
    if request.kind == 'CONTINUE':
        slot = f'|slot={request.slot}' if request.slot else ''
        more = (f'|players={request.players}' if request.players else '') + (f'|start={request.start}' if request.start else '')
        more += f'|starts={continue_starts_text(request.starts)}' if request.starts else ''
        more += f"|open={','.join(map(str, request.open_slots))}" if request.open_slots else ''
        more += '|mods=1' if request.mods else ''
        more += f'|autosave={request.autosave}' if request.autosave in autosavechoice.WORDS else ''
        return f'CONTINUE|{1 if request.public else 0}|{request.save}|{clean_name(request.name)}{slot}{more}'
    if request.kind == 'JOIN':
        return 'JOIN' + join_modifier_suffix(request)
    if request.kind == 'JOINCODE':
        return f'JOINCODE|{request.text}' + join_modifier_suffix(request)
    if request.kind == 'JOINGAME':
        return f'JOINGAME|{request.game_id}' + join_modifier_suffix(request)
    if request.kind == 'JOINLAN':
        return f'JOINLAN|{request.index}' + join_modifier_suffix(request)
    if request.kind == 'JOINSLOT':
        return f'JOIN{request.slot}'
    if request.kind == 'KICK':
        return f'KICK|{request.slot}'
    if request.kind == 'SLOT':
        return f'SLOT|{request.slot}'
    if request.kind == 'MOVE':
        return f'MOVE|{request.slot}|{request.to}'
    if request.kind == 'NAME':
        return f'NAME|{request.text}'
    if request.kind == 'CHATKEY':
        return f'CHATKEY|{request.text}'
    if request.kind == 'COLOR':
        return f'COLOR|{request.text}'
    if request.kind == 'CARD':
        return f'CARD|{request.text}'
    if request.kind == 'CARDRULES':
        return f'CARDRULES|{request.text}|{request.slot or ""}' + (f'|{request.relations}' if request.relations in ('on', 'off') else '')
    if request.kind == 'MODS':
        return f'MODS|{request.text}'
    if request.kind == 'MOD':
        return f"MOD|{request.text}|{'on' if request.on else 'off'}"
    if request.kind == 'DLC':
        return f"DLC|{request.text}|{'on' if request.on else 'off'}"
    if request.kind == 'SAVESTARTS':
        return f'SAVESTARTS|{request.text}'
    if request.kind == 'SAVEMODS':
        return f'SAVEMODS|{request.save}'
    if request.kind == 'SAVEMOD':
        return f"SAVEMOD|{request.save}|{request.text}|{'on' if request.on else 'off'}"
    if request.kind == 'ALLOW':
        return f'ALLOW|{request.slot}'
    if request.kind == 'LETIN':
        return f'LETIN|{request.slot}' if request.slot else 'LETIN'
    if request.kind == 'JOINWAY':
        return f'JOINWAY|{request.text}'
    if request.kind == 'RESYNC':
        if request.text in ('offer', 'restart', 'join'):
            return f'RESYNC|{request.text}'
        return 'RESYNC' if request.on else 'RESYNC|cancel'
    if request.kind == 'RESTART':
        return f'RESTART|back={request.index}' if request.index else 'RESTART'
    if request.kind == 'STEAMPLAY':
        return f'STEAMPLAY|{1 if request.on else 0}'
    if request.kind == 'X4COPY':
        return f'X4COPY|{request.text}'
    if request.kind == 'REPORT':
        return f'REPORT|{1 if request.on else 0}|{request.about}|{request.text}'
    if request.kind in SWITCH_REQUESTS:
        return f'{request.kind}|{1 if request.on else 0}'
    return request.kind


def describe(request):
    """A request for the launcher's log: its kind and fields, nothing but what the page sent (the host's game name and
    a typed code are what the player typed)."""
    if request.kind == 'HOST' and request.players:
        return (f'HOST players={request.players} drop-in={request.open} public={int(request.public)} '
                f'start={request.start or "(default)"} company={request.mode or "(default)"} '
                + (f'seta={request.seta} ' if request.seta else '') + (f'others={request.others} ' if request.others else '')
                + (f'relations={request.relations} ' if request.relations else '')
                + (f'slots={request.slots} ' if request.slots else '')
                + (f'p2p={request.p2p} ' if request.p2p else '') + (f'autosave={request.autosave} ' if request.autosave else '')
                + f'name={request.name!r}')
    if request.kind == 'NAME':
        return 'NAME (the player\'s name, not logged)'
    if request.kind == 'CONTINUE':
        return (f'CONTINUE save={request.save} public={int(request.public)} name={request.name!r}'
                + (f' players={request.players}' if request.players else '') + (f' start={request.start}' if request.start else '')
                + (f' starts={continue_starts_text(request.starts)}' if request.starts else '')
                + (f" open={','.join(map(str, request.open_slots))}" if request.open_slots else '')
                + (f' autosave={request.autosave}' if request.autosave else '')
                + (' with the mods ticked for it' if request.mods else ''))
    if request.kind == 'JOINCODE':
        return f'JOINCODE text={request.text[:80]!r}'
    if request.kind == 'JOINGAME':
        return f'JOINGAME game={request.game_id}'
    if request.kind == 'JOINLAN':
        return f'JOINLAN row={request.index}'
    if request.kind == 'JOINSLOT':
        return f'JOINSLOT slot={request.slot}'
    if request.kind == 'STEAMPLAY':
        return f'STEAMPLAY on={int(request.on)}'
    if request.kind == 'X4COPY':
        return f'X4COPY {request.text}'
    if request.kind == 'REPORT':
        return f'REPORT why={request.about} names={int(request.on)} note={len(request.text)} chars'
    return request.kind


def request_hex(text):
    """A request as a Steam-started page spells it through the helper's pipes (steamplay.TextRequests): the lowercase
    hex of its UTF-8 bytes."""
    return text.encode('utf-8').hex()


def request_from_hex(digits):
    """The request text of spelled hex digits, or None when they are not the hex of UTF-8 text."""
    if not digits or len(digits) % 2 or not re.fullmatch(r'[0-9a-f]+', digits):
        return None
    try:
        return bytes.fromhex(digits).decode('utf-8')
    except UnicodeDecodeError:
        return None


# ---- what a join names ----
@dataclass(frozen=True)
class JoinTarget:
    """What a typed or pasted text names: a join code of the master ('code'), a long LAN invite code ('invite'), host
    addresses ('address'), or nothing usable ('invalid', with the reason for the page)."""
    kind: str
    code: str = ''
    addresses: tuple = ()   # (host, TCP lobby port) pairs, tried in this order
    token: str = ''         # an invite code's token
    why: str = ''


def parse_address(text):
    """'10.20.0.5', '10.20.0.5:47000', 'host.example', 'host.example:47000' -> (host, TCP lobby port), or None. The
    port is the host's lobby (TCP, same port as the UDP relay); without one the default lobby port."""
    host, colon, port_text = text.rpartition(':')
    if not colon:
        host = text
        port_text = ''
    if port_text and (not port_text.isdigit() or not 0 < int(port_text) < 65536):
        return None
    port = int(port_text) if port_text else LOBBY_TCP_PORT
    if session.IPV4.fullmatch(host):
        return host, port
    if HOST_NAME.fullmatch(host) and re.search(r'[A-Za-z]', host):
        return host.rstrip('.'), port
    return None


def join_target(text, normalize_code=None):
    """Classify what a player typed or pasted (NETPLAY.md: the text box takes a join code, a long LAN invite code, or
    an address). normalize_code: nat.normalize_code (None when package 2 is missing: codes are then unknown)."""
    text = (text or '').strip()[:JOIN_TEXT_MAX]
    if not text:
        return JoinTarget('invalid', why='Nothing to join: type or paste a join code, an invite code or an address.')
    invite = lobby.parse_invite(text)
    if invite:
        address, port, token = invite
        return JoinTarget('invite', addresses=((address, port),), token=token)
    code = normalize_code(text) if normalize_code else None
    if code:
        return JoinTarget('code', code=code)
    if CODE_SHAPE.fullmatch(text):
        return JoinTarget('invalid', why=f'{text} is not a join code (codes use 2-9 and A-Z without I and O).')
    addresses = []
    for part in re.split(r'[,;]', text):   # a list of addresses: comma or semicolon; text with spaces is no address
        part = part.strip()
        if not part:
            continue
        address = parse_address(part)
        if address is None:
            return JoinTarget('invalid', why=f'{part[:60]} is neither a join code, an invite code nor an address.')
        addresses.append(address)
    return JoinTarget('address', addresses=tuple(dict.fromkeys(addresses)))


CLIP_ADDRESS = re.compile(r'\b\d{1,3}(?:\.\d{1,3}){3}\b|:\d{2,5}\b')


def clip_kind(text, normalize_code=None):
    """What the clipboard holds for Join with code: ('code', the code), ('invite', ''), ('address', '') or ('none', ''). Any word
    could be a host name: only what looks like an address (numbers with points, a port) is called one."""
    target = join_target(text, normalize_code)
    if target.kind == 'code':
        return 'code', target.code
    if target.kind == 'invite' or target.kind == 'address' and CLIP_ADDRESS.search(text):
        return target.kind, ''
    return 'none', ''


# ---- the state table ----
def clean_value(value):
    """A state value without None entries (the page's Lua table has no use for nil fields)."""
    if isinstance(value, dict):
        return {key: clean_value(item) for key, item in value.items() if item is not None}
    if isinstance(value, (list, tuple)):
        return [clean_value(item) for item in value if item is not None]
    return value


class State:
    """The state table the page draws (NETPLAY.md), and the stamp that tells the page it changed. Thread safe: the flow's
    jobs write it, the backend reads it. Sticky fields (stick) are in every phase's table until they change: what
    belongs to the launcher, not to a phase (steam_play, the Steam switch; host_starts, the Host form's starts)."""

    def __init__(self):
        self.lock = threading.Lock()
        self.stamp = 0
        self.phase = 'idle'
        self.lines = ()
        self.fields = {}
        self.sticky = {}   # fields every state carries (the Steam switch, the Host form's starts), whatever the phase

    def set(self, phase, lines, **fields):
        """A new phase and lines; fields replace the earlier ones (the sticky ones stay, unless named)."""
        lines = self.cut(phase, lines)
        fields = clean_value(fields)
        with self.lock:   # the sticky ones as they are now: one that changes meanwhile (the word on a report) is not put back
            fields = {**self.sticky, **fields}
            if (phase, lines, fields) == (self.phase, self.lines, self.fields):
                return
            self.stamp += 1
            self.phase = phase
            self.lines = lines
            self.fields = fields

    @staticmethod
    def cut(phase, lines):
        limit = ERROR_LINE_MAX_CHARS if phase == 'error' else LINE_MAX_CHARS
        return tuple(str(line)[:limit] for line in lines if line is not None)[:LINES_MAX]

    def say(self, lines, only=None):
        """Other lines, and nothing else: the phase and the fields stay as they are at that moment, not as somebody read them some
        seconds before. only: while the lines are still these."""
        with self.lock:
            lines = self.cut(self.phase, lines)
            if lines == self.lines or (only is not None and self.lines != self.cut(self.phase, only)):
                return
            self.stamp += 1
            self.lines = lines

    def update(self, **fields):
        """Change some fields and keep the phase and lines (players coming, a ping); None takes a field away."""
        with self.lock:
            merged = dict(self.fields)
            for key, value in fields.items():
                if value is None:
                    merged.pop(key, None)
                else:
                    merged[key] = clean_value(value)
            if merged == self.fields:
                return
            self.stamp += 1
            self.fields = merged

    def stick(self, **fields):
        """Fields every state carries from now on (None takes one away), and into the state now."""
        with self.lock:
            for key, value in fields.items():
                if value is None:
                    self.sticky.pop(key, None)
                else:
                    self.sticky[key] = clean_value(value)
        self.update(**fields)

    def view(self):
        """(stamp, phase, lines, fields) as they are now."""
        with self.lock:
            return self.stamp, self.phase, self.lines, dict(self.fields)

    def text(self, stamp=None):
        """The table as the Lua file the page reads (lobby.state_text); stamp: another stamp sequence's number."""
        own_stamp, phase, lines, fields = self.view()
        return lobby.state_text(own_stamp if stamp is None else stamp, phase, lines, **fields)


# ---- package 2's modules ----
class Network:
    """masterclient, nat, netifs and landisco (package 2), imported when first asked for. A module this checkout does
    not have is None, and the flow goes on without it (no master: the LAN lobby). Tests pass fakes by name."""
    NAMES = ('masterclient', 'nat', 'netifs', 'landisco')

    def __init__(self, **modules):
        unknown = set(modules) - set(self.NAMES)
        if unknown:
            raise ValueError(f'unknown network modules: {sorted(unknown)}')
        self.modules = dict(modules)
        self.lock = threading.Lock()

    def get(self, name):
        with self.lock:
            if name not in self.modules:
                try:
                    self.modules[name] = importlib.import_module(f'{__package__}.{name}')
                except ImportError:
                    self.modules[name] = None
            return self.modules[name]


def master_error_types(net):
    """The exceptions a master call may raise: the client's MasterError, and the socket's own."""
    module = net.get('masterclient')
    error = getattr(module, 'MasterError', None) if module else None
    return (error, OSError) if isinstance(error, type) else (OSError,)


def server_client(flow):
    """A client of the lobby server for this flow, which has its address and the module."""
    client = flow.net.get('masterclient').MasterClient(flow.config.master_url)
    client.while_busy, client.on_refused = flow.while_busy, flow.refusals.note
    return client


def no_answer(error):
    """Whether a master call ended without any answer: too late, no route, a connection that broke."""
    return not int(getattr(error, 'status', 0) or 0) and (isinstance(error, OSError) or getattr(error, 'code', '') == 'unreachable')


def error_why(error):
    """The page's text for a master error: its 'why', or the exception's own text."""
    why = getattr(error, 'why', '') or str(error)
    return str(why)[:LINE_MAX_CHARS]


# ---- what the flow hands to its backend ----
@dataclass
class RelayPlan:
    """The relay this PC runs for the session (direct and LAN modes): bound to every interface, sources allowed as the
    host's lobby saw them (allow_from now, allow_file for the ones that check in later; NETPLAY.md "VLANs")."""
    port: int
    token: str
    allow_file: Path
    allow_from: tuple = ()


@dataclass
class SessionStart:
    """Everything the backend needs to load the session: this PC's slot and relay, the common load second, the
    overlay and session save its X4 runs (installed already), and the relay it runs itself (None: the relay is
    elsewhere: on the host's PC, or the master's)."""
    slot: int
    clients: int
    relay_host: str       # the IPv4 address this PC's game sends to
    port: int             # the relay's UDP port
    token: str            # the relay token (32 hex)
    arm_at: int           # the UTC second every client loads at
    overlay: Path
    snapshot: Path
    mode: str             # 'direct', 'relay' or 'lan'
    relay: RelayPlan | None = None
    late: bool = False    # a drop-in slot: this PC joins the running game (hotjoin.hot_join; arm_at is past or unused)
    adaptive: bool = False  # the relay plans the input delay from measured round trips (start_adaptive)
    window: int | None = None  # a drop-in game's measured fixed window k (the master's start: relay.lookahead)
    stand_in: tuple = ()  # a continued game started without these saved players: this PC's relay stands in for them
    host_slot: int = 1    # the slot of the PC that hosts: 1, or in a continued game the player who continued it there
    join_start: str = ''  # per-joiner picked gamestart id (Step 5)
    join_fresh: bool = False  # rejoiner opted to start fresh (Step 5)
    open_slots: tuple = ()  # the session's drop-in slots (this PC's own relay runs the join path for them: start_relay)
    files_port: int = 0   # a late start on a host's own relay: the TCP port of its join files (its lobby); 0: the relay's
    # A slot is a slot (a session with rejoin slots, slots_on): the rejoin slots nobody plays at the Start; this PC's own
    # relay drops them from tick 0 (--gone-at-start) and a player joins them while the game runs.
    gone_at_start: tuple = ()
    # A master game (armclock, X4MP_ARM_CLOCK): seconds this PC's clock is behind the master's, rounded; its gate arms at
    # arm_at - arm_shift by its own clock (local_arm). arm_at stays the master's second: the round's identity.
    arm_shift: int = 0
    path: str = ''        # 'vlan' (direct over virtual LAN) or 'turn' (host local relay bridged through Cloudflare TURN)
    turn_bridge: object = None  # TurnHostBridge kept alive for the session when path == 'turn'
    over: object = None   # a late start of a master game: says whether the game has ended meanwhile (LobbyWatch.over)
    here: tuple = ()      # the slots of those who sit in the lobby as it starts, this PC's own list (nothere.slots)


def local_arm(start):
    """The load second by this PC's clock: what its gate waits for and its page counts down to (arm_at less arm_shift)."""
    arm_at = getattr(start, 'arm_at', None)
    if not isinstance(arm_at, (int, float)) or isinstance(arm_at, bool):
        return arm_at
    shift = getattr(start, 'arm_shift', 0)
    return arm_at - shift if isinstance(shift, int) and not isinstance(shift, bool) else arm_at


def master_arm_shift(game, master_url, load_at, log):
    """The arm shift of a master game's start (armclock.arm_shift), by the master the game's client talks to."""
    client = (game or {}).get('master')
    return armclock.arm_shift(getattr(client, 'base_url', None) or master_url, load_at, log)


@dataclass
class FlowConfig:
    """What the flow plays with. kit: a netkit.Kit; master_url: None for no master (the LAN lobby only)."""
    kit: object
    release: str
    master_url: str | None = None
    port: int = RELAY_UDP_PORT    # the host's port (UDP relay and TCP lobby/files share this port)
    advertise: str = ''           # --bind: the address put into invite codes (the listeners bind 0.0.0.0 all the same)
    load_wait: int = 30           # seconds from the last ready player to the common load (LAN games)
    lan_discovery: bool = True
    mode: str = 'coop'            # a new session's mode and start (netkit.HOST_SESSION_START)
    base_start: str = ''
    # A full game waits for the host's Start (1 Dec); a test rig's host (x4ls lobby --auto, x4ls host) starts it itself.
    auto_start: bool = False
    # A continued game: its Start by itself this many seconds after hosting, with whoever is there and ready (the host alone
    # too); 0: the host's Start (x4ls host --continue ID --start-after S: a rig, or a PC that only holds the game).
    start_after: int = 0
    # The round after a restart after a desync (rejoin.py, netlobby.run): what the old session's job left (its game's
    # code, token, id and secret, the players' names); None in a first round.
    rejoin: dict | None = None
    lane: int = 0                 # this launcher's lane (x4ls lobby --lane): its launcher id is the lane's (Flow.launcher_id)
    # Hosting with the master: the game runs through the server's relay, no port mapping on the router is tried and no
    # reachability probe (x4ls lobby/host --relay-only, or RELAY_ONLY_ENV=1: relay_only). 10 Dec: a host who wanted no
    # router change took a drop-in slot only to get this.
    relay_only: bool = False
    # Hosting a drop-in game with the master: this PC's own relay in direct mode when the master's probe reaches it, the
    # join files from this PC (dropin_direct). On since 27 Dec for every host the probe reaches (DROPIN_DIRECT_ENV=0: the
    # master's relay, as before); this field and the switch's 1 (x4ls lobby/host --drop-in-direct) say it was asked for.
    dropin_direct: bool = False
    # The connection path (16 Dec, on by default): a master game whose host the probe does not reach runs on the host's
    # relay when every joiner reaches the host over a virtual LAN (Hamachi, Radmin, ZeroTier, Tailscale); False (or
    # VLAN_PATH_ENV=0): no virtual-LAN addresses offered, no check-in before the start (vlan_path).
    vlan_path: bool = True
    # A slot is a slot (owner, 11 Dec; hotjoin-2): a game hosted on this PC's own relay (LAN, invite code, direct with
    # the master) is a join game: every slot 2..N may be empty at the Start, drop and be joined (again) while it runs
    # (SLOTS_ENV=1: slots_on). Off by default until the live proof.
    slots: bool = False
    # Seamless hot-join (feat/seamless-hotjoin): unfilled lobby slots up to players_max automatically become dormant
    # open hot-join slots at Start time (absent_mask, zero ships/CPU until enroll_late()). Opt-out via X4MP_AUTO_OPEN=0.
    auto_open: bool = True


RELAY_ONLY_ENV = 'X4MP_RELAY_ONLY'
DROPIN_DIRECT_ENV = 'X4MP_DROPIN_DIRECT'
VLAN_PATH_ENV = 'X4MP_VLAN_PATH'              # 0: no virtual-LAN path (docs/NETPLAY.md "The connection path")
NO_DIRECT_ENV = 'X4MP_NO_DIRECT'              # 1 (tests): host as a PC nobody reaches from outside, no port mapping
NO_TURN_ENV = 'X4MP_NO_TURN'                  # 1: opt out of Cloudflare TURN relay bridge (use master relay directly)
VLAN_ADDRESSES_ENV = 'X4MP_VLAN_ADDRESSES'    # a,b (tests): the virtual-LAN addresses a host offers
SLOTS_ENV = 'X4MP_SLOTS'


def slots_on(config, environ=None):
    """True when this PC hosts its own-relay games as join games (a slot is a slot: FlowConfig.slots or SLOTS_ENV=1)."""
    environ = os.environ if environ is None else environ
    return bool(getattr(config, 'slots', False)) or environ.get(SLOTS_ENV, '').strip() == '1'


# Seamless hot-join (on by default): players may join in the lobby OR drop into any open slot while the game runs.
# Setting DROP_IN_JOINS = False or X4MP_DROP_IN=0 restores lobby-only mode (every player joins before the host starts).
# The host's Resync (the same players back into the continued game) is never refused either way.
DROP_IN_JOINS = True
DROP_IN_ENV = 'X4MP_DROP_IN'   # '0': lobby joins only (opt out); '1': force drop-in joins on
AUTO_OPEN_ENV = 'X4MP_AUTO_OPEN'   # '0': opt out of automatic dormant open slots for unfilled lobby slots
STARTED_LINE = 'This game has already started. In this version players join in the lobby before the host starts.'
DROP_IN_OFF_LINE = 'Drop-in slots are off in this version: every player joins in the lobby before the host starts.'


def drop_in_on(environ=None):
    """True when this launcher offers joins while a game runs (default True; X4MP_DROP_IN=0 or DROP_IN_JOINS=False opts out)."""
    environ = os.environ if environ is None else environ
    raw = environ.get(DROP_IN_ENV, '').strip().lower()
    if raw in ('0', 'off', 'no', 'false'):
        return False
    if raw == '1':
        return True
    return bool(DROP_IN_JOINS)


def auto_open_on(config=None, environ=None):
    """True when unfilled lobby slots automatically become dormant open hot-join slots on Start (zero CPU / zero ships
    spawned until enroll_late()). Disabled when drop-in joins are off, config.auto_open is False, or X4MP_AUTO_OPEN=0."""
    environ = os.environ if environ is None else environ
    if not drop_in_on(environ):
        return False
    if config is not None and getattr(config, 'auto_open', True) is False:
        return False
    return environ.get(AUTO_OPEN_ENV, '').strip().lower() not in ('0', 'off', 'no', 'false')


def dormant_open_slots(players_max, present_slots, existing_open=(), host_slot=1):
    """Slots 1..players_max not occupied by a lobby player become dormant open hot-join slots (never host_slot)."""
    present = {int(k) for k in present_slots} | {int(host_slot)}
    opened = {int(k) for k in (existing_open or ()) if 2 <= int(k) <= players_max and int(k) != host_slot}
    for k in range(2, int(players_max) + 1):
        if k != host_slot and k not in present:
            opened.add(k)
    return tuple(sorted(opened))


# A join game (rejoin slots) runs on this PC's own relay only: the server's relay as deployed does not run rejoin slots.
SLOTS_RELAY_REFUSAL = ('This game lets players join and come back at any time, which needs your PC to run the game '
                       "(direct mode), and the server could not reach your PC's ports.")
SLOTS_RELAY_HELP = ('Open the ports on your router (or allow port mapping) and host again, or host on the LAN / by '
                    'invite code. The server\'s relay takes such games after its next update.')


def dropin_direct(config, environ=None):
    """True when this PC hosts a master game's drop-in slots on its own relay in direct mode, when the master's probe reaches
    it (else the master's relay carries them); never with relay_only. Start alone plays a new game that way: with its Resync
    going to the master's relay instead, a friend who could join before it could not any more (27 Dec)."""
    environ = os.environ if environ is None else environ
    return bool(getattr(config, 'dropin_direct', False)) or environ.get(DROPIN_DIRECT_ENV, '').strip() != '0'


def dropin_direct_asked(config, environ=None):
    """The host asked for it himself, so he says that his PC is reached; by default nobody knows that before the probe."""
    environ = os.environ if environ is None else environ
    return bool(getattr(config, 'dropin_direct', False)) or environ.get(DROPIN_DIRECT_ENV, '').strip() == '1'


def vlan_path(config, environ=None):
    """True unless switched off (FlowConfig.vlan_path False or VLAN_PATH_ENV=0): a master game this PC hosts offers its
    virtual-LAN addresses, a master game this PC joins checks in at them before the start (docs/NETPLAY.md "The
    connection path"; on by default, 16 Dec)."""
    environ = os.environ if environ is None else environ
    if getattr(config, 'vlan_path', True) is False:
        return False
    return environ.get(VLAN_PATH_ENV, '').strip() not in ('0', 'off', 'no', 'false')


RESYNC_NET_ENV = 'X4MP_RESYNC_NET'   # 0: a resync's next round redoes the host's whole network set-up, as before 18 Dec


def resync_net(config=None, environ=None):
    """True unless switched off (FlowConfig.resync_net False or RESYNC_NET_ENV=0): a resync keeps what the session's
    network already has (resync-net, 18 Dec; on by default): the master's restart word off the restart's path
    (netlobby.also_tell), the ended round's report beside the next round (netlobby.game_over), and the port mapping,
    the master's probe and the pings of the round before reused by the next round after one cheap check (netkeep)."""
    environ = os.environ if environ is None else environ
    if getattr(config, 'resync_net', True) is False:
        return False
    return environ.get(RESYNC_NET_ENV, '').strip() not in ('0', 'off', 'no', 'false')


def no_direct(environ=None):
    """A test switch (NO_DIRECT_ENV=1): this PC hosts a master game without asking the router or the master's probe,
    as a PC nobody reaches from outside; unlike relay only the master may still pick the virtual-LAN path."""
    environ = os.environ if environ is None else environ
    return environ.get(NO_DIRECT_ENV, '').strip() == '1'


def vlan_override(environ=None):
    """A test switch (VLAN_ADDRESSES_ENV='a,b'): the virtual-LAN addresses this host offers instead of its adapters'
    (dotted IPv4 only; a site's LAN range is still never offered). None when unset."""
    environ = os.environ if environ is None else environ
    text = environ.get(VLAN_ADDRESSES_ENV)
    if text is None:
        return None
    return [part.strip() for part in text.split(',') if session.IPV4.fullmatch(part.strip())]


def no_turn(environ=None):
    """True when Cloudflare TURN bridging is explicitly disabled (X4MP_NO_TURN=1)."""
    environ = os.environ if environ is None else environ
    return environ.get(NO_TURN_ENV, '').strip() == '1'


def relay_only(config, environ=None):
    """True when this PC hosts master games through the server's relay only (FlowConfig.relay_only or RELAY_ONLY_ENV=1)."""
    environ = os.environ if environ is None else environ
    return bool(getattr(config, 'relay_only', False)) or environ.get(RELAY_ONLY_ENV, '').strip() == '1'


def host_address(config=None):
    """The address a host's lobby and its own relay listen on: every one. A server whose players all come over the lobby
    server's relay listens to its own PC alone: nobody else asks here, and Windows' firewall has nothing to ask about them."""
    from . import netkit
    return '127.0.0.1' if netkit.server_slot() and relay_only(config) else '0.0.0.0'


class Cancelled(Exception):
    """The player cancelled, or the flow ended: a job unwinds and cleans up."""


COMMAND_POLL_S = 0.1   # how often a job waiting for a request looks at its queue and its cancel
LOADING_POLL_S = 0.2
RESTART_NOTICE_S = 4   # the page shows why X4 closes this long before it quits (state field quit_after)
# What a player does where the launcher cannot start X4's Workshop sync itself (workshop.py's text).
MODS_PAGE_LINE = "Open its Workshop page, press Subscribe there, then press Try again."
MODS_ASK_LINE = ('Steam subscribes you to {items} Workshop item{s}. The subscription{s} stay{one}, so X4 can have {them} on in your own games '
                 'too until you unsubscribe. X4 closes, starts once to fetch {them}, and you join by yourself. Your place is kept.')
MODS_HERE_LINE = 'Every mod of this game is on this PC already.'
MODS_CHANGED_LINE = 'The host changed the list. Every mod on it is on this PC already.'
MODS_WARN_LINE = 'Mods marked ! may contain program code. Say yes only if you trust this host.'   # the owner's, 1 Jan 2027
MODS_AGAIN_LINE = 'Press Try again to be asked once more.'
MODS_LATER_LINE = 'Once those are right, join again: you are asked about the others then.'
# The Steam-started X4's notice before it restarts for a host, a join or a continue (docs/NETPLAY.md "Second X4 and
# restart notices"): the page counts down this long with Restart now and Cancel (state fields quit_after, restart_for,
# restart_game, restart_cancel); Cancel keeps X4 (no restart), and the helper starts nothing. 2 s since 0.26.3 (5 s before:
# the 7 Dec playtest found the 5 4 3 2 1 too long after a Host or Continue the player had just pressed).
RESTART_COUNTDOWN_S = 2
RESTART_KINDS = ('host', 'join', 'continue', 'alone', 'profile')

# The common load (9 Dec: no "The game loads in 28 s" any more, the last three seconds only). A player is ready only
# once its X4 shows the Multiplayer page (PAGE_UP_WAIT_S at most after its X4 reached the start menu; the page comes
# some 10-20 s after it): what the old fixed wait (load_wait, 30 s) was for. Once every player says so, the host sets
# the load second LOAD_LEAD_S ahead, rounded up to a whole second (2-3 s): the start reaches a joiner (half a round
# trip, 0.2 s at 400 ms), its launcher writes the session's config (two 0.2 s polls), and its page reads the state
# 'session' (every 20 frames, through the helper's pipe every 40: 1.3 s at 30 frames a second): about 2 s at worst,
# 2 s to spare for the clocks of two PCs. A game with a player that did not say its page is up (an older launcher, a
# page that never came) keeps the long wait: its config may be written before its page (the player would see X4's own
# menu until the load). 13 Dec (fastsync-1): 2 s (2-3 s), was 4 (4-5 s): a player whose config comes after the second
# loads at once when it comes (the probe waits only while the second is ahead), the first common step waits for the
# last player's load anyway (tens of seconds after it), and a PC whose clock is behind loads that much later, never
# earlier than its config: the spare bought nothing but seconds of every load.
LOAD_LEAD_S = 2
PAGE_UP_WAIT_S = 60
COUNTDOWN_S = 3      # the page and the progress window show 3, 2, 1 for the last seconds; before that, no number


def load_second(lead=LOAD_LEAD_S, clock=time.time):
    """The common load's UTC second: at least `lead` seconds from now, a whole second."""
    return int(math.ceil(clock() + lead))


def load_in(arm_at, clock=time.time):
    """The seconds to the load second (the state's load_in, which the page counts down by itself): a fraction, so the
    page's 3, 2, 1 fall on the load second; 0 once it is past."""
    return round(max(0.0, arm_at - clock()), 2)


def loading_line(slot, clients, host=False):
    """The page's first line between the start and the load: no seconds in it (the page counts 3, 2, 1 itself)."""
    return f'Starting the game: you are player {slot} of {clients}' + (', the host.' if host else '.')


# ---- jobs ----
STALL_S = 300        # a hand-over step (HostHandOver, JoinHandOver) without progress this long ends the job (#130)
STALL_POLL_S = 1.0


class Job:
    """One thing the flow does at a time, in its own thread: host a game, join one, or list games. Requests that
    belong to it (START, READY, LEAVE) reach it through commands."""
    replaceable = False   # a browse may give way to another request; a host or a join is cancelled first
    # Seconds a step may go without progress (step, show, update, progress) before the flow gives up on the job and
    # says so on the page; None: no limit (a hosted game waits for its players as long as the host likes).
    stall_limit = None

    def __init__(self, flow, request):
        self.flow = flow
        self.request = request
        self.cancelled = threading.Event()
        self.commands = queue.Queue()
        self.thread = None
        self.cleanups = []   # what to undo when the job ends, latest first
        self.step_text = 'starting'   # what the job does now (step): the log's rows and a stall's message
        self.step_at = time.time()    # when it last moved on (step, show, update, progress)
        self.stalled = False
        self.busy = None              # since when the server refuses this address, and the last refusal (while_busy)
        self.ending = False           # its cleanups run: what they ask is not waited for (while_busy)

    @property
    def net(self):
        return self.flow.net

    @property
    def config(self):
        return self.flow.config

    def start(self):
        self.thread = threading.Thread(target=self.main, name=f'netplay-{type(self).__name__}', daemon=True)
        self.thread.start()
        return self

    def alive(self):
        return self.thread is not None and self.thread.is_alive()

    def cancel(self):
        self.cancelled.set()

    def on_stall(self, action):
        """Run action at once when the stall limit lets this job go (Flow.stalled): its thread may hang for good, so
        what must not wait for its cleanups (leaving the master's game: the slot and the heartbeat) runs from there."""
        self.stall_actions = [*getattr(self, 'stall_actions', ()), action]

    def released(self):
        for action in getattr(self, 'stall_actions', ()):
            try:
                action()
            except Exception as error:   # noqa: BLE001 - every action runs
                self.flow.log(f'netplay: release after the stall failed: {error}')

    def current(self):
        return self.flow.job is self and not self.cancelled.is_set()

    def check(self):
        if self.cancelled.is_set():
            raise Cancelled()

    def wanted(self):
        """Before X4 is closed, restarted or given a session (backend.install_session's check): a cancelled job ends
        here, with one line, and X4 stays as it is (lobbyfix-1, 11 Dec: the owner's Continue, cancelled within 4 s, had
        its preparation run on for 30 s and then closed X4 for the session's restart)."""
        if self.cancelled.is_set():
            if not getattr(self, 'said_cancelled', False):
                self.said_cancelled = True
                self.flow.log(f'netplay: cancelled: X4 stays as it is ({type(self).__name__} '
                              f'{self.request.kind}: nothing installed, no restart)')
            raise Cancelled()

    def sleep(self, seconds):
        """Wait, but not past a cancel."""
        if self.cancelled.wait(seconds):
            raise Cancelled()

    def while_busy(self, seconds):
        """The server refuses this address for the moment and the client's own short waits are over (masterclient.BUSY_WAITS_S):
        waits `seconds` with a word on the page and is True, the request is asked again; False once BUSY_S are over, or for
        a job that ends: its page says how it ended. The page then shows again what it showed."""
        if self.ending or self.cancelled.is_set():
            return False
        now = time.monotonic()
        if self.busy is None or now - self.busy['last'] > BUSY_OVER_S:
            self.busy = {'since': now, 'last': now}
            self.flow.log(f'netplay: the server refuses this address for the moment (too many requests at once): asked again '
                          f'for at most {BUSY_S} s')
        if now - self.busy['since'] >= BUSY_S:
            return False
        lines = self.flow.state.view()[2]
        self.moved()
        if self.current():
            self.flow.state.say(BUSY_LINES)
        self.sleep(seconds)
        self.busy['last'] = time.monotonic()
        self.moved()
        if self.current():
            self.flow.state.say(lines, only=BUSY_LINES)
        return True

    def command(self, timeout=0.0):
        """The next request for this job, or None after timeout seconds; a cancel ends the wait (Cancelled)."""
        deadline = time.time() + timeout
        while True:
            try:
                return self.commands.get_nowait()
            except queue.Empty:
                pass
            self.check()
            left = deadline - time.time()
            if left <= 0:
                return None
            self.cancelled.wait(min(COMMAND_POLL_S, left))

    def step(self, text):
        """The job moves on to `text` (a short phrase the page may show): one row of the launcher's log, and the stall
        limit's clock starts again."""
        self.step_text = text
        self.step_at = time.time()
        self.flow.log(f'netplay: {type(self).__name__}: {text}')

    def moved(self):
        self.step_at = time.time()

    def show(self, phase, *lines, **fields):
        """The page's state, while this job is the flow's."""
        self.moved()
        if self.current():
            known = getattr(self.flow, 'known_mods', None)
            if known is not None and phase in ('hosting', 'waiting'):   # the lobby: every player sees them before the Start
                fields['known_mods'] = known.lobby()
            self.flow.state.set(phase, lines, **fields)

    def update(self, **fields):
        self.moved()
        if self.current():
            self.flow.state.update(**fields)

    ASKS_IN = 'joining'   # the page's phase meanwhile

    def ask_patiently(self, client, question, again=None):
        """question() of the master, asked again while nothing answers (MASTER_ASKS_S); any answer, a refusal too, stands. Only
        for a question that changes nothing there, or that the master takes as the same one when it comes twice.
        again(error, n, seconds): whether another one follows the n-th, which failed after `seconds` (None: no_answer)."""
        usual = getattr(client, 'timeout', None)
        try:
            for n, wait in enumerate(MASTER_ASKS_S, 1):
                self.check()
                client.timeout = wait
                began = time.monotonic()
                try:
                    return question()
                except master_error_types(self.net) as error:
                    goes_on = again(error, n, time.monotonic() - began) if again else no_answer(error)
                    if not goes_on or n == len(MASTER_ASKS_S):
                        raise
                    self.flow.log(f'netplay: the master server did not answer ({error_why(error)}): asking again '
                                  f'({n + 1} of {len(MASTER_ASKS_S)})')
                self.show(self.ASKS_IN, f'The lobby server does not answer yet: asking again, {n + 1} of {len(MASTER_ASKS_S)}.',
                          'Cancel stops it.')   # (the page draws the first line alone)
                self.sleep(MASTER_ASK_GAP_S)
        finally:
            client.timeout = usual

    def progress(self, what, done):
        self.update(progress={'what': what, 'done': round(max(0.0, min(1.0, float(done))), 3)})

    def on_end(self, action):
        """Run action when the job ends (cancelled, failed or done)."""
        self.cleanups.append(action)

    def wait_until_running(self, start, **fields):
        """After the start: 'loading' until the backend has written the session's config (Flow.session_running).
        load_in: the seconds to the load second, which the page counts down by itself once 'session' came (it reads no
        state then): no number before the last COUNTDOWN_S seconds, then 3, 2, 1."""
        while not self.flow.session_started.is_set():
            self.check()
            if self.flow.session_over.is_set():
                return
            left = load_in(local_arm(start)) if isinstance(start.arm_at, (int, float)) else 0
            extra = {'load_in': left} if left > 0 else {}   # the page counts the last seconds 3, 2, 1 from it
            from . import resyncline
            note = self.flow.session_info.get('load_note') or loading_line(start.slot, start.clients)
            self.show('loading', *resyncline.with_line(resyncline.LOADING, note, on=resyncline.round_after(self.config)),
                      **extra, **fields)
            self.sleep(LOADING_POLL_S)

    def page_up(self, wait_s=0.0):
        """True once this PC's X4 shows the Multiplayer page (its first UI state ran the page: the session's config
        written now is read when the page hears 'session'). Waits at most wait_s; False without a backend that can
        tell (a test's), or when the page has not come."""
        finder = getattr(self.flow.backend, 'page_up', None)
        if not callable(finder):
            return False
        try:
            return bool(finder(wait_s, self.check))
        except Cancelled:
            raise
        except Exception as error:   # noqa: BLE001 - not known: the long margin then
            self.flow.log(f'netplay: whether the page is up is not known: {type(error).__name__}: {error}')
            return False

    def watch(self):
        """The stall limit: a step without progress for stall_limit seconds hands the page back to the player with
        what failed (Flow.stalled); the job is cancelled and its thread left to end by itself."""
        while self.thread is not None and self.thread.is_alive() and not self.cancelled.is_set():
            if time.time() - self.step_at > self.stall_limit:
                self.stalled = True
                self.flow.stalled(self)
                return
            self.cancelled.wait(STALL_POLL_S)

    def main(self):
        if self.stall_limit:
            threading.Thread(target=self.watch, name=f'netplay-watch-{type(self).__name__}', daemon=True).start()
        try:
            self.run()
        except Cancelled:
            pass
        except JobFailed as failure:
            self.flow.log(f'netplay: {type(self).__name__} failed at {self.step_text!r}: {" ".join(failure.lines)}')
            self.failing(failure.lines)
            self.flow.failed(self, failure.lines, report=not isinstance(failure, NothingToJoin))
        except SystemExit as error:   # the launcher's own refusals (netkit, session) carry the reason as text
            self.flow.log(f'netplay: {type(self).__name__} failed at {self.step_text!r}: {error}')
            self.flow.failed(self, (str(error),))
        except Exception as error:   # a bug must not leave the page waiting forever
            import traceback
            self.flow.log(f'netplay: {type(self).__name__} failed at {self.step_text!r}: {type(error).__name__}: {error}\n'
                          + traceback.format_exc()[-2000:])
            self.flow.failed(self, (f'Something went wrong in {MOD_NAME}.', "The launcher's log has the details."))
        finally:
            self.ending = True
            for action in reversed(self.cleanups):
                try:
                    action()
                except Exception as error:   # every cleanup runs, whatever the one before did
                    self.flow.log(f'netplay: cleanup failed: {error}')
            self.flow.ended(self)

    def run(self):
        raise NotImplementedError

    def failing(self, lines):
        """A JobFailed is on its way to the page, before the cleanups run (a joiner tells the host why)."""


class JobFailed(Exception):
    """A job ends with lines for the page (phase 'error')."""
    def __init__(self, *lines):
        super().__init__(' '.join(lines))
        self.lines = lines


class NothingToJoin(JobFailed):
    """No code, or not one: the player's slip, said on the page. No problem report is sent of it."""


LAN_SCAN_S = 2.5          # landisco.scan's listening time
BROWSE_REFRESH_S = 10     # the list is asked again this often while the page shows it


class BrowseJob(Job):
    """BROWSE: the public games of the master server and the games announced on the LAN, again every few seconds."""
    replaceable = True

    def run(self):
        self.show('browsing', 'Looking for games...')
        master, master_note = self.flow.master()
        # a LAN scan listens for broadcasts: inbound, which Windows Firewall blocks for a program it has no rule for
        # (the laptop heard nothing with the release's own python.exe, 23 Nov); asked once per BROWSE job
        blocked = firewall_allowed() is False
        logged = None
        while True:
            if callable(getattr(self.flow, 'show_my_cards', None)):
                self.flow.show_my_cards()   # pick up editor saves created while X4 Online stayed open
            if master is None and master_note == MASTER_SILENT:   # asked again at every refresh: it may answer now
                master, master_note = self.flow.master()
            self.flow.show_last_game(master)
            games = self.public_games(master)
            unreachable = games is None or master_note == MASTER_SILENT
            games = games or []
            lan = self.lan_games()
            self.flow.listing = {'games': games, 'lan': lan}
            listed = listing_line(games, lan, self.config.release) + (' (the lobby server cannot be reached)'
                                                                       if unreachable else '')
            if listed != logged:   # what the page is given to draw, once per change (the page notes what it drew)
                logged = listed
                self.flow.log(listed)
            if unreachable:   # 18 Dec: never '0 public games' when the list could not be asked at all
                lines = [*UNREACHABLE_LINES, f'{len(lan)} game(s) on the local network.']
            else:
                lines = [f'{len(games)} public game(s), {len(lan)} on the local network.']
                if master_note:
                    lines.append(master_note)
            if not games and not lan and not unreachable:
                lines.append('Nobody is hosting right now. Host a game, or join with a code.')
            extra = {'firewall': 'blocked'} if blocked and not lan else {}
            self.show('browsing', *lines, games=[game_row(game, self.config.release) for game in games],
                      lan=[lan_row(index, entry, self.config.release) for index, entry in enumerate(lan, 1)], **extra)
            self.command(BROWSE_REFRESH_S)   # BROWSE again asks at once; otherwise the list is asked again after a while

    def public_games(self, master):
        """The master's public games; None when the master was asked and did not answer."""
        if master is None:
            return []
        try:
            games = master.games(self.config.release)
        except master_error_types(self.net) as error:
            self.flow.log(f'netplay: the public list failed: {error_why(error)}')
            return None
        return [game for game in games if isinstance(game, dict) and GAME_ID.fullmatch(str(game.get('game_id', '')))][:GAMES_SHOWN_MAX]

    def lan_games(self):
        landisco = self.net.get('landisco')
        if landisco is None or not self.config.lan_discovery:
            return []
        try:
            found = landisco.scan(LAN_SCAN_S)
        except OSError as error:   # the discovery port is taken (another launcher on this PC listens)
            self.flow.log(f'netplay: no LAN scan: {error}')
            return []
        return [entry for entry in found if isinstance(entry, dict)][:LAN_SHOWN_MAX]


# A join gave up after one question the server did not answer in time (26 Dec: 13 of 26 questions of one player's line ran
# out of time, and the server was there all along). Each of its questions is asked so often, with so long to answer.
MASTER_ASKS_S = (8, 10, 14)
MASTER_ASK_GAP_S = 2.0   # between two: a line that fails at once gets a moment too
# The server refuses an address that asks too often, and several players in one house share it ('slow down'). What the job
# asks is asked again for this long at most (Job.while_busy): the address is heard again as soon as fewer ask at once.
BUSY_S = 240
BUSY_OVER_S = 45         # no refusal for this long: the next one begins a new wait
BUSY_LINES = ('The server is busy: waiting, then asking again...',
              'Several players behind one internet address ask it at once. This goes on by itself; Cancel stops it.')
MASTER_SILENT = 'The master server does not answer: LAN games only.'   # Flow.master's note when it did not answer
UNREACHABLE_LINES = ('The lobby server cannot be reached right now: public games cannot be shown (local network games can).',
                     f"Check this PC's internet connection. If the \"{MOD_NAME}\" icon works, a firewall blocks the mod's "
                     'helper (pythonw.exe): allow it.')


def listing_line(games, lan, release):
    """The browse's log row: how many games the state carries and their names (and which are of another release)."""
    def other(row):
        compatible = row.get('compatible')
        return compatible is False or (compatible is None and row.get('release') not in (None, release))

    def names(rows):
        return ', '.join(clean_name(row.get('name') or '?') + (' (another release)' if other(row) else '')
                         for row in rows[:8]) + (', ...' if len(rows) > 8 else '')
    return (f'netplay: BROWSE: {len(games)} public game(s)' + (f' [{names(games)}]' if games else '')
            + f', {len(lan)} on the LAN' + (f' [{names(lan)}]' if lan else '') + ' in the state')


def game_row(game, release):
    """A public game as the state's games list has it."""
    compatible = game.get('compatible')
    if compatible is None:
        compatible = game.get('release') == release
    runs = game.get('running')   # a running game and its waiting room in one line (master/roomway.py): who plays, who waits
    runs = runs if isinstance(runs, dict) and all(type(runs.get(k)) is int and 0 <= runs[k] <= 99 for k in ('playing', 'waiting')) else None
    return {'id': str(game.get('game_id')), 'name': clean_name(game.get('name') or 'A game'),
            'players': int(game.get('players') or 0), 'max': int(game.get('players_max') or 0),
            'state': str(game.get('state') or 'lobby'), 'compatible': bool(compatible),
            'mode': str(game.get('mode') or '') or None, 'open': int(game.get('open_slots_free') or 0),
            'start': game_start(runs or game), **({'runs': {k: runs[k] for k in ('playing', 'waiting')}} if runs else {})}


def game_start(game):
    """A listed game's start (the master's optional gamestart field), None when it has none or not one of a start id."""
    start = str(game.get('gamestart') or '')
    return start if START_ID.fullmatch(start) else None


def lan_row(index, entry, release):
    """A LAN announcement as the state's lan list has it."""
    return {'index': index, 'name': clean_name(entry.get('name') or 'A LAN game'), 'players': int(entry.get('players') or 0),
            'max': int(entry.get('players_max') or 0), 'compatible': entry.get('release') == release}


# ---- the master's lobby of one game ----
LOBBY_POLL_WAIT_S = 25    # the master's long poll holds an answer this long at most (NETPLAY.md)
LOBBY_RETRY_MAX_S = 10
# What one address may ask is 5 a second (master/limits.py), and several players may sit in one house. A poll that is answered
# at once is not asked again at once: an ended game's always is, for a minute or ten; behind the Start every PC tells its load
# every STEP_EVERY_S, and each of these ends everybody's poll. Before the Start nothing waits, the Start is heard at once.
LOBBY_PAUSE_S = {'started': 1.5, 'ended': 10}
# Before the Start each step of a joiner ends everybody's poll too: eight launchers in one house asked 15 times a second (30
# Dec). Once the server has refused this one (crowded), it looks again after a pause, but not when every joiner is ready:
# then nobody has steps to tell, and the Start is still heard at once.
LOBBY_CROWDED_S = (2, 4)


class Refusals:
    """How often the server refused this launcher as one too many from its address, for the log alone: a row at the first one and
    the number at every Start, 0 too. The short waits write nothing, so a game that came through did not say whether it had met
    one (30 Dec, eight launchers behind one address)."""

    def __init__(self, log):
        self.log, self.count, self.lock = log, 0, threading.Lock()

    def note(self):
        with self.lock:
            self.count += 1
            is_first = self.count == 1
        if is_first:
            self.log('netplay: the server refused a request for the first time (too many at once from this address): asked again')

    def at_start(self):
        """The Start is here; what comes behind it counts for the next one."""
        with self.lock:
            count, self.count = self.count, 0
        self.log(f'netplay: requests refused before this Start (too many at once from this address): {count}')


def crowded(client):
    asked = getattr(client, 'crowded', None)
    return callable(asked) and asked() is True
HEARTBEAT_S = 30          # a game without a heartbeat for 90 s is gone at the master
FORGOTTEN_BEAT_S = 300    # between two beats of a game the server has forgotten (Heartbeat.forgotten)


class LobbyWatch:
    """The master's lobby of one game (players, ready, the start), long-polled in its own thread, so that a job's loop
    never waits 25 s for it. latest() is the newest answer; error the last failure (None after an answer)."""

    def __init__(self, client, game_id, ticket, errors, log=print, wait=LOBBY_POLL_WAIT_S):
        self.client = client
        self.game_id = game_id
        self.ticket = ticket
        self.errors = errors
        self.log = log
        self.wait = wait
        self.lock = threading.Lock()
        self.answer = None
        self.since = 0
        self.error = None
        self.failures = 0
        self.stopped = threading.Event()
        self.thread = threading.Thread(target=self.run, name='netplay-lobby', daemon=True)
        self.thread.start()
        # the master's clock while the lobby runs (armclock: a few timed /health probes; a fake client has none)
        threading.Thread(target=armclock.sharpen, args=(client, self.stopped), name='netplay-clock', daemon=True).start()

    def run(self):
        while not self.stopped.is_set():
            try:
                answer = self.client.lobby(self.game_id, self.ticket, since=self.since, wait=self.wait)
            except self.errors as error:
                with self.lock:
                    self.error = error
                    self.failures += 1
                    pause = min(2 * self.failures, LOBBY_RETRY_MAX_S)
                self.stopped.wait(pause)
                continue
            if not isinstance(answer, dict):
                self.stopped.wait(1)
                continue
            with self.lock:
                self.answer = answer
                self.error = None
                self.failures = 0
                stamp = answer.get('stamp')
                if isinstance(stamp, int) and stamp > self.since:
                    self.since = stamp
            self.stopped.wait(self.pause(answer))

    def pause(self, answer):
        """The seconds before the next poll."""
        joiners = [row for row in answer.get('players') or () if isinstance(row, dict) and not row.get('host')]
        if (answer.get('state') == 'lobby' and crowded(self.client)
                and not all(row.get('ready') is True for row in joiners)):
            return random.uniform(*LOBBY_CROWDED_S)
        return LOBBY_PAUSE_S.get(answer.get('state'), 0)

    def latest(self):
        with self.lock:
            return self.answer

    def gone(self):
        """True when the master no longer knows the game (deleted, or no heartbeat for 90 s)."""
        with self.lock:
            error = self.error
        return error is not None and getattr(error, 'status', 0) == 404

    def over(self):
        """True when the game has ended at the master (its polls say so for a while) or is not known there any longer."""
        return self.gone() or (self.latest() or {}).get('state') == 'ended'

    def removed(self):
        """True when the host removed this player (the master's 403 'removed')."""
        with self.lock:
            error = self.error
        return error is not None and getattr(error, 'code', '') == 'removed'

    def stop(self):
        self.stopped.set()


class Heartbeat:
    """The master's heartbeat of one game (the host's secret) or one player (a ticket), every 30 s in its own thread:
    an upload, a download, an overlay build or X4 starting again takes minutes, and a game without a heartbeat for
    90 s is gone. state() gives (the game's state, the relay's tick) at each beat.

    A server that knew the game and answers 'no such game' has forgotten it: it was started again (26 Dec: the system's
    daily updates did that, and a player's game over their own line went on without it), or this PC was silent too long.
    The log says so once in plain words, on_forgotten() is told, and the server is asked every FORGOTTEN_BEAT_S."""

    def __init__(self, client, game_id, auth, errors, log=print, state=None, interval=HEARTBEAT_S, on_forgotten=None):
        self.client = client
        self.game_id = game_id
        self.auth = auth
        self.errors = errors
        self.log = log
        self.state = state or (lambda: ('lobby', 0))
        self.interval = interval
        self.stopped = threading.Event()
        self.sooner = threading.Event()
        self.beats = 0
        self.answered = time.monotonic()
        self.late = 0.0   # the longest a beat's answer was overdue since the server last took one: so long it heard nothing
        self.answered_at = None   # when the server last answered a beat, with a refusal too (ownline.py)
        self.on_forgotten = on_forgotten
        self.forgotten = False
        self.thread = threading.Thread(target=self.run, name='netplay-heartbeat', daemon=True)
        self.thread.start()

    def every(self, interval):
        """Another period from now on; the wait that runs counts by it too."""
        self.interval = interval
        self.answered, self.late = time.monotonic(), 0.0
        self.sooner.set()

    def moved(self, game_id, auth):
        """The server has the game under another id now (nethost.HostJob.new_code)."""
        self.game_id, self.auth, self.forgotten = game_id, auth, False
        self.sooner.set()

    def turn(self):
        """Waits until the next beat; False when stopped."""
        began = time.monotonic()
        while not self.stopped.is_set():
            left = began + self.period() - time.monotonic()
            if left <= 0:
                return True
            if self.sooner.wait(left):
                self.sooner.clear()
        return False

    def overdue(self):
        """The longest time (s) an answer to a beat came later than it should since the server last took one, the one still
        out included. A beat it takes says that the place is still this player's: what was before counts no more."""
        return max(self.late, time.monotonic() - self.answered - self.period())

    def period(self):
        """The seconds between two beats now: a server that has forgotten the game is asked seldom."""
        return max(self.interval, FORGOTTEN_BEAT_S) if self.forgotten else self.interval

    def run(self):
        while self.turn():
            state, tick = self.state()
            try:
                self.client.heartbeat(self.game_id, self.auth, tick=tick, state=state)
                self.beats += 1
                self.late, self.answered = 0.0, time.monotonic()
                self.answered_at = time.monotonic()
                self.forgotten = False
            except self.errors as error:
                if not self.forgotten:
                    self.log(f'netplay: heartbeat failed: {error_why(error)}')
                if getattr(error, 'status', 0):   # refused, but answered
                    self.late, self.answered = self.overdue(), time.monotonic()
                    self.answered_at = time.monotonic()
                if getattr(error, 'status', 0) == 404 and self.beats and not self.forgotten:
                    self.forget(state)

    def forget(self, state):
        self.forgotten = True
        if state == 'session':
            self.log('netplay: the lobby server does not know this running game any more (it was started again, or did not hear '
                     'from this PC for a while). A game over the host\'s own line or Cloudflare\'s goes on without it; its old code '
                     'is gone')
        if callable(self.on_forgotten):
            self.on_forgotten()

    def stop(self):
        self.stopped.set()
        self.sooner.set()


def player_rows(answer, fallback=()):
    """The players of a lobby answer as the state's players list ({slot, ready, host}). The host's row is Ready (the
    page's waiting room, MULTIPLAYER-PAGE.md: "Player 1 Host · You Ready"): its session is ready while it waits. The
    master counts the host's Start as its ready (NETPLAY.md "Slots and start"), which decides nothing on this side:
    the start's checks count the joiners only (29 Nov, #112: the host's row said "Getting ready")."""
    rows = []
    for player in (answer or {}).get('players') or []:
        if not isinstance(player, dict) or not isinstance(player.get('slot'), int):
            continue
        host = bool(player.get('host'))
        row = {'slot': player['slot'], 'ready': bool(player.get('ready')) or host, 'host': host}
        name = clean_name(player.get('name') or '') if isinstance(player.get('name'), str) else ''
        if name:   # its chat name (a master or LAN host since 9 Dec): the lobby's slot list shows who sits there
            row['name'] = name
        step = clean_step(player.get('step'))
        if step is not None and not host:
            row['step'] = step
        card = clean_name(player.get('card_name') or '') if isinstance(player.get('card_name'), str) else ''
        if card:   # the custom start this player brings (a master since 17 Dec): every lobby row shows its name
            row['card_name'] = card
        rows.append(row)
    rows.sort(key=lambda row: row['slot'])
    from . import playername   # names-1: one name twice in the lobby: "Name (2)", as the chat shows it
    shown = playername.distinct({row['slot']: row['name'] for row in rows if row.get('name')})
    for row in rows:
        if row.get('name'):
            row['name'] = shown.get(row['slot'], row['name'])
    if shown:   # a report made later writes slot-K for these names (report.Scrubber)
        from . import report
        report.note_players({slot: playername.without_suffix(name) for slot, name in shown.items()})
        report.note_players(shown)
    return rows or list(fallback)


def slot_info(names=None, new_slots=(), players_max=0, rows=None, opened=()):
    """The state's slot_info (9 Dec, slot select): [{slot, last, new}] for the lobby's slot list: the chat name of the
    player who last played each slot of a continued game (last), and the slots that are new players (new: a continue with
    more players than the save has). rows ({slot: {start, open}}, nethost.new_slot_rows: add-player 3) give a new
    player's slot its start (a gamestart id) and open (it joins while the game runs). opened: the session's drop-in slots
    (11 Dec: a returning player's slot may be one: its row says open too). [] for a new game."""
    names = {int(k): clean_name(v) for k, v in (names or {}).items() if str(k).isdigit() and isinstance(v, str)}
    rows = {int(k): v for k, v in (rows or {}).items() if str(k).isdigit() and isinstance(v, dict)}
    new = {int(k) for k in new_slots or () if isinstance(k, int)} | set(rows)
    top = max([players_max, *names, *new] or [0])
    out = []
    for slot in range(1, min(top, 8) + 1):
        if names.get(slot) or slot in new:
            entry = {'slot': slot, 'last': names.get(slot) or '', 'new': slot in new and not names.get(slot)}
            row = rows.get(slot) or {}
            if isinstance(row.get('start'), str) and START_ID.fullmatch(row['start']):
                entry['start'] = row['start']
            if row.get('open') is True or slot in set(opened or ()):
                entry['open'] = True
            out.append(entry)
    return out


def merged_slot_info(info, rows, players_max, opened=()):
    """A joiner's slot_info: the host's or master's (names; an older one has none) with the starts and drop-in marks
    its own copy of the session says (nethost.new_slot_rows: add-player 3), so the slots show with the server as deployed."""
    names = {str(e['slot']): e['last'] for e in info or () if isinstance(e, dict) and e.get('last')}
    new = [e['slot'] for e in info or () if isinstance(e, dict) and e.get('new') is True]
    return slot_info(names, new, players_max, rows, opened)


def answer_slot_info(answer, players_max=0):
    """slot_info of a master's lobby answer (its slot_names and new_slots; an older master has neither: [])."""
    answer = answer if isinstance(answer, dict) else {}
    names = answer.get('slot_names') if isinstance(answer.get('slot_names'), dict) else {}
    new = answer.get('new_slots') if isinstance(answer.get('new_slots'), list) else ()
    return slot_info(names, new, players_max)


def host_slot_of(players, default=1):
    """The host's slot among a lobby's player rows (its row says host): 1, or the player who continued the game on its PC."""
    for row in players or ():
        if isinstance(row, dict) and row.get('host') and isinstance(row.get('slot'), int) and 1 <= row['slot'] <= 8:
            return row['slot']
    return default


# A joiner's step on the host's page (docs/NETPLAY.md "Joiner steps and the host's Start"): what the joiner's launcher
# does now, told to the master (POST .../step) or to a LAN host (a {'step': ...} line). The master's lobby answer
# carries it in each player row, with its age (age_s) for the stall hint, and the players who left for X4's restart or
# with an error in 'away' for a few minutes.
STEPS = ('lookup', 'download', 'overlay', 'restart', 'x4', 'load', 'ready', 'error')
MODS_READS, MODS_COMES = 'mods?', 'mods'   # the step 'lookup' with one of these reasons: the player reads the list of the game's mods; they are fetched
STEP_EVERY_S = 1.5        # a step moving on is told at most this often (a new kind of step at once)
STEP_CROWDED = 4          # ... and so many times slower while the server refuses this address (crowded)
STEP_WHY_MAX = 80


def clean_step(value):
    """A step as the page may show it ({what, done, bytes, why, age_s}), or None when it is not one."""
    if not isinstance(value, dict) or value.get('what') not in STEPS:
        return None
    step = {'what': value['what']}
    done = value.get('done')
    if isinstance(done, (int, float)) and not isinstance(done, bool) and 0 <= done <= 1:
        step['done'] = round(float(done), 3)
    amounts = value.get('bytes')
    if (isinstance(amounts, (list, tuple)) and len(amounts) == 2
            and all(isinstance(n, int) and not isinstance(n, bool) and n >= 0 for n in amounts) and amounts[0] <= amounts[1]):
        step['bytes'] = [amounts[0], amounts[1]]
    why = value.get('why')
    if isinstance(why, str) and why.strip():
        step['why'] = ''.join(ch for ch in why if ch.isprintable())[:STEP_WHY_MAX].strip()
    age = value.get('age_s')
    if isinstance(age, int) and not isinstance(age, bool) and age >= 0:
        step['age_s'] = age
    return step


def away_rows(answer):
    """The lobby answer's players who left for X4's restart or with an error: [{slot, step}] (state field away)."""
    rows = []
    for entry in (answer or {}).get('away') or []:
        if isinstance(entry, dict) and isinstance(entry.get('slot'), int) and not isinstance(entry.get('slot'), bool):
            step = clean_step(entry.get('step'))
            if step is not None:
                rows.append({'slot': entry['slot'], 'step': step})
    return rows


class StepSender:
    """A joiner's steps, told to the host's page by send(step): the latest one, a new kind at once and the same kind
    moving on at most every STEP_EVERY_S. In its own thread (a master call must not hold a download), or inline (a LAN
    host's line). A master of an older release (no such path) turns it off; nothing else is ever raised."""

    def __init__(self, send, errors=(OSError,), log=print, inline=False, every=STEP_EVERY_S, clock=time.monotonic,
                 host=False, client=None):
        self.send = send
        self.client = client   # the master's client: steps moving on are told less often while it is refused (crowded)
        self.host = host   # the host's own load step (loadview): a server that refuses it turns this sender off
        self.errors = tuple(errors) or (OSError,)
        self.log = log
        self.inline = inline
        self.every = every
        self.clock = clock
        self.lock = threading.Lock()
        self.wanted = None
        self.sent = None
        self.sent_at = None
        self.off = False
        self.wake = threading.Event()
        self.stopped = threading.Event()
        self.thread = None
        if not inline:
            self.thread = threading.Thread(target=self.run, name='netplay-steps', daemon=True)
            self.thread.start()

    def put(self, what, done=None, amounts=None, why=None):
        step = clean_step({'what': what, 'done': done, 'bytes': list(amounts) if amounts else None, 'why': why})
        if step is None or self.off:
            return
        with self.lock:
            self.wanted = step
        if self.inline:
            self.flush()
        else:
            self.wake.set()

    def flush(self):
        with self.lock:
            step, sent = self.wanted, self.sent
        if step is None or step == sent or self.off:
            return
        now, every = self.clock(), self.every * (STEP_CROWDED if crowded(self.client) else 1)
        if sent is not None and sent['what'] == step['what'] and self.sent_at is not None and now - self.sent_at < every:
            return
        try:
            self.send(step)
        except self.errors as error:
            code = getattr(error, 'code', '')
            if code in ('not_found', 'bad_method') or getattr(error, 'status', 0) == 404:
                self.off = True   # an older master: the host's page shows "Getting ready" as before
                self.log('netplay: this master takes no joiner steps (an older release): the host sees "Getting ready"')
            elif self.host and (code == 'forbidden' or getattr(error, 'status', 0) == 403):
                self.off = True   # the host's own load step (loadview): a server before loadui-1 takes joiners' only
                self.log("netplay: this master takes no host step: the others see the host's load only in a direct game")
            else:
                self.log(f'netplay: the step was not told: {error_why(error)}')
            return
        with self.lock:
            self.sent, self.sent_at = step, now

    def run(self):
        while not self.stopped.is_set():
            self.wake.wait(self.every)
            self.wake.clear()
            self.flush()

    def stop(self):
        """The last step goes out first (a new kind of step is never held back)."""
        if not self.inline:
            self.stopped.set()
            self.wake.set()
            if self.thread is not None:
                self.thread.join(2)
        self.flush()


def resolve_ipv4(host):
    """A relay host as the dotted IPv4 address the gate needs (native_gate_relay_host takes no names). Raises
    JobFailed when the name has no IPv4 address."""
    host = str(host or '')
    if session.IPV4.fullmatch(host):
        return host
    import socket
    try:
        found = socket.getaddrinfo(host, None, socket.AF_INET, socket.SOCK_DGRAM)
    except (OSError, UnicodeError):
        found = []
    for entry in found:
        address = entry[4][0]
        if session.IPV4.fullmatch(address):
            return address
    # no address in the page's line (a video or stream shows it)
    raise JobFailed('The relay\'s address has no IPv4 address this PC can use.')


def checked_start(start):
    """A lobby answer's start ({load_at, relay: {host, port, token}, mode}) checked field by field; JobFailed when a
    value could not go into the game's config as it is (a token is 32 hex, a port 1..65535)."""
    relay = start.get('relay') if isinstance(start, dict) else None
    if not isinstance(relay, dict):
        raise JobFailed('The master server sent a start without a relay.')
    token = str(relay.get('token') or '')
    port = relay.get('port')
    load_at = start.get('load_at')
    mode = str(start.get('mode') or 'relay')
    if not HEX32.fullmatch(token) or not isinstance(port, int) or not 0 < port < 65536:
        raise JobFailed('The master server sent a start this launcher cannot use (relay token or port).')
    if not isinstance(load_at, (int, float)) or mode not in ('direct', 'relay'):
        raise JobFailed('The master server sent a start this launcher cannot use (load time or mode).')
    window = relay.get('lookahead')
    return {'mode': mode, 'host': str(relay.get('host') or ''), 'port': port, 'token': token, 'load_at': int(load_at),
            'adaptive': relay.get('adaptive') is True,
            # sectors_as_the_relay_can; the older word also lets a friend into a running game (late_over_old_server)
            'sector_bytes': relay.get('sector_bytes') is True or relay.get('lane_bytes') is True,
            # 'vlan' (16 Dec, a master since then): a direct game over the host's virtual-LAN address
            'path': ('vlan' if mode == 'direct' and start.get('path') == 'vlan'
                     else 'turn' if mode == 'relay' and start.get('path') == 'turn' else ''),
            'window': window if type(window) is int and 1 <= window <= session.ADAPTIVE_KMAX else None,
            'lane_bytes': relay.get('lane_bytes') is True}


# A server of before 0.29.3 checks a late joiner's package with that version's reader and refuses this one's.
LATE_OLD_SERVER = ('This game runs over the lobby server, and the server cannot yet bring a player of this version into a running game.',
                   'Ask the host to save and to continue the game: then you can start together with everyone.')


def late_over_old_server(start, late):
    """LATE_OLD_SERVER when a drop-in join would fail at the server that carries the game, else None. The server that reads
    this version's package says lane_bytes with the start; a direct or a TURN game has the host's own relay, no server's."""
    return LATE_OLD_SERVER if late and start['mode'] == 'relay' and not start['path'] and not start.get('lane_bytes') else None


def start_adaptive(start, overlay):
    """Whether a master game's session runs the adaptive window: in direct mode the host's relay decides it from the
    overlay as every player does (one release per game: the master refuses another); in relay mode only when the master's
    relay says it runs it (a master before 1 Dec runs the fixed window and says nothing)."""
    if not session.adaptive_window(overlay):
        return False
    return start['mode'] == 'direct' or start.get('adaptive') is True


# The log's row of a game that starts without them; the Host form says it beforehand (loadingchoice.page_view).
SECTORS_OFF_ROW = 'netplay: Dynamic sectors are off here: the lobby server is too old for them'


def sectors_as_the_relay_can(start, network, log):
    """A master game's sectors are shared out between the PCs only over a relay that carries what the PCs then tell each
    other: the host's own (one release per game; behind Cloudflare it is the host's too), or a master's that says it takes
    the bulk lane's records as bytes (sector_bytes, or the older lane_bytes). An older one takes a tenth as much. MEASURED (25 Dec, the server's files of 0.29.1, two
    games): a Resync took 836 and 952 steps to bring the sectors together, 138 and 142 over our own, and after 960 it is
    given up. All PCs get the same start, so all decide the same. `network`: the state's, with 'sectors_off' in such a game
    (the page's Connection row says it)."""
    network.pop('sectors_off', None)
    if start['mode'] == 'direct' or start.get('path') == 'turn' or start.get('sector_bytes') is True:
        return
    if hostswitches.share_none():
        network['sectors_off'] = True
        log(SECTORS_OFF_ROW)


# ---- the flow ----
IDLE_LINES =('Host a game, or join one: with a code, from the list, or by address.',)


HOST_RECORD_WORDS = {'desync': 'desync', 'stop': 'its game stopped', 'crash': 'its X4 crashed',
                     'error': 'its start failed', 'end': "the game's end"}


def host_record_line(row):
    """The host's page line of a record that arrived: 'From Bravo2Wing: desync at step 16,200, 1.2 MB'."""
    who = clean_name(row.get('name') or '') or f'Player {row.get("slot")}'
    what = HOST_RECORD_WORDS.get(row.get('kind'), str(row.get('kind')))
    if isinstance(row.get('tick'), int):
        what += f' at step {row["tick"]:,}'
    return f'From {who}: {what}, {int(row.get("bytes") or 0) / (1 << 20):.1f} MB'


class Flow:
    """The page's requests and its state, and the one job that runs at a time.

    backend: what the flow needs from the launcher it runs in (see Backend). The flow hands a session's start to the
    backend through starts (a queue of SessionStart) and goes on writing the state during the session."""

    def __init__(self, config, backend, net=None, log=print):
        self.config = config
        self.backend = backend
        self.net = net or Network()
        self.log = log
        self.state = State()
        if drop_in_on():   # the page's drop-in choices (native_gate_lobby.lua drop_in_on); none while off (0.27.0)
            self.state.stick(drop_in=True)
        from . import knownmods, knownmodsnews, mods, netkit, roots, updatecheck
        roots.tell(self.log)
        version_text = netkit.version_label(getattr(config, 'kit', None), getattr(config, 'release', ''))
        if version_text:
            self.state.stick(mod_version=version_text)
        if getattr(config, 'release', ''):
            self.state.stick(release=str(config.release))
        current_version = netkit.kit_version(getattr(config, 'kit', None))
        self.known_news = getattr(config, 'mods_list', None) or knownmodsnews.News(self.log, self.new_known_mods)
        self.known_mods = knownmods.Known(self.log, current_version, self.known_news.newest)   # the lines about listed mods
        self.update_checker = None
        if current_version and updatecheck.parse_version(current_version) is not None:
            self.update_checker = updatecheck.UpdateChecker(
                current_version,
                on_update=self._on_update_check,
                fetcher=getattr(config, 'update_fetcher', None),
                log=self.log,
            )
            self.state.stick(update_check=self.update_checker.snapshot())
        self.lock = threading.RLock()
        self.refusals = Refusals(self.log)
        self.job = None
        self.starts = queue.Queue()
        self.handover = None              # the Steam helper: the request X4 is started again for (backend.restart_for)
        self.handover_before = None       # ... and what runs once that X4 has closed (hand_over_ready's before_start)
        self.handover_game = ''           # ... and the game's name for the restarted X4's line (x4ls lobby --restarted)
        self.restarting = False           # a restart notice runs: the helper starts X4 again only while this stays True
        self.listing = {'games': [], 'lan': []}   # the last browse: what JOINGAME and JOINLAN name
        self.copy_text = ''               # what COPY puts on the clipboard (a join code or an invite code)
        # the last host or join request's text: a failed one's error page offers Try again with it (state field
        # retry), also when the request came from the launcher itself (the round after a Resync), not the page
        self.retry_text = ''
        self.session_over = threading.Event()
        self.session_started = threading.Event()   # the backend wrote the session's config: the page may run it
        self.session_info = {}            # the backend's view of the running session (run folder, tick)
        self.background_view = ((), None)  # what runs in the background (netprep: the first game): idle lines, progress
        # Send report (docs/NETPLAY.md "Problem reports"): the game a report belongs to (its id and this PC's slot,
        # kept in .local across X4's restarts), the report being made, what the other players of the game sent.
        self.report_busy = False
        self.report_say = threading.Lock()   # the page's word on it: report_word, report_told, report_end
        self.report_going = None             # the state field report while one is made and sent
        self.report_told_at = 0.0
        self.report_code = ''
        self.game_now = None
        self.others_reported = {}         # slot -> why, of the game_now
        self.desync_tick = None
        self.mod_mismatch_reason = None
        self.desync_verdict, self.desync_split = '', None   # the split rule's word on this game (split_seen)
        self.resync_hold = None           # a resync's next round: its first steps watched (resynchold.Hold)
        self.local_desync_at = 0.0
        self.desync_job = None            # the automatic desync report of the game running now (DesyncJob)
        self.save_reports = {}            # game folder's name -> savereport.Pieces: the report at every autosave
        self.report_watching = None       # the game id the master is asked about now (report_watch)
        self.load_recent_game()
        self.start_auto_reports()
        self.refresh_steam()
        # The game's mods (mods.py): the Host form's Mods rows; a joiner's missing Workshop items (GETMODS)
        self.mods_wanted = []
        self.refused_saves = set()   # ids of the saves a CONTINUE of this launcher could not go on from (nethost)
        self.named_saves = set()     # ids of the earlier saves it found instead
        self._mods_lock = threading.RLock()
        self._mods_gen = 0
        self._mods_pending = None
        self._mods_worker = None
        self.x4_page_seen, self.x4_page_at = None, 0.0   # watch_x4_page
        # The starts a game hosted here may have (the Host form's Start), read from this PC's game data in a thread.
        # Guarded by source identity so an earlier no-mods read can never overwrite a later modded read.
        self.save_starts_asked, self.save_starts_read = '', {}   # the save whose own starts the page shows (show_save_starts)
        self.save_mods_asked, self.save_mods_worker = '', None   # the save whose mods it shows (show_save_mods)
        self.host_starts = hoststarts.Starts(self.read_host_starts, log)   # assigned before it runs: show_host_starts reads it
        mods.no_game()   # the last round's mods: this round's job switches its own on, and then they stay
        threading.Thread(target=self.first_host_mods, name='netplay-host-mods', daemon=True).start()
        self.idle()
        self.show_player_name()
        self.show_chat_keys()
        self.show_look()
        self.show_loading()
        self.show_autosave()
        self.show_map_choice()
        self.show_join_way()
        self.show_my_cards()
        threading.Thread(target=self.show_saved_games, name='netplay-saved-games', daemon=True).start()
        if self.update_checker is not None:
            self.update_checker.start(force=False)
            self.known_news.start()   # with it, off with it, and at most once a day

    def new_known_mods(self):
        """A newer list of mods with a known problem came (knownmodsnews.py): the form's and the lobby's lines from it."""
        self.known_mods = self.known_mods.anew()
        self.show_host_mods()

    # the players' own custom starts (customstarts.py; switch X4LS_CUSTOM_CARDS): the page's "My custom starts" (state
    # my_cards: this profile's editor saves, the chosen one, the host's rules), CARD|<name> and CARDRULES|<rule>|<budget>
    def show_my_cards(self, profile=None):
        from . import customstarts
        if not customstarts.switch_on():   # no editor cards: the page still lists the game's starts to pick (PICK_PREFIX)
            self.state.stick(my_cards=customstarts.page_view([], os.environ.get(customstarts.MY_CARD_ENV, ''),
                                                             customstarts.host_rules(), enabled=False))
            return
        try:
            if profile is not None:
                rows = customstarts.own_cards(profile)
            else:
                rows = customstarts.own_cards_from(customstarts.own_profiles())
        except OSError as error:
            self.log(f'netplay: the own custom starts could not be listed: {error}')
            rows = []
        self.state.stick(my_cards=customstarts.page_view(rows, os.environ.get(customstarts.MY_CARD_ENV, ''),
                                                         customstarts.host_rules(), enabled=True))

    def set_my_card(self, name, profile=None):
        from . import customstarts
        if name:
            os.environ[customstarts.MY_CARD_ENV] = name
        else:
            os.environ.pop(customstarts.MY_CARD_ENV, None)
        self.log('netplay: custom start ' + (f'{name!r} chosen' if name else 'none: the host\'s start'))
        job = self.job if self.job is not None and self.job.alive() else None
        if job is not None:   # a joiner waiting in the lobby says ready again with it (netjoin send_pick)
            job.repick = True
        self.show_my_cards(profile)

    def set_card_rules(self, rule, budget, relations=''):
        from . import customstarts
        customstarts.set_host_rules(rule, budget, relations={'on': True, 'off': False}.get(relations))
        self.log(f'netplay: the host\'s rules for the players\' own starts: {rule}' + (f', at most {budget:,} Cr' if budget else '')
                 + ({'on': ', own faction relations allowed', 'off': ', own faction relations not allowed'}.get(relations, '')))
        self.show_my_cards()

    # the player's name (playername.py, names-1): the page's "Your name" row and NAME|<text>
    def player_name(self):
        """(name, source) of this player (the backend's player_name; an older backend: its chat name)."""
        read = getattr(self.backend, 'player_name', None)
        try:
            if callable(read):
                return read()
        except (OSError, ValueError, SystemExit):
            return '', 'none'
        name = self.chat_name()
        return (name, 'chat') if name else ('', 'none')

    def show_player_name(self):
        from . import playername
        self.state.stick(player_name=playername.page_view(*self.player_name()))

    def set_player_name(self, text):
        """Keep the page's name for this install ('' goes back to the Steam name), show it and the saves' notes again."""
        from . import playername
        try:
            playername.set_page_name(text)
        except OSError as error:
            self.log(f'netplay: the name could not be kept: {error}')
            return
        self.show_player_name()
        if getattr(self, 'report_settings', None) is not None and self.report_folder() is not None:
            self.publish_report_name()
        threading.Thread(target=self.show_saved_games, name='netplay-saved-games', daemon=True).start()

    # the keys that open this player's chat (chatkeys.py): the page's "Chat key" row and CHATKEY|<text>
    def show_chat_keys(self):
        read = getattr(self.backend, 'chat_keys_view', None)
        try:
            view = read() if callable(read) else None
        except (OSError, ValueError, SystemExit):
            view = None
        if view:
            self.state.stick(chat_keys=view)

    def set_chat_keys(self, text):
        """Keep the page's chat keys for this install ('' goes back to / and \\) and show them."""
        from . import chatkeys
        try:
            chatkeys.set_page_keys(text)
        except OSError as error:
            self.log(f'netplay: the chat keys could not be kept: {error}')
            return
        self.show_chat_keys()

    def show_last_game(self, master):
        """The game this player was in last, while it still runs (lastgame.py): asked when the page lists the games."""
        now = time.monotonic()
        if now - getattr(self, 'last_game_asked', -lastgame.ASK_S) < lastgame.ASK_S:
            return
        self.last_game_asked = now
        try:
            self.state.stick(last_game=lastgame.ask(master, master_error_types(self.net)))
        except OSError as error:
            self.log(f'netplay: the last game: {error.strerror or "the file"}')

    # the settings page's "Your colour" and "Names over the ships" (chatlook.py): state 'look', COLOR|<name>, NAMETAGS|<0/1>
    def show_look(self):
        self.state.stick(look=chatlook.page_view())

    def set_look(self, request):
        try:
            if request.kind == 'COLOR':
                chatlook.choose_color(request.text)
            else:
                chatlook.choose_nametags(request.on)
        except OSError as error:
            self.log(f'netplay: the choice could not be kept: {error.strerror or "the file"}')
            return
        self.show_look()

    # AMD FSR Frame Generation held off in multiplayer after X4 closed inside it (framegen.py): the page has no switch for it
    # any more, X4's own settings turn it on again. FRAMEGEN|<0/1> of an older page still does what it says.
    def set_frame_generation(self, on):
        from . import framegen
        try:
            framegen.choose(on)
        except OSError as error:
            self.log(f'netplay: the choice of AMD FSR Frame Generation could not be kept: {error.strerror or "the file"}')
        else:
            self.log(f'netplay: AMD FSR Frame Generation {"as the settings have it" if on else "off"} in multiplayer from the '
                     'next start of X4 on')

    def frame_generation_ended(self, result, run_dir):
        """X4 closed inside its frame generation: off from the next start on, which may come before game_over
        (netlobby.game_over)."""
        from . import framegen, report
        framegen.ended(report.frame_generation_end(result, run_dir), self.log)

    # the Host form's Dynamic Sector Loading (loadingchoice.py): state 'loading' and LOADING|<0/1>
    def show_loading(self):
        self.state.stick(loading=loadingchoice.page_view(old_server=getattr(self, 'old_server', False)))

    def set_loading(self, on):
        """Keep the choice for the games made or continued here from now on, and show it."""
        try:
            loadingchoice.choose(on)
        except OSError as error:
            self.log(f'netplay: the Dynamic Sector Loading choice could not be kept: {error}')
            return
        self.show_loading()

    # the Host menu's Autosave (autosavechoice.py): state 'autosave' = {minutes}; none where no game saves itself
    def show_autosave(self):
        from . import linuxplat
        if not linuxplat.is_native_linux():
            self.state.stick(autosave=autosavechoice.page_view())

    def keep_autosave(self, minutes):
        """The host made a new game with it: the next one starts with the same choice."""
        try:
            autosavechoice.choose(minutes)
        except OSError as error:
            self.log(f'netplay: the choice of the autosave could not be kept: {error.strerror or "the file"}')
            return
        self.show_autosave()

    # the page's Map in the browser (mapchoice.py): state 'webmap' and WEBMAP|<0/1>
    def show_map_choice(self):
        self.state.stick(webmap=mapchoice.put_in())

    def set_map_choice(self, on):
        try:
            mapchoice.choose(on)
        except OSError as error:
            self.log(f'netplay: the choice of the map in the browser could not be kept: {error.strerror or "the file"}')
            return
        self.show_map_choice()

    # Join with code was opened (CLIP): state 'clip' {n, kind, code}. A join code stands in the page's field; an invite code and
    # an address are named, never shown (the page may be on a stream): JOIN reads the clipboard itself. In a thread: Windows asks
    # the program that filled the clipboard last, and one that stands still would hold the page's answer.
    def show_clip(self):
        def read():
            try:
                kind, code = clip_kind(self.backend.clipboard_get(), getattr(self.net.get('nat'), 'normalize_code', None))
            except Exception as error:   # noqa: BLE001 - the field stays empty
                self.log(f'netplay: the clipboard could not be read: {type(error).__name__}')
                kind, code = 'none', ''
            with self.lock:
                self.clips = getattr(self, 'clips', 0) + 1
                clip = {'n': self.clips, 'kind': kind, 'code': code or None}
            self.state.stick(clip=clip)
        threading.Thread(target=read, name='netplay-clip', daemon=True).start()

    # the Host form's Joining (joinchoice.py): state 'join_way' and JOINWAY|<safe or fast>
    def show_join_way(self):
        self.state.stick(join_way=joinchoice.page_view())

    def set_join_way(self, way):
        if not joinchoice.FAST_OFFERED:
            self.log('netplay: the way to join is not a choice in this version: everybody reloads')
            return
        try:
            joinchoice.choose(way)
        except OSError as error:
            self.log(f'netplay: the way to join could not be kept: {error}')
            return
        self.show_join_way()

    # the game's mods (mods.py, docs/MODS.md): the Host form's Mods rows (state host_mods), the host's choice (MODS), a
    # joiner's list of mods (state mods_ask, GETMODS|<key>) and what is said of one that did not come (state mods_get)
    def x4_install(self):
        read = getattr(self.backend, 'x4_install', None)
        try:
            return read() if callable(read) else None
        except (OSError, ValueError, SystemExit):
            return None

    def show_host_mods(self):
        """The Host form's rows: every mod installed for this PC's X4, ticked when the host chose it (none: no rows)."""
        from . import mods
        install = self.x4_install()
        try:
            rows = mods.page_rows(install, mods.chosen(), known=self.known_mods.page_lines) if install is not None else []
        except OSError as error:
            self.log(f'netplay: the mods of this PC could not be listed: {error}')
            rows = []
        self.state.stick(host_mods=rows or None)
        self.show_host_dlcs()   # a mod that is on may need a pack

    # the DLC packs of a new game hosted here (dlcs.py): the Host form's rows (state host_dlcs) and the host's choice (DLC)
    def host_dlcs(self):
        """(install, {DLC id: version} installed, the mods chosen as [(label, folder)]), or None: this X4 is not known."""
        from . import game, mods
        install = self.x4_install()
        if install is None:
            return None
        names = set(mods.chosen())
        local = mods.installed(install) if names else {}
        chosen = [(mods.label(entry), entry['path']) for name, entry in local.items() if mods.picked(name, entry, names)]
        return install, game.installed_dlcs(install), chosen

    def show_host_dlcs(self):
        """The Host form's rows: every DLC pack of this PC's X4, on unless the host turned it off."""
        from . import dlcs
        rows = []
        try:
            here = self.host_dlcs()
            if here is not None:
                install, installed, chosen = here
                rows = dlcs.page_rows(install, installed, dlcs.chosen(), chosen)
        except (OSError, SystemExit, ValueError) as error:
            self.log(f'netplay: the DLC packs of this PC could not be listed: {error}')
        self.state.stick(host_dlcs=rows or None)

    def read_x4_page(self):
        """A DLC pack turned on or off on X4's own Extensions page in X4 Online is the host's choice, as on the Host form
        (dlcs.look). The presses found: [(DLC id, on)]."""
        from . import dlcs
        read = getattr(self.backend, 'x4_page', None)
        try:
            profile_id = read() if callable(read) else None
            if not isinstance(profile_id, int):
                return []
            path = dlcs.page_file(profile_id)
            self.x4_page_seen = path, dlcs.signature(path)   # before the look: the next one finds a press made during it
            return dlcs.look(profile_id, lambda text: self.log(f'netplay: {text}'))
        except (OSError, SystemExit, ValueError) as error:
            self.log(f"netplay: X4's Extensions page could not be read: {error}")
            return []

    def watch_x4_page(self):
        """Called again and again while our page's X4 is open: once a second it is asked whether X4 wrote that file since;
        then the Host form's rows and its list of starts follow the press (in a thread: nobody waits here)."""
        now = time.monotonic()
        if self.x4_page_seen is None or now < self.x4_page_at:   # None: the first look is still to come (first_host_mods)
            return
        from . import dlcs
        self.x4_page_at = now + X4_PAGE_EVERY_S
        path, seen = self.x4_page_seen
        if dlcs.signature(path) != seen:
            self.x4_page_seen = path, dlcs.signature(path)
            threading.Thread(target=self.follow_x4_page, name='netplay-x4-page', daemon=True).start()

    def follow_x4_page(self):
        if self.read_x4_page():
            self.show_host_dlcs()
            self._read_host_starts_again()

    def toggle_host_dlc(self, name, on):
        """DLC|<id>|on|off: kept for the next new games hosted here; the Start list is read again without the packs that
        are off (their own starts go with them)."""
        from . import dlcs, game
        self._ensure_mods_sync()
        with self._mods_lock:
            try:
                left = dlcs.choose(dlcs.toggled(dlcs.chosen(), name, on))
            except OSError as error:
                self.log(f'netplay: the host\'s DLC packs could not be kept: {error}')
                return
            self.log(f'netplay: DLC packs off for the next new game: {game.dlc_names(left) or "none"}')
            self.show_host_dlcs()
            self._read_host_starts_again()

    def activate_host_dlcs(self, beside=False):
        """The packs the host turned off, left out of the game it makes now (dlcs.activate); one that another pack or a
        chosen mod needs stays on. beside: for the page alone (its X4, its list of starts): a game that has its own list
        keeps it (as activate_host_mods). Returns the ones left out now."""
        from . import dlcs, game, mods

        def switch(left):
            if beside:
                mods.while_no_game(lambda: dlcs.activate(left))
            else:
                before = dlcs.off()
                if dlcs.activate(left) != before:   # a game asked for before the page's thread was through, or another's list
                    self.refresh_host_starts()
            return dlcs.off()
        self.read_x4_page()
        names = dlcs.chosen()
        here = self.host_dlcs() if names else None
        if here is None:
            return switch(())
        install, installed, chosen = here
        can, refused = dlcs.allowed(names, install, installed, chosen)
        for name, why in refused.items():
            self.log(f'netplay: {game.dlc_names([name])} stays on: {why}')
        left = switch(can)
        if left and not beside:
            self.log(f'netplay: this new game is made without {game.dlc_names(left)}')
        return left

    def first_host_mods(self):
        """At the launcher's start: the Host form's rows, and the mods the host chose before made active (the Start list
        then has their game starts). Only starts one host_starts read (with chosen mods active, or vanilla when none
        are chosen) so a stale vanilla scan can never race and overwrite modded starts."""
        from . import dlcs, mods
        self.read_x4_page()
        self.show_host_mods()
        try:
            chosen = mods.chosen()
        except OSError:
            chosen = []
        if chosen or dlcs.chosen():   # the Start list has the mods' starts, and not those of the packs that are off
            self.set_host_mods(chosen)
        else:
            mods.while_no_game(lambda: dlcs.activate(()))   # the last round's game had its own
            initial = self.host_starts
            initial.start(lambda rows, src=initial: self.show_host_starts(rows, expected=src))

    def x4_lacks(self, names):
        """X4's own rows at its start: DLC folders it leaves out, not this account's in Steam (dlcs.NOT_OWNED)."""
        from . import game
        take = getattr(self.backend, 'x4_lacks', None)
        if callable(take):
            take(names)
            self.log(f'netplay: X4 leaves out {game.dlc_names(names)}: the folder is here, and Steam does not name it as this '
                     "account's: it counts as missing")

    def x4_has(self, text):
        """HASDLC: the packs X4 runs with. One whose folder is here and that X4 leaves out counts as not here from now on."""
        from . import dlcs, game
        take = getattr(self.backend, 'x4_has', None)
        said = dlcs.said(text)
        if not callable(take) or said is None:
            return
        lacks = take(*said)
        self.log(f"netplay: X4 runs with {len(said[0]) - len(said[1])} DLC pack(s)"
                 + (f' and not with {game.dlc_names(lacks)}, though the folder is here (not this account\'s in Steam, or switched '
                    'off): such a pack counts as missing' if lacks else '')
                 + (f"; {text.count('?')} of them it lists with an error: they count as here" if '?' in text else ''))

    def save_and_installed_dlcs(self, saved):
        """({DLC id: version} the save names, those this PC has), None for what is not known."""
        from . import game
        used = game.save_dlcs(saved['save']) if saved.get('save') else None
        read = getattr(self.backend, 'installed_dlcs', None)
        try:
            return used, read() if callable(read) else None
        except (OSError, SystemExit, ValueError):
            return used, None

    def show_save_starts(self, save_id):
        """SAVESTARTS|<save id>: the starts the new players of this saved game can have are those of the mods and packs IT was
        made with, not of the ones ticked on the Host form (28 Dec). Read beside those, in a thread of its own."""
        self.save_starts_asked = save_id
        if (self.state.view()[3].get('save_starts') or {}).get('save') != save_id:
            self.state.stick(save_starts={'save': save_id, 'reading': True})   # heard: the page asks again while nobody says this
        threading.Thread(target=self._read_save_starts, args=(save_id,), name='netplay-save-starts', daemon=True).start()

    def _read_save_starts(self, save_id):
        """The state's save_starts (sticky) for the save asked for last: {save, same: True} (the Host form's list is its list),
        {save, starts, greyed} (as host_starts and host_starts_greyed) or {save, why} (not to be read here, in plain words);
        {save, reading: True} until then."""
        def show(**fields):
            if self.save_starts_asked == save_id:
                self.state.stick(save_starts=dict(fields, save=save_id))
        saved = self.saved_game(save_id)
        if saved is None:
            show(why='This saved game is not on this PC any more.')
            return
        from . import dlcs, mods, savemods
        try:
            entries = self.game_mods_here(dict(saved, add_mods=savemods.ticked(saved.get('id'))))
        except JobFailed as error:
            show(why=' '.join(error.lines)[:LINE_MAX_CHARS])
            return
        left, record = dlcs.left_of_save(*self.save_and_installed_dlcs(saved)), mods.record(entries)

        def in_order(data):
            return sorted(json.dumps({key: value for key, value in one.items() if key != mods.UNREAD}, sort_keys=True) for one in data)
        if left == dlcs.off() and in_order(record) == in_order(mods.active_record()):
            show(same=True)
            return
        key = json.dumps([in_order(record), left, saved.get('mode')])
        kept = self.save_starts_read.get(key)
        if kept is None:
            def load():
                with mods.reading_as(entries, left):
                    read = getattr(self.backend, 'host_starts', None)
                    return read(saved.get('mode') or 'coop') if callable(read) else None
            starts = hoststarts.Starts(load, self.log).start()
            starts.done.wait()
            if starts.rows is None:
                show(why='The starts of this save\'s mods could not be read: ' + str(starts.error or 'no game data')[:200])
                return
            kept = ([dict(row, default=True) if row['id'] == self.default_start() else dict(row) for row in starts.rows], starts.greyed())
            self.save_starts_read = {key: kept}   # one save's: the next one's mods are others, and may be read beside this
        show(starts=kept[0], greyed=kept[1])

    def activate_saved_mods(self, saved):
        """CONTINUE: as _activate_saved_mods, and the save's own DLC list counts, not the Host form's (dlcs.for_save): the
        table of starts is read again when that is another list."""
        from . import dlcs, mods
        used, installed = self.save_and_installed_dlcs(saved)
        mods.game_begins()
        before = dlcs.off()
        left = dlcs.for_save(used, installed)
        record = self._activate_saved_mods(saved)
        if left != before and not record:   # with mods it is read again anyway
            self.refresh_host_starts()
        return record

    def _activate_saved_mods(self, saved):
        """The mods a saved game was made with (saved_mods_here), active for the game that goes on from it. Returns the record."""
        from . import mods
        entries = self.game_mods_here(saved)
        if not entries:
            return mods.activate([])
        record = mods.activate(entries, borrowed=True)   # their options are the save's
        if mods.unread_line():
            self.log('netplay: ' + mods.unread_line())
        self.log('netplay: the saved game\'s mods: ' + ', '.join(f"{m['folder']} {m['version']}" for m in record))
        more = self.mods_beside
        if more:
            self.log(f"netplay: mods added to this save: {len(more)}: " + ', '.join(f"{m['folder']} {m['version']} {m['sha256'][:12]}" for m in more))
        self.refresh_host_starts()
        return record

    mods_beside = ()   # of the game that goes on: what it runs besides its save's own mods (game_mods_here)

    def game_mods_here(self, saved):
        """This PC's entries of the mods the game that goes on from `saved` runs: the save's own (saved_mods_here), and
        behind them those ticked for it on the Continue form (add_mods) or, after a Resync or /restart to a save from before
        they were added, those of the running game (still_mods): savemods.for_continue. JobFailed naming one that is not here."""
        from . import mods, savemods
        self.mods_beside = ()
        entries = self.saved_mods_here(saved)
        names, still = saved.get('add_mods') or [], saved.get('still_mods') or []
        if not names and not still:
            return entries
        install = self.x4_install()
        local = mods.installed(install) if install is not None else {}
        cache = mods.default_cache()
        try:
            if still:
                problems, more = mods.compare(still, local, cache, stubs=mods.workshop_stubs(install))
            else:
                gone = [name for name in names if name not in local]
                problems = [{'line': f'The mod {name}, ticked for this save, is not on this PC any more: take it out of the list.'}
                            for name in gone]
                more = [] if gone else [mods.with_hash(local[name], cache) for name in names]
        except (OSError, mods.ModError) as error:
            raise JobFailed('The mods added to this save could not be read:', str(error)[:LINE_MAX_CHARS]) from None
        cache.save()
        if problems:
            raise JobFailed('The game cannot go on with the mods added to this save:', *[p['line'] for p in problems][:4])
        both = savemods.beside(entries, more)
        if len(both) > mods.LIST_MAX:
            raise JobFailed(f'A game takes {mods.LIST_MAX} mods at most.', 'Take some of the added ones out of the list.')
        self.mods_beside = tuple(both[len(entries):])
        return both

    def show_save_mods(self, save_id):
        """SAVEMODS|<save id>: the mods of the save the Continue form shows, and those ticked for it. In a thread of its own,
        one request after the other."""
        self._after_the_last(save_id)

    def toggle_save_mod(self, save_id, folder, on):
        """SAVEMOD|<save id>|<folder>|on|off: kept for this save's next CONTINUE (savemods.tick)."""
        self._after_the_last(save_id, folder, on)

    def _after_the_last(self, save_id, *press):
        self.save_mods_asked, before = save_id, self.save_mods_worker

        def work():
            if before is not None:
                before.join()
            self._say_save_mods(save_id, *press)
        self.save_mods_worker = threading.Thread(target=work, name='netplay-save-mods', daemon=True)
        self.save_mods_worker.start()

    def with_added_mods(self, saved, request, info=None):
        """The save a CONTINUE goes on from, with the mods its game gets besides (savemods.for_continue): behind every press
        made before the CONTINUE. JobFailed when it counts on ticks that are not there, or not yet."""
        from . import savemods
        worker = getattr(self, 'save_mods_worker', None)
        if worker is not None:
            worker.join(SAVE_MODS_WAIT_S)
            if request.mods and worker.is_alive():
                raise JobFailed('The mods ticked for this save are still being read.', 'Press Continue again in a moment.')
        out = savemods.for_continue(saved, request, info)
        if request.mods and savemods.on() and out is saved:
            raise JobFailed('No mod is ticked for this save any more.', 'Look at its list under Continue a game, then press Continue again.')
        return out

    def _say_save_mods(self, save_id, folder='', on=False):
        """The state's save_mods (sticky) for this save (savemods.page), after one tick of the host's (folder); nothing but
        {save} where no mod can be added: the switch is off, or the save's own mods are not here as they were."""
        from . import dlcs, game as x4game, mods, savemods
        shown, lines = {'save': save_id}, []
        saved, install = self.saved_game(save_id), self.x4_install()
        if savemods.on() and saved is not None and install is not None:
            try:
                own, local = self.saved_mods_here(saved), mods.installed(install)
                added = [name for name in savemods.ticked(save_id) if name in local]
                if folder:
                    left = dlcs.left_of_save(*self.save_and_installed_dlcs(saved))
                    packs = {name: v for name, v in x4game.installed_dlcs(install).items() if name not in left}
                    added, lines = savemods.choice(own, added, folder, on, local, packs)
                    savemods.tick(save_id, added)
                    self.log(f"netplay: ticked for this save: {', '.join(added) or 'none'}")
                    for line in lines:
                        self.log(f'netplay: {line}')
                shown = savemods.page(save_id, own, added, local, [line[:LINE_MAX_CHARS] for line in lines[:4]])
            except JobFailed:
                pass   # its Continue says which mod, as ever
            except (OSError, SystemExit, ValueError, mods.ModError) as error:
                self.log(f'netplay: the mods of this save could not be listed: {error}')
        if self.save_mods_asked == save_id:
            self.state.stick(save_mods=shown)
        if folder and getattr(self, 'save_starts_asked', '') == save_id:
            self.show_save_starts(save_id)   # the new mods may bring starts for the new players

    def saved_mods_here(self, saved):
        """This PC's entries of the mods a saved game was made with: the game's record (its sidecar's recipe,
        savedgames.entry 'mods': the same files, by content hash), else what the save's <patches> header names (a save
        dependency); [] without. JobFailed naming a mod this PC does not have now (or has in another version)."""
        from . import mods
        install = self.x4_install()
        local = mods.installed(install) if install is not None else {}
        wanted = saved.get('mods') or []
        if wanted:
            cache = mods.default_cache()
            problems, entries = mods.compare(wanted, local, cache, stubs=mods.workshop_stubs(install), saved=True)
            cache.save()
            if problems:
                raise JobFailed('This saved game was made with mods this PC does not have as they were:',
                                *[p['line'].replace('This game uses', 'It uses').replace(', then join again', '')
                                  for p in problems][:4])
            return entries
        used = mods.save_mods(game_save_head(saved.get('save'))) or {}
        if not used:
            return []
        by_id = {}
        for entry in local.values():
            by_id.setdefault(entry['id'], entry)
            by_id.setdefault(entry['folder'], entry)
        missing = sorted(name for name in used if name not in by_id)
        if missing:
            raise JobFailed(f"This saved game was made with the mod(s) {', '.join(missing)}, which this PC does not have now.",
                            'Install them again, then continue the game.')
        cache = mods.default_cache()
        entries = []
        for name in sorted(used):
            entry = by_id[name]
            if entry['folder'] not in [e['folder'] for e in entries]:
                entries.append(mods.with_hash(entry, cache))
        cache.save()
        return entries

    def refresh_host_starts(self):
        """Re-read the Start table for whatever mods are currently active (e.g. after joining or continuing a modded game)
        without touching saved host-form mod preferences."""
        self._ensure_mods_sync()
        with self._mods_lock:
            pending = hoststarts.Starts(self.read_host_starts, self.log)
            previous = self.host_starts
            self.host_starts = pending
            if previous is not None and previous is not pending:
                previous.done.set()
            self._mods_gen += 1
            gen = self._mods_gen

        def publish(rows, expected_gen=gen, expected_src=pending):
            with self._mods_lock:
                if self._mods_gen != expected_gen:
                    return
            self.show_host_starts(rows, expected=expected_src)

        pending.start(publish)

    def chosen_mods(self):
        from . import mods
        try:
            return mods.chosen()
        except OSError:
            return []

    def _ensure_mods_sync(self):
        if not hasattr(self, '_mods_lock'):
            self._mods_lock = threading.RLock()
            self._mods_gen = 0
            self._mods_pending = None
            self._mods_worker = None

    def toggle_host_mod(self, folder, on):
        """MOD|<folder>|on|off: serialized read-modify-write so rapid clicks never lose a toggle."""
        self._ensure_mods_sync()
        with self._mods_lock:
            names, lines = self.with_needed_mods(self.chosen_mods(), folder, on)
            for line in lines:
                self.log(f'netplay: {line}')
            self.state.stick(host_mods_note=[line[:LINE_MAX_CHARS] for line in lines[:4]] or None)
            self.set_host_mods(names)

    def with_needed_mods(self, names, folder, on):
        """(names, lines) after the click: mods.choice; mod_choice alone when this PC's mods cannot be read."""
        from . import game as x4game, mods
        install = self.x4_install()
        try:
            local = mods.installed(install) if install is not None else {}
            dlcs = x4game.installed_dlcs(install) if local else {}
        except OSError as error:
            self.log(f'netplay: what the mod needs could not be read: {error}')
            local = {}
        return mods.choice(names, folder, on, local, dlcs) if folder in local else (mod_choice(names, folder, on), [])

    def set_host_mods(self, names):
        """MODS|...: the host's mods, kept for the next games hosted here; the Start list is read again with them (a mod's
        own game starts). Rapid toggles are coalesced and executed serially on a single background worker so
        activate_host_mods(), os.environ and cache.save() never race concurrently."""
        from . import mods
        self._ensure_mods_sync()
        with self._mods_lock:
            try:
                mods.choose(names)
            except OSError as error:
                self.log(f'netplay: the host\'s mods could not be kept: {error}')
                return
            self.log('netplay: the host\'s mods: ' + (', '.join(names) or 'none'))
            self.show_host_mods()
            self._read_host_starts_again()

    def _read_host_starts_again(self):
        """The Start list read again with the mods and DLC packs chosen now, by the one worker (set_host_mods)."""
        with self._mods_lock:
            pending = hoststarts.Starts(self.read_host_starts, self.log)
            previous = self.host_starts
            self.host_starts = pending   # a HOST from now on waits for the table read WITH these mods (not the old one)
            if previous is not None and previous is not pending:
                previous.done.set()   # unblock any waiter that was watching an unstarted/superseded Starts
            replaced = self._mods_pending
            if replaced is not None:
                replaced[1].done.set()   # superseded before starting: unblock any waiter cleanly
            self._mods_gen += 1
            self._mods_pending = (self._mods_gen, pending)
            if self._mods_worker is None or not self._mods_worker.is_alive():
                self._mods_worker = threading.Thread(target=self._run_host_mods_worker, name='netplay-host-mods', daemon=True)
                self._mods_worker.start()

    def _run_host_mods_worker(self):
        while True:
            with self._mods_lock:
                item = self._mods_pending
                if item is None:
                    self._mods_worker = None
                    return
                gen, pending = item
                self._mods_pending = None
            try:
                self.activate_host_mods(beside=True)
            except JobFailed as error:
                self.log(f'netplay: {error}')
            with self._mods_lock:
                superseded = self._mods_pending is not None and self._mods_gen != gen
            if superseded:
                pending.done.set()
                continue

            def publish(rows, expected_gen=gen, expected_src=pending):
                with self._mods_lock:
                    if self._mods_gen != expected_gen:
                        return
                self.show_host_starts(rows, expected=expected_src)

            pending.start(publish)
            pending.done.wait()

    def activate_host_mods(self, beside=False):
        """The mods the host chose, active for the game it hosts now (mods.activate: every view, profile and the session
        tools run them). None chosen: none active, as without mods. beside: for the list of starts only, from the Host
        form's thread: a game that has its own mods keeps them (mods.activate_ticked). Returns the active record."""
        from . import game as x4game, mods
        switch_on = mods.activate_ticked if beside else mods.activate
        names = mods.chosen()
        install = self.x4_install()
        if not names or install is None:
            record = switch_on([])
            if record is None:
                return mods.active_record()
            self.activate_host_dlcs(beside)
            return record
        cache = mods.default_cache()
        try:
            entries, missing = mods.host_entries(install, names, cache)
        except (OSError, mods.ModError) as error:
            raise JobFailed('The mods chosen for this game could not be read:', str(error)[:LINE_MAX_CHARS]) from None
        cache.save()
        if missing:
            self.log(f"netplay: chosen mods no longer installed (left out): {', '.join(missing)}")
        try:
            lacking = mods.needed([e['folder'] for e in entries], {e['folder']: e for e in entries}, x4game.installed_dlcs(install))[1]
        except OSError:
            lacking = []   # only for the log
        for mod, row, _have in lacking:   # chosen before, or by a list
            self.log(f"netplay: {mod['folder']} needs {row['id']} {row['version']}".rstrip()
                     + ', which is not on in this game: X4 will not load it')
        record = switch_on(entries)
        if record is None:
            self.log('netplay: the ticked mods wait for the next game hosted here: this one has its own')
            return mods.active_record()
        self.activate_host_dlcs(beside)
        if mods.unread_line():
            self.log('netplay: ' + mods.unread_line())
        self.log('netplay: this game\'s mods: ' + (', '.join(f"{m['folder']} {m['version']} {m['sha256'][:12]}"
                                                            for m in record) or 'none'))
        return record

    def mods_missing(self, problems):
        """A join stopped for mods (netjoin.check_mods): the Workshop items among them for the page's button (state
        mods_get: {items: [{workshop, name, version}], text}); none (a mod from a mod site, a non-Steam X4, a mod whose
        older copy is the host's: this PC can only wait for the host): no button."""
        from . import mods, workshop
        items = [{'workshop': p['mod']['workshop'], 'name': mods.label(p['mod']), 'version': p['mod'].get('version', '')}
                 for p in problems if p['mod'].get('workshop') and p.get('older') != 'host']
        install = self.x4_install()
        if items and (install is None or mods.workshop_root(install) is None or workshop.dll_path(install) is None):
            self.mods_wanted = []
            self.state.stick(mods_get={'items': [], 'text': 'This X4 is not a Steam copy: get the mods by hand.'})
            return
        self.mods_wanted = items
        if items and any(not p['mod'].get('workshop') or p.get('older') == 'host' for p in problems):   # no press brings those: no button
            self.state.stick(mods_get={'items': [], 'text': MODS_LATER_LINE})
            return
        self.state.stick(mods_get={'items': items, 'text': MODS_AGAIN_LINE} if items else None)

    def mods_question(self, wanted, problems, local, changed=False, unsaid=(), marked=None):
        """What a joiner is asked before the game's mods are fetched and the join goes on: {items, install, ask}, ask being the
        page's field mods_ask ({rows, accept, text, warn, busy, and the list's key: mods.ask_rows, docs/MODS.md). accept is False when a press could
        not do it: a mod that is not in the Workshop, the host's older copy, an X4 that is not Steam's, no way to fetch. changed:
        the host has another list than the one this player accepted (with every mod here, a press is still asked for). unsaid:
        so is one for mods that changed since this player's yes. marked (modyes.marks): the mods with program code."""
        from . import mods, modyes, workshop
        install = self.x4_install()
        steam = bool(install is not None and mods.workshop_root(install) is not None and workshop.dll_path(install) is not None)
        rows = mods.ask_rows(wanted, problems, local, steam)
        items = [{'workshop': p['mod']['workshop'], 'name': mods.label(p['mod']), 'version': p['mod'].get('version', '')}
                 for p in problems if p['mod'].get('workshop')]
        for mod, row in zip(wanted, rows):
            row.update(source=modyes.source_of(mod), program=(marked or {}).get(mod['folder'], True), comes=row['state'] not in ('host', 'hand'))
        accept = ((bool(items) or (changed or bool(unsaid)) and not problems) and len(items) <= workshop.ITEM_MAX
                  and (not items or callable(getattr(self.backend, 'workshop_sync', None)))
                  and all(row['state'] not in ('host', 'hand') for row in rows))
        many = len(items) != 1
        text = (MODS_ASK_LINE.format(items=len(items), s='s' if many else '', one='' if many else 's', them='them' if many else 'it')
                if items else MODS_CHANGED_LINE if changed else MODS_HERE_LINE)
        self.mods_shown = {row['item'] for row in rows if row['item']}
        return {'items': items, 'install': install,
                'ask': {'rows': rows, 'accept': accept, 'text': text if accept else '', 'busy': False,
                        'warn': MODS_WARN_LINE if any(row['program'] for row in rows) else None}}

    def fetch_mods(self, install, items, say, stop):
        """A joiner's accepted mods, in the join's own thread: Steam subscribes (workshop.run_child), X4's own sync fetches them
        (the backend's workshop_sync). workshop.WorkshopError with the player's line; its items are what is still missing,
        first the one whose Workshop page helps, or none when only another try does. stop: an Event that ends it."""
        from . import workshop
        try:
            answer = workshop.run_child(install, [item['workshop'] for item in items],
                                        on_row=lambda data: self.log(f'netplay: Workshop: {data}'), cancelled=stop)
        except (OSError, workshop.WorkshopError) as error:
            raise workshop.WorkshopError(f"Steam did not subscribe you to the game's mods: {error}", items) from None
        refused = [item for item in items if item['workshop'] in answer['refused']]
        if refused:
            code = answer['refused'][refused[0]['workshop']]
            raise workshop.WorkshopError(f"Steam did not subscribe you to {refused[0]['name']}: {workshop.result_words(code)}.",
                                         refused + [item for item in items if item not in refused])
        self.log(f"netplay: Workshop: subscribed to {', '.join(answer['subscribed']) or 'none'}, no answer for "
                 f"{', '.join(answer['silent']) or 'none'}")
        try:
            self.backend.workshop_sync(install, items, say, cancelled=stop.is_set)
        except workshop.WorkshopError as error:
            raise workshop.WorkshopError(f"X4 did not fetch the game's mods: {error}", error.items) from None
        self.log(f"netplay: Workshop: X4 installed {', '.join(workshop.names(items))}")

    def mods_left(self, items, left):
        """The fetch of an accepted list failed and the join ends: the page's button and the Workshop page, as get_mods has them."""
        self.mods_wanted = list(left) or list(items)
        self.state.stick(mods_get={'items': self.mods_wanted, 'text': MODS_PAGE_LINE if left else MODS_AGAIN_LINE,
                                   'page': left[0]['name'][:LINE_MAX_CHARS] if left else None})

    def open_mod_page(self, item=''):
        """MODPAGE: the Workshop page, in the player's Steam, of the first mod that is still missing; MODPAGE|<item>: of one on the
        list the player is asked about (mods_question), no other."""
        import webbrowser

        from . import mods
        if item and item not in getattr(self, 'mods_shown', ()):
            return
        item = item or (str(self.mods_wanted[0].get('workshop') or '') if self.mods_wanted else '')
        if not mods.WORKSHOP_ID.fullmatch(item):
            return
        try:
            opened = webbrowser.open(f'steam://url/CommunityFilePage/{item}')
        except Exception as error:   # noqa: BLE001 - a line for the page, never a failed request
            self.log(f'netplay: MODPAGE {item}: {type(error).__name__}: {error}')
            opened = False
        self.log(f"netplay: MODPAGE {item}: {'opened' if opened else 'not opened'}")
        if not opened:
            self.note(f'Steam did not open the page of Workshop item {item}.')

    # saved games (savedgames.py): the page's "Continue a game", and the name a continued game matches its slots by
    def chat_name(self):
        """This player's chat name (the backend's: --chat-name, else the name kept in its multiplayer profile), or ''."""
        read = getattr(self.backend, 'chat_name', None)
        try:
            return str(read() or '') if callable(read) else ''
        except (OSError, ValueError):
            return ''

    def launcher_id(self):
        """This launcher's own id for the master's joins (32 hex, kept per kit and lane across launcher starts): a join
        from it retakes a slot an earlier join of it still holds (lobbyfix-3, 12 Dec). '' when it cannot be kept."""
        import secrets
        try:
            path = Path(self.config.kit.sessions) / f'launcher-id-{int(getattr(self.config, "lane", 0) or 0)}.txt'
            known = path.read_text(encoding='ascii').strip() if path.is_file() else ''
            if HEX32.fullmatch(known):
                return known
            path.parent.mkdir(parents=True, exist_ok=True)
            made = secrets.token_hex(16)
            path.write_text(made + '\n', encoding='ascii')
            return made
        except (OSError, AttributeError, TypeError, ValueError, UnicodeError):
            return ''

    def name_key(self):
        """This player's key for its slot in a continued game: its chat name's; in the round after a restart after a
        desync without a chat name, its old slot's (rejoin.slot_key: the host gives every nameless slot that key)."""
        from . import rejoin, savedgames
        key = savedgames.name_key(self.chat_name())
        again = getattr(getattr(self, 'config', None), 'rejoin', None)
        if not key and isinstance(again, dict) and again.get('role') == 'join' and str(again.get('slot') or '').isdigit():
            key = rejoin.slot_key(int(again['slot']))
        return key

    def saved_games_folder(self):
        read = getattr(self.backend, 'saved_games_folder', None)
        return read() if callable(read) else None

    def show_saved_games(self):
        """The state's saved_games (sticky): this PC's saved games, newest first; also after every session."""
        from . import game, savedgames
        folder = self.saved_games_folder()
        if folder is None:
            return
        custom = game.chosen_saves_folder() is not None
        self.state.stick(saves_folder=str(folder), saves_folder_custom=custom)
        try:
            refused = getattr(self, 'refused_saves', set())
            savedgames.tidy(folder, log=self.log, spare=refused | getattr(self, 'named_saves', set()))
            rows = savedgames.page_rows(folder, self.chat_name(), refused=refused)
        except OSError as error:
            self.log(f'netplay: the saved games could not be listed: {error}')
            return
        self.state.stick(saved_games=rows)

    def saved_game(self, save_id):
        """The save a CONTINUE names (savedgames.entry), or None."""
        from . import savedgames
        folder = self.saved_games_folder()
        return savedgames.find(folder, save_id) if folder is not None else None

    def idle(self, *lines):
        extra, progress = self.background_view
        fields = {'progress': progress} if progress else {}
        if extra:   # the page draws these as a notice of their own (the second X4 of the background preparation)
            fields['background'] = list(extra)
        ended = tuple(getattr(self, 'end_lines', ()))   # how the last game ended, when it is worth a word (game_over)
        self.state.set('idle', [*self.idle_lines(), *ended, *lines, *extra], **fields)

    def background(self, lines=(), progress=None):
        """What runs in the background (netprep.page_view: the first game being prepared): lines under the idle page's
        and its progress (state field progress); () and None when nothing does. The idle page is drawn again with it."""
        view = (tuple(str(line) for line in lines), dict(progress) if progress else None)
        if view == self.background_view:
            return
        self.background_view = view
        with self.lock:
            job = self.job if self.job is not None and self.job.alive() else None
            if self.state.phase == 'idle' and job is None:
                self.idle()

    def idle_lines(self):
        lines = getattr(self.backend, 'idle_lines', None)
        return tuple(lines()) if callable(lines) else IDLE_LINES

    # the start of a hosted game
    def default_start(self):
        return self.config.base_start or hoststarts.DEFAULT

    def read_host_starts(self):
        read = getattr(self.backend, 'host_starts', None)
        return read(self.config.mode or 'coop') if callable(read) else None

    def show_host_starts(self, rows, expected=None):
        """The page's Start choices (state field host_starts, in every phase): {id, label, page, line, story, default};
        and the starts it lists greyed (host_starts_greyed: {id, label, why}: every other start of this PC's game, the
        reason it cannot be hosted yet beside it)."""
        starts = getattr(self, 'host_starts', None)
        if expected is not None and starts is not expected:
            return
        default = self.default_start()
        greyed = starts.greyed() if isinstance(starts, hoststarts.Starts) else []
        self.state.stick(host_starts=[dict(row, default=True) if row['id'] == default else dict(row) for row in rows],
                         host_starts_greyed=greyed)
        if getattr(self, 'save_starts_asked', ''):   # the Host form's mods may be another list now than the shown save's
            self.show_save_starts(self.save_starts_asked)

    def start_label(self, start):
        """A start's name for the page's lines: the table's label (the game's English text), else its short id."""
        row = hoststarts.find(self.host_starts.rows, start)
        return (row or {}).get('label') or hoststarts.short(start)

    def titled(self, text):
        """A line for the page with the title of every start it names by its id (X4's own ids end in _gamestart_<name>):
        "new players cannot start with The Untested Explorer: ...". An id this PC's table does not have stays."""
        labels = {**(getattr(self.host_starts, 'labels', None) or {}),
                  **{row['id']: row['label'] for row in self.host_starts.rows or () if row.get('label')}}
        return re.sub(r'\b[a-z0-9_]*_?gamestart_[a-z0-9_]+', lambda found: labels.get(found.group()) or found.group(), str(text))

    def host_start(self, start='', others='', slots=''):
        """(gamestart, story) of a HOST's start ('' the launcher's default): story True gives every slot 2..N its own
        copy of the start's story, None when this PC has no table of hostable starts (the session tool decides then).
        A galaxy start (a game mod's own, hoststarts.py: the host's alone): slots 2..N take others (a start of the base
        game; '' its default), named for the session tools (netkit.set_players_start), and story is that start's.
        JobFailed when the start cannot be hosted (the page offers only those that can)."""
        from . import netkit
        netkit.set_players_start()
        netkit.set_slot_starts({})
        wanted = start or self.default_start()
        starts = self.host_starts
        rows = starts.wait(HOST_STARTS_WAIT_S)
        while self.host_starts is not starts:   # the host's mods came meanwhile (first_host_mods): their table counts
            starts = self.host_starts
            rows = starts.wait(HOST_STARTS_WAIT_S)
        if rows is None:
            return wanted, None
        try:
            row, own = hoststarts.players_start(rows, wanted, others)
        except ValueError as error:
            raise JobFailed(f'A game cannot be hosted with the start {wanted}:', str(error)[:LINE_MAX_CHARS]) from None
        if row is None:
            why = self.host_starts.refused.get(wanted) or "this PC's game has no such start (its DLC? Host, DLC packs)"
            raise JobFailed(f'A game cannot be hosted with the start {wanted}:', why[:LINE_MAX_CHARS])
        try:   # each slot's own start (the Host form's Player k rows)
            own_slots = hoststarts.slot_starts(rows, row, slots, others_named=own is not None)
        except ValueError as error:
            raise JobFailed(f'A game cannot be hosted with these players\' starts:', str(error)[:LINE_MAX_CHARS]) from None
        if own_slots:
            netkit.set_slot_starts(own_slots)
            self.log('netplay: HOST: the players\' own starts: ' + ', '.join(f'player {k} {v}' for k, v in sorted(own_slots.items())))
        if own is not None:
            netkit.set_players_start(row['id'], own['id'])
            self.log(f"netplay: HOST: {row['id']} (mod {row.get('mod') or own.get('mod') or '-'}): the other players "
                     f"start in {own['id']}")
            return row['id'], bool(own['story'])
        return row['id'], bool(row['story'])

    # requests
    def request(self, text, word=''):
        """A request of the page (its text; word: lobby.Request.word). Returns the parsed request, None when the text is not one."""
        request = parse_request(text)
        if request is None:
            self.log(f'netplay: not a request: {str(text)[:80]!r}')
            return None
        self.log(f'netplay: request {describe(request)} (phase {self.state.phase})')
        if word:
            request = replace(request, word=word)
        with self.lock:
            if request.kind in RETRY_KINDS:
                self.retry_text = text.strip()
            if request.kind in ('CARD', 'CARDRULES', 'LOADING', 'DLC'):   # a test's page picks: the held first request waits for them
                self.page_pick_at = time.monotonic()
            self.dispatch(request)
        return request

    def dispatch(self, request):
        job = self.job if self.job is not None and self.job.alive() else None
        if request.kind == 'COPY':
            self.copy()
            return
        if request.kind == 'NAME':   # any time: it counts from the next game on
            self.set_player_name(request.text)
            return
        if request.kind in ('COLOR', 'NAMETAGS'):   # any time: it counts from the next game on
            self.set_look(request)
            return
        if request.kind == 'CHATKEY':   # any time: it counts from the next game on
            self.set_chat_keys(request.text)
            return
        if request.kind == 'CARD':   # any time: it goes with this player's next ready
            self.set_my_card(request.text)
            return
        if request.kind == 'CARDRULES':   # the host's rules for the players' own starts: the next game hosted here
            self.set_card_rules(request.text, request.slot, request.relations)
            return
        if request.kind == 'HASDLC':   # X4's own word on its DLC packs, once a start: a job that waits looks at it (netjoin)
            self.x4_has(request.text)
            return
        if request.kind == 'LOADING':   # a Resync goes on with what its game began with
            if job is not None and not job.replaceable:
                self.log('netplay: LOADING while a game is being hosted or joined: Cancel first')
                return
            self.set_loading(request.on)
            return
        if request.kind == 'JOINWAY':   # a Resync goes on with what its game began with
            if job is not None and not job.replaceable:
                self.log('netplay: JOINWAY while a game is being hosted or joined: Cancel first')
                return
            self.set_join_way(request.text)
            return
        if request.kind in ('MODS', 'MOD', 'DLC') and (job is None or job.replaceable):
            from . import mods
            mods.no_game()   # no game is being made: they are switched on at once, for the list of starts
        if request.kind == 'MODS':   # the Host form's mods: kept for the next game hosted here
            self.set_host_mods([name for name in request.text.split(',') if name])
            return
        if request.kind == 'MOD':    # one of them turned on or off
            self.toggle_host_mod(request.text, request.on)
            return
        if request.kind == 'DLC':    # a DLC pack of the next new game turned on or off
            self.toggle_host_dlc(request.text, request.on)
            return
        if request.kind == 'SAVEMODS':   # the page's Continue form shows this save
            self.show_save_mods(request.save)
            return
        if request.kind == 'SAVEMOD':    # one more mod for the game that goes on from it, or one less
            self.toggle_save_mod(request.save, request.text, request.on)
            return
        if request.kind == 'SAVESTARTS':   # the page shows a saved game's new players: the starts of that save's own mods
            self.show_save_starts(request.text)
            return
        if request.kind == 'GETMODS':   # the yes to the host's list: the player's own click, every time
            if job is not None and getattr(job, 'mods_asked', False):   # "Accept and join": the join waits for this press
                job.commands.put(request)
                return
            if job is not None and not job.replaceable:
                self.log('netplay: GETMODS while a game is being hosted or joined: Cancel first')
                return
            again = parse_request(self.retry_text) if self.retry_text and not request.text else None
            if again is None or not again.joins:
                self.log('netplay: GETMODS: no join asks for mods')
                return
            if job is not None:   # the button of a join that ended fetches nothing by itself: one press would be a yes to several
                job.cancel()
            self.begin(again)
            return
        if request.kind == 'MODPAGE':
            self.open_mod_page(request.text)
            return
        if request.kind == 'CLIP':
            self.show_clip()
            return
        if request.kind == 'FIREWALL':
            # Windows' elevation prompt waits for the player: not in the thread that answers the page (a Steam-started
            # X4 waits for that answer in its frame, so its page stood still behind the prompt)
            threading.Thread(target=self.allow_firewall, name='netplay-firewall', daemon=True).start()
            return
        if request.kind == 'OPENLOG':
            self.open_log()
            return
        if request.kind == 'OPENSAVES':
            self.open_saves(request.save)
            return
        if request.kind == 'CHANGESAVESDIR':
            if request.text:
                self.change_saves_folder(request.text)
            else:
                threading.Thread(target=self.change_saves_folder, name='netplay-saves-dir', daemon=True).start()
            return
        if request.kind == 'RESETSAVESDIR':
            self.reset_saves_folder()
            return
        if request.kind == 'REPORT':
            self.send_report(request)
            return
        if request.kind == 'COPYREPORT':
            code = self.report_code or ((self.report_settings.get('last') or {}).get('code') or '')
            if code:
                self.backend.clipboard_set(code)
            return
        if request.kind == 'SENDALL':
            self.set_sending(request.on)
            return
        if request.kind == 'AUTOREPORT':
            self.set_auto_reports(request.on)
            return
        if request.kind == 'REPORTNOTICE':
            self.seen_report_notice()
            return
        if request.kind == 'HOSTREPORT':
            self.set_host_reports(request.on)
            return
        if request.kind == 'REPORTNAME':
            self.set_report_name(request.on)
            return
        if request.kind == 'SAVEREPORT':
            self.set_save_reports(request.on)
            return
        if request.kind == 'FRAMEGEN':
            self.set_frame_generation(request.on)
            return
        if request.kind == 'WEBMAP':
            self.set_map_choice(request.on)
            return
        if request.kind == 'OPENHOSTREPORTS':
            self.open_host_reports()
            return
        if request.kind == 'OPENUPDATE':
            self.open_update()
            return
        if request.kind == 'CHECKUPDATE':
            self.check_update(force=True)
            return
        if request.kind == 'RESYNC':   # the host's Resync / Cancel: the running session's restart after a desync
            watch = self.session_info.get('rejoin_watch')
            if watch is not None and request.text == 'offer':
                if not watch.take_offer():
                    self.log('netplay: RESYNC|offer without an offer')
            elif watch is not None:
                watch.request(request.on, restart=request.text == 'restart', joining=request.text == 'join')
            else:
                self.log('netplay: RESYNC without a running session')
            return
        if request.kind == 'RESTART':   # the host's restart from the newest save (rejoin.Watch.restart), also after a stop
            watch = self.session_info.get('rejoin_watch')
            if watch is not None:
                watch.restart(request.index or None)
            else:
                self.log('netplay: RESTART without a running session')
            return
        if request.kind in ('STEAMPLAY', 'STEAMRESTART', 'SINGLEPLAYER'):
            self.steam_request(request, job)
            return
        if request.kind == 'X4COPY':
            self.pick_copy(request.text)
            return
        if request.kind == 'MPPROFILE' and not self.backend.restart_for(request):
            self.note('This X4 runs in its multiplayer profile already: hosting and joining need no restart here.')
            return
        if request.kind == 'CANCEL' and job is not None and self.state.phase in ('loading', 'session'):
            # the start is out and the others load: this player leaves, the game is not taken away from them
            self.clear_rejoin()
            job.commands.put(Request('LEAVE'))
            return
        if request.kind == 'CANCEL':
            self.cancel()
            return
        if request.kind in ('START', 'READY', 'LEAVE', 'KICK', 'SLOT', 'MOVE', 'ALLOW', 'LETIN'):
            if request.kind == 'LEAVE':
                self.clear_rejoin()
            if job is not None:
                job.commands.put(request)
            return
        if job is not None and not job.replaceable:
            self.log(f'netplay: {request.kind} while a game is being hosted or joined: Cancel first')
            return
        if job is not None:
            job.cancel()
        self.begin(request)

    def begin(self, request):
        self.restarting = False   # a new request: a restart notice before it is over
        self.state.stick(mods_get=None, mods_ask=None)   # a join's missing mods belong to that join only
        if request.kind != 'BROWSE':
            self.state.stick(clip=None)   # a code from the clipboard is not kept in the state
        if request.kind == 'JOINSLOT':
            self.state.set('error', ('Choosing a start of a running game needs a kit with a server.',))
            return
        if self.backend.restart_for(request):
            why = getattr(self.backend, 'start_refusal', lambda: None)()
            if why:   # the next X4 would not start: this one is not closed for it
                self.log(f'netplay: {request.kind}: X4 stays open: {why}')
                self.state.set('error', ('X4 cannot be started for multiplayer now. This X4 stays open.', why))
                return
            # The Steam helper: what X4 needs once it starts again (the session made or found, a joiner's download and
            # overlay) is readied first while this X4 stays on the page (a job of the backend's), so that the restart
            # goes straight into the game; a backend without such a job hands over at once.
            make = getattr(self.backend, 'handover_job', None)
            job_class = make(request) if callable(make) else None
            if job_class is None:
                self.hand_over(request)
                return
            self.state.set('preparing', ('Getting the game ready...',))
            job = job_class(self, request)
            self.job = job
            job.start()
            return
        # The first phase at once: the answer to a pipe's open is the state right after the request. The job is the
        # flow's before its thread runs, or what it shows first would not count as its own (Job.current).
        if request.kind == 'BROWSE':
            self.clear_rejoin()
            self.show_my_cards()
            self.check_update(force=False)
            self.state.set('browsing', ('Looking for games...',))
            job = BrowseJob(self, request)
            # the page's start view (its first BROWSE, Refresh): the saved games are read again too, so that a game
            # played since (in another X4, with another launcher of this kit) is listed with its newest saves
            threading.Thread(target=self.show_saved_games, name='netplay-saved-games', daemon=True).start()
        elif request.kind in ('HOST', 'CONTINUE'):
            from . import nethost
            self.show_my_cards()
            self.state.set('preparing', ('Getting the session ready...',))
            job = nethost.HostJob(self, request)
        else:
            from . import netjoin
            self.show_my_cards()
            self.state.set('joining', ('Joining...',))
            job = netjoin.JoinJob(self, request)
        self.job = job
        job.start()

    def hand_over(self, request):
        """The Steam helper: the request is carried out by X4 started again in the disposable profile (x4ls lobby
        --request). A join is resolved here first (the clipboard, the LAN row), so that nothing it needs is lost."""
        if request.kind == 'MPPROFILE':   # no game: X4 opens on the Multiplayer page of its multiplayer profile
            text = 'MPPROFILE'
            what = 'It opens on the Multiplayer page there: hosting and joining need no restart from then on.'
            kind = 'profile'
        elif request.kind in ('HOST', 'CONTINUE'):
            text = request_text(request)
            what = 'It hosts the game there.'
            kind = 'host' if request.kind == 'HOST' else 'continue'
        else:
            plan = self.join_plan(request)
            if plan[0] == 'invalid':
                self.state.set('error', (plan[1],))
                return
            text = plan_text(plan)
            what = 'It joins the game there.'
            kind = 'join'
        self.handover = text
        self.handover_game = ''
        self.restarting = True
        self.state.set('restart', ('X4 closes now and comes back in a moment, in its multiplayer profile.', what),
                       **restart_fields(kind, '', RESTART_COUNTDOWN_S))

    def hand_over_ready(self, job, text, lines, quit_after=None, before_start=None, kind=None, game=''):
        """A hand-over job is done: X4 quits (after quit_after seconds of the lines) and starts again with text as its
        request; before_start runs once that X4 has closed (a session made without it). kind (RESTART_KINDS): the page's
        notice offers Restart now and Cancel, and game names the game there and in the restarted X4's line. Nothing
        happens when the job is not the flow's any more (cancelled)."""
        with self.lock:
            if self.job is not job or job.cancelled.is_set():
                return False
            self.handover = text
            self.handover_before = before_start
            self.handover_game = str(game or '')
            self.restarting = True
            if kind:
                fields = restart_fields(kind, game, quit_after or RESTART_COUNTDOWN_S)
            else:
                fields = {'quit_after': quit_after or RESTART_NOTICE_S}
            self.state.set('restart', lines, **fields)
            return True

    def restart_pending(self):
        """True while the restart notice runs and nobody cancelled it (the helper waits for X4 to close only then)."""
        with self.lock:
            return self.restarting and self.state.phase == 'restart'

    def take_handover(self):
        return self.take_handover_with()[0]

    def take_handover_with(self):
        """(the request X4 starts again for or None, what runs once X4 has closed or None)."""
        with self.lock:
            text, before = self.handover, getattr(self, 'handover_before', None)
            self.handover = None
            self.handover_before = None
            return text, (before if text else None)

    def take_handover_game(self):
        """The game's name of the hand-over just taken ('' when none was given)."""
        with self.lock:
            return getattr(self, 'handover_game', '')

    def join_plan(self, request):
        """What a join request names: ('game', game id, listed game or None), ('target', JoinTarget, LAN entry or None),
        or ('invalid', why, None)."""
        if request.kind == 'JOINGAME':
            listed = next((game for game in self.listing['games'] if str(game.get('game_id')) == request.game_id), None)
            return 'game', request.game_id, listed
        if request.kind == 'JOINLAN':
            lan = self.listing['lan']
            if not 1 <= request.index <= len(lan):
                return 'invalid', 'That LAN game is not in the list any more: Browse again.', None
            entry = lan[request.index - 1]
            return 'target', lan_target(entry, self.net), entry
        text = request.text
        if request.kind == 'JOIN':
            text = self.backend.clipboard_get()[:JOIN_TEXT_MAX]
            if not text.strip():
                why = getattr(self.backend, 'clipboard_missing', lambda: '')()   # it cannot be read here (Linux without the means)
                return 'invalid', why or 'The clipboard is empty: copy the join code or invite code first, then press Join.', None
        nat = self.net.get('nat')
        target = join_target(text, getattr(nat, 'normalize_code', None))
        if target.kind == 'invalid':
            return 'invalid', target.why, None
        return 'target', target, None

    def copy(self):
        if self.copy_text:
            self.backend.clipboard_set(self.copy_text)

    def allow_firewall(self):
        """FIREWALL: ask Windows for an inbound rule for this launcher's own Python, through Windows' own elevation prompt
        (the player sees it and decides). The router had opened the ports and the master still could not reach this PC:
        Windows Defender Firewall knows nothing of a release's own python.exe (the live runs of 23 Nov). The rule takes
        effect for the next game this PC hosts."""
        rule = firewall_rule()
        if rule is None:
            self.log('netplay: FIREWALL: nothing to do off Windows')
            return
        try:
            import ctypes
            started = ctypes.windll.shell32.ShellExecuteW(None, 'runas', 'netsh.exe', rule, None, 0)
        except (OSError, AttributeError) as error:
            self.log(f'netplay: FIREWALL: could not ask Windows: {error}')
            return
        if started > 32:
            self.log('netplay: FIREWALL: Windows was asked for the rule')
            self.note('Windows Firewall: once allowed, the next game you host is direct (Cancel, then Host again).')
        else:
            self.log(f'netplay: FIREWALL: not allowed (ShellExecute {started})')
            self.note('Windows Firewall was not changed: the game goes on through the server\'s relay.')

    def steam_request(self, request, job):
        """STEAMPLAY, STEAMRESTART and SINGLEPLAYER: the backend's (steam_play, restart_steam, single_player); a
        backend without them says so. Not while a game is hosted or joined."""
        if job is not None and not job.replaceable:
            self.log(f'netplay: {request.kind} while a game is being hosted or joined: Cancel first')
            return
        name = {'STEAMPLAY': 'steam_play', 'STEAMRESTART': 'restart_steam', 'SINGLEPLAYER': 'single_player'}[request.kind]
        action = getattr(self.backend, name, None)
        if not callable(action):
            self.note('This X4 cannot do that here.')
            return
        line = action(request.on) if request.kind == 'STEAMPLAY' else action()
        self.refresh_steam()
        if line:
            self.note(line)

    def refresh_steam(self):
        """The page's Steam switch (state field steam_play: on, pending, steam_running), from the backend."""
        view = getattr(self.backend, 'steam_view', None)
        value = view() if callable(view) else None
        self.state.stick(steam_play=value if isinstance(value, dict) else None, x4_copy=self.copy_view())

    def copy_view(self):
        """The page's row for a PC with Steam's and GOG's X4 (state field x4_copy: {now, next}, the shop of the X4 that
        X4 Online plays now and of the one it plays from its next start on); None with one X4."""
        from . import game
        try:
            return game.copy_view()
        except (SystemExit, OSError) as error:
            self.log(f'netplay: which X4s are here: {error}')
            return None

    def pick_copy(self, name):
        """X4COPY: X4 Online plays that shop's X4 from its next start on."""
        from . import game
        try:
            folder = game.choose_copy(name)
        except OSError as error:
            self.note(f'{MOD_NAME} could not keep that ({error.strerror or error}).')
            return
        self.refresh_steam()
        if folder is None:
            self.note(f"X4 from {shop.NAMES[name]} is not on this PC any more, or not in the version {MOD_NAME} plays.")
        elif name == shop.HERE:
            self.note(f'{MOD_NAME} goes on with your X4 from {shop.NAMES[name]}.')
        else:
            self.note(f'{MOD_NAME} plays your X4 from {shop.NAMES[name]} from its next start on: close X4, then start '
                      'the mod with its icon.')

    def note(self, line):
        """One more line under the page's current lines (the phase and the rest of the state stay)."""
        kept = [text for text in self.state.view()[2] if not str(text).startswith('Windows Firewall')][:LINES_MAX - 1]
        self.state.say([*kept, line])

    def clear_rejoin(self):
        """Drop ended-round auto-resync state once the player cancels, browses, or leaves a failed restart."""
        if getattr(self.config, 'rejoin', None) is not None:
            self.config.rejoin = None
            self.config.auto_start = False
            self.config.start_after = 0

    def cancel(self):
        """CANCEL: the job unwinds in its thread (it leaves or deletes its game there); the page is idle at once."""
        job = self.job
        self.job = None
        self.state.stick(mods_ask=None)
        if self.restarting and self.state.phase == 'restart':
            self.log('netplay: the restart was cancelled: X4 stays')
        self.handover = None
        self.handover_before = None
        self.restarting = False
        self.clear_rejoin()
        if job is not None:
            job.cancel()
            self.unwinding = job   # its thread may still finish a step (a continue's build): the next host waits for it
        self.copy_text = ''
        self.idle()

    def log_path(self):
        """The launcher's log file that the page names (backend.log_path), or None."""
        path = getattr(self.backend, 'log_path', None)
        try:
            return path() if callable(path) else None
        except Exception:   # noqa: BLE001 - the page goes on without the path
            return None

    def open_log(self):
        """OPENLOG: the backend shows the folder of its log (Explorer); a backend without one says so."""
        action = getattr(self.backend, 'open_log', None)
        if not callable(action):
            self.note('This X4 cannot open the log folder here.')
            return
        try:
            action()
        except Exception as error:   # noqa: BLE001 - a line for the page, never a failed request
            self.log(f'netplay: the log folder did not open: {error}')
            where = self.log_path()
            self.note(f'The log folder did not open. The log: {where}' if where else 'The log folder did not open.')

    def _on_update_check(self, snap):
        """Publish the latest update-check snapshot into sticky lobby state."""
        if isinstance(snap, dict):
            self.state.stick(update_check=dict(snap))

    def check_update(self, force=False):
        """Trigger a non-blocking background update check (cached unless force=True)."""
        checker = getattr(self, 'update_checker', None)
        if checker is not None:
            checker.start(force=force)

    def open_update(self):
        """OPENUPDATE: open the validated GitHub release download URL in the user's default browser."""
        from . import updatecheck
        checker = getattr(self, 'update_checker', None)
        snap = checker.snapshot() if checker is not None else {}
        url = updatecheck.validate_release_url(snap.get('url') or '') or updatecheck.RELEASES_URL
        safe = updatecheck.validate_release_url(url)
        if not safe:
            self.log('netplay: OPENUPDATE refused: invalid release URL')
            return
        opener = getattr(self.backend, 'open_url', None)
        try:
            if callable(opener):
                opener(safe)
                opened = True
            else:
                opened = updatecheck.open_release_url(safe)
        except Exception as error:   # noqa: BLE001 - never crash on browser open failure
            self.log(f'netplay: OPENUPDATE failed: {error}')
            opened = False
        if opened:
            self.log(f'netplay: OPENUPDATE opened {safe}')
        else:
            self.note('Could not open the download page in your browser.')

    @staticmethod
    def _open_in_file_manager(path, select=False):
        path = Path(path)
        if os.name == 'nt':
            flags = getattr(subprocess, 'CREATE_NO_WINDOW', 0)
            if select and path.is_file():
                subprocess.Popen(['explorer', f'/select,{path}'], creationflags=flags)
            else:
                os.startfile(str(path))
        elif sys.platform == 'darwin':
            subprocess.Popen(['open', '-R', str(path)] if select and path.is_file() else ['open', str(path)])
        else:
            subprocess.Popen(['xdg-open', str(path.parent if select and path.is_file() else path)])

    def open_saves(self, save_id=''):
        """OPENSAVES[|<save_id>]: open this PC's multiplayer saves folder (or select a specific save file inside it)
        in Explorer / the system file manager. Paths are strictly validated to stay inside saved_games_folder()."""
        folder = self.saved_games_folder()
        if folder is None:
            self.note('This X4 has no saved games folder here.')
            return
        folder = Path(folder)
        if not folder.exists():
            self.note('No saved games folder exists yet.')
            return
        target = folder
        select_file = None
        if save_id:
            from . import savedgames
            found = savedgames.find(folder, save_id)
            if found is not None:
                candidate = Path(found['save'])
                try:
                    if candidate.resolve().is_relative_to(folder.resolve()) and candidate.exists():
                        select_file = candidate
                        target = candidate.parent
                except OSError:
                    pass
        action = getattr(self.backend, 'open_saves', None)
        try:
            if callable(action):
                action(select_file or target)
            else:
                self._open_in_file_manager(select_file or target, select=select_file is not None)
        except Exception as error:   # noqa: BLE001 - a line for the page, never a failed request
            self.log(f'netplay: the saves folder did not open: {error}')
            self.note(f'The saves folder did not open. Folder: {target}')

    @staticmethod
    def _pick_saves_folder():
        """Open a native folder picker for the user's multiplayer saves folder; returns path string or None."""
        title = f'Choose where {MOD_NAME} keeps your multiplayer saves'
        if os.name == 'nt':
            from . import progresswin
            return progresswin.choose_folder(title=title, allow_new_folder=True)
        if sys.platform == 'darwin':
            res = subprocess.run(['osascript', '-e', f'POSIX path of (choose folder with prompt "{title}")'],
                                 capture_output=True, text=True, errors='replace')
            return res.stdout.strip() or None if res.returncode == 0 else None
        for cmd in (['zenity', '--file-selection', '--directory', f'--title={title}'],
                    ['kdialog', '--getexistingdirectory', str(Path.home()), '--title', title]):
            try:
                res = subprocess.run(cmd, capture_output=True, text=True, errors='replace')
                if res.returncode == 0 and res.stdout.strip():
                    return res.stdout.strip()
                return None
            except FileNotFoundError:
                continue
        return None

    def change_saves_folder(self, chosen_path=''):
        """CHANGESAVESDIR[|<path>]: let the player pick a folder (e.g. on a secondary drive) for multiplayer saves,
        relocate existing saves off a full boot drive, persist the setting, and refresh the saved games list."""
        from . import game, saves as _saves
        picker = getattr(self.backend, 'pick_saves_folder', None)
        if not chosen_path:
            try:
                chosen_path = (picker() if callable(picker) else self._pick_saves_folder()) or ''
            except Exception as error:   # noqa: BLE001
                self.log(f'netplay: folder picker failed: {error}')
                self.note('Could not open the folder picker.')
                return
        chosen_path = str(chosen_path).strip()
        if not chosen_path:
            return
        try:
            target = Path(chosen_path).expanduser().resolve()
            target.mkdir(parents=True, exist_ok=True)
            probe = target / f'.x4online-write-test-{os.getpid()}'
            probe.write_text('ok', encoding='utf-8')
            probe.unlink(missing_ok=True)
        except OSError as error:
            self.log(f'netplay: saves folder not writable ({chosen_path}): {error}')
            self.note(f'That folder cannot be used ({error.strerror or error}). Pick another folder.')
            return
        old_folder = self.saved_games_folder()
        moved, left = 0, []
        if old_folder is not None:
            try:
                moved = _saves.relocate_saves(old_folder, target, log=self.log, left=left)
            except OSError as error:
                self.log(f'netplay: moving saves to {target} failed: {error}')
                left.append(str(old_folder))
        setter = getattr(self.backend, 'set_saves_folder', None)
        try:
            if callable(setter):
                setter(target)
            else:
                game.save_saves_folder(target)
        except OSError as error:
            self.log(f'netplay: could not save saves_dir setting: {error}')
            self.note(f'Could not save the folder setting ({error.strerror or error}).')
            return
        self.log(f'netplay: saves folder set to {target} (moved {moved} save group(s))')
        self.show_saved_games()
        extra = f' (moved {moved} save folder(s) from the previous drive)' if moved else ''
        self.note(f'Saves folder set to {target}{extra}.')
        if left:   # they are not in the list any more: say where they are
            self.note(f'Some saved games could not be moved and are still in {old_folder}.')

    def reset_saves_folder(self):
        """RESETSAVESDIR: clear custom saves_dir back to the default .local/runs folder."""
        from . import game
        setter = getattr(self.backend, 'set_saves_folder', None)
        try:
            if callable(setter):
                setter(None)
            else:
                game.save_saves_folder(None)
        except OSError as error:
            self.log(f'netplay: could not reset saves_dir setting: {error}')
            self.note(f'Could not reset the saves folder ({error.strerror or error}).')
            return
        self.show_saved_games()
        self.note('Saves folder reset to the default location.')

    def help_lines(self):
        """What to try after a host or join that stood still. Never a file to send: a log holds names, a report leaves them out."""
        return (f'Try again. If it happens again, press Send report on this page, then start "{MOD_NAME}" from its shortcut.',)

    # problem reports (report.py; docs/NETPLAY.md "Problem reports")
    REPORT_POLL_S = 60             # the master is asked this often which players of the game sent a report ...
    REPORT_WATCH_S = 2 * 3600      # ... for this long after the game was seen

    def report_sources(self):
        """Where this launcher's logs are (report.Sources), or None for a backend that cannot make a report."""
        sources = getattr(self.backend, 'report_sources', None)
        try:
            return sources() if callable(sources) else None
        except Exception as error:   # noqa: BLE001 - no report then, said on the page
            self.log(f'netplay: the report sources are not known: {error}')
            return None

    def report_folder(self):
        sources = self.report_sources()
        return Path(sources.local) if sources is not None else None

    def load_recent_game(self):
        """A game played in the last hours (X4 started again since): reports made now still link to it."""
        from . import report
        recent = report.recent_game(self.report_folder())
        if recent is not None:
            self.game_now = recent
            self.watch_reports()

    def game_seen(self, game_id, slot, players=0, mode=''):
        """A host or join job has its game at the master: the id and this PC's slot for reports, kept on disk; a new
        game forgets what the other players of the one before reported."""
        from . import report
        if not game_id:
            return
        if (self.game_now or {}).get('game_id') != game_id:
            self.others_reported = {}
            self.desync_tick = None
            self.mod_mismatch_reason = None
            self.desync_verdict, self.desync_split = '', None
            if self.desync_job is not None:
                self.desync_job.cancel.set()
                self.desync_job = None
            self.state.stick(reports_others=None, trouble=None, mod_mismatch=None)
        self.game_now = {'game_id': game_id, 'slot': int(slot or 0), 'players': players, 'mode': mode, 'at': time.time()}
        self.log(f'netplay: game_id={game_id} slot={slot} (reports link to it)')
        report.remember_game(self.report_folder(), game_id, slot, players, mode)
        self.watch_reports()

    def place_is(self, slot):
        """This PC's place in its game now (its own Take, the host's Move): a report is filed under the place it plays in."""
        from . import report
        game = self.game_now
        if not game or not slot or game.get('slot') == int(slot):
            return
        self.game_now = dict(game, slot=int(slot))
        self.log(f'netplay: slot={int(slot)} (reports name this place)')
        report.remember_game(self.report_folder(), game['game_id'], slot, game.get('players') or 0, game.get('mode') or '')

    def lobby_news(self, answer):
        """What a lobby answer of the master says about problems: the relay's first desync, the reports of others."""
        if not isinstance(answer, dict):
            return
        desync = answer.get('desync')
        if isinstance(desync, dict) and isinstance(desync.get('tick'), int):
            self.trouble_desync(desync['tick'])
            watch = self.session_info.get('rejoin_watch')
            if watch is not None:   # a join resync there: did the game split again after it
                watch.server_desync(desync)
        if isinstance(answer.get('reports'), list):
            self.others_seen(answer['reports'])

    def check_local_desync(self, every=10.0):
        """The relay of this PC (a direct or LAN game's host): its desync-status.json, every `every` seconds."""
        run_dir = self.session_info.get('run_dir')
        if not run_dir or time.time() - self.local_desync_at < every:
            return
        self.local_desync_at = time.time()
        try:
            status = json.loads((Path(run_dir) / 'desync-status.json').read_text(encoding='utf-8'))
        except (OSError, ValueError):
            return
        first = status.get('first_mismatch') if isinstance(status, dict) else None
        if isinstance(first, int):
            self.trouble_desync(first)

    def client_line(self, k, line):
        """Every line of this PC's X4 log while the session runs (session.monitor_play's client_hook): the sync view's
        SYNCVIEW_OUT row is the relay's first differing step, seen by this client; SYNCVIEW_SPLIT the split rule's verdict."""
        hold = self.resync_hold
        if hold is not None and not hold.done():
            hold.line(line)
            hold.poll()
        if savereport.SAVE_ROW in line or 'JOIN_' in line and savereport.JOIN_ROW.search(line):
            self.autosave_row(k, line)
            return
        if 'SESSION_ENDED ' in line and savereport.ENDED_ROW.search(line):
            self.session_info['own_end'] = 'left' if ' cause=left ' in line else 'itself'
            self.own_end_row(k)
        if 'PRESENCE_STATE ' in line:
            try:
                from . import discord_rpc, progress
                if progress.FEED is not None and progress.FEED.launch:
                    discord_rpc.on_client_line(line)
            except Exception:   # noqa: BLE001
                pass
            return
        if 'SYNCVIEW_SPLIT ' in line:
            found = SYNCVIEW_SPLIT.search(line)
            if found:
                steps = found.group(4)
                self.split_seen(found.group(1), int(found.group(2)), int(steps) if steps.isdigit() else None, found.group(5))
            return
        if 'SYNCVIEW_OUT ' not in line:
            return
        found = SYNCVIEW_OUT.search(line)
        if found:
            row = {'client': k, 'compared': found.group(2), 'mismatches': int(found.group(3) or 0),
                   'diverged': found.group(4) == 'true', 'digests': found.group(5)}
            self.trouble_desync(int(found.group(1)), source='client', row=row)

    def relay_line(self, line):
        """Every line of this PC's relay log (a direct or LAN game's host): its DESYNC notice names the first step; a
        drop-in game's join rows (and a join game's DROP rows: the slot is free again) go to the host job's join_host
        (nethost.serve_drop_ins)."""
        if 'NATIVE_GATE JOIN ' in line:   # a report's pieces wait while somebody joins (savereport.py)
            from . import rejoin
            joined, pieces = rejoin.RELAY_JOIN.search(line), self.running_pieces()
            if joined and pieces is not None:
                pieces.join_row(int(joined.group(1)), joined.group(2), time.monotonic())
        hook = getattr(self, 'join_host', None)
        if hook is not None and ('NATIVE_GATE JOIN ' in line or 'NATIVE_GATE DROP ' in line):
            try:
                hook(line)
            except Exception as error:   # the join's service never stops the session's line reading
                self.log(f'netplay: a drop-in join row was not handled: {error!r}')
        if 'NATIVE_GATE P2P pairs=' in line:   # the page's 'direct' / 'via host' per pair (X4LS_P2P games only)
            paths = p2p_paths(line)
            if paths is not None:
                self.state.update(p2p_paths=paths or None)
            return
        if 'NATIVE_GATE EXTENSIONS_MISMATCH ' in line or 'NATIVE_GATE DESYNC_CAUSE ' in line:
            match = re.search(r'\breason=([^\r\n]+)', line)
            if match:
                self.note_mod_mismatch(match.group(1).strip())
            return
        if 'NATIVE_GATE DESYNC ' not in line:
            return
        found = RELAY_DESYNC.search(line)
        if found:
            self.trouble_desync(int(found.group(2)), source='relay')

    def note_mod_mismatch(self, reason):
        """Surface a runtime Workshop/mod mismatch on the Multiplayer session page, sync view, and desync trouble."""
        reason = str(reason or '').strip()[:LINE_MAX_CHARS]
        if not reason or getattr(self, 'mod_mismatch_reason', None) == reason:
            return
        self.mod_mismatch_reason = reason
        self.log(f'netplay: runtime mod mismatch detected: {reason}')
        self.state.stick(mod_mismatch=reason)
        if getattr(self, 'desync_tick', None) is not None:
            self.state.stick(trouble=self.trouble_fields())

    def split_seen(self, kind, start, steps=None, why=None):
        """The split rule's verdict (SYNCVIEW_SPLIT): the page and the chat say a healed split quietly (trouble verdict
        'healed', split {start, steps}); 'apart' (a real desync) stays. The desync report's part 2 waits for 'apart'.
        'back' (31 Dec): the split told as apart is equal again: the page and the chat have it as a healed one; its report,
        the whole of it, is made as of any real desync."""
        if kind == 'back':
            with self.lock:
                self.desync_verdict = 'healed'
                self.desync_split = {'start': start, 'back': True, **({'steps': steps} if steps is not None else {})}
            self.log(f'netplay: the split from step {start} is equal again: the game is in sync (its report stays)')
            if self.desync_tick is not None:
                self.state.stick(trouble=self.trouble_fields())
            return
        hold = self.resync_hold
        if hold is not None:
            hold.verdict(kind, start)
        with self.lock:
            if getattr(self, 'desync_verdict', '') == 'apart' or kind == 'checking' and getattr(self, 'desync_verdict', ''):
                return
            self.desync_verdict = kind
            self.desync_split = {'start': start, **({'steps': steps} if steps is not None else {}), **({'why': why} if why else {})}
            job = self.desync_job
            if job is not None:
                job.verdict = kind
        if kind != 'checking':
            self.log(f'netplay: the split from step {start} ' + ('matched again: the game is in sync' if kind == 'healed' else
                                                                 f'is a real desync ({why or "apart"})'))
        if kind == 'apart':
            self.first_world(start)   # a split behind one that healed: another step than trouble_desync's
        if self.desync_tick is not None:
            self.state.stick(trouble=self.trouble_fields())

    def first_world(self, tick):
        """The game parted at `tick`: X4's world files around it stay for a report by hand, hours later (firstworld.py)."""
        from . import firstworld
        with self.lock:
            keeper = getattr(self, 'world_keeper', None)
            if keeper is None:
                keeper = self.world_keeper = firstworld.Keeper(self.report_sources, self.log, self.DESYNC_POLL_S, self.session_over)
        keeper.unlike(tick)

    def trouble_fields(self, **fields):
        """The state's trouble (a desync): the first step, the report's state, and the split rule's verdict."""
        out = {'kind': 'desync', 'tick': self.desync_tick if fields.get('tick') is None else fields['tick']}
        job = self.desync_job
        if job is not None and job.codes and 'report' not in fields:
            fields = {'report': 'sent', 'code': job.codes[0], **fields}
        elif job is not None and 'report' not in fields and job.state in ('waiting', 'part1', 'later'):
            # (12 Dec) the split rule's verdict while part 1 is made: the report is still being sent (the owner's page and
            # chat asked "Please send a report" for a report already on its way)
            fields = {'report': 'sending' if job.state != 'later' else 'later', **fields}
        out.update({k: v for k, v in fields.items() if k != 'tick'})
        if getattr(self, 'mod_mismatch_reason', None) and 'cause' not in out:
            out['cause'] = self.mod_mismatch_reason
        verdict = getattr(self, 'desync_verdict', '')
        if verdict in ('healed', 'apart'):
            out['verdict'] = verdict
            out['split'] = dict(getattr(self, 'desync_split', None) or {})
        return out

    def arm_resync_hold(self, host, round_no, tick_reader=None, alone=False):
        """A resync's next round starts (netlobby): its first steps are watched (resynchold.py). alone: no other player is in it."""
        from . import resynchold
        self.state.stick(resync_hold=None)
        self.resync_hold = resynchold.Hold(host, round_no, self.resync_hold_said, self.log, tick_reader, alone=alone)
        self.log(f'netplay: resync hold: round {round_no}: the first {resynchold.HOLD_STEPS} steps are watched')

    def resync_hold_said(self, verdict, text):
        """The hold check's verdict: state field resync_hold and one line under the page's lines. Held: the page's resync
        line says 'Back in sync' from now on (until 24 Dec it did before the first step, also in a game that never ran one)."""
        from . import joinwords
        text = joinwords.of(text)
        hold = self.resync_hold
        now = self.state.view()[3].get('resync')
        if verdict == 'held' and isinstance(now, dict) and now.get('phase') == 'back':
            from . import rejoin
            self.state.stick(resync={**now, 'text': joinwords.of(rejoin.TEXT['back'])})
        self.state.stick(resync_hold={**(hold.fields() if hold is not None else {'state': verdict}), 'text': text})
        self.note(text)

    def trouble_desync(self, tick, source='master', row=None):
        """The game went out of step at `tick` (seen by this client's sync view, this PC's relay or the master's): the
        page and the chat say so (state field trouble), and while the game runs the automatic desync report is made and
        sent at once (start_desync_report; without it the page and the chat offer Send report)."""
        hold = self.resync_hold
        if hold is not None:
            hold.desync(tick)
        with self.lock:
            if self.desync_tick is not None:
                return
            self.desync_tick = tick
        job = self.start_desync_report(tick, source, row)
        self.first_world(tick)
        self.host_problem('desync', tick)   # this PC's record of it to the game's host (hostreports.py)
        self.log(f'netplay: the desync at step {tick} was seen ({source}): '
                 + ('the desync report is made and sent now' if job is not None else 'the page offers Send report'))
        self.state.stick(trouble=self.trouble_fields(tick=tick, **({'report': 'sending'} if job is not None else {})))

    def others_seen(self, rows):
        """The master's list of a game's reports: the other players' (not this PC's slot) as state field
        reports_others, and a line for each new one."""
        own = int((self.game_now or {}).get('slot') or 0)
        found = {}
        for row in rows or ():
            if isinstance(row, dict) and isinstance(row.get('slot'), int) and row['slot'] != own:
                found[row['slot']] = str(row.get('kind') or 'manual')
        new = sorted(set(found) - set(self.others_reported))
        if not new:
            return
        self.others_reported.update(found)
        self.state.stick(reports_others=[{'slot': slot, 'kind': kind} for slot, kind in sorted(self.others_reported.items())])
        who = ', '.join(f'Player {slot}' + (' (host)' if slot == 1 else '') for slot in new)
        self.log(f'netplay: the master has reports of this game from slot(s) {", ".join(map(str, new))}')
        if not self.report_code:
            self.note(f'{who} sent a problem report for this game. Send yours too: Send report.')

    def watch_reports(self):
        """While the game is recent: the master is asked every minute which players of it sent a report."""
        game_id = (self.game_now or {}).get('game_id')
        if not game_id or not self.config.master_url or self.report_watching == game_id:
            return
        module = self.net.get('masterclient')
        if module is None:
            return
        self.report_watching = game_id
        threading.Thread(target=self.report_watch, args=(module, game_id), name='netplay-report-watch',
                         daemon=True).start()

    def report_watch(self, module, game_id):
        try:
            client = module.MasterClient(self.config.master_url)
        except (ValueError, TypeError):
            return
        client.on_refused = self.refusals.note
        started = time.time()
        try:
            while (self.game_now or {}).get('game_id') == game_id and time.time() - started < self.REPORT_WATCH_S:
                asked = getattr(client, 'game_reports', None)
                if not callable(asked):
                    return
                try:
                    self.others_seen(asked(game_id))
                except master_error_types(self.net) as error:
                    self.log(f'netplay: the reports of the game were not asked: {error_why(error)}')
                except Exception as error:   # noqa: BLE001 - a watcher's failure is a row, never a lost page
                    self.log(f'netplay: report watch: {type(error).__name__}: {error}')
                time.sleep(self.REPORT_POLL_S)
        finally:
            if self.report_watching == game_id:
                self.report_watching = None

    REPORT_TOLD_S = 1.0      # the page hears how far a report is at most this often
    REPORT_COPY_S = 0.5      # the page waits this long for the clipboard to have the code

    def send_report(self, request):
        """REPORT: the report is made and sent in a thread of its own (it takes seconds, on a slow line minutes); the page shows
        the state field report: sending (step: making, what is being done; sending, the MB out and in all; answer, all is out),
        then sent (its code), kept (in the queue, it goes by itself), saved (the Desktop, no server) or failed. One at a time:
        a second press is answered on the page (again)."""
        with self.lock:
            busy = self.report_busy
            self.report_busy = True
        if busy:
            self.log('netplay: REPORT while a report is being made (ignored)')
            self.report_word(again=True)
            return
        with self.report_say:
            self.report_going = {'state': 'sending', 'step': 'making'}
            self.state.stick(report=dict(self.report_going))
        threading.Thread(target=self.report_main, args=(request,), name='netplay-report', daemon=True).start()

    def report_word(self, **fields):
        """More about the report on its way, on the page at once; nothing once it has its end (report_end)."""
        with self.report_say:
            if self.report_going is None:
                return
            self.report_going.update(fields)
            self.report_told_at = time.monotonic()
            self.state.stick(report=dict(self.report_going))

    def report_told(self, step, **fields):
        """report.make_and_send's tell: every new step at once, the numbers in it REPORT_TOLD_S apart."""
        going = self.report_going
        if going is None or going.get('step') == step and time.monotonic() - self.report_told_at < self.REPORT_TOLD_S:
            return
        self.report_word(step=step, **fields)

    def report_end(self, result):
        """The report's last word on the page; from now on the next one may be asked for."""
        with self.report_say:
            self.report_going = None
            self.state.stick(report=result)
        with self.lock:
            self.report_busy = False

    def report_main(self, request):
        from . import report
        outcome = None
        try:
            sources = self.report_sources()
            if sources is None:
                result = {'state': 'failed', 'why': 'This X4 cannot make a report here: open the log folder instead.'}
            else:
                if isinstance(self.desync_tick, int):   # the census records and the log rows around the desync first
                    sources = replace(sources, desync_tick=self.desync_tick)
                game = self.game_now or {}
                attach = self.host_attachments(game.get('game_id') or '')
                if attach:   # this PC hosts: the players' records of the game go along (hostreports.py)
                    sources = replace(sources, attach=attach)
                meta = {'release': self.config.release, 'game': game.get('game_id') or '', 'slot': game.get('slot') or 0,
                        'kind': request.about or 'manual', 'note': report.clean_note(request.text),
                        'phase': self.state.phase, 'desync_tick': self.desync_tick,
                        'others_reported': sorted(self.others_reported)}
                self.attach_report_identity(meta)
                master, _note = self.master()
                outcome = report.make_and_send(sources, meta, names=False, master=master,   # the chat stays out, always
                                               master_url=self.config.master_url or '', log=self.log,
                                               errors=master_error_types(self.net),
                                               keep_usernames=self.report_name_on(), tell=self.report_told)
                result = self.report_result(outcome)
        except Exception as error:   # noqa: BLE001 - the page must hear of it
            import traceback
            self.log(f'netplay: the report failed: {type(error).__name__}: {error}\n' + traceback.format_exc()[-1500:])
            result = {'state': 'failed', 'why': f'The report could not be made ({type(error).__name__}).'}
        self.report_end(result)
        if outcome is not None and outcome.state == 'sent':   # behind the page's word: nothing here can keep it from the player
            try:
                self.send_whole_logs(sources, meta, outcome, False)   # the chat stays out, whatever a page says
            except Exception as error:   # noqa: BLE001 - the report itself is sent
                self.log(f'netplay: the whole log of {outcome.code} was not queued ({type(error).__name__}: {error})')

    def report_copy(self, code):
        """The code to the clipboard in a thread of its own: Windows asks the program that filled it last, and one that stands
        still would keep the page's word back for as long."""
        def copy():
            try:
                self.backend.clipboard_set(code)
            except Exception:   # noqa: BLE001 - Copy on the page does it again
                pass
        thread = threading.Thread(target=copy, name='netplay-report-copy', daemon=True)
        thread.start()
        thread.join(self.REPORT_COPY_S)

    def report_arrived(self, code, entry):
        """A report kept by hand went out of the queue by itself: the page that said so has its code now. No code: the server had
        it already, and its answer was lost (report.arrived)."""
        with self.report_say:
            shown = self.state.sticky.get('report') or {}
            if self.report_going is not None or shown.get('state') != 'kept':
                return
            if not code:
                self.state.stick(report={'state': 'there'})
                return
            self.report_code = code
            self.state.stick(report={'state': 'sent', 'code': code, 'what': str(entry.get('what') or 'the logs'), 'later': True,
                                     'linked': bool((entry.get('meta') or {}).get('game'))})

    def send_whole_logs(self, sources, meta, outcome, names):
        """Send report's whole X4 logs (the running X4's, or the last game's), after its zip: queued with its code and
        sent now in a thread of their own at report.LOG_RATE; what does not go now goes with the queue."""
        from . import report
        logs = report.report_logs(sources)
        if not logs or not outcome.token:
            return
        path = report.queue_logs(sources.local, outcome.code, outcome.token, {**meta, 'kind': 'manual'}, logs,
                                 names=names, master_url=self.config.master_url or '', log=self.log,
                                 keep_usernames=self.report_name_on())

        def send():
            from . import rejoin
            report.low_priority()
            rejoin.wait_resync_quiet()   # not while a resync runs: after the continued game's first step
            try:
                entry = json.loads(path.with_suffix('.json').read_text(encoding='utf-8'))
                master, _note = self.master()
                if master is not None:
                    report.send_entry(path, entry, master, self.log, errors=master_error_types(self.net))
            except Exception as error:   # noqa: BLE001 - the queue keeps it
                self.log(f'netplay: the whole log of {outcome.code} waits in the queue ({type(error).__name__}: {error})')
        threading.Thread(target=send, name='netplay-report-logs', daemon=True).start()

    def report_result(self, outcome):
        """The page's state field report for a report.Outcome."""
        what = outcome.manifest.summary() if outcome.manifest else ''
        if outcome.state == 'sent':
            self.report_code = outcome.code
            self.report_copy(outcome.code)
            if outcome.others:
                self.others_seen(outcome.others)
            return {'state': 'sent', 'code': outcome.code, 'what': what,
                    'linked': bool((self.game_now or {}).get('game_id'))}
        if outcome.state == 'kept':   # the server did not answer: in the queue, sent when it answers (report.keep_manual)
            return {'state': 'kept', 'what': what, 'why': outcome.why, **({'slow': True} if outcome.slow else {})}
        return {'state': 'saved', 'path': outcome.path, 'name': Path(outcome.path).name, 'what': what,
                'why': outcome.why}

    # automatic reports (report.queue_report / send_queue): after every game, never during play; ON unless the player
    # turns "Send logs automatically" off (since 0.27.0, the owner's word: on for every player at the update, whatever
    # an older settings file held; an off chosen from 0.27.0 on is kept: report.load_settings)
    AUTO_SEND_POLL_S = 300         # the queue is looked at this often (and at once after a game)
    SETTINGS_POLL_S = 5            # a settings file that would not open is tried this often (settle_report_settings)
    AUTO_ERROR_GAP_S = 600         # at most one automatic report of a failed host or join in this long

    def start_auto_reports(self):
        """The player's setting (on unless they turned it off), the last auto report's code, and the sender of the
        queue (with sending off it sends only reports the player made by hand; an automatic one queued before waits on
        disk, is sent if the player turns sending on, and is dropped a week after it was made)."""
        from . import report
        folder = self.report_folder()
        self.report_settings = report.load_settings(folder)
        self.installed = installed_launcher()
        self.rig_auto = auto_reports_override()   # a test rig's word (X4MP_AUTO_REPORTS), or None
        if self.rig_auto is None and not self.installed:   # a test launcher: by hand only, unless X4MP_AUTO_REPORTS=1
            self.rig_auto = False
        if 'unread' in self.report_settings:   # everything is off until settle_report_settings has read the file
            self.log('netplay: the report settings file does not open: nothing is sent until it was read')
        else:
            if self.report_settings.get('damaged'):
                self.log('netplay: the report settings file is damaged: every switch is off until the player sets it')
            report.rig_auto_reports(self.report_settings, self.rig_auto)
        self.auto_error_at = 0.0
        self.auto_wake = threading.Event()
        self.auto_sending = False
        self.start_host_reports(folder)
        if folder is None:   # a launcher without logs to send: no setting, no notice
            return
        if any(entry and entry.get('manual') and not entry.get('code') for _path, entry in report.queued(folder)):
            self.state.stick(report={'state': 'kept', 'waiting': True})   # one by hand is left from an earlier start
        self.publish_report_auto()
        self.publish_report_name()
        self.publish_report_save()
        if folder is not None:
            self.report_home = str(folder)
            Flow.LAST[self.report_home] = self
            threading.Thread(target=self.auto_sender, name='netplay-auto-report', daemon=True).start()

    def settle_report_settings(self):
        """The settings file that would not open at the start (report.load_settings), tried again: its values, with the
        player's clicks since then, are in force, on the page and in the file."""
        from . import report
        settings, folder = self.report_settings, self.report_folder()
        if 'unread' not in settings or not report.read_again(folder, settings, self.rig_auto):
            return
        report.save_settings(folder, settings)
        self.log('netplay: the report settings file was read')
        self.publish_report_auto()
        self.publish_report_name()
        self.publish_report_save()
        self.publish_report_host()

    def auto_refused(self):
        """The guard of a test launcher (installed_launcher False): True (and one line in the log) when its master is
        one a release kit's master.json names (the kit it plays with, the kit around this checkout): the players'
        lobby server, compared by the kit's own value. A forgotten X4MP_AUTO_REPORTS=0, a click on the page or a
        queue left on disk then still sends nothing automatic there."""
        url = self.config.master_url or ''
        installed = getattr(self, 'installed', None)
        if (installed_launcher() if installed is None else installed) or not url:
            return False
        try:
            from . import masterclient as module, netkit
        except ImportError:   # a checkout without the master client sends nothing to a master
            return False
        mine = module.normalize_base_url(url)
        for root in (getattr(self.config.kit, 'root', None), netkit.kit_root_of_checkout()):
            if root is not None and mine is not None and module.master_url(root, env={}) == mine:
                self.log(f'netplay: {TEST_REFUSED_LINE} (the master of {Path(root).name}/master.json)')
                return True
        return False

    def publish_report_auto(self):
        settings = self.report_settings
        self.publish_sending()
        # no start-up notice about it (the owner: no banners at a start; sending is on unless the player turned it
        # off on the page, where the setting's own text says what is sent)
        self.state.stick(report_auto={'on': settings['auto'], 'notice': False, 'text': None})
        last = settings.get('last')
        if isinstance(last, dict) and last.get('code'):
            self.state.stick(report_last={'code': str(last['code']), 'kind': str(last.get('kind') or ''), 'auto': True})

    def publish_sending(self):
        from . import report
        self.state.stick(report_all=report.sending(self.report_settings))

    def set_sending(self, on):
        """SENDALL|0/1: the page's one switch "Send logs and problem reports" (the owner, 1 Jan 2027): the logs, the names in
        them, the save with the inputs, and the logs to the host. The four words of before stay for an older page."""
        from . import report
        self.report_settings.pop('saved_auto', None)   # the player's own click (also in a test rig's launcher)
        report.choose_all(self.report_settings, on)
        self.report_settings['notice_release'] = str(self.config.release)
        report.save_settings(self.report_folder(), self.report_settings)
        self.log(f'netplay: logs and problem reports are sent by themselves: {"on" if on else "off"}')
        for publish in (self.publish_report_auto, self.publish_report_name, self.publish_report_save, self.publish_report_host):
            publish()
        self.auto_wake.set()
        if on and getattr(self, 'host_wake', None) is not None:
            self.host_wake.set()

    def publish_report_save(self):
        self.publish_sending()
        self.state.stick(report_save={'on': self.report_settings.get('save') is not False})

    def save_reports_on(self):
        """Whether automatic save & input journal replay transfer is allowed now (opt-out setting + auto on + not refused)."""
        settings = getattr(self, 'report_settings', None) or {}
        return bool(settings.get('auto')) and settings.get('save') is not False and not self.auto_refused()

    def set_save_reports(self, on):
        """SAVEREPORT|0/1: the page's "Send save & inputs for replay tests"."""
        from . import report
        report.choose(self.report_settings, 'save', on)
        report.save_settings(self.report_folder(), self.report_settings)
        self.log(f'netplay: save & input replay reports {"on" if on else "off"}')
        self.publish_report_save()
        self.auto_wake.set()

    def set_auto_reports(self, on):
        """AUTOREPORT|0/1: the page's "Send logs automatically" (and the notice counts as seen)."""
        from . import report
        self.report_settings.pop('saved_auto', None)   # the player's own click (also in a test rig's launcher)
        report.choose(self.report_settings, 'auto', on)
        self.report_settings['notice_release'] = str(self.config.release)
        report.save_settings(self.report_folder(), self.report_settings)
        self.log(f'netplay: automatic reports {"on" if on else "off"}')
        self.publish_report_auto()
        self.auto_wake.set()

    def report_name_on(self):
        settings = getattr(self, 'report_settings', None)
        return not (isinstance(settings, dict) and settings.get('report_name') is False)

    def steam_username(self):
        name, source = self.player_name()
        if source == 'steam' and name:
            return name
        read = getattr(self.backend, 'steam_username', None)
        try:
            return str(read() or '') if callable(read) else ''
        except Exception:   # noqa: BLE001
            return ''

    def log_identity(self, slot=None, role=''):
        from . import playername
        name, source = self.player_name()
        steam_name = name if source == 'steam' else self.steam_username()
        self.log(playername.identity_line(name=name, steam_name=steam_name, slot=slot, role=role))

    def publish_report_name(self):
        settings = self.report_settings
        self.publish_sending()
        name = self.player_name()[0] or self.steam_username() or ''
        self.state.stick(report_name={'on': settings.get('report_name') is not False, 'name': name})

    def set_report_name(self, on):
        """REPORTNAME|0/1: the page's "Include username in reports" (on by default, opt-out)."""
        from . import report
        report.choose(self.report_settings, 'report_name', on)
        report.save_settings(self.report_folder(), self.report_settings)
        self.log(f'netplay: username in reports {"on" if on else "off"}')
        self.publish_report_name()

    def report_player_name(self):
        """The reporter's multiplayer / Steam display username for reports, or '' when opted out or unnamed."""
        from . import playername
        if not self.report_name_on():
            return ''
        return playername.clean(self.player_name()[0] or self.steam_username() or '')

    def report_steam_user(self):
        """The reporter's Steam PersonaName for reports, or '' when opted out or unknown."""
        from . import playername
        if not self.report_name_on():
            return ''
        name, source = self.player_name()
        if source == 'steam' and name:
            return playername.clean(name)
        return playername.clean(self.steam_username() or '')

    def attach_report_identity(self, meta):
        """Attach `player` and `steam_user` to report metadata when not opted out."""
        pname = self.report_player_name()
        suser = self.report_steam_user()
        if pname:
            meta['player'] = pname
        if suser:
            meta['steam_user'] = suser
        return meta

    def seen_report_notice(self):
        from . import report
        self.report_settings['notice_release'] = str(self.config.release)
        report.save_settings(self.report_folder(), self.report_settings)
        self.publish_report_auto()

    LAST = {}   # by the reports' folder: this program's newest flow. Each round in one X4 has a flow of its own, and the
    #             senders of the rounds before it live on

    def playing(self):
        """A game runs on this PC now: this flow's session, that of this program's newest flow (until 1 Jan 2027 the sender
        of a round that was over sent its report and its save, 84 MB, through the whole next round), or the backend's (the
        helper's: a launcher beside it)."""
        for flow in (self, Flow.LAST.get(getattr(self, 'report_home', None))):
            if flow is not None and flow.session_started.is_set() and not flow.session_over.is_set():
                return True
        busy = getattr(self.backend, 'playing', None)
        try:
            return bool(busy()) if callable(busy) else False
        except Exception:   # noqa: BLE001 - unknown: not now
            return True

    # the report at every autosave (savereport.py): one report of a game round, its log in pieces while the game runs
    SAVE_PIECE_WAIT_S = 10.0       # the game's end and a desync's report wait this long at most for a piece that stops

    def autosave_row(self, k, line):
        """client_line: a row of an autosave or of a join in this PC's X4 log. An autosave written: its piece's thread."""
        now, pieces = time.monotonic(), self.round_pieces(k)
        if pieces is None:
            return
        if savereport.SAVE_ROW not in line:
            pieces.join_row(0, 'row', now)
            return
        pieces.saving_at = now
        wait = pieces.saved(now) if savereport.SAVED.search(line) and self.pieces_on() else None
        if wait is not None:
            self.log(f'netplay: report at autosave: the next piece goes in {wait:.0f} s')
            self.piece_thread(pieces)

    def left_line(self):
        """The page's first line once X4 asked LEAVE: the player's own wish, or X4's ended page after an end by itself (a lost
        line: 28 Dec, the host read that he had left)."""
        return ('The game has ended on this PC: its page in X4 says why.' if self.session_info.get('own_end') == 'itself' else
                'You left the session; it goes on for the others.')

    def own_end_row(self, k):
        """client_line: this PC's X4 says that its game has ended. It waits on its ended page now, and the game-end report
        is made only when the player leaves that page; who switches the PC off there would send nothing of the end."""
        pieces = self.round_pieces(k)
        if pieces is None or pieces.client != f'client{k}' or not self.pieces_on():
            return
        self.log(f'netplay: report at the end: what is new goes in {savereport.ENDED_S:.0f} s')
        if pieces.ended(time.monotonic()):
            self.piece_thread(pieces)

    def round_pieces(self, k):
        """The pieces (savereport.Pieces) of the round that runs, made at their first use; None: no game runs."""
        run_dir = self.session_info.get('run_dir')
        if not run_dir or not self.session_started.is_set():
            return None
        run = Path(run_dir).name
        pieces = self.save_reports.get(run)
        if pieces is None:
            game = self.game_now or {}
            pieces = savereport.Pieces(run=run, client=f'client{k}', slot=int(game.get('slot') or k),
                                       game=str(game.get('game_id') or ''))
            self.save_reports = {**dict(list(self.save_reports.items())[-3:]), run: pieces}
        return pieces

    def pieces_on(self):
        settings = getattr(self, 'report_settings', None)
        return bool(settings and settings.get('auto') and self.report_folder() is not None)

    def piece_thread(self, pieces):
        threading.Thread(target=savereport.run, args=(self, pieces), name='netplay-save-report', daemon=True).start()

    def line_echo(self, master):
        """savereport.LineWatch's question: the round trip in ms to the master's UDP echo now (None: no answer), or None
        when there is no echo to ask."""
        nat, address = self.net.get('nat'), None
        errors = (ValueError, TypeError, OSError) + master_error_types(self.net)
        try:
            host, port = master.echo_address()
            address = (socket.gethostbyname(host), int(port))   # asked once: not a name's look-up every two seconds
        except (AttributeError, *errors):
            pass
        if nat is None or address is None:
            return None

        def ask():
            try:
                seen = nat.public_endpoint(address, timeout=savereport.PROBE_WAIT_S)
            except errors:
                return None
            return float(seen[2]) if seen else None
        return ask

    def report_ips(self, pieces=None):
        """The pseudonyms this game's reports gave so far (the autosaves' pieces, the desync report): one address and one
        player keep their name in all of them."""
        known = {}
        for rows in (pieces.ips if pieces is not None else (), self.desync_job.ips if self.desync_job is not None else ()):
            for kind, address, name in rows:
                known.setdefault((kind, address), name)
        return tuple((kind, address, name) for (kind, address), name in known.items())

    def auto_report(self, kind, wait=False, run_dir=None):
        """An automatic report of what just happened (a game's end, a failed host or join): collected now (the game
        folder is fresh) into the queue, sent when nobody plays. Nothing when the player turned it off. run_dir: the
        ended round's game folder: what its autosaves' pieces sent (savereport.py) does not go again."""
        from . import report
        settings = getattr(self, 'report_settings', None)
        sources = self.report_sources()
        if not settings or not settings['auto'] or sources is None or self.auto_refused():
            return None
        if kind == 'error':
            if time.time() - self.auto_error_at < self.AUTO_ERROR_GAP_S:
                return None
            self.auto_error_at = time.time()
        game = self.game_now or {}
        meta = {'release': self.config.release, 'game': game.get('game_id') or '', 'slot': game.get('slot') or 0,
                'kind': kind, 'note': '', 'phase': self.state.phase, 'desync_tick': self.desync_tick,
                'others_reported': sorted(self.others_reported)}
        self.attach_report_identity(meta)
        if kind == 'ended' and getattr(self, 'end_why', ''):   # X4 ended from outside (game_over): the why line
            meta['exit_why'] = self.end_why
        job = self.desync_job
        if job is not None and job.queued:   # the desync report's parts: not sent twice (the census, the log window)
            meta['follows'] = list(job.codes)
            sources = replace(sources, desync_tick=job.tick, census_skip=frozenset(job.census_sent),
                              window_sent=job.window_sent, log_from=tuple(sorted(job.log_sent.items())),
                              ips=tuple(map(tuple, job.ips)))
        elif isinstance(self.desync_tick, int):
            sources = replace(sources, desync_tick=self.desync_tick)
        logs, pieces = None, self.save_reports.get(Path(run_dir).name) if run_dir else None
        if pieces is not None and pieces.code:
            meta['follows'] = [pieces.code, *meta.get('follows', ())]
            sources = replace(sources, ips=self.report_ips(pieces))
            logs = pieces.rest(report.report_logs(sources, dict(sources.log_from)), run_dir)

        save_enabled = self.save_reports_on()

        def make():
            report.low_priority()
            try:
                report.queue_report(sources, meta, self.config.master_url or '', log=self.log, logs=logs,
                                    keep_usernames=self.report_name_on(),
                                    save_enabled=save_enabled)
            except Exception as error:   # noqa: BLE001 - an automatic report never disturbs the game
                self.log(f'netplay: the automatic report was not made: {type(error).__name__}: {error}')
            self.auto_wake.set()
        # a thread of its own also when the caller waits: on Linux a lowered thread cannot raise itself again and every
        # program it starts is as low, and this caller (netlobby.game_over) starts the next game's X4
        maker = threading.Thread(target=make, name='netplay-auto-make', daemon=True)
        maker.start()
        if wait:
            maker.join()
        return True

    def end_now(self, run_dir=None):
        """game_over's quick part, at once when the rest waits for a resync's next round to load (netlobby.game_over):
        no part of the desync report from now on, and the host's game folder in its records' registry (the next round's
        Flow reads that registry when it starts: the players' records of the ended game then go to its folder)."""
        job = self.desync_job
        if job is not None:
            job.cancel.set()
        pieces = self.save_reports.get(Path(run_dir).name) if run_dir else None
        if pieces is not None:
            pieces.stop(close=True)
        target = getattr(self, 'host_target', None)
        if target is not None and target.local is not None and run_dir and getattr(self, 'host_inbox', None) is not None:
            self.host_inbox.set_run_dir(target.local, run_dir)

    def game_over(self, result, run_dir=None):
        """The backend: a session ended and its folder is complete (summary.json, the X4 logs)."""
        from . import framegen, report
        job = self.desync_job
        if job is not None:   # no part of the desync report from now on; one being made or sent is waited for
            job.cancel.set()
            if not job.idle.wait(self.DESYNC_FINAL_WAIT_S):
                self.log('netplay: a part of the desync report is still being sent; the game-end report goes on')
        pieces = self.save_reports.get(Path(run_dir).name) if run_dir else None
        if pieces is not None and not pieces.stop(self.SAVE_PIECE_WAIT_S, close=True):
            self.log('netplay: a piece of the report at an autosave does not stop; the game-end report goes on')
        kind = report.game_end_kind(result, run_dir, self.desync_tick)
        words = ()
        outside = report.outside_end_why(result, run_dir) if kind == 'ended' else {}
        self.end_why = '; '.join(f'{client}: {why}' for client, why in sorted(outside.items()))
        if outside:   # ended from outside (End task, taskkill): no crash; the page says so in plain words
            self.log(f'netplay: the game ended from outside, not by a crash: {self.end_why}')
            words = report.OUTSIDE_END_LINES
        elif kind == 'crash' and report.frame_generation_end(result, run_dir):
            self.log('netplay: X4 ended itself inside its own frame generation (AMD FSR 3)')
            words = framegen.OFF_LINES if framegen.note() else framegen.END_LINES
        if words:
            self.end_lines = words
            with self.lock:
                if self.state.phase == 'idle':
                    self.idle()
        self.host_end(kind, run_dir)
        queued = self.auto_report(kind, wait=True, run_dir=run_dir)
        self.log(f'netplay: the game ended ({kind}): automatic report ' + ('queued' if queued else 'off'))
        if queued:   # the zip now: this launcher may end in a moment (what is left goes with the next start); the whole
            try:     # X4 log after it from the sender thread (minutes at report.LOG_RATE)
                self.send_auto_queue(logs=False)
            except Exception as error:   # noqa: BLE001 - the queue keeps it
                self.log(f'netplay: automatic reports: {type(error).__name__}: {error}')
            self.auto_wake.set()

    # the desync report (docs/NETPLAY.md "Problem reports"): every player's launcher sends its own at the game's first
    # desync while the game runs, in two parts (report.collect_desync), throttled and at the lowest thread priority
    DESYNC_SETTLE_S = 5.0          # after the desync is seen: the census record of that step, the log rows after it
    DESYNC_AFTER_WAIT_S = 420      # part 2 waits this long at most for the census captures after the desync
    DESYNC_POLL_S = 5.0            # ... looking this often
    DESYNC_RETRY_S = 45.0          # a part the master did not take is tried once more after this, then left to the queue
    DESYNC_RATE = 24 * 1024        # bytes a second: the upload beside the running game (a far player has 1 Mbit/s, and plays on it)
    DESYNC_PART2_IN_GAME = False   # part 2 with the whole X4 log, sent beside the running game; else it is made without that log and
    #                                waits in the queue for the game's end, whose report has the log
    DESYNC_FINAL_WAIT_S = 90.0     # the game's end waits this long at most for a part being made or sent

    def start_desync_report(self, tick, source, row=None):
        """The desync report's job (DesyncJob, desync_main in a thread), or None: automatic reports are off, this
        backend makes no reports, no game runs on this PC now (the game-end report has it), or one runs already."""
        settings = getattr(self, 'report_settings', None)
        if not settings or not settings['auto'] or self.report_folder() is None:
            return None
        if not self.session_started.is_set() or self.session_over.is_set() or self.auto_refused():
            return None
        with self.lock:
            if self.desync_job is not None:
                return None
            job = DesyncJob(tick=tick, source=source, game=dict(self.game_now or {}), row=dict(row or {}),
                            seen_at=time.time())
            job.idle.set()
            self.desync_job = job
        threading.Thread(target=self.desync_main, args=(job,), name='netplay-desync-report', daemon=True).start()
        return job

    def desync_meta(self, job):
        game = job.game
        meta = {'release': self.config.release, 'game': game.get('game_id') or '', 'slot': game.get('slot') or 0,
                'note': '', 'phase': 'session', 'source': job.source, 'seen_at': round(job.seen_at, 3),
                'sync_view': job.row, 'others_reported': sorted(self.others_reported)}
        return self.attach_report_identity(meta)

    def desync_sources(self, job):
        sources = self.report_sources()
        return replace(sources, desync_tick=job.tick, ips=self.report_ips(self.running_pieces())) if sources is not None else None

    def running_pieces(self):
        """The pieces of the round that runs now (savereport.Pieces), or None: no autosave yet."""
        run_dir = self.session_info.get('run_dir')
        return self.save_reports.get(Path(run_dir).name) if run_dir else None

    def sending_on(self):
        """Whether something may go to the developers by itself now: the player's switch, asked at every part and every chunk."""
        return bool((getattr(self, 'report_settings', None) or {}).get('auto'))

    def desync_part(self, job, part, window_at=None, follows=(), logs=False, send=True):
        """One part made into the queue and sent now (throttled); a part the master does not take now is tried once
        more, then waits in the queue (sent after the game). logs: the whole X4 log written so far goes after the zip
        (packed now, sent in parts while the game runs; the game-end report goes on from where it stops). ('sent',
        code) or ('later', why) or None (nothing new). send=False: into the queue only."""
        from . import rejoin, report
        if rejoin.resync_running():   # no part made while a resync runs: the ended round's report has it (made once
            return ('later', RESYNC_LATER_LINE)   # the next round's game loads: netlobby.hold_report)
        sources = self.desync_sources(job)
        if sources is None or not self.sending_on():   # switched off since the report began (until 1 Jan 2027 it still went)
            return None
        pieces = self.running_pieces()
        if pieces is not None and logs:   # the autosaves' pieces make way: this part goes on from the last one
            pieces.stop(self.SAVE_PIECE_WAIT_S)
            follows = [*([pieces.code] if pieces.code else ()), *follows]
        meta = {**self.desync_meta(job), **({'follows': list(follows)} if follows else {})}
        job.idle.clear()
        try:
            whole = report.report_logs(sources) if logs else ()
            if pieces is not None and logs:
                whole = pieces.rest(whole)
            path, entry, info = report.queue_desync(sources, meta, job.tick, part, sorted(job.census_sent), window_at,
                                                    self.config.master_url or '', log=self.log, logs=whole,
                                                    keep_usernames=self.report_name_on())
            job.queued.append(path.name)
            job.ips = list(entry.get('ips') or job.ips)
            for item in entry.get('logs') or ():
                if item.get('file'):   # live/clientK/engine-output.log.xz: the game-end report goes on from its end
                    job.log_sent[item['name'].split('/')[1]] = int(item['end'])
                    source = dict(sources.live).get(item['name'][len('live/'):-len('.xz')])
                    if pieces is not None and source is not None and item['name'].split('/')[1] == pieces.client:
                        pieces.went(source, int(item['end']))   # ... and so does the next autosave's piece
            for ticks in info['census'].values():
                job.census_sent.update(ticks)
            job.window_sent = job.window_sent or bool(info['window'])
            if not send:
                self.auto_wake.set()
                return ('later', 'a game runs')
            for attempt in range(2):
                if self.auto_refused():
                    return ('later', TEST_REFUSED_LINE)
                if not self.sending_on():
                    return self.part_thrown_away(path, part)
                master, _note = self.master()
                if master is None:
                    return ('later', 'no master server answers')
                outcome = report.send_entry(path, entry, master, self.log, errors=master_error_types(self.net),
                                            rate=self.DESYNC_RATE, log_rate=self.DESYNC_RATE,
                                            may_go=lambda: self.sending_on() and not job.cancel.is_set() and not rejoin.resync_running())
                if not self.sending_on():   # meanwhile: what did not go yet never goes
                    self.part_thrown_away(path, part)
                    return ('sent', outcome[1]) if outcome[0] in ('sent', 'pending') else None
                if outcome[0] in ('sent', 'pending'):
                    return ('sent', outcome[1])
                if outcome[0] != 'wait' or attempt or job.cancel.wait(self.DESYNC_RETRY_S):
                    return ('later', outcome[-1])
            return ('later', '')
        finally:
            job.idle.set()
            if pieces is not None and logs:
                pieces.go_on()

    def part_thrown_away(self, path, part):
        from . import report
        report.drop(path)
        self.log(f'netplay: desync report part {part}: sending was switched off: what had not gone yet is thrown away')

    def desync_main(self, job):
        """Part 1 a few seconds after the desync (the census records before it and at it, the log around it); part 2
        once the census captures after it are written (or DESYNC_AFTER_WAIT_S passed). The game's end (job.cancel)
        stops what is not made yet: the game-end report then has it."""
        from . import report
        report.low_priority()
        try:
            if job.cancel.wait(self.DESYNC_SETTLE_S) or self.session_over.is_set():
                job.state = 'final'
                self.log('netplay: the game ended before the desync report was made: the game-end report has it')
                return
            job.state = 'part1'
            outcome = self.desync_part(job, 1)
            if outcome is None:
                job.state = 'off'
                self.state.stick(trouble=self.trouble_fields(tick=job.tick))
                return
            if outcome[0] == 'sent':
                self.desync_sent(job, outcome[1])
            else:
                job.state = 'later'
                self.log(f'netplay: desync report part 1 not sent now ({outcome[1]}): it waits in the queue')
                self.state.stick(trouble=self.trouble_fields(tick=job.tick, report='later'))
            if not self.verdict_apart(job):
                return
            census = self.census_after(job)
            if census is None:
                return
            follows = list(job.codes)
            if not self.DESYNC_PART2_IN_GAME:
                self.desync_part(job, 2, window_at=min(census) if census else None, follows=follows, send=False)
                self.log(f'netplay: desync report part 2 (census of steps {sorted(census)}) waits for the end of the game, whose '
                         'report has the whole X4 log')
                return
            outcome = self.desync_part(job, 2, window_at=min(census) if census else None, follows=follows, logs=True)
            if outcome is not None and outcome[0] == 'sent':
                job.codes.append(outcome[1])
                self.log(f'netplay: desync report part 2 sent as {outcome[1]} (census of steps {sorted(census)}, the '
                         'whole X4 log so far)')
        except Exception as error:   # noqa: BLE001 - a desync report never disturbs the game
            import traceback
            self.log(f'netplay: the desync report failed: {type(error).__name__}: {error}\n' + traceback.format_exc()[-1500:])
            if job.state in ('waiting', 'part1'):
                job.state = 'off'
                self.state.stick(trouble=self.trouble_fields(tick=job.tick))
        finally:
            job.idle.set()

    DESYNC_VERDICT_WAIT_S = 90.0   # no verdict of the split rule this long after part 1 (an older page): part 2 as before

    def verdict_apart(self, job):
        """Part 2 (the whole X4 log, the census after the split: megabytes) only for a real desync (11 Dec: a one-step split
        that matched again at the next step made every PC send it). True once the split rule says 'apart', or when it said
        nothing for DESYNC_VERDICT_WAIT_S; a healed split waits on (a later real one sends it); False: the game ended."""
        since = time.time()
        told = False
        while True:
            verdict = job.verdict
            if verdict == 'apart' or (not verdict and time.time() - since >= self.DESYNC_VERDICT_WAIT_S):
                return True
            if verdict == 'healed' and not told:
                told = True
                self.log('netplay: the split matched again: the desync report keeps part 1 (no whole log, no census after it)')
            if job.cancel.wait(self.DESYNC_POLL_S) or self.session_over.is_set():
                return False

    def census_after(self, job):
        """The census ticks after the desync that part 2 takes, once CENSUS_AFTER of them (with those part 1 had) are
        written or DESYNC_AFTER_WAIT_S passed: [ticks] (maybe none: part 2 still takes the whole X4 log so far), or
        None (the game ended: the game-end report has the rest)."""
        from . import report
        deadline = time.time() + self.DESYNC_AFTER_WAIT_S
        while True:
            sources = self.desync_sources(job)
            found = set()
            for _prefix, folder, since in (sources.census if sources is not None else ()):
                found.update(tick for tick, _path, complete in report.census_files(folder, since)
                             if complete and tick >= job.tick)
            had = {tick for tick in job.census_sent if tick >= job.tick}
            new = sorted(found - job.census_sent)[:max(0, report.CENSUS_AFTER - len(had))]
            if len(had) + len(new) >= report.CENSUS_AFTER or time.time() >= deadline:
                return new   # none new: part 2 still takes the whole X4 log
            if job.cancel.wait(self.DESYNC_POLL_S) or self.session_over.is_set():
                return None

    def desync_sent(self, job, code):
        """Part 1 went to the master: its code for the page, the chat line and COPYREPORT."""
        from . import report
        job.codes.append(code)
        job.state = 'sent'
        self.log(f'netplay: desync report part 1 sent as {code} (step {job.tick}, census {sorted(job.census_sent)})')
        self.state.stick(trouble=self.trouble_fields(tick=job.tick, report='sent', code=code),
                         report_last={'code': code, 'kind': 'desync', 'auto': True})
        if not self.report_code:
            self.report_code = code   # COPYREPORT copies it; the others' reports no longer ask for one
        self.report_settings['last'] = {'code': code, 'kind': 'desync', 'game': job.game.get('game_id') or '',
                                        'at': time.time()}
        report.save_settings(self.report_folder(), self.report_settings)

    def replaced(self):
        """This flow's round is over and a newer round's flow has the queue: one sender in a launcher, not one more with every round."""
        return self.session_over.is_set() and Flow.LAST.get(getattr(self, 'report_home', None)) not in (None, self)

    def auto_sender(self):
        report_module = __import__(f'{__package__}.report', fromlist=['report'])
        report_module.low_priority()
        while True:
            self.auto_wake.wait(self.SETTINGS_POLL_S if 'unread' in self.report_settings else self.AUTO_SEND_POLL_S)
            self.auto_wake.clear()
            if self.replaced():
                return
            try:
                self.settle_report_settings()
                self.send_auto_queue()
            except Exception as error:   # noqa: BLE001 - the sender lives on
                self.log(f'netplay: automatic reports: {type(error).__name__}: {error}')

    def send_auto_queue(self, logs=True):
        """The queue to the master once nobody plays (also queued reports of an earlier start), each report's whole X4
        log after it (logs=False: only the zips now). A player who turned it off sends nothing automatic: the queue
        waits and is dropped after a week; the whole log of a report sent by hand still goes."""
        from . import rejoin, report
        folder = self.report_folder()
        if folder is None or not report.queued(folder) or self.playing() or self.auto_sending:
            return []
        if rejoin.resync_heard():   # not while a resync runs: after its first step (this PC's own end is none)
            return []
        auto = self.report_settings['auto']
        if not auto and not any(entry and entry.get('manual') for _path, entry in report.queued(folder)):
            report.send_queue(folder, None, log=self.log)   # only the drop of old ones
            return []
        self.auto_sending = True
        try:
            # the guard of a test launcher (auto_refused): only what was sent by hand goes to that master
            auto = auto and not (any(entry and not entry.get('manual') for _path, entry in report.queued(folder))
                                 and self.auto_refused())
            master, _note = self.master()
            sent = report.send_queue(folder, master, log=self.log, errors=master_error_types(self.net),
                                     may_send=lambda: not self.playing() and not self.replaced() and not rejoin.resync_heard()
                                     and (self.report_settings['auto'] or not auto),
                                     logs=logs, only=lambda entry: auto or bool(entry.get('manual')),
                                     saves_allowed=self.save_reports_on,
                                     there=lambda entry: self.report_arrived('', entry) if entry.get('manual') else None)
        finally:
            self.auto_sending = False
        for code, entry in sent:
            if entry.get('manual'):
                self.report_arrived(code, entry)
        if sent:
            code, entry = sent[-1]
            self.report_settings['last'] = {'code': code, 'kind': (entry.get('meta') or {}).get('kind', ''),
                                            'game': (entry.get('meta') or {}).get('game', ''), 'at': time.time()}
            report.save_settings(folder, self.report_settings)
            self.publish_report_auto()
        return sent

    # players' logs to the host (hostreports.py; docs/NETPLAY.md "Players' logs on the host's PC"): every player's record
    # of a problem (a desync, its own game's stop or crash, a failed start) and of each game's end goes to the game's
    # host by itself; on unless the player turns "Send problem data to the host" off
    HOST_SEND_POLL_S = 30          # the records waiting for the host are looked at this often (and at once when made)
    HOST_SETTLE_S = 5.0            # a desync's record waits this long (the census record of that step, the rows after it)

    def start_host_reports(self, folder):
        from . import hostreports
        self.host_target = None           # where this PC's records of the game running now go (hostreports.Target)
        self.host_made = set()            # (kind, step) of the records of that game made already
        self.host_inbox = self.host_outbox = None
        if folder is None:
            return
        self.host_inbox = hostreports.Inbox(folder, log=self.log, on_arrival=self.host_record_arrived)
        self.host_outbox = hostreports.Outbox(folder, log=self.log)
        self.host_wake = threading.Event()
        self.publish_report_host()
        threading.Thread(target=self.host_sender, name='netplay-host-reports', daemon=True).start()

    def publish_report_host(self):
        from . import hostreports
        self.publish_sending()
        self.state.stick(report_host={'on': self.report_settings.get('host') is not False, 'text': hostreports.HOST_LINE})

    def set_host_reports(self, on):
        """HOSTREPORT|0/1: the page's "Send problem data to the host"."""
        from . import report
        report.choose(self.report_settings, 'host', on)
        report.save_settings(self.report_folder(), self.report_settings)
        self.log(f'netplay: problem data to the host {"on" if on else "off"}')
        self.publish_report_host()
        if on and getattr(self, 'host_wake', None) is not None:
            self.host_wake.set()

    def host_on(self):
        return getattr(self, 'host_inbox', None) is not None and \
            (getattr(self, 'report_settings', None) or {}).get('host') is not False

    def host_session(self, start):
        """A session starts: where this PC's records of it go. The host: its own inbox (the players' records of this
        game are taken from now on, signed with the session's relay token). A player of a direct or LAN game: the
        host's lobby it reached. A game on the master's relay: nowhere (the host's PC is not reachable from outside)."""
        from . import hostreports
        self.host_target, self.host_made = None, set()
        if getattr(self, 'host_inbox', None) is None:
            return
        info = self.session_info.get('rejoin') if isinstance(self.session_info.get('rejoin'), dict) else {}
        name = ''
        try:
            name = str(self.player_name()[0] or '')
        except Exception:   # noqa: BLE001 - the file then says 'player K'
            pass
        arm_at = int(start.arm_at or 0) if isinstance(start.arm_at, int) else 0
        game_id = str(info.get('game_id') or (self.game_now or {}).get('game_id') or '')
        if info.get('role') == 'host':
            session_info = self.session_info
            game = self.host_inbox.add_game(start.token, arm_at, game_id, run_dir=lambda: session_info.get('run_dir'))
            self.host_target = hostreports.Target((), start.token, arm_at, game_id, int(start.slot), name, local=game)
            self.log(f'netplay: host reports: the players\' records of this game go to {game.folder()}')
        elif start.mode in ('direct', 'lan') and info.get('address') and info.get('tcp_port'):
            self.host_target = hostreports.Target(((str(info['address']), int(info['tcp_port'])),), start.token, arm_at,
                                                  game_id, int(start.slot), name)
            self.log(f'netplay: host reports: this PC\'s records of the game go to the host\'s lobby '
                     f'(TCP {int(info["tcp_port"])})' + ('' if self.host_on() else ' (off: none are made)'))
        else:
            self.log('netplay: host reports: a game on the master\'s relay: no records to the host')

    def host_problem(self, kind, tick=None, wait=None):
        """A problem in the game running now: this PC's record of it made (in a thread, at the lowest priority) and
        sent to the host at once. Once per kind and step a game; nothing when off or without a host to send to."""
        target = getattr(self, 'host_target', None)
        if target is None or not self.host_on() or (kind, tick) in self.host_made:
            return False
        self.host_made.add((kind, tick))
        threading.Thread(target=self.host_make, args=(target, kind, tick),
                         kwargs={'wait': self.HOST_SETTLE_S if wait is None and kind == 'desync' else (wait or 0.0)},
                         name='netplay-host-record', daemon=True).start()
        return True

    def host_end(self, kind, run_dir=None):
        """The game is over: this PC's game-end record (its stop, crash or failed start, else the game's end): the
        report's zip of the game folder and the X4 log's gate rows, sent once this PC plays no more."""
        target = getattr(self, 'host_target', None)
        if target is not None and target.local is not None and run_dir:
            self.host_inbox.set_run_dir(target.local, run_dir)   # the host's game folder: the records' place
        self.host_target = None
        if target is None or not self.host_on():
            return False
        own = kind if kind in ('stop', 'crash', 'error') else 'end'
        if (own, None) in self.host_made:
            return False
        self.host_made.add((own, None))
        threading.Thread(target=self.host_make, args=(target, own, None), kwargs={'run_dir': run_dir},
                         name='netplay-host-record', daemon=True).start()
        return True

    def host_make(self, target, kind, tick, wait=0.0, run_dir=None):
        """One record: made into the outbox (or, on the host, into its own inbox)."""
        from . import hostreports, report
        import secrets
        report.low_priority()
        making = None
        try:
            if wait:
                time.sleep(wait)
            sources = self.report_sources()
            if sources is None:
                return
            if run_dir:
                sources = replace(sources, current=Path(run_dir))
            meta = {'release': self.config.release, 'game': target.game_id, 'slot': target.slot, 'kind': kind,
                    'note': '', 'phase': self.state.phase, 'to': 'host',
                    'desync_tick': tick if kind == 'desync' else self.desync_tick}
            work = Path(sources.local) / 'reports' / 'to-host'
            work.mkdir(parents=True, exist_ok=True)
            making = work / f'{secrets.token_hex(6)}.making'
            scrubber = report.this_pc_scrubber(keep_ips=report.master_addresses(self.config.master_url or ''),
                                               names=False)
            if kind == 'desync':
                report.collect_desync(replace(sources, desync_tick=tick), making, meta, scrubber, tick)
            else:
                if isinstance(self.desync_tick, int):
                    sources = replace(sources, desync_tick=self.desync_tick)
                report.collect(sources, making, meta, scrubber)
                if kind != 'error':
                    hostreports.add_log_rows(making, report.report_logs(sources), scrubber, log=self.log)
            if target.local is not None:
                self.host_inbox.store_own(target.local, making, target.slot, kind, tick, target.name)
            else:
                self.host_outbox.add(target, making, kind, tick, problem=kind != 'end')
                self.host_wake.set()
            making = None
        except Exception as error:   # noqa: BLE001 - a record never disturbs the game
            import traceback
            self.log(f'netplay: host reports: the {kind} record was not made: {type(error).__name__}: {error}\n'
                     + traceback.format_exc()[-1200:])
        finally:
            if making is not None:
                making.unlink(missing_ok=True)

    def host_may_send(self, problem):
        """A record goes now: the switch is on and no game loads; a game-end record only while nobody plays."""
        from . import rejoin
        if not self.host_on() or self.state.phase == 'loading' or rejoin.resync_running():   # none while a resync runs
            return False
        return problem or not self.playing()

    def host_sender(self):
        from . import report
        report.low_priority()
        while True:
            self.host_wake.wait(self.HOST_SEND_POLL_S)
            self.host_wake.clear()
            try:
                self.host_outbox.send_due(may_send=self.host_may_send)
            except Exception as error:   # noqa: BLE001 - the sender lives on
                self.log(f'netplay: host reports: {type(error).__name__}: {error}')

    def host_lobby_over(self, lobby_host):
        """The host's job ended: its lobby takes the players' records for a while (hostreports.Inbox.linger)."""
        if getattr(self, 'host_inbox', None) is not None and self.session_started.is_set():
            self.host_inbox.linger(lobby_host)
        else:
            lobby_host.close()

    def host_record_arrived(self, row):
        """A player's record reached this host: the page's list (state field host_reports) and the folder."""
        own = (getattr(self, 'host_target', None) or None)
        rows = [item for item in self.host_inbox.records(row.get('game') or '')
                if own is None or own.local is None or item['slot'] != own.slot]
        self.state.stick(host_reports={'folder': str(Path(row['path']).parent.parent),
                                       'rows': [host_record_line(item) for item in rows[-8:]],
                                       'count': len(rows)})

    def open_host_reports(self):
        view = self.state.view()[3].get('host_reports') if callable(getattr(self.state, 'view', None)) else None
        folder = (view or {}).get('folder')
        if not folder:
            self.note('No player has sent a record to this PC yet.')
            return
        from . import report
        try:
            report.show_in_explorer(folder)
        except OSError as error:
            self.note(f'The folder did not open: {folder} ({error})')

    def host_attachments(self, game_id):
        """Send report on the host: the players' records of this game, problems first (newest first), then the ends."""
        inbox = getattr(self, 'host_inbox', None)
        if inbox is None:
            return ()
        rows = [row for row in inbox.records(game_id, since=time.time() - 6 * 3600) if Path(row['path']).is_file()]
        rows.sort(key=lambda row: (row['kind'] == 'end', -row['at']))
        return tuple((f'players/{row["event"]}/{Path(row["path"]).name}', row['path']) for row in rows)

    # what the jobs report
    def stalled(self, job):
        """A job's step made no progress for job.stall_limit seconds: the job is cancelled and let go (its thread may
        hang in a call nothing can interrupt; what it does later is not the flow's any more), and the page says what
        stood still and what to try."""
        with self.lock:
            if self.job is not job or job.cancelled.is_set():
                return
            minutes = max(1, round(job.stall_limit / 60))
            self.log(f'netplay: {type(job).__name__} made no progress for {job.stall_limit:.0f} s at {job.step_text!r}: '
                     'stopped (#130)')
            job.cancel()
            self.job = None
            self.handover = None
            self.handover_before = None
            self.restarting = False
            plural = 's' if minutes != 1 else ''
        # its thread is let go (it may never end): the master's slot and heartbeat are given up now (lobbyfix-3, 12 Dec:
        # a stalled join's heartbeat held its slot, and every retry of the same player was refused 'every place is taken')
        threading.Thread(target=job.released, name='netplay-release', daemon=True).start()
        with self.lock:
            self.state.set('error', (f'Stopped waiting: {job.step_text} made no progress for {minutes} minute{plural}.',
                                     *self.help_lines(), 'Cancel to go back.'))
        self.auto_report('error')
        self.host_problem('error')

    def failed(self, job, lines, report=True):
        with self.lock:
            if self.job is job:
                kind = getattr(getattr(job, 'request', None), 'kind', '')
                retry = self.retry_text if kind in RETRY_KINDS and self.retry_text else None
                self.state.set('error', [*map(self.titled, lines), 'Cancel to go back.'], **({'retry': retry} if retry else {}))
        if report and not job.cancelled.is_set():
            self.auto_report('error')
            self.host_problem('error')

    def ended(self, job):
        with self.lock:
            if self.job is job and self.state.phase not in ('error', 'session', 'loading', 'restart'):
                self.job = None
                self.idle()

    def begin_session(self, start):
        """A job's session starts: the backend takes it from starts."""
        self.log_identity(slot=getattr(start, 'slot', None))
        try:
            self.host_session(start)
        except Exception as error:   # noqa: BLE001 - the records to the host never hold the game
            self.log(f'netplay: host reports: {type(error).__name__}: {error}')
        try:
            from . import discord_rpc, progress
            if progress.FEED is not None and progress.FEED.launch:
                discord_rpc.notify(
                    'loading',
                    role='host' if start.slot == start.host_slot else 'join',
                    connected=start.clients,
                    max_players=start.clients,
                    session_id=start.token,
                )
        except Exception:   # noqa: BLE001 - presence never interrupts a session start
            pass
        self.starts.put(start)

    def take_start(self, timeout=0.0):
        try:
            return self.starts.get(timeout=timeout) if timeout else self.starts.get_nowait()
        except queue.Empty:
            return None

    def session_running(self, **info):
        """The backend: the session's config is written and it runs (the run folder, a reader of the relay's tick).
        Only now may the page hear 'session': it runs the config and the overlay's files on that phase."""
        self.end_lines, self.end_why = (), ''   # the last game's end words belong to that game
        self.session_info.update(info)
        try:
            lastgame.remember(self.session_info.get('rejoin'))
        except OSError as error:
            self.log(f'netplay: the last game could not be kept: {error.strerror or "the file"}')
        self.session_started.set()

    def end_session(self, result=None):
        """The backend: the session is over (its X4 closed); the job ends its game."""
        self.session_info['result'] = result
        self.session_over.set()
        try:
            from . import discord_rpc, progress
            if progress.FEED is not None and progress.FEED.launch:
                discord_rpc.clear()
        except Exception:   # noqa: BLE001
            pass
        threading.Thread(target=self.show_saved_games, name='netplay-saved-games', daemon=True).start()
        job = self.job
        if job is not None:
            job.cancel()

    # the master
    def master(self, ask=None):
        """(a client of the master server or None, a line for the page or ''). None: no master is configured, this
        checkout has no master client, or the server does not answer (the line then knows why: homecode.Silent); the flow
        then keeps to the LAN. ask: how the first question is asked (a join: Job.ask_patiently); None: once."""
        url = self.config.master_url
        module = self.net.get('masterclient')
        if not url:
            return None, ''
        if module is None:
            return None, 'This launcher has no master client: LAN games only.'
        client, asked, began = server_client(self), [], time.monotonic()

        def question():
            asked.append(1)
            return client.health()
        try:
            health = ask(client, question) if ask else question()
        except master_error_types(self.net) as error:
            fault = homecode.fault_of(error, len(asked), time.monotonic() - began)
            self.log(f'netplay: the master server does not answer: {error_why(error)} ({fault.row()})')
            return None, homecode.Silent(MASTER_SILENT, fault)
        if len(asked) > 1:
            self.log(f'netplay: the master server answered the question no. {len(asked)}, after {time.monotonic() - began:.0f} s')
        old = isinstance(health, dict) and not (health.get('sector_bytes') or health.get('lane_bytes'))   # sectors_as_the_relay_can
        if old != getattr(self, 'old_server', False):
            self.old_server = old
            self.show_loading()
        return client, ''

    def while_busy(self, seconds):
        """Whether a request the server refused as one too many from this address is asked again after `seconds` more: what the
        job itself asks (Job.while_busy). The threads beside it (the lobby's watch, the beats, the steps) ask by their own
        clock, and none of them ends a start."""
        job = self.job
        return job is not None and job.thread is threading.current_thread() and job.while_busy(seconds)

    def master_ping(self, client):
        """(public IP known, round trip in ms or None) through the master's UDP echo (MasterClient.echo_address)."""
        nat = self.net.get('nat')
        echo = getattr(client, 'echo_address', None)
        if nat is None or not callable(echo):
            return False, None
        errors = (ValueError, TypeError) + master_error_types(self.net)
        try:
            address = echo()
            if not address:
                return False, None
            host, port = address
            seen = nat.public_endpoint(host, echo_port=port)
        except errors as error:
            self.log(f'netplay: no echo from the master: {error}')
            return False, None
        if not seen:
            return False, None
        return True, int(round(float(seen[2])))


def line_check(client, net, log=print):
    """Whether this PC's line gives every connection another public address: True, False, or None (not known: no echo, or
    one answer alone; it stops nobody's game). The lobby server's relay hears the addresses the players' web calls came
    from, so X4's packets from one more address are not heard there (a server that takes the game's token instead says
    token_address). Never an address in the log."""
    nat = net.get('nat')
    ask, echo = getattr(nat, 'line_addresses', None), getattr(client, 'echo_address', None)
    if not callable(ask) or not callable(echo):
        return None
    try:
        address = echo()
        seen = ask(address[0], echo_port=address[1]) if address else []
    except (ValueError, TypeError, OSError) + master_error_types(net) as error:
        log(f'netplay: this line was not checked: {error}')
        return None
    changes = len(set(seen)) > 1 if len(seen) > 1 else None
    log(f'netplay: this line: {len(seen)} answers of the server\'s echo, {len(set(seen))} address(es): '
        + {True: 'it takes another address for every connection', False: 'one address', None: 'not known'}[changes])
    return changes


LINE_LATE_S = 6.0   # a net that answered nothing in the first 2 s is asked once more for so long
# The waiting page of a player whose net lets no game packets through (no_packets). A guess, so it stops nobody.
NO_PACKETS = ("Nothing answers this PC's game packets (UDP): a VPN, a firewall or this network may block them. If your game "
              'does not start, try it without the VPN.')


def no_packets(client, net, log=print):
    """True when the server's UDP echo answers this PC nothing at all, asked a second time and longer, though its web part
    answers: X4's packets would most likely not come through either (28 Dec: a player read only 'the host left the game'
    after his X4 had loaded for nothing). False or not known: False."""
    nat = net.get('nat')
    ask, echo = getattr(nat, 'line_addresses', None), getattr(client, 'echo_address', None)
    if not callable(ask) or not callable(echo):
        return False
    try:
        address = echo()
        if not address or ask(address[0], echo_port=address[1], timeout=LINE_LATE_S):
            return False
    except (ValueError, TypeError, OSError) + master_error_types(net):
        return False
    log('netplay: no game packet (UDP) comes back to this PC from the lobby server, asked twice: a VPN, a firewall or this '
        'network may block them')
    return True


def line_beside(client, net, log=print):
    """line_check on a thread of its own: a call that waits up to `wait` seconds for its answer (None: not known yet). Its
    silent() is True once no_packets has found that nothing comes back; nobody waits for that."""
    box, quiet, checked = [], [], threading.Event()

    def check():
        try:
            box.append(line_check(client, net, log))
        finally:
            checked.set()   # (an error in the check: nobody waits for it, as before)
        if box[0] is None and no_packets(client, net, log):
            quiet.append(True)
    threading.Thread(target=check, name='x4mp-line-check', daemon=True).start()

    def answer(wait=0.0):
        checked.wait(wait)
        return box[0] if box else None
    answer.silent = lambda: bool(quiet)
    return answer


def site_pings(client, net, log=print):
    """{region: round trip ms} to the master's relay sites (its health's relay_sites, each with a UDP echo), for the
    master to run a relay-mode game where its slowest player is nearest (master/sites.py). {} when the master lists
    none (a master before 1 Dec) or nothing answers; a site that does not answer is left out."""
    nat = net.get('nat')
    if nat is None or not callable(getattr(client, 'health', None)):
        return {}
    errors = (ValueError, TypeError, OSError) + master_error_types(net)
    try:
        seen = getattr(client, 'health_seen', None)   # the answer of the set-up's first /health (resync-net)
        listed = ((seen() if callable(seen) and resync_net() else client.health()) or {}).get('relay_sites') or []
        base = client.echo_address() if callable(getattr(client, 'echo_address', None)) else None
    except errors:
        return {}
    targets = []
    for site in listed[:8]:
        if not isinstance(site, dict):
            continue
        region, host, port = site.get('region'), site.get('host') or (base[0] if base else ''), site.get('echo_port')
        if not isinstance(region, str) or not host or not isinstance(port, int):
            continue
        targets.append((region, host, port))
    if not targets:
        return {}
    out = {}

    def _ping_one(target):
        region, host, port = target
        try:
            seen_ep = nat.public_endpoint(host, echo_port=port)
        except errors as error:
            log(f'netplay: no echo from relay site {region}: {error}')
            return region, None
        return region, int(round(float(seen_ep[2]))) if seen_ep else None

    if len(targets) == 1:
        region, ms = _ping_one(targets[0])
        if ms is not None:
            out[region] = ms
        return out
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(max_workers=len(targets), thread_name_prefix='x4mp-site-ping') as pool:
        for region, ms in pool.map(_ping_one, targets):
            if ms is not None:
                out[region] = ms
    return out


def lan_target(entry, net):
    """A LAN announcement as a JoinTarget: its code when it has one (the game is the master's), else its candidate
    addresses at its lobby port, the one on this PC's subnet first (netifs.best_for), then the sender's."""
    tcp_port = int(entry.get('tcp_port') or LOBBY_TCP_PORT)
    candidates = [str(ip) for ip in entry.get('candidates') or [] if session.IPV4.fullmatch(str(ip))]
    sender = str(entry.get('ip') or '')
    ordered = order_candidates(candidates, net)
    if session.IPV4.fullmatch(sender) and sender not in ordered:
        ordered.append(sender)
    addresses = tuple((ip, tcp_port) for ip in ordered)
    code = str(entry.get('code') or '-')
    nat = net.get('nat')
    normalized = nat.normalize_code(code) if nat is not None and code != '-' else None
    if normalized:
        return JoinTarget('code', code=normalized, addresses=addresses)
    return JoinTarget('address', addresses=addresses)


def order_candidates(candidates, net, own_ip=None):
    """A host's LAN candidates in the order a joiner tries them: the ones on this PC's own subnet first
    (netifs.best_for with this PC's primary address), then the others as the host gave them."""
    candidates = list(dict.fromkeys(candidates))
    netifs = net.get('netifs')
    if netifs is None or not candidates:
        return candidates
    try:
        ordered = list(netifs.best_for(own_ip or lobby.local_address(), candidates))
    except (OSError, ValueError, TypeError):
        return candidates
    return [ip for ip in ordered if ip in candidates] + [ip for ip in candidates if ip not in ordered]


def plan_text(plan):
    """A resolved join as the request text x4ls lobby --request takes (the Steam helper's hand-over)."""
    kind, value, _ = plan
    if kind == 'game':
        return f'JOINGAME|{value}'
    target = value
    if target.kind == 'code':
        return f'JOINCODE|{target.code}'
    if target.kind == 'invite':
        host, tcp_port = target.addresses[0]
        return f'JOINCODE|{lobby.invite(host, tcp_port, target.token)}'
    return 'JOINCODE|' + ','.join(f'{host}:{port}' for host, port in target.addresses)


class Backend:
    """What the flow needs from the launcher it runs in. x4ls lobby (netlobby.LobbyBackend) makes and installs sessions;
    the Steam helper (steamplay) hands hosting and joining over to x4ls lobby (restart_for)."""

    def restart_for(self, request):
        """True: this request is carried out by starting X4 again elsewhere (the flow says 'restart')."""
        return False

    def clipboard_get(self):
        return lobby.clipboard_get()

    def clipboard_missing(self):
        return lobby.clipboard_missing()

    def clipboard_set(self, text):
        return lobby.clipboard_set(text)

    def host_session(self, players, progress, cancelled, open_slots=(), base_start='', story=None, mode=''):
        """The session to host for this many players (netkit.SessionFiles), open_slots joined while it runs; may close
        X4 to make one. base_start: every player's start ('' the launcher's default); story: its slots 2..N play the
        start's story as their own copies (None: as this PC's game data says, Flow.host_start); mode: 'coop' or
        'factions' ('' the launcher's default: its --mode, else coop)."""
        raise NotImplementedError

    def host_starts(self, mode):
        """(rows, refused) of hoststarts.load for this PC's game, or None (no game data here: hosting keeps its default
        start). Runs in its own thread (Flow.host_starts)."""
        return None

    def save_folder(self):
        """The save folder of this PC's X4 in the session (its join saves are in save/mpjoin), or None."""
        return None

    def install_session(self, files, progress, check=None):
        """X4 runs this session's overlay with its save staged (starts X4 again when it runs another). check (the job's
        Job.wanted) is called right before X4 is changed, closed or started: it raises Cancelled for a cancelled job."""
        raise NotImplementedError

    def restart_why(self, files):
        """Why X4 must close and start again for this session (the page says so first), or None."""
        return None

    def runs_story(self):
        """True while this PC's X4 runs a story session's load order (a story game then needs no restart)."""
        return False

    def page_up(self, wait_s, check=None):
        """True once the X4 of the session shows the Multiplayer page (Job.page_up), waiting at most wait_s (check()
        between looks: a cancel ends the wait). False: not known here (the player's ready then keeps the long wait)."""
        return False

    def kit_session(self):
        """The kit's own session (a playtest kit's overlay and snapshot), or None."""
        return None

    def installed_dlcs(self):
        """{DLC id: version} of the official DLCs this PC's X4 runs with (game.installed_dlcs), or None when unknown: a
        joiner then skips the DLC check."""
        return None

    def active_dlcs(self, files=None):
        """{DLC id: version} of the official DLCs currently loaded in this PC's running X4 view for `files`, or None
        when X4 is not running `files` yet (or unknown)."""
        return None

    def x4_has(self, here, off):
        """X4's own word: the DLC packs it has, the ones of them switched off. Returns those whose folder is here and that it
        does not run with (dlcs.not_loaded); installed_dlcs and active_dlcs leave them out from then on."""
        return ()

    def x4_lacks(self, names):
        """Packs X4 itself says it leaves out, or refuses a save for: they count as not loaded until x4_has says otherwise."""

    def not_loaded_dlcs(self):
        """The packs this PC has a folder of and X4 does not run with, as X4 said last (x4_has); (): none, or not said yet."""
        return ()

    def installed_mods(self):
        """{folder: entry} of the mods this PC has for its X4 (mods.installed), or None when unknown: a joiner of a game
        with mods is then refused (it cannot run them)."""
        return None

    def x4_install(self):
        """This PC's X4 folder, or None when unknown (the host's mod list is then empty)."""
        return None

    def x4_page(self):
        """The launcher profile whose X4's Extensions page is this player's (dlcs.look); None: presses there do not count."""
        return None

    # A backend that can start X4's own Workshop sync has workshop_sync(install, items, say, cancelled): the page's X4 closes,
    # the player's own X4 starts from its folder, and it returns once every item ([{workshop, name, version}]) is in X4's
    # extensions folder (workshop.WorkshopError else); say(line) for the page. Without it the page tells the player.

    def work_folder(self):
        """A folder of this run for a job's own files (the relay's allow list, the copies a host uploads)."""
        raise NotImplementedError

    def report_sources(self):
        """Where Send report takes its files from (report.Sources); None: this launcher cannot make one."""
        return None


def wait_until(predicate, timeout, step=0.05):
    """Test and launcher helper: poll predicate until it is true or timeout seconds pass; its last value."""
    deadline = time.time() + timeout
    while True:
        value = predicate()
        if value or time.time() > deadline:
            return value
        time.sleep(step)


__all__ = ['Request', 'parse_request', 'request_text', 'request_hex', 'request_from_hex', 'JoinTarget', 'join_target',
           'State', 'Network', 'Flow', 'FlowConfig', 'SessionStart', 'RelayPlan', 'Backend', 'Job', 'JobFailed', 'LobbyWatch']


def firewall_rule(executable=None):
    """netsh's arguments for an inbound rule allowing this Python (python.exe beside pythonw.exe), or None off Windows."""
    import os
    import sys
    if os.name != 'nt':
        return None
    exe = Path(executable or sys.executable)
    if exe.name.lower() == 'pythonw.exe':
        exe = exe.with_name('python.exe')
    name = f'{MOD_NAME} ({exe.parent.parent.name or exe.parent.name})'
    return (f'advfirewall firewall add rule name="{name}" dir=in action=allow program="{exe}" enable=yes '
            f'profile=any description="{MOD_NAME}: other players reach the game on this PC directly"')


def firewall_allowed(executable=None, rules_text=None):
    """Whether Windows Firewall has an enabled inbound Allow rule for this Python (python.exe beside pythonw.exe):
    True, False, or None off Windows or when netsh cannot be asked. Windows itself adds such rules ("python.exe", TCP
    and UDP) when the player answers its security alert, which comes when a new program first listens; this tells the
    page whether to offer FIREWALL. Reading the rules needs no administrator rights (netsh, under a second)."""
    import os
    import re as _re
    import subprocess
    import sys
    if os.name != 'nt' and rules_text is None:
        return None
    exe = Path(executable or sys.executable)
    if exe.name.lower() == 'pythonw.exe':
        exe = exe.with_name('python.exe')
    wanted = os.path.normcase(os.path.normpath(str(exe)))
    if rules_text is None:
        # Popen itself, not subprocess.run: the launcher's tests stand in for run() (the overlay build), and an answer
        # nobody can get is 'unknown' (no button), never an error of the page
        try:
            process = subprocess.Popen(['netsh', 'advfirewall', 'firewall', 'show', 'rule', 'name=all', 'dir=in', 'verbose'],
                                       stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                       creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
            out, _ = process.communicate(timeout=20)
        except Exception:   # noqa: BLE001 - OSError, TimeoutExpired, or a stand-in that does not take these arguments
            return None
        if process.returncode:
            return None
        rules_text = out.decode('mbcs' if os.name == 'nt' else 'utf-8', errors='replace')
    for block in _re.split(r'\r?\n\s*\r?\n', rules_text):
        fields = {key.strip().lower(): value.strip() for key, value in _re.findall(r'^([A-Za-z ]+):\s*(.*)$', block, _re.M)}
        program = fields.get('program', '')
        if not program or os.path.normcase(os.path.normpath(program)) != wanted:
            continue
        if fields.get('enabled', '').lower() == 'yes' and fields.get('action', '').lower() == 'allow':
            return True
    return False


SERVER_PING_TARGET_MAX = 400   # session.window_for_rtt caps k at ADAPTIVE_KMAX (8: 236 ms at 30 Hz) anyway


def server_pings(pings, environ=None):
    """The relay-site pings a server's game registers (nethost): each measured round trip raised to
    X4LS_SERVER_PING_TARGET, so the master's drop-in window (session.window_for_rtt of the slowest ping) covers players
    up to that ping; with no site measured, the master's default site gets it. None: not a server with a ping target
    (the pings and the window stay as they are)."""
    text = ((os.environ if environ is None else environ).get('X4LS_SERVER_PING_TARGET') or '').strip()
    if not text.isdigit() or not 0 < int(text) <= SERVER_PING_TARGET_MAX:
        return None
    target = int(text)
    raised = {region: max(float(ms), target) for region, ms in (pings or {}).items()}
    return raised or {'local': target}
