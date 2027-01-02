"""Send report: everything the developers need after a desync, a stop or a failed host or join, in one zip
(docs/NETPLAY.md, "Problem reports").

What goes in (collect): the helper's logs (helper.log, helper-lobby.log) and the newest one or two game folders of
.local/runs (launcher.log, summary.json, desync-status.json, desyncs.log, errors.log, relay.log, native-barrier.json,
each client's X4 log and crash note), and while a session runs the X4 log it writes now and its census records (those
around a desync step first, then the newest: Sources.census). Only text logs and small JSON: never a save (.xml.gz,
.xml), never the session's files (netplay/, saves/, installed/ with the session's config), never anything of the
player's own X4 profile. A long log keeps its start and its end; the zip stops at REPORT_MAX.

What is taken out (Scrubber) before anything is written into the zip: the Windows user name (in paths and alone), the
PC's name, public IP addresses other than the master's (each becomes ip-1, ip-2, ... so that one address stays one
name) and the home network's (lan-1, lan6-1 ...), Steam ids, e-mail addresses, tokens and secrets, join codes and LAN
invites, the players' names (slot-K), company names and the host's game name, and unless the player agrees the players'
chat (chat.log and the chat rows' names and text in the X4 logs). The browser map's rows (every shown player's place)
are left out whole, always.

report.json in the zip says what it holds: the release, the game id and slot (so that the reports of one game's
players link together), what prompted it, the player's note, and every file with its size and what was cut.

Sending (send): the zip goes to the master (POST /api/v1/reports), which answers a short code (R-7KQ2) the player
pastes to us. Without an answer from the master the zip is saved on the Desktop and Explorer shows it.

While a session runs, a report also takes the census records of the running X4 (the profile's x4lan-census-*.txt: the
objects each census capture changed, tools/dev/census_record_diff.py), which x4ls copies into the game folder only at the
end. At a desync (netplay.Flow.trouble_desync) every player's launcher sends a desync report of its own at once, in two
small parts (collect_desync): the census records around the first differing step and the X4 log's rows around it, then
the census captures after it; the report at the game's end leaves out what they sent."""
import ast
import contextlib
from dataclasses import dataclass, field
import glob
import hashlib
import io
import ipaddress
import json
import lzma
import os
from pathlib import Path
import platform
import re
import socket
import shutil
import subprocess
import sys
import threading
import time
import urllib.parse
import zipfile

MIB = 1 << 20
REPORT_MAX = 20 * MIB             # the zip (the master's cap is the same)
FILE_MAX = 6 * MIB                # a text file longer than this keeps its first and last part
FILE_HEAD = 1 * MIB
RAW_MAX = 160 * MIB               # read at most this much text in all (a report is made in seconds)
BARRIER_READ_MAX = 256 * MIB      # a native-barrier.json larger than this is left out
BARRIER_KEEP = 2 * MIB            # ... and one larger than this keeps only the rows around the first desync
NOTE_MAX_BYTES = 150
RUNS_KEPT = 2                     # the newest game folders
RUN_NAME = re.compile(r'\d{8}-\d{6}(?:-(?:lobby|join|hotjoin)\d+(?:-\d+)?)?')
TEXT_SUFFIXES = ('.log', '.txt', '.json', '.jsonl')
SKIPPED_PARTS = {'saves', 'save', 'netplay', 'installed', 'upload', 'join', 'snapshot'}
LEFT_NAMED = 40                    # files of a game folder no report takes, named in its list at most
LAST_GAME = 'netplay-last-game.json'
LAST_GAME_S = 6 * 3600            # a game this old is not offered for a report's game id any more
KINDS = ('manual', 'error', 'ended', 'desync', 'session')
CUT_MARK = '\n[... X4 Online report: {left} bytes of the middle are left out ...]\n'
# The order in a run folder: what tells most first, so the cap cuts the least useful.
FIRST = ('summary.json', 'perf-timings.jsonl', 'launcher.log', 'desync-status.json', 'desyncs.log', 'errors.log', 'x4lan-crash.txt',
         'relay.log', 'native-barrier.json')
# The gate's desync rings (log-1, 12 Dec): written beside a running X4's log only at a desync (diagnostics/damage_ring.h), each
# under DESYNC_FILE_MAX; a desync report and the game's report take them with the log.
RING_FILES = ('x4lan-damage-ring.txt', 'x4lan-event-ring.txt', 'x4lan-view-ring.txt', 'x4lan-script-ring.txt',
              'x4lan-script-old-ring.txt', 'x4lan-timer-ring.txt',
              'x4lan-draws-event-ring.txt', 'x4lan-draws-script-ring.txt')   # as they stood when the scripts' draws first differed


# ---- what is taken out ----
# Not the vote for faster time in a step's receipt (session/seta.h: |V<rule>.<running>.<held>.<non-voting>|, one digit, one digit, two hex
# masks): four numbers with points, but no address, and the same on every PC, while an address's name counts up in each PC's own report.
IPV4 = re.compile(r'(?<![\d.])(?!(?<=\|V)\d\.\d\.\d{1,3}\.\d{1,3}(?=\|))(\d{1,3}(?:\.\d{1,3}){3})(?!\.?\d)')
IPV6 = re.compile(r'(?<![0-9A-Fa-f:.])((?:[0-9A-Fa-f]{0,4}:){2,7}[0-9A-Fa-f]{0,4})(?![0-9A-Fa-f:])')
# C:\Users\<name>, /home/<name>, /Users/<name> (a Mac), Z:\home\<name> (Proton), %-encoded (the gate's K.pct rows) and
# "Documents and Settings" (an old profile path); a name with spaces when a separator follows it (C:\Users\Mara Lind\x)
USERS_PATH = re.compile(r'(?i)(?:(?<![A-Za-z0-9])|(?<=%5C)|(?<=%2F))(Users|home|Documents and Settings)((?:\\\\|\\|/|%5C|%2F)+)'
                        r'((?:%20|[^\\/\n\r\t"\'<>|:*?%]){1,64}?(?=\\|/|%5C|%2F)|[^\\/\s"\'<>|:*?%]+)')
STEAM_ID = re.compile(r'(?<!\d)7656119\d{10}(?!\d)')
# The number of the Steam account is the same person's (the 17 digits less STEAM_BASE). At the places where Steam and X4 name
# a folder by it, it goes by the place; the 17 digits also in hex and with the bytes turned round, and in Steam's two older
# forms; an account that is known (this PC's: steam_accounts, or one the text itself told) wherever its number stands.
STEAM_BASE = 76561197960265728
STEAM_ACCOUNT = re.compile(r'(?i)(\bSteam user |(?:\b|(?<=%5C)|(?<=%2F))userdata(?:[\\/]|%5C|%2F)+|(?:\b|(?<=%5C)|(?<=%2F))Egosoft(?:[\\/]|%5C|%2F)+X4(?:[\\/]|%5C|%2F)+(?=\d{6})'
                           r'|\bGalaxy user nickname for user ID (?=\d{6}))(\d+)')
STEAM_ACCOUNT_MARKS = ('Steam user ', 'userdata', 'Egosoft', 'EgoSoft', 'egosoft',      # (native Linux writes EgoSoft)
                       'user nickname for user ID ')      # GOG's X4 in its own log: the number of the player's GOG account
STEAM_ID_HEX = re.compile(r'(?i)(?<![0-9a-f])(?:0x)?(?=[01]*[2-9a-f])(?:0?1100001[0-9a-f]{8}|[0-9a-f]{8}01001001)(?![0-9a-f])')
STEAM_ID_OLD = re.compile(r'\bU:1:(\d+)|\bSTEAM_[0-5]:([01]):(\d+)')
ACCOUNT_MIN = 100000               # a smaller one is no number to look for (and a test lane's folder is called 45851)
# bounded parts: a long run of letters in a log must not make the search quadratic
EMAIL = re.compile(r'(?<![A-Za-z0-9._%+-])[A-Za-z0-9._%+-]{1,64}@[A-Za-z0-9-]{1,63}(?:\.[A-Za-z0-9-]{1,63}){0,8}\.[A-Za-z]{2,24}')
# up to eight signs between the word and the number: summary.json is written indented ('"secret": "..'), and such a
# text quoted inside another has a backslash before each quote
TOKEN = re.compile(r'(?i)((?:token|secret|ticket)\W{0,8})([0-9a-f]{32})')
CHAT_ROW = re.compile(r'NATIVE_GATE (?:CHAT|CHAT_EVENT|CHAT_LOCAL) ')
CHAT_FIELD = re.compile(r'\b(name|old|text)=\S*')
CHAT_TEXT_FIELD = re.compile(r'\btext=\S*')
# A join code (master/codes.py: XXXX-XXXX of 32 letters and digits) and a LAN invite (lobby.CODE: X4MP-<ip>-<port>-<hex>):
# what lets a stranger into the game. Never sent (the page logs a typed one: netplay.describe JOINCODE).
JOIN_CODE = re.compile(r'(?<![A-Za-z0-9-])[2-9A-HJ-NP-Z]{4}-[2-9A-HJ-NP-Z]{4}(?![A-Za-z0-9-])')
# What a guest TYPES to join (the page's request JOINCODE|, the launcher's row JOINCODE text=): a code in any letter case,
# with or without its hyphen, or the host's own address or name. The field goes by its place, and what it told goes wherever
# it stands. Addresses and stand-ins alone stay for the patterns behind this one.
CODE_PLACE = re.compile(r'(?<![A-Za-z0-9_])(JOINCODE)(?:\|| text=)')
CODE_EXTRAS = re.compile(r'(?:\|(?:start=[A-Za-z0-9_]{0,64}|fresh=[01]))+\Z')
CODE_LEFT = re.compile(r'(?:-|(?:X4MP-|x4mp-)\S*|(?:(?:\d{1,3}(?:\.\d{1,3}){3}|[a-z]+-\d+|<[^<>\r\n]*>)(?::\d{1,5})?(?:[\s,;]+|\Z))*)\Z')
CODE_REFUSED = re.compile(r'(?m)(?:^|(?<=: )|(?<=[\'"=|]))[^\'":=|\r\n]{1,80}?(?= is (?:not a join code \(codes use|neither a join code, an invite code))')
CODE_MARKS = (b'JOINCODE', b'RESYNC_WORD ', b'RESYNC_END_SEEN ')
LAN_INVITE = re.compile(r'(?i)X4MP-(?:\d{1,3}\.){3}\d{1,3}(?:-(?:\d{1,5}(?:-[0-9a-f]{0,32})?)?)?')
# What every player sent in a step, byte for byte in hex: the probe's row 'INPUTS tick=.. blobs=<slot 1>,<slot 2>,..' and the
# relay's native-barrier.json ("blob": per step and slot). A blob (tools/dev/native_gate_inputs.py) is a pilot record or orders
# alone, or 4d 01 and sections of kind, length and bytes in rising kinds. Section 0x43 is the chat: the names the players
# told each other and their lines, as plain text to anybody who reads the hex.
BLOBS_FIELD = re.compile(r'(\bblobs=)([^\s"\'\\]*)')
BLOB_FIELD = re.compile(r'("blob"\s*:\s*")([^"]*)(")')
BLOB_CHAT = 0x43
BLOB_KINDS = frozenset((0x01, 0x43, 0x48, 0x49, 0x4a, 0x4e, 0x4f, 0x50, 0x53, 0x55, 0x56, 0x58, 0x59, 0x5a))
BLOB_ALONE = (0x01, 0x50)         # a pilot record or orders with nothing beside them stand without the 4d 01
BLOB_PILOT_BYTES = 28
# Where the continued game is (rejoin.where_word, the relay's word '2:<code>:<port>:<addresses>'): the join code and the
# host's addresses in hex, in the X4 logs' RESYNC_WORD, relay.log and relay-control.txt.
WHERE_WORD = re.compile(r'2:(?:(?:(?<=\bword=2:)|(?<=\bresync 2:)|(?<=\bresync-slot \d 2:))[0-9a-f:,-]+'
                        r'|(?<![0-9A-Za-z:.-]2:)(?:-|[0-9a-f]{1,32}):(?:-|[0-9a-f]{1,4}):(?:-|[0-9a-f,]*[0-9a-f])(?![0-9A-Za-z:]))')
WHERE_NONE = ('2:-:-:-', '2:-:-:0')
# The same word without its mark: a joiner's X4 tells it so at a Resync (native_gate_probe.lua RESYNC_END_SEEN .. where=).
WHERE_SEEN = re.compile(r'(\bRESYNC_END_SEEN [^\r\n]*?\bwhere=)(\S+)|(?<![A-Za-z0-9_])(where=)((?:-|[0-9a-f]{1,32}):(?:-|[0-9a-f]{1,4}):(?:-|[0-9a-f,]*[0-9a-f])?)')
# X4's own rows that spell a text of its menus: the box of the chat is one, so a line of the chat stood there in plain
# letters (soak, 27 Dec). The text goes whatever it is, to its end on a later row as well.
SHOWN_TEXT = re.compile(r"(Widget system warning\.[^\n']*\bText ')(?:[^\n]*(?=' will not be visible)"
                        r"|(?:(?!\n\[)[\s\S]){0,8000}?(?=' will not be visible)|[^\r\n]*)|(Too many icons in text )[^\r\n]*")
# The LAN ranges whose address names a player's home network: each becomes lan-1, lan-2 ... (one address, one name in a
# report). Loopback, 0.x (also the shape of a release number: 0.26.5.9), multicast and the reserved ones stay.
LAN_NETS = tuple(ipaddress.ip_network(net) for net in ('10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16', '169.254.0.0/16',
                                                      '100.64.0.0/10', 'fc00::/7', 'fe80::/10', 'fec0::/10'))
# The gate's rows that carry a player's name by its slot (native_gate_chat.lua: K.pct-encoded): the scrubber learns
# name -> slot from them and writes slot-K wherever the name shows.
NAME_ROW = re.compile(r'NATIVE_GATE (CHAT|CHAT_EVENT|CHAT_LOCAL|CHAT_NAME_TOLD|CHAT_ARMED|COMPANY_NAME) [^\n]*?'
                      r'\bslot=(\d{1,2})\b[^\n]*?\bname=(\S+)')
# The rows and files that hold a player's name at a known place: there it goes whatever it is, a short one or one of the logs'
# own words too, and the scrubber learns it for every other place (learn_text).
SLOT_NAME = re.compile(r'(NATIVE_GATE (?:(?:CHAT_NAME_TOLD|CHAT_ARMED) [^\n]*?\bslot=(\d{1,2})\b[^\n]*?\bname=|SAVE_SLOT [^\n]*?\bslot=(\d)\b'
                       r'[^\n]*?\bchat=))(?!-(?:\s|$))(\S+)')
IDENTITY = re.compile(r'(\bidentity steam=)([^\n]*?)( name=)([^\r\n]*?)(?=(?: slot=(\d+))?(?: role=\w*)?\s*(?:\n|$))')   # playername.identity_line
NAMES_BY_SLOT = re.compile(r'("(?:names|seated|player_names)"\s*:\s*\{)([^{}]*)(?=\})')     # summary.json's rejoin_info
NAME_BY_SLOT = re.compile(r'("(\d{1,2})"\s*:\s*)"((?:[^"\\\n]|\\.)*)"')
RECORD_FILE = re.compile(r'\bslot(\d{1,2})-(?!player\d+(?:-\d+)?\.zip)[A-Za-z0-9_-]+?((?:-\d+)?\.zip)\b')   # hostreports: slot<K>-<name>.zip
# What the player typed on the Multiplayer page, as the logs write a request, whatever stands before it (the page asks, first
# request, LOBBY REQUEST, <the request> asked for: ..): the game's name, the player's own, a report's note, a custom start's
# name. The launcher's next row says what it understood.
REQUEST = re.compile(r'(?<![A-Za-z0-9_])(HOST|CONTINUE|NAME|REPORT|CARD|CHANGESAVESDIR)\|')
REQUEST_MARKS = ('HOST|', 'CONTINUE|', 'NAME|', 'REPORT|', 'CARD|', 'CHANGESAVESDIR|')
REQUEST_AFTER = re.compile(r' asked for: waiting for X4 to close| while a game runs \(ignored\)')
JSON_ROW = re.compile(r'[ \t]*(?:[\[{][ \t]*)*"')
JSON_TEXT = re.compile(r'(?:[^"\\\r\n]|\\[^rn])*')      # to its end or that of a row in it
ROW_REST = re.compile(r'[^\r\n]*')
# A custom start's name, typed in X4's editor, as the launcher tells whose start is played (its quotes: the launcher's, or
# Python's own for a name with one in it).
START_NAME = re.compile(r"""(\bcustom start )(?:(\\?['"])[^\r\n]*?\2(?= (?:chosen|sent with|of player \d|as player \d|is not |\()|: )|'[^"\r\n]*')""")
START_OF_PLAYER = re.compile(r"(\bplayer \d: )'[^\r\n]*?'(?=, player \d: |\)|[\r\n]|\Z)")
# The folder a player picked for the saves, as the launcher tells it (netplay.change_saves_folder); the one in use now goes
# wherever it stands (own_folders).
SAVES_FOLDER = re.compile(r'(\b[Ss]aves folder (?:set to |not writable \()|\bmoving saves to |\bstill in )(?=[A-Za-z]:|[\\/~])[^\r\n]*?(?=\.? \(moved \d|\): | failed: |\.?(?:[\r\n]|\Z))')
FOLDER_WORDS = {'program files', 'program files (x86)', 'games', 'steam', 'steamlibrary', 'steamapps', 'common', 'x4 foundations', 'x4foundations',
                'gog games', 'gog galaxy', 'x4online', 'x4 online', 'mnt', 'media', 'run', 'home', 'users', 'opt', 'usr', 'var'}
SAVE_FAILED = re.compile(r'(\bPLAYER_SAVE_FAILED why=request text=)[^\r\n]*?(?= at=\d+|[\r\n]|\Z)')   # what a save's request held, whole
# A continued game: 'CONTINUE: <which save> of <the game's name> (2 players, ..', and X4's own name of its saves.
GAME_OF = re.compile(r'(\bCONTINUE: )([^\r\n]*?)( of )([^\r\n]*?)(?= \(\d+ players)')
GAME_NAME_JSON = re.compile(r'("game_name"\s*:\s*)"((?:[^"\\\n]|\\.)+)"')
# A kept save (saves.file_stem): <the game's name>-<what it was saved as>-t<step>, in the rows of the gate and the launcher also
# without the game, and where it is asked for without the step. The player types what it is saved as, and may type a name:
# the game's own words for its saves stay, and the step.
SAVE_STEP = re.compile(r'-t\d+(?![A-Za-z0-9_])')
SAVE_STEM = re.compile(r'[A-Za-z0-9_-]*\Z')
SAVE_STEM_MAX = 120
LONE_BACKSLASH = re.compile(r'(?<!\\)(?:\\\\)*\\\Z')
SAVE_KIND = re.compile(r'(?:\A|-)(c\d|\d{1,3}|desync|host-left|long-session|save|quicksave|autosave|periodic|resync|restart|stop)\Z')
SAVE_LABELS = {'autosave', 'saved game', 'milestone'}      # savedgames.entry, beside the words of SAVE_KIND
SAVE_ROW = re.compile(r'(NATIVE_GATE (?:WARN |WARNING |ERROR )?(?:PLAYER_SAVE|SAVE_AGAIN|LOCAL_SAVE|MP_MENU_SAVE) [^\r\n]*?\bname=)'
                      r'(?![a-z][a-z0-9_]*-M\d{1,3}-slot\d(?!\S))(?!<)(\S+?)(?=(?:-t\d+)?(?:\s|\Z))')      # (a milestone's name is ours)
SAVE_REQUEST = re.compile(r'(\[X4LAN\] SAVE_REQUEST_MD request=\d+\|(?!autosave\|)[^|\r\n]*\|)(?!<)([^\r\n]*?)(?= time=)')
SAVE_TOLD = re.compile(r'(\b[Ss]aved(?: the game)? for everyone: )(?!<)([^\r\n]*?)(?= \((?:Multiplayer page|your save is this))')
SAVE_TOLD_SHORT = re.compile(r'(\b(?:Saving the game for everyone|game saved) \()(?!<)([^\r\n]*?)(?=\)(?:\.\.\.|\s|\Z))')
GAME_WORDS = {'x4 game', 'a game', 'a lan game', 'game'}      # a game nobody gave a name
LEARN_WHOLE = 8 * MIB              # learn_file: a file up to this is read whole, of a longer one the rows of NAME_MARKS
NAME_MARKS = (b'NATIVE_GATE CHAT', b'NATIVE_GATE SAVE_SLOT ', b'identity steam=', b'request HOST ', b'request CONTINUE ', b'LOBBY REQUEST ',
              b'the page asks ', b'what=SetComponentName(', b', class=player)')
# A name typed in the game, for a ship, a station or the player's own character: a stand-in, the same one through the whole
# report (Scrubber.typed). Told by the row of a rename at its step (UI_BUILD_APPLIED .. what=SetComponentName(<component>,<name>),
# to the end of the row: a name may hold brackets itself), and the character's by X4's own rows, the object of class player,
# and by our script's row of a repair.
RENAME_ROW = re.compile(r'(\bwhat=SetComponentName\([^,\n]*,)([^\r\n]*?)(\)(?: scope)?(?: result=error)?)(?=\r?$)', re.M)
CHARACTER = re.compile(r"(\(name=')((?:(?!\(name=')[^\n])*?)(', class=player\))")
CHARACTER_ROW = re.compile(r'(\[X4LAN\] REPAIR_EVENT name=\S* player=)([^\r\n]*?)( suit=)')
TYPED_PLACES = ((RENAME_ROW, 'what=SetComponentName('), (CHARACTER, ', class=player)'), (CHARACTER_ROW, 'REPAIR_EVENT '))
# Where X4 calls an object by its name: (name='X', class=ship_s), component: X (ID: 9), component: 0x9 X. A typed name of one
# plain word (a ship called Miner) is looked for there alone, the logs are full of such words; any other one everywhere.
OBJECT_NAME = r"(\(name='|\bcomponent: (?:[^\r\n()]{1,80}? - )?|\b0x[0-9a-fA-F]+ )(%s)(?=', class=| \(ID: \d+\)|[ ,.;)\]\r\n]|\Z)"
TYPED_MIN = 5
STAND_IN = re.compile(r'(?:typed|slot|name)-\d+|-')
COMPANY_ROW = re.compile(r'(NATIVE_GATE COMPANY_NAME [^\n]*?\bslot=(\d{1,2})\b[^\n]*?\bname=)\S+')
# X4's script log writes the same once more (native_gate_ui_replay.xml CompanyName): a company is called as its player, and
# `short` is that name's first three letters.
COMPANY_SCRIPT = re.compile(r'(\[X4LAN\] COMPANY_NAME slot=(\d{1,2}) faction=\S+ )name=([^\r\n]*) short=[^\r\n]* now=([^\r\n]*)( time=)')
# a control profile's file the player named himself (inputmap_<name>.xml), in any text: the own settings' note names the
# files it brought over (28 Dec: a report without the player's name carried one). X4's own file names stay, and the
# stand-in machine.settings_facts gives. Up to the first .xml of the row: a word too many goes sooner than a name stays.
INPUTMAP_FILE = re.compile(r'(?i)inputmap(?:[_\-](?:\\u[0-9a-f]{4}|[^\\/:*?"<>|\r\n]){0,255}?|\w{1,255}?)\.xml')
INPUTMAP_KEPT = re.compile(r'(?i)inputmap(?:_\d+|-other\d*)?\.xml')
CHAT_NAME_SETTING = re.compile(r'(native_gate_chat_name\s*=\s*)(\'(?:[^\'\\\n]|\\.)*\'|"(?:[^"\\\n]|\\.)*")')
# the host's game name as the launcher logs the page's request (netplay.describe HOST / CONTINUE)
GAME_NAME_FIELD = re.compile(r'(\b(?:HOST|CONTINUE) [^\n]*?\bname=)(\'(?:[^\'\\\n]|\\.)*\'|"(?:[^"\\\n]|\\.)*")')
NAME_MIN = 3
# a player called so is not searched for (the logs are full of these words; the name tells nothing)
NAME_WORDS = {'player', 'players', 'host', 'slot', 'tick', 'name', 'game', 'client', 'relay', 'none', 'true', 'false',
              'error', 'server', 'master', 'lobby', 'chat', 'join', 'test', 'steam', 'ship', 'save', 'step', 'nil'}

# Names this launcher knows (lobby.py / netplay.player_rows: the slot list; nethost: the host's game name), for every
# report made in this process; the scrubber writes slot-K (a name without a known slot: name-1, name-2 ...).
KNOWN_PLAYERS = {}
KNOWN_GAMES = set()


def note_players(slots):
    """The lobby's slot list ({slot: name}) as the page shows it: a report made later writes slot-K for each name."""
    for slot, name in (slots or {}).items():
        if isinstance(name, str) and name.strip():
            KNOWN_PLAYERS[name.strip()] = int(slot) if str(slot).isdigit() else None


def note_game_name(name):
    if isinstance(name, str) and len(name.strip()) >= NAME_MIN:
        KNOWN_GAMES.add(name.strip())


def requests(text, pattern=REQUEST):
    """Each request of the page in `text`: (its word, where its fields begin, where they end). All of the row behind the word
    is its own but what the launcher says after it, or a JSON file's own signs."""
    at = 0
    while (m := pattern.search(text, at)) is not None:
        in_json = JSON_ROW.match(text, text.rfind('\n', 0, m.start()) + 1, m.start())
        at = (JSON_TEXT if in_json else ROW_REST).match(text, m.end()).end()
        after = REQUEST_AFTER.search(text, m.end(), at)
        at = after.start() if after else at
        yield m.group(1), m.end(), at


def typed_codes(text):
    """Where in `text` each thing typed to join stands: (begin, end), without the quotes and the start picked beside it."""
    for _, begin, end in requests(text, CODE_PLACE):
        extras = CODE_EXTRAS.search(text[begin:end])
        end -= len(extras.group(0)) if extras else 0
        quoted = re.match(r'(\\?[\'"])[^\r\n]*\1\Z', text[begin:end]) if text[begin - 1] == '=' else None
        quote = len(quoted.group(1)) if quoted else 0
        yield begin + quote, end - quote


# The rows the browser map reads out of X4's log (webmap/playing.py MARKER): every shown player's name, ship and place.
# They are for the map on this PC only, so a report, a whole log and a record for the host have none of them.
MAP_ROW = 'WEBMAP_PAYLOAD'


def without_map_rows(text):
    """(the text without the map's rows, how many there were)"""
    lines = text.split('\n')
    kept = [line for line in lines if MAP_ROW not in line]
    return '\n'.join(kept), len(lines) - len(kept)


def without_requests(text):
    """(`text` with '-' for the fields of every request, how many there were)."""
    parts, at, found = [], 0, 0
    for _, begin, end in requests(text):
        if end > begin:
            parts += [text[at:begin], '-']
            at, found = end, found + 1
    return ''.join(parts) + text[at:], found


def save_word(label):
    """What a save is called in a list: the game's own word for it, else '<save name>'."""
    word = label.strip().casefold()
    return label if word in SAVE_LABELS or SAVE_KIND.fullmatch(word) else '<save name>'


def kept_name(stem):
    """A kept save's name (its file's without '-t<step>') without what a player typed: the game's name and the save's."""
    kind = SAVE_KIND.search(stem)
    if kind is None:
        return stem if stem == 'x4lan-census' else '<save name>'
    return ('<game name>-' if kind.start() else '') + kind.group(1)


def without_save_names(text):
    """(`text` with every <name>-t<step> in it by kept_name, how many it changed)."""
    parts, at, changed = [], 0, 0
    for m in SAVE_STEP.finditer(text):
        begin = SAVE_STEM.search(text, max(at, m.start() - SAVE_STEM_MAX), m.start()).start()
        begin += text.startswith('-', begin, m.start())      # what stands before it is a stand-in already: '<game name>-c1-t300'
        stem = text[begin:m.start()]
        kept = kept_name(stem) if stem else stem
        if kept != stem and stem[0] in 'bfnrtu' and LONE_BACKSLASH.search(text, max(at, begin - 9), begin):
            # a folder's last sign in a log, or a row's end in a JSON text ('\\n'), which '\\<' would break
            if len(stem) > 1 and kept_name(stem[1:]) == stem[1:]:
                continue
            begin, kept = begin - 1, '/' + kept
        if kept != stem:
            parts += [text[at:begin], kept]
            at, changed = m.start(), changed + 1
    return ''.join(parts) + text[at:], changed


def blob_without_chat(blob):
    """One player's input blob (hex) without its chat section, in the form the game itself would have sent; '-' for
    anything that is not such a blob whole: what cannot be read here is not sent."""
    if not blob:
        return ''
    try:
        data = bytes.fromhex(blob)
    except ValueError:
        return '-'
    if len(data) * 2 != len(blob):
        return '-'
    if data[0] in BLOB_ALONE:
        return blob if data[0] != 0x01 or len(data) == BLOB_PILOT_BYTES else '-'
    if data[:2] != b'\x4d\x01' or len(data) < 5:
        return '-'
    kept, last, at = [], 0, 2
    while at < len(data):
        kind, length = data[at], data[at + 1] if at + 1 < len(data) else 0
        end = at + 2 + length
        if kind not in BLOB_KINDS or kind <= last or not length or end > len(data):
            return '-'
        if kind != BLOB_CHAT:
            kept.append((kind, data[at:end]))
        last, at = kind, end
    if not kept:
        return ''
    if len(kept) == 1 and kept[0][0] in BLOB_ALONE:
        return kept[0][1][2:].hex()
    return '4d01' + b''.join(section for _kind, section in kept).hex()


def spellings(name):
    """`name` as the logs may spell it: as it is; in JSON (\\u00f6, also JSON within JSON); %-encoded (K.pct, a URL); as part
    of a file name, where other letters became a dash or a _ (hostreports.name_key, saves.safe_filename_prefix); and with
    the letters a wrong code page broke. For most names, plain letters and digits, all of these are the name itself."""
    if re.fullmatch(r'[A-Za-z0-9]+', name):
        return {name}
    data = name.encode('utf-8', 'replace')
    quoted = json.dumps(name)[1:-1]
    found = {name, quoted, json.dumps(quoted)[1:-1], re.sub(r'\\u[0-9a-f]{4}', lambda m: '\\u' + m.group(0)[2:].upper(), quoted),
             name.encode('ascii', 'backslashreplace').decode(), urllib.parse.quote(name, safe='~'), urllib.parse.quote_plus(name),
             data.decode('cp1252', 'replace'), data.decode('latin-1')}
    lossy = {re.sub(r'[^A-Za-z0-9_-]+', '-', name).strip('-')[:24], re.sub(r'[^A-Za-z0-9]+', '_', name).strip('_')[:32].strip('_'),
             name.encode('ascii', 'replace').decode(), re.sub(r'[^\x00-\x7f]', '\ufffd', name), data.decode('ascii', 'replace')}
    return found | {text for text in lossy if len(re.findall(r'[A-Za-z0-9]', text)) >= NAME_MIN and searched_name(text)}


# In front of a name: no letter or digit, unless it ends a %20 or a \\n in front of it.
ALONE = r'(?:(?<![A-Za-z0-9%s])|(?<=%%[0-9A-Fa-f]{2})|(?<=\\[nrt]))'


class word:   # noqa: N801 - used as the pattern it stands for
    """A pattern for `text` alone (not inside a longer name), any case, in all its spellings. Most blocks of a log hold none
    of them, and a plain search says so in a hundredth of the pattern's time."""

    def __init__(self, text):
        found = sorted(spellings(text), key=len, reverse=True)
        self.pattern = re.compile('(?i)' + ALONE % '' + '(?:' + '|'.join(map(re.escape, found)) + ')(?![A-Za-z0-9])')
        self.lower = {spelled.lower() for spelled in found}

    def subn(self, instead, text):
        lower = text.lower()
        if not any(spelled in lower for spelled in self.lower):
            return text, 0
        return self.pattern.subn(instead, text)


def searched_name(name):
    """Whether a player's name is looked for in the texts (long enough, not one of the logs' own words)."""
    name = str(name or '').strip()
    return len(name) >= NAME_MIN and not name.isdigit() and name.lower() not in NAME_WORDS


def account_spellings(account):
    """The number of a Steam account as a text may hold it: its digits, in hex, in hex with the bytes turned round. A short hex
    number only in its eight digits: X4's own IDs look like the others."""
    eight = f'{account:08x}'
    return str(account), sorted({eight, bytes.fromhex(eight)[::-1].hex()} | ({f'{account:x}'} if account >> 24 else set()))


class Clean(str):
    """A text that went through Scrubber.apply: the only kind a report's zip takes (ZipWriter.put)."""


class Scrubber:
    """Takes personal data out of a text (apply), counting what it took (counts)."""

    def __init__(self, user_names=(), pc_names=(), home='', keep_ips=(), names=False, players=None, games=(),
                 keep_usernames=False, accounts=(), folders=()):
        self.folders = [folder_pattern(folder) for folder in sorted(set(folders), key=len, reverse=True)]
        self.accounts, self.account_marks, self.account_pattern = set(), (), None
        self.codes, self.code_marks, self.code_pattern = set(), (), None
        for account in accounts:
            self.learn_account(account)
        self.home = str(home or '')
        self.keep_usernames = bool(keep_usernames)
        self.names = bool(names)
        self.preserved_users = set()
        if self.keep_usernames or self.names:
            for pname in dict(players or {}):
                if isinstance(pname, str) and pname.strip():
                    self.preserved_users.add(pname.strip().casefold())
        self.users = [word(name) for name in dict.fromkeys(user_names)
                      if name and len(name) >= 2 and name.strip().casefold() not in self.preserved_users]
        self.pcs = [word(name) for name in dict.fromkeys(pc_names) if name and len(name) >= 2]
        self.keep = set(keep_ips)
        self.ips = {}
        self.typed_known, self.typed_object, self.typed_anywhere, self.typed_spellings = 0, None, None, {}
        self.counts = {}
        self.players = {}            # name -> its replacement (slot-K, name-N)
        self.player_pattern = None
        self.player_spellings = {}
        self.game_names = {name for name in games if searched_name(name)}
        self.games = [word(name) for name in dict.fromkeys(games) if searched_name(name)]
        for name, slot in dict(players or {}).items():
            self.learn(name, slot)

    def learn(self, name, slot=None):
        """A player's name (and its slot when known): written as slot-K (else name-N) from now on. A name the gate
        writes %-encoded (K.pct) is learnt in both spellings."""
        name = str(name or '').strip()
        if not searched_name(name):
            return
        spellings = {name, urllib.parse.unquote(name)}
        token = f'slot-{int(slot)}' if isinstance(slot, int) or str(slot or '').isdigit() else None
        for spelled in spellings:
            if not searched_name(spelled):
                continue
            known = self.players.get(spelled)
            if known is not None and (token is None or known == token):
                continue
            if token is None:
                token = known or f'name-{sum(1 for value in self.players.values() if value.startswith("name-")) + 1}'
            self.players[spelled] = token
            self.player_pattern = None

    def learn_code(self, typed):
        """A join code, or the host's name typed for one: looked for in every text from now on, however it is spelled."""
        from . import nat
        code = nat.normalize_code(typed)
        found = {code} if code else set()
        for part in re.split(r'[,;]', '' if code else typed):
            host = re.sub(r':\d*\Z', '', part.strip())
            if re.fullmatch(r'(?!(?i:x4mp-))(?=[^.]*[A-Za-z0-9-]\.)(?=.*[A-Za-z])[A-Za-z0-9.-]{5,253}', host) and host not in self.keep:
                found.add(host.lower())
        if found <= self.codes:
            return
        self.codes |= found
        self.code_marks = tuple({code[:4].lower() for code in self.codes})
        spelled = [f'{code[:4]}[-_ ]?{code[5:]}' if '.' not in code else re.escape(code) for code in sorted(self.codes)]
        self.code_pattern = re.compile(rf"(?i)(?<![A-Za-z0-9])(?:{'|'.join(spelled)})(?![A-Za-z0-9])")

    def learn_codes(self, text, written=True):
        """The join codes `text` tells: typed, in the Resync's word, or (written) as the launcher writes them."""
        if 'JOINCODE' in text:
            for begin, end in typed_codes(text):
                self.learn_code(text[begin:end])
        for mark, pattern in (('2:', WHERE_WORD), ('where=', WHERE_SEEN)):
            for m in pattern.finditer(text) if mark in text else ():
                code = re.match(r'(?:.*where=|2:)([0-9a-f]{2,32}):', m.group(0))
                if code and len(code.group(1)) % 2 == 0:
                    self.learn_code(bytes.fromhex(code.group(1)).decode('ascii', 'replace'))
        if written and '-' in text:
            for code in set(JOIN_CODE.findall(text)):
                self.written_code(code)

    def written_code(self, code):
        if any(ch.isdigit() for ch in code):       # (four capitals, a hyphen, four capitals may be two words)
            self.learn_code(code)
        return '<code>'

    def scrub_codes(self, text):
        """The join codes, whatever the switch for the names says."""
        self.learn_codes(text, written=False)
        if '-' in text:
            text, found = JOIN_CODE.subn(lambda m: self.written_code(m.group(0)), text)
            self.count('code', found)
        if 'JOINCODE' in text:
            parts, at = [], 0
            for begin, end in typed_codes(text):
                if CODE_LEFT.match(text, begin, end) is None:
                    self.count('code')
                    parts += [text[at:begin], '<code>']
                    at = end
            text = ''.join(parts) + text[at:]
        if ' a join code' in text:
            text, found = CODE_REFUSED.subn('<code>', text)
            self.count('code', found)
        if self.codes:
            low = text.lower()
            if any(mark in low for mark in self.code_marks):
                text, found = self.code_pattern.subn('<code>', text)
                self.count('code', found)
        return text

    def learn_account(self, account):
        """A Steam account's number: looked for in every text from now on."""
        account = int(account)
        if account in self.accounts or not ACCOUNT_MIN <= account < 1 << 32:
            return
        self.accounts.add(account)
        spelled = [account_spellings(number) for number in sorted(self.accounts)]
        digits, hexed = [s[0] for s in spelled], [h for s in spelled for h in s[1]]
        self.account_marks = tuple(dict.fromkeys([*digits, *hexed, *(h.upper() for h in hexed)]))
        self.account_pattern = re.compile(rf"(?<!\d)(?:{'|'.join(digits)})(?!\d)|(?i:(?<![0-9a-z])(?:0x)?0*(?:{'|'.join(hexed)})(?![0-9a-z]))")

    def scrub_steam(self, text):
        """A Steam account in every spelling, whatever the switch for the names says."""
        if '7656119' in text:
            for m in STEAM_ID.finditer(text):
                self.learn_account(int(m.group(0)) - STEAM_BASE)
            text, found = STEAM_ID.subn('<steamid>', text)
            self.count('steamid', found)
        if '1100001' in text or '01001001' in text:
            text, found = STEAM_ID_HEX.subn('<steamid>', text)
            self.count('steamid', found)
        if 'U:1:' in text or 'STEAM_' in text:
            for m in STEAM_ID_OLD.finditer(text):
                self.learn_account(m.group(1) or 2 * int(m.group(3)) + int(m.group(2)))
            text, found = STEAM_ID_OLD.subn('<steamid>', text)
            self.count('steamid', found)
        if any(mark in text for mark in STEAM_ACCOUNT_MARKS):
            for m in STEAM_ACCOUNT.finditer(text):
                self.learn_account(m.group(2))
            text, found = STEAM_ACCOUNT.subn(lambda m: m.group(1) + '<steamid>', text)
            self.count('steamid', found)
        if any(mark in text for mark in self.account_marks):
            text, found = self.account_pattern.subn('<steamid>', text)
            self.count('steamid', found)
        return text

    def learn_rows(self, text):
        """name -> slot from the gate's name rows of `text` (NAME_ROW)."""
        if 'NATIVE_GATE' not in text:
            return
        for m in NAME_ROW.finditer(text):
            value = m.group(3)
            if value != '-' and m.group(1) != 'COMPANY_NAME':
                self.learn(value, int(m.group(2)))

    def learn_text(self, text, codes=True):
        """Every name `text` holds at a known place, players' and the game's. A report's files are all read for names before
        the first one is cleaned: the launcher's logs go over many games, and stand before the X4 logs that tell who played."""
        if codes:
            self.learn_codes(text)
        if self.names or self.keep_usernames:
            return
        self.learn_rows(text)
        if 'NATIVE_GATE SAVE_SLOT' in text:
            for m in SLOT_NAME.finditer(text):
                self.learn(urllib.parse.unquote(m.group(4)), int(m.group(2) or m.group(3)))
        if 'identity steam=' in text:
            for m in IDENTITY.finditer(text):
                for name in (m.group(2), m.group(4)):
                    self.learn(name, m.group(5))
        if '"names"' in text or '"player_names"' in text:
            for found in NAMES_BY_SLOT.finditer(text):
                for m in NAME_BY_SLOT.finditer('' if found.group(1).startswith('"seated') else found.group(2)):
                    try:
                        self.learn(json.loads(f'"{m.group(3)}"'), int(m.group(2)))
                    except ValueError:
                        pass
        if 'CONTINUE: ' in text:
            for m in GAME_OF.finditer(text):
                self.learn_game(m.group(4))
        if '"game_name"' in text:
            for m in GAME_NAME_JSON.finditer(text):
                try:
                    self.learn_game(json.loads(f'"{m.group(2)}"'))
                except ValueError:
                    pass
        if any(mark in text for mark in REQUEST_MARKS):
            for kind, begin, end in requests(text):
                fields = text[begin:end].split('|')
                if kind == 'NAME':
                    self.learn(fields[0])
                elif kind in ('HOST', 'CONTINUE') and len(fields) > 2:
                    self.learn_game(fields[2])
        if 'name=' in text:
            for m in GAME_NAME_FIELD.finditer(text):
                try:
                    self.learn_game(ast.literal_eval(m.group(2)))
                except (ValueError, SyntaxError):
                    pass
        for pattern, mark in TYPED_PLACES:
            if mark in text:
                for m in pattern.finditer(text):
                    self.typed(m.group(2))

    def learn_game(self, name):
        name = str(name or '').strip()
        if (searched_name(name) and name.lower() not in GAME_WORDS and name not in self.game_names
                and not re.match(r'[a-z0-9_]+=', name)):   # (a request without a name goes on with slot=1, start=..)
            self.game_names.add(name)
            self.games.append(word(name))

    def typed(self, name):
        """The stand-in of a name typed in the game: typed-1, typed-2 ..; a player's name keeps the player's."""
        name = name.strip()
        if not name or STAND_IN.fullmatch(name):
            return name
        return self.players.get(name) or self.pseudonym(name, 'typed')

    def scrub_typed(self, text):
        """The typed names at their places, and wherever else one stands."""
        found = 0
        for pattern, mark in TYPED_PLACES:
            if mark in text:
                text, n = pattern.subn(lambda m: m.group(1) + self.typed(m.group(2)) + m.group(3), text)
                found += n
        known = {name: token for (kind, name), token in self.ips.items() if kind == 'typed'}
        if len(known) != self.typed_known:
            self.typed_known = len(known)
            longest = sorted(known, key=len, reverse=True)
            self.typed_object = re.compile(OBJECT_NAME % '|'.join(map(re.escape, longest)))
            self.typed_spellings = {spelled: known[name] for name in longest if not re.fullmatch('[A-Za-z]*', name)
                                    for spelled in spellings(name) if len(spelled) >= TYPED_MIN and re.search('[^\\W\\d_]{2}', spelled)}
            anywhere = sorted(self.typed_spellings, key=len, reverse=True)
            self.typed_anywhere = re.compile(ALONE % '_' + '(' + '|'.join(map(re.escape, anywhere)) + ')(?![A-Za-z0-9_])') if anywhere else None
        if any(name in text for name in known):
            text, n = self.typed_object.subn(lambda m: m.group(1) + known[m.group(2)], text)
            found += n
        if self.typed_anywhere is not None and any(spelled in text for spelled in self.typed_spellings):
            text, n = self.typed_anywhere.subn(lambda m: self.typed_spellings[m.group(1)], text)
            found += n
        self.count('typed', found)
        return text

    def known_places(self, text):
        """The names at their known places out of `text`, whatever they are."""
        found = 0
        if 'NATIVE_GATE' in text:
            text, n = SLOT_NAME.subn(lambda m: f'{m.group(1)}slot-{m.group(2) or m.group(3)}', text)
            found += n
        if 'identity steam=' in text:
            text, n = IDENTITY.subn(lambda m: m.group(1) + self.players.get(m.group(2).strip(), '-') + m.group(3)
                                    + self.players.get(m.group(4).strip(), '-'), text)
            found += n
        if '"names"' in text or '"seated"' in text or '"player_names"' in text:
            text, n = NAMES_BY_SLOT.subn(lambda m: m.group(1) + NAME_BY_SLOT.sub(lambda k: f'{k.group(1)}"slot-{k.group(2)}"', m.group(2)), text)
            found += n
        if '.zip' in text:
            text, n = RECORD_FILE.subn(lambda m: f'slot{m.group(1)}-player{m.group(1)}{m.group(2)}', text)
            found += n
        self.count('player', found)
        found = 0
        if any(mark in text for mark in REQUEST_MARKS):
            text, n = without_requests(text)
            found += n
        for mark, pattern, instead in (('custom start ', START_NAME, '<start name>'), ("player ", START_OF_PLAYER, '<start name>'),
                                       ('PLAYER_SAVE_FAILED ', SAVE_FAILED, '-'), ('aves ', SAVES_FOLDER, '<folder>'),
                                       ('still in ', SAVES_FOLDER, '<folder>')):
            if mark in text:
                text, n = pattern.subn(lambda m, instead=instead: m.group(1) + instead, text)
                found += n
        if 'CONTINUE: ' in text:
            text, n = GAME_OF.subn(lambda m: m.group(1) + save_word(m.group(2)) + m.group(3) + '<game name>', text)
            found += n
        if '"game_name"' in text:
            text, n = GAME_NAME_JSON.subn(lambda m: m.group(1) + '"<game name>"', text)
            found += n
        for mark, pattern in (('SAVE', SAVE_ROW), ('SAVE_REQUEST_MD ', SAVE_REQUEST), ('for everyone: ', SAVE_TOLD),
                              ('game', SAVE_TOLD_SHORT)):
            if mark in text:
                text, n = pattern.subn(lambda m: m.group(1) + kept_name(m.group(2)), text)
                found += n
        if '-t' in text:
            text, n = without_save_names(text)
            found += n
        self.count('game_name', found)
        return text

    def scrub_players(self, text):
        if not self.players:
            return text
        if self.player_pattern is None:
            self.player_spellings = {spelled: token for name, token in self.players.items() for spelled in spellings(name)}
            self.player_spellings.update(self.players)   # (one player's name may be another's as a file name)
            alternatives = sorted(self.player_spellings, key=len, reverse=True)
            self.player_pattern = re.compile(ALONE % '_' + '(' + '|'.join(re.escape(n) for n in alternatives) + r')(?![A-Za-z0-9_])')
        if not any(spelled in text for spelled in self.player_spellings):   # (as in word)
            return text
        text, found = self.player_pattern.subn(lambda m: self.player_spellings[m.group(1)], text)
        self.count('player', found)
        return text

    def lan(self, address, text, prefix):
        if address.is_loopback or text in self.keep or not any(address in net for net in LAN_NETS
                                                                 if net.version == address.version):
            return text
        self.count('lan')
        return self.pseudonym(text, prefix)

    def count(self, what, number=1):
        if number:
            self.counts[what] = self.counts.get(what, 0) + number

    def pseudonym(self, address, prefix):
        key = (prefix, address)
        if key not in self.ips:
            self.ips[key] = f'{prefix}-{sum(1 for kind, _ in self.ips if kind == prefix) + 1}'
        return self.ips[key]

    def ip4(self, match):
        text = match.group(1)
        try:
            address = ipaddress.IPv4Address(text)
        except ValueError:
            return text
        if not address.is_global:
            return self.lan(address, text, 'lan')
        if text in self.keep:
            return text
        self.count('ip')
        return self.pseudonym(text, 'ip')

    def ip6(self, match):
        text = match.group(1)
        if text.count(':') < 2:
            return text
        try:
            address = ipaddress.IPv6Address(text)
        except ValueError:
            return text
        if not address.is_global:
            return self.lan(address, str(address), 'lan6')
        if str(address) in self.keep:
            return text
        self.count('ip')
        return self.pseudonym(str(address), 'ip6')

    def users_path(self, match):
        if match.group(3).lower() in ('public', 'default', 'all users', '<user>', 'steamuser'):   # steamuser: Proton's
            return match.group(0)
        self.count('user')
        return f'{match.group(1)}{match.group(2)}<user>'

    def control_profile(self, match):
        """A control profile's file name in a text without the player's name: X4's own stays, one he typed goes."""
        if INPUTMAP_KEPT.fullmatch(match.group(0)):
            return match.group(0)
        self.count('control_profile')
        return 'inputmap-other.xml'

    def chat(self, line):
        if self.names or not CHAT_ROW.search(line):
            return line
        self.count('chat')
        if self.keep_usernames:
            return CHAT_TEXT_FIELD.sub('text=-', line)
        return CHAT_FIELD.sub(lambda m: f'{m.group(1)}=-', line)

    def blobs(self, value):
        """The players' inputs of a step (hex, a comma between the slots). Without the chat, always; without the players'
        names nothing of it at all: a name typed for a ship or a company stands in the other sections."""
        if not value or value == '-':
            return value
        self.count('input')
        if not self.names and not self.keep_usernames:
            return '-'
        return ','.join(blob_without_chat(blob) for blob in value.split(','))

    def where(self, match):
        if match.group(0) in WHERE_NONE:
            return match.group(0)
        self.count('code')
        return WHERE_NONE['0' in match.group(0).rpartition(':')[2].split(',')]   # (0: rejoin.KEPT_MARK, no address)

    def where_seen(self, match):
        word = match.group(2) or match.group(4)
        if word in ('-', *(none[2:] for none in WHERE_NONE)):
            return match.group(0)
        self.count('code')
        return (match.group(1) or match.group(3)) + WHERE_NONE['0' in word.rpartition(':')[2].split(',')][2:]

    def apply(self, text):
        if text.startswith('WORLD_RECORD_') and only_census(text):
            return Clean(text)
        if MAP_ROW in text:   # whatever else the player agreed to: where everybody is every 60 steps goes nowhere
            text, found = without_map_rows(text)
            self.count('map', found)
        text = self.scrub_codes(text)
        if 'blobs=' in text:
            text = BLOBS_FIELD.sub(lambda m: m.group(1) + self.blobs(m.group(2)), text)
        if '"blob"' in text:
            text = BLOB_FIELD.sub(lambda m: m.group(1) + self.blobs(m.group(2)) + m.group(3), text)
        if '2:' in text:
            text = WHERE_WORD.sub(self.where, text)
        if 'where=' in text:
            text = WHERE_SEEN.sub(self.where_seen, text)
        if 'Widget system' in text or 'Too many icons' in text:
            text, found = SHOWN_TEXT.subn(lambda m: (m.group(1) or m.group(2)) + '-', text)
            self.count('text', found)
        if 'X4MP-' in text or 'x4mp-' in text:
            text, found = LAN_INVITE.subn('<invite>', text)
            self.count('code', found)
        if not self.names:
            if not self.keep_usernames:
                self.learn_text(text, codes=False)          # (scrub_codes had them)
                if 'inputmap' in text.lower():
                    text = INPUTMAP_FILE.sub(self.control_profile, text)
                text = self.scrub_typed(self.known_places(text))
                for pattern in self.folders:
                    text, found = pattern.subn('<folder>', text)
                    self.count('user', found)
            if 'NATIVE_GATE CHAT' in text:
                text = '\n'.join(self.chat(line) for line in text.split('\n'))
            if 'COMPANY_NAME' in text:   # a company's name a player typed (factions mode)
                text, found = COMPANY_ROW.subn(lambda m: f'{m.group(1)}company-{m.group(2)}', text)
                self.count('player', found)
            if not self.keep_usernames and '[X4LAN] COMPANY_NAME ' in text:
                text, found = COMPANY_SCRIPT.subn(lambda m: f'{m.group(1)}name=company-{m.group(2)} short=- now='
                                                  + (f'company-{m.group(2)}' if m.group(4) == m.group(3) else 'other') + m.group(5), text)
                self.count('player', found)
            if not self.keep_usernames and 'native_gate_chat_name' in text:
                text, found = CHAT_NAME_SETTING.subn(lambda m: m.group(1) + "'<player>'", text)
                self.count('player', found)
            if 'name=' in text:
                text, found = GAME_NAME_FIELD.subn(lambda m: m.group(1) + "'<game name>'", text)
                self.count('game_name', found)
            for pattern in self.games:
                text, found = pattern.subn('<game name>', text)
                self.count('game_name', found)
        if self.home:
            for spelled in {self.home, self.home.replace('\\', '/'), self.home.replace('\\', '\\\\'), json.dumps(self.home)[1:-1]}:
                found = text.lower().count(spelled.lower())
                if found:
                    self.count('user', found)
                    text = re.sub(re.escape(spelled), lambda _m: '%USERPROFILE%', text, flags=re.IGNORECASE)
        text = USERS_PATH.sub(self.users_path, text)
        if not self.names and not self.keep_usernames:   # after the paths: a player called as the PC's user keeps %USERPROFILE% in a path
            text = self.scrub_players(text)
        for pattern in self.users:
            text, found = pattern.subn('<user>', text)
            self.count('user', found)
        for pattern in self.pcs:
            text, found = pattern.subn('<pc>', text)
            self.count('pc', found)
        if '@' in text:
            text, found = EMAIL.subn('<email>', text)
            self.count('email', found)
        text = self.scrub_steam(text)
        text, found = TOKEN.subn(lambda m: m.group(1) + '<token>', text)
        self.count('token', found)
        text = IPV4.sub(self.ip4, text)
        if text.count(':') >= 2:
            text = IPV6.sub(self.ip6, text)
        return Clean(text)


def learn_file(scrubber, path, start=0, pause=0.0):
    """The names a file holds at known places (Scrubber.learn_text), before anything is cleaned. A long log is searched for
    its few rows that name somebody, about a second for a gigabyte; with `pause` a breath after each MiB (X4 plays)."""
    marks = CODE_MARKS if scrubber.names or scrubber.keep_usernames else NAME_MARKS + CODE_MARKS     # (names stay: the codes alone)
    try:
        with Path(path).open('rb') as handle:
            if handle.seek(0, os.SEEK_END) - start <= LEARN_WHOLE:
                handle.seek(start)
                scrubber.learn_text(handle.read(LEARN_WHOLE).decode('utf-8', 'replace'))
                return
            handle.seek(start)
            rest = b''
            while True:
                data = handle.read(MIB)
                block = rest + data
                cut = block.rfind(b'\n') + 1 if data else len(block)
                for mark in marks:
                    at = block.find(mark, 0, cut)
                    while at >= 0:
                        after = block.find(b'\n', at, cut)
                        after = cut if after < 0 else after
                        scrubber.learn_text(block[block.rfind(b'\n', 0, at) + 1:after].decode('utf-8', 'replace'))
                        at = block.find(mark, after, cut)
                if not data:
                    return
                rest = block[cut:] if len(block) - cut < MIB else b''
                if pause:
                    time.sleep(pause)
    except OSError:
        return


def steam_accounts():
    """The numbers of the Steam accounts of this PC: the signed-in one and each that Steam keeps a folder for."""
    from . import linuxplat, ownsettings, steamlib
    found = set()
    for ask in (ownsettings.steam_user, *((lambda: linuxplat.active_user(None),) if sys.platform.startswith('linux') else ())):
        with contextlib.suppress(Exception):   # no Steam, or none signed in: the places and the 17 digits still go by their shape
            found.add(int(ask() or 0))
    with contextlib.suppress(Exception):
        found |= {int(folder.parent.name) for folder in steamlib.user_configs()}
    return found


def own_part(folder, home=''):
    """`folder` down to its last word that is no program's (D:\\Mara\\SteamLibrary\\steamapps: D:\\Mara), or None: nothing of
    it is the player's own, or only the home folder, which goes by itself."""
    parts = re.split(r'([\\/]+)', str(folder).rstrip('\\/'))
    own = [i for i in range(2, len(parts), 2) if parts[i].casefold() not in FOLDER_WORDS]
    if not own:
        return None
    part = ''.join(parts[:own[-1] + 1])
    inside = [re.sub(r'[\\/]+', '/', text).rstrip('/').casefold() + '/' for text in (str(home), part)]
    return None if home and inside[0].startswith(inside[1]) else part


def folder_pattern(folder):
    """`folder` in every spelling a log has: \\, / and a doubled \\ between its words, JSON's letters, %5C."""
    words = [word for word in re.split(r'[\\/]+', folder) if word]
    spelled = r'(?:\\+|/+|%5C|%2F)'.join('(?:' + '|'.join(sorted({re.escape(s) for s in spellings(word)}, key=len, reverse=True)) + ')' for word in words)
    return re.compile(('(?<![A-Za-z0-9])' if folder[:1] not in '\\/' else r'(?:\\|/)+') + spelled + r'(?![A-Za-z0-9_])', re.IGNORECASE)


def own_folders(home=''):
    """The words of this PC's folders that a player chose: the saves', X4's (the folder he named, Steam's library, GOG's)."""
    from . import game
    found = []
    for ask in ('chosen_saves_folder', 'chosen_folder', 'steam_install', 'gog_install'):
        with contextlib.suppress(Exception):
            found.append(getattr(game, ask)())
    return [part for folder in found if folder and (part := own_part(folder, home))]


def this_pc_scrubber(keep_ips=(), names=False, env=os.environ, keep_usernames=False, extra_players=()):
    """A Scrubber for this PC: its user name (USERNAME and the profile folder's name), its names, its home folder."""
    home = env.get('USERPROFILE') or os.path.expanduser('~')
    users = [env.get('USERNAME', ''), Path(home).name if home else '']
    try:
        import getpass
        users.append(getpass.getuser())
    except Exception:   # noqa: BLE001 - no user name known: the paths are still scrubbed by their shape
        pass
    pcs = [env.get('COMPUTERNAME', ''), socket.gethostname().split('.')[0]]
    players = {**{name: None for name in own_names(env)}, **{name: None for name in extra_players if name}, **KNOWN_PLAYERS}
    return Scrubber(user_names=users, pc_names=pcs, home=home if len(home) > 3 else '', keep_ips=keep_ips, names=names,
                    players=players, games=KNOWN_GAMES, keep_usernames=keep_usernames, accounts=steam_accounts(), folders=own_folders(home))


def own_names(env=os.environ):
    """This player's own names, read on this PC only: the name set on the page and the Steam display name (unless
    X4LS_STEAM_NAME=0); a report writes slot-K (or name-1) for them."""
    found = []
    try:
        from . import playername
        found.append(playername.page_name())
        if env.get('X4LS_STEAM_NAME', '') != '0':
            found.append(playername.steam_persona_name())
    except Exception:   # noqa: BLE001 - no name known: the lobby's list and the gate's rows still name them
        pass
    return [name for name in found if name]


def master_addresses(url):
    """The master's addresses (what the session needs, kept in the logs): its host name's IPv4/IPv6 addresses."""
    host = urllib.parse.urlsplit(url or '').hostname if url else None
    if not host:
        return set()
    try:
        return {info[4][0] for info in socket.getaddrinfo(host, None)}
    except OSError:
        return {host}


# ---- what goes in ----
@dataclass
class Sources:
    """Where a report's files come from: the .local folder (helper logs, the last game), the runs folder, the game
    folder of the session running now (first, whatever its name), and live files (arcname, path) such as the X4 log
    being written."""
    local: Path
    runs: Path
    current: Path | None = None
    live: tuple = ()
    census: tuple = ()                 # (arcname prefix, profile folder, since): a running X4's census records (live/)
    desync_tick: int | None = None     # the game's first desync: the census records and a log window around it first
    census_skip: frozenset = frozenset()   # census ticks a desync report of this game sent (the game-end report skips them)
    window_sent: bool = False          # a desync report sent the log window around the desync (not again at the end)
    log_from: tuple = ()               # (client folder, byte): where the whole X4 log goes on (a desync report sent the rest)
    live_from: tuple = ()              # (live arcname, byte): where THIS game's session starts in a live X4 log (an X4 kept
                                       # open through resyncs in place writes every round into one log): the log window's start
    ips: tuple = ()                    # (kind, address, pseudonym): the names an earlier report of the game gave
    machine: dict | None = None        # machine.report_files' context: profile (the session profile), log (its X4 log)
    attach: tuple = ()                 # (arcname, path): the players' records this host received (hostreports.py),
                                       # zips scrubbed on their own PCs: stored as they are, newest problem first
    session: tuple = ()                # (overlay, snapshot) of the game running here: its config block (every session
                                       # switch) goes in, the snapshot's SHA-256 names the base a replay starts from
    replay: tuple = ()                 # optional explicit (kind, path) replay files (never put into report.zip)


@dataclass
class Manifest:
    files: list = field(default_factory=list)     # {name, size, cut}
    left_out: list = field(default_factory=list)  # {name, why}
    runs: list = field(default_factory=list)
    zip_bytes: int = 0
    scrubbed: dict = field(default_factory=dict)

    def summary(self):
        """'helper.log and 2 game folders: 14 files, 1.3 MB' for the page."""
        parts = []
        if any(entry['name'].startswith('helper') for entry in self.files):
            parts.append('the helper log')
        if self.runs:
            parts.append(f'{len(self.runs)} game folder' + ('s' if len(self.runs) != 1 else ''))
        if any(entry['name'].startswith('live/') and entry['name'].endswith('.log') for entry in self.files):
            parts.append("this game's X4 log")
        census = sum(1 for entry in self.files if Path(entry['name']).name.startswith('x4lan-census-'))
        if census:
            parts.append(f'{census} census record' + ('s' if census != 1 else ''))
        what = ', '.join(parts) if parts else 'the report note'
        return f'{what}: {len(self.files)} files, {self.zip_bytes / MIB:.1f} MB'


LIVE_CENSUS_KEPT = 3                 # census records of a running game in a report (about 2 MB of text each, ~1 MB zipped)


def newest_census_records(folder, count=LIVE_CENSUS_KEPT):
    """The newest census records of a running X4's profile (x4lan-census-<k>.txt, native_gate_world_record: k is the
    capture's number modulo the records kept, so the newest are the newest written), newest first."""
    try:
        found = [path for path in Path(folder).glob('x4lan-census-*.txt') if path.is_file()]
        found.sort(key=lambda path: path.stat().st_mtime, reverse=True)
    except OSError:
        return []
    return found[:count]


def newest_runs(runs, count=RUNS_KEPT, current=None):
    """The newest game folders (their names start with the time), the current one first."""
    found = []
    if current is not None and Path(current).is_dir():
        found.append(Path(current))
    try:
        listed = sorted((path for path in Path(runs).iterdir() if path.is_dir() and RUN_NAME.fullmatch(path.name)),
                        key=lambda path: path.name, reverse=True)
    except OSError:
        listed = []
    for path in listed:
        if len(found) >= count:
            break
        if all(path.resolve() != other.resolve() for other in found):
            found.append(path)
    return found[:count]


def run_files(run, rest=None):
    """The text files of a game folder that go into a report, in their order (FIRST, then the clients', then the rest).
    rest: a list that takes the others (Path; a skipped folder once), which stay on this PC."""
    chosen = []
    for path in Path(run).rglob('*'):
        try:
            if not path.is_file():
                continue
        except OSError:
            continue
        relative = path.relative_to(run)
        skipped = next((k for k, part in enumerate(relative.parts[:-1]) if part.lower() in SKIPPED_PARTS), None)
        if skipped is not None or path.suffix.lower() not in TEXT_SUFFIXES or path.name.lower() == 'native-inputs.jsonl':
            stays = path if skipped is None else Path(run).joinpath(*relative.parts[:skipped + 1])
            if rest is not None and stays not in rest:
                rest.append(stays)
            continue
        chosen.append(path)

    def rank(path):
        name = path.name
        if name in FIRST:
            return (0, FIRST.index(name), str(path))
        if name == 'engine-output.log':
            return (1, 0, str(path))
        if name.startswith('x4lan-census-'):
            return (3, 0, str(path))
        return (2, 0, str(path))
    return sorted(chosen, key=rank)


def plain_text(path):
    """Whether the cleaner can read a file: not UTF-16 nor a packed one (each has a zero byte at its head: gzip, zip, xz), whose
    names no pattern would find."""
    with Path(path).open('rb') as handle:
        head = handle.read(LOG_HEAD)
    return b'\0' not in head and not head.startswith((b'\xff\xfe', b'\xfe\xff'))


def read_text(path, budget, file_max=FILE_MAX, file_head=FILE_HEAD):
    """(text, cut): the file as text; a long one keeps its first file_head bytes and its end up to file_max, both of whole
    lines: the rest of a row cut in two has lost the word that tells the scrubber what it is."""
    size = path.stat().st_size
    limit = min(file_max, max(0, budget))
    with path.open('rb') as handle:
        if size <= limit:
            data = handle.read(limit)
            return data.decode('utf-8', 'replace'), False
        head = handle.read(min(file_head, limit // 2))
        tail_size = max(0, limit - len(head))
        handle.seek(max(len(head), size - tail_size))
        tail = handle.read(tail_size)
    if b'\n' in head:
        head = head[:head.rfind(b'\n') + 1]
    if b'\n' in tail:
        tail = tail[tail.find(b'\n') + 1:]
    left = size - len(head) - len(tail)
    return head.decode('utf-8', 'replace') + CUT_MARK.format(left=left) + tail.decode('utf-8', 'replace'), True


def reduced_barrier(path):
    """native-barrier.json, at most BARRIER_KEEP: its verdict and mismatch fields, and the states of the ticks
    around the first desync (and the last common ones). None when it is too large to read or not JSON."""
    size = path.stat().st_size
    if size <= BARRIER_KEEP:
        return path.read_text(encoding='utf-8', errors='replace'), False
    if size > BARRIER_READ_MAX:
        return None, True
    try:
        data = json.loads(path.read_text(encoding='utf-8', errors='replace'))
    except ValueError:
        return None, True
    if not isinstance(data, dict):
        return None, True
    states = data.get('states') if isinstance(data.get('states'), dict) else {}
    first = data.get('first_digest_mismatch')
    keep = set()
    ticks = sorted(int(tick) for tick in states if str(tick).lstrip('-').isdigit())
    if isinstance(first, int):
        keep.update(tick for tick in ticks if abs(tick - first) <= 3)
    keep.update(ticks[-3:])
    data['states'] = {str(tick): states.get(str(tick), states.get(tick)) for tick in sorted(keep)}
    for heavy in ('released_at', 'live_inputs', 'common_ticks'):
        if heavy in data:
            data[heavy] = f'(left out of the report: {len(data[heavy]) if hasattr(data[heavy], "__len__") else "?"} rows)'
    data['report_reduced'] = 'states: only the ticks around the first desync and the last three'
    return json.dumps(data, indent=1, default=str), True


class ZipWriter:
    """The zip, written entry by entry; an entry that would take it over the cap is left out."""

    def __init__(self, path, cap):
        self.path = Path(path)
        self.cap = cap
        self.handle = self.path.open('wb')
        self.zip = zipfile.ZipFile(self.handle, 'w', zipfile.ZIP_DEFLATED, compresslevel=6)

    def size(self):
        return self.handle.tell()

    def put(self, name, text):
        """The one way a text goes in: through the cleaner (Clean), or not at all."""
        if not isinstance(text, Clean):
            raise TypeError(f'{name} did not go through the cleaner')
        self.zip.writestr(name, text.encode('utf-8'))

    def add(self, name, text, reserve=0):
        """True when the entry went in. The compressed size is measured first, so the cap holds; not while the text would
        fit as it is (each text was compressed twice until 28 Dec)."""
        data = text.encode('utf-8')
        if self.size() + len(data) + len(data) // 1000 + 1024 + reserve > self.cap:
            buffer = io.BytesIO()
            with zipfile.ZipFile(buffer, 'w', zipfile.ZIP_DEFLATED, compresslevel=6) as probe:
                probe.writestr(name, data)
            if self.size() + len(buffer.getvalue()) + reserve > self.cap:
                return False
        self.put(name, text)
        return True

    def add_stored(self, name, path, reserve=0):
        """Another player's record as it is (a zip his launcher cleaned: record_clean), when it fits under the cap."""
        if self.size() + Path(path).stat().st_size + 1024 + reserve > self.cap:
            return False
        self.zip.write(path, name, compress_type=zipfile.ZIP_STORED)
        return True

    def close(self):
        self.zip.close()
        self.handle.close()


# ---- census records (native_gate_world_record, session/world_hash.h; tools/dev/census_record_diff.py) ----
CENSUS_HEAD = re.compile(rb'WORLD_RECORD_([12]) tick=(\d+) objects=\d+ changed=\d+ rows=(\d+) state=\S+\n')
# bytes per object row (WORLD_RECORD_ROW: fixed width, newline included) by the record's version: 2 (12 Dec) adds the raw
# hull, shield value and shield changed-time bits to each row
FIRST_WORLD = 'x4lan-census-first-t'  # + <step>.txt: the world files of the first unlike step, kept in the game folder (firstworld.py)
CENSUS_ROWS = {b'1': 120, b'2': 171}
CENSUS_ROW = CENSUS_ROWS[b'2']
CENSUS_ONLY = re.compile(r'WORLD_RECORD_([12]) tick=\d+ objects=\d+ changed=\d+ rows=\d+ state=[A-Z0-9_]+(?::[0-9a-f]+)*\n')
CENSUS_NUMBERS = re.compile(r'[0-9a-f \n-]*')
CENSUS_CUT = re.compile(r'\n\[\.\.\. X4 Online report: \d+ bytes of the middle are left out \.\.\.\]\n')   # CUT_MARK


def only_census(text):
    """Whether a text is a census record and nothing besides: the gate's head line, then rows of hex numbers of the record's
    fixed width (read_text may have cut its middle). Such a text holds nothing of a person, and it goes into a report as
    it is (Scrubber.apply): the records were nearly all of the 19 to 40 s a report took (28 Dec), and a number of a row
    that looks like the player's Steam account broke the row."""
    head = CENSUS_ONLY.match(text)
    if head is None:
        return False
    width = CENSUS_ROWS[head.group(1).encode('ascii')]
    for rows in CENSUS_CUT.split(text[head.end():], maxsplit=1):
        count, rest = divmod(len(rows), width)
        if rest or rows.count('\n') != count or rows[width - 1::width] != '\n' * count or not CENSUS_NUMBERS.fullmatch(rows):
            return False
    return True


CENSUS_BEFORE = 2                 # a desync report takes the last records before the first differing step ...
CENSUS_AFTER = 2                  # ... and the first ones at or after it (the capture that names the split, and the next)


def census_record(path):
    """(tick, complete) of a census record file, or None when it is none. complete: its size is the header's rows of
    fixed width (a record the gate's writer thread is still writing is not)."""
    try:
        path = Path(path)
        size = path.stat().st_size
        with path.open('rb') as handle:
            head = handle.read(512)
    except OSError:
        return None
    match = CENSUS_HEAD.match(head)
    if not match:
        return None
    return int(match.group(2)), size == match.end() + int(match.group(3)) * CENSUS_ROWS[match.group(1)]


def census_files(folder, since=0.0):
    """[(tick, path, complete)] of the census records in a profile or client folder, by tick; a file older than `since`
    (a game before this one in the same profile) is not listed."""
    out = []
    try:
        paths = sorted(Path(folder).glob('x4lan-census-*.txt'))
    except OSError:
        return out
    for path in paths:
        try:
            if since and path.stat().st_mtime < since:
                continue
        except OSError:
            continue
        found = census_record(path)
        if found is not None:
            out.append((found[0], path, found[1]))
    return sorted(out, key=lambda item: item[0])


def pick_census(records, tick, sent=(), before=CENSUS_BEFORE, after=CENSUS_AFTER):
    """The complete records around the desync step `tick` not sent yet: the last `before` before it (the census agreed
    there, so census_record_diff can name the split exactly) and the first `after` at or after it."""
    whole = [item for item in records if item[2]]
    earlier = [item for item in whole if item[0] < tick][-before:] if before else []
    later = [item for item in whole if item[0] >= tick][:after]
    return [item for item in earlier + later if item[0] not in set(sent)]


# ---- a window of a long X4 log around one step ----
TICK_FIELD = re.compile(rb'\btick=(\d{1,9})\b')
WINDOW_BLOCK = 64 * 1024
WINDOW_MAX = 6 * MIB              # the rows around the desync step (an X4 log of a session grows by up to ~10 MB a minute)
WINDOW_HEAD = 256 * 1024          # ... and the log's start (the boot, the session's config and defaults)
WINDOW_MARK = '\n[... X4 Online report: {what} ...]\n'
RECORD_ROW = re.compile(rb'\bDESYNC_RECORD first=(\d{1,9}) ')   # the first line of the probe's record of a parting
RECORD_NEAR = 64                  # ... of this parting: its step, or at most a round of the far sectors away
RECORD_BACK = 512 * MIB           # how far back from the log's end the record is looked for
RECORD_READ = 32 * MIB            # what is read from the record on
# The rings the probe writes out behind its record (13 MB of UI_LAZY_ROW in a game of three hours), least useful
# first: a window too small for all of them goes without the first ones. The whole log has them.
RECORD_DUMPS = ('UI_LAZY_ROW', 'BODY_POSE_ROW', 'NAV_OCTREE_LOOKUP', 'ANIM_SERVED_ROW', 'ANIM_LOAD_ROW',
                'ANIM_CLOCK_HOLD_ROW', 'WARP_RNG_ROW', 'PATH_TRANSFORMS_ROW', 'BODY_CLOCK_ROW')


def block_tick(handle, offset, block=WINDOW_BLOCK):
    """The median step (tick=N fields) of the log's block at offset, or None when it names none."""
    handle.seek(offset)
    ticks = sorted(int(value) for value in TICK_FIELD.findall(handle.read(block)))
    return ticks[len(ticks) // 2] if ticks else None


def offset_of_tick(handle, size, tick, block=WINDOW_BLOCK, low=0):
    """The offset of the first block whose rows are at step `tick` or later (a binary search on the rows' tick=
    fields; a block without any counts as earlier: the load's rows come first), searched from byte `low` on (this
    session's start in a log of several sessions: each counts from tick 0)."""
    high = size
    while high - low > block:
        middle = (low + high) // 2
        found = block_tick(handle, middle, block)
        if found is None or found < tick:
            low = middle
        else:
            high = middle
    return low


def offset_of_record(handle, size, tick, low=0, block=4 * MIB):
    """The offset of the line in which X4 wrote down the parting at step `tick` (RECORD_ROW), or None. A search by
    steps cannot find it: old rows (RECORD_DUMPS) stand behind it, and offset_of_tick walks past them to the log's
    end (26 Dec 2026: two players' reports of one parting, both without the rows that name its ship). A record stands
    behind its step: nothing in front of one of an earlier step can be this one's, so the search ends there."""
    high, low = size, max(low, size - RECORD_BACK)
    while high > low:
        start = max(low, high - block)
        begin = max(low, start - 256)   # a line on the edge of two blocks is whole in one of them
        handle.seek(begin)
        data = handle.read(high - begin)
        for found in reversed(list(RECORD_ROW.finditer(data)) if b'DESYNC_RECORD' in data else ()):
            line = data.rfind(b'\n', 0, found.start()) + 1
            if not line and begin > low:
                continue   # its line starts in front of `begin`: whole in the next block
            if abs(int(found[1]) - tick) <= RECORD_NEAR:
                return begin + line
            if int(found[1]) < tick:
                return None
        high = start
    return None


def record_rows(handle, size, start, budget):
    """(data, end, left out): the log's whole lines from byte `start` on, at most `budget` bytes of them, without as
    many of RECORD_DUMPS as it takes; end: the byte behind the last line; left out: {ring: its rows left out}."""
    handle.seek(start)
    data = handle.read(min(size - start, RECORD_READ))
    lines = data[:data.rfind(b'\n') + 1].splitlines(keepends=True)
    total, out = sum(map(len, lines)), {}
    marks = [(name, f' {name} '.encode('ascii')) for name in RECORD_DUMPS]
    kinds = [next((name for name, mark in marks if mark in line[:120]), None) for line in lines]
    for name in RECORD_DUMPS:
        if total <= budget:
            break
        rows = [len(line) for line, kind in zip(lines, kinds) if kind == name]
        if rows:
            out[name] = len(rows)
            total -= sum(rows)
    kept, size_kept, end = [], 0, start
    for line, kind in zip(lines, kinds):
        if kind not in out:
            if size_kept + len(line) > budget:
                break
            kept.append(line)
            size_kept += len(line)
        end += len(line)
    return b''.join(kept), end, out


def log_window(path, tick, budget=WINDOW_MAX, head=WINDOW_HEAD, block=WINDOW_BLOCK, session=0):
    """(text, info): the start of an X4 log's session and the rows around step `tick` (40 % of `budget` before it),
    whole lines only. info: {size, start, end, first, last} (offsets and the steps of the window's first and last rows).
    A parting X4 wrote down at `tick` (offset_of_record) is the window: a sixteenth before its first line, then its
    rows and the steps behind it, without the dumped rings that have no room (info's left_out: {ring: rows}).
    `session`: the byte where this game's session starts in the log: an X4 kept open through resyncs in place writes
    every round into one log, each round counting from tick 0 (12 Dec: a host's desync record carried the round
    before's rows); the head and the search start there and the earlier sessions are left out (one mark line)."""
    path = Path(path)
    size = path.stat().st_size
    session = session if 0 < session < size else 0
    earlier = (WINDOW_MARK.format(what=f'{session} bytes of this X4\'s earlier sessions left out (resyncs in place); '
                                       'this session follows') if session else '')
    with path.open('rb') as handle:
        if size - session <= head + budget:
            handle.seek(session)
            data = handle.read(size - session)
            ticks = TICK_FIELD.findall(data)
            return earlier + data.decode('utf-8', 'replace'), {'size': size, 'start': session, 'end': size, 'whole': True,
                                                               'first': int(ticks[0]) if ticks else None,
                                                               'last': int(ticks[-1]) if ticks else None}
        top_end = session + head
        record = offset_of_record(handle, size, tick, low=session)
        left_out = {}
        if record is not None:
            start = max(top_end, record - budget // 16)
            data, end, left_out = record_rows(handle, size, start, budget)
        else:
            at = offset_of_tick(handle, size, tick, block, low=session)
            start = max(top_end, at - int(budget * 0.4))
            end = min(size, start + budget)
            start = max(top_end, end - budget)
            handle.seek(start)
            data = handle.read(end - start)
        handle.seek(session)
        top = handle.read(head)
    if start > session:   # whole lines: from the first line start after `start` (the head ends in the middle of one too)
        cut = data.find(b'\n')
        if cut >= 0:
            data = data[cut + 1:]
            start += cut + 1
    cut = data.rfind(b'\n')
    data = data[:cut + 1] if cut >= 0 else data
    top = top[:top.rfind(b'\n') + 1] or top
    ticks = TICK_FIELD.findall(data)
    info = {'size': size, 'start': start, 'end': end if record is not None else start + len(data),
            'first': int(ticks[0]) if ticks else None, 'last': int(ticks[-1]) if ticks else None}
    without = ''
    if left_out:
        info['left_out'] = left_out
        without = ' without ' + ', '.join(f'{rows} {name}' for name, rows in left_out.items())
    text = (earlier + top.decode('utf-8', 'replace')
            + WINDOW_MARK.format(what=f'{start - session - len(top)} bytes left out; the rows around step {tick} follow '
                                      f'(steps {info["first"]}..{info["last"]}){without}')
            + data.decode('utf-8', 'replace')
            + (WINDOW_MARK.format(what=f'{size - info["end"]} bytes after this left out') if info['end'] < size else ''))
    return text, info


class Bundle:
    """One report zip being written: every text through the scrubber, the cap kept, the manifest kept up."""

    def __init__(self, out_zip, scrubber, cap=REPORT_MAX):
        self.manifest = Manifest()
        self.writer = ZipWriter(out_zip, cap)
        self.scrubber = scrubber
        self.cap = cap
        self.reserve = 64 * 1024   # report.json is written last
        self.budget = RAW_MAX
        self.out = Path(out_zip)
        self.machine = None       # machine.json as written (add_machine): the summary's source
        self.config_sha = ''      # the session's config block's SHA-256 (add_machine)
        self.told = None          # told(files so far) hears of every file (make_and_send's page)

    def add_text(self, name, text, cut=False):
        self.budget -= len(text)
        clean = self.scrubber.apply(text)
        name = self.scrubber.scrub_steam(name).replace('<steamid>', 'steamid')      # (no < in a file's name)
        if self.writer.add(name, clean, self.reserve):
            self.manifest.files.append({'name': name, 'size': len(clean.encode('utf-8')), 'cut': cut})
            return True
        self.manifest.left_out.append({'name': name, 'why': f'the report is full ({self.cap >> 20} MB)'})
        return False

    def add_file(self, name, path, kind=None, file_max=FILE_MAX, file_head=FILE_HEAD):
        if self.told is not None:
            self.told(len(self.manifest.files) + 1)
        try:
            if not plain_text(path):
                self.manifest.left_out.append({'name': name, 'why': 'not a text the cleaner can read'})
                return False
            if kind == 'barrier':
                text, cut = reduced_barrier(path)
                if text is None:
                    self.manifest.left_out.append({'name': name, 'why': 'too large to read'})
                    return False
            else:
                text, cut = read_text(path, self.budget, file_max, file_head)
        except OSError as error:
            self.manifest.left_out.append({'name': name, 'why': f'not readable ({type(error).__name__})'})
            return False
        return self.add_text(name, text, cut)

    def add_window(self, name, path, tick, budget=WINDOW_MAX, session=0):
        """The log's rows around step `tick` (log_window; `session`: this game's start in the log); its info, or None."""
        try:
            text, info = log_window(path, tick, min(budget, max(0, self.budget)), session=session)
        except OSError as error:
            self.manifest.left_out.append({'name': name, 'why': f'not readable ({type(error).__name__})'})
            return None
        return info if self.add_text(name, text, not info.get('whole')) else None

    def add_census(self, name, path):
        """A census record whole (census_record_diff reads every row), or not at all."""
        try:
            text = Path(path).read_text(encoding='utf-8', errors='replace')
        except OSError as error:
            self.manifest.left_out.append({'name': name, 'why': f'not readable ({type(error).__name__})'})
            return False
        return self.add_text(name, text)

    def finish(self, meta, extra=None, summary=None):
        manifest = self.manifest
        reporter_player = str(meta.get('player') or '').strip() if isinstance(meta.get('player'), str) else ''
        reporter_steam = str(meta.get('steam_user') or '').strip() if isinstance(meta.get('steam_user'), str) else ''
        if summary is not None:   # small, never refused by the cap (written as report.json is)
            from . import reportsummary
            clean_summary = {k: v for k, v in summary.items() if k not in ('player', 'steam_user')}
            scrubbed_summary = self.scrubber.apply(reportsummary.text(clean_summary))
            if reporter_player or reporter_steam:
                sobj = json.loads(scrubbed_summary)
                if reporter_player:
                    sobj['player'] = reporter_player
                if reporter_steam:
                    sobj['steam_user'] = reporter_steam
                scrubbed_summary = Clean(reportsummary.text(sobj))     # (cleaned, and the name this player lets go along)
            self.writer.put('summary.json', scrubbed_summary)
        manifest.scrubbed = dict(self.scrubber.counts)
        clean_meta = {k: v for k, v in meta.items() if k not in ('player', 'steam_user')}
        report = {'kind': 'x4online-report', 'version': 1, 'clean': CLEAN, 'made': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
                  **clean_meta, 'names_included': self.scrubber.names, 'scrubbed': manifest.scrubbed, 'files': manifest.files,
                  'left_out': manifest.left_out, 'runs': manifest.runs, **(extra or {}),
                  'system': {'os': platform.platform(terse=True), 'python': sys.version.split()[0]}}
        # the player's note and the reasons of left_out (an error's path) through the scrubber too; the reporter's
        # own display/Steam username (when not opted out) is kept cleanly on top-level 'player' / 'steam_user'
        scrubbed_json = self.scrubber.apply(json.dumps(report, indent=1, ensure_ascii=False, default=str))
        if reporter_player or reporter_steam:
            obj = json.loads(scrubbed_json)
            if reporter_player:
                obj['player'] = reporter_player
            if reporter_steam:
                obj['steam_user'] = reporter_steam
            scrubbed_json = Clean(json.dumps(obj, indent=1, ensure_ascii=False, default=str))
        self.writer.put('report.json', scrubbed_json)
        self.writer.close()
        manifest.zip_bytes = self.out.stat().st_size
        return manifest


def census_name(prefix, tick):
    """The zip name of a census record: by its capture's step (census_record_diff keys records by their header, and
    the files of two parts never share a name)."""
    return f'{prefix}/x4lan-census-t{tick}.txt'


def ordered_census(records, tick):
    """A live report's census records: those around the desync first (pick_census), then the newest; complete only."""
    whole = [item for item in records if item[2]]
    first = pick_census(whole, tick) if tick is not None else []
    rest = sorted((item for item in whole if item not in first), key=lambda item: -item[0])
    return first + rest


def add_machine(bundle, sources, meta):
    """machine.json and the session profile's settings files (machine.report_files: the PC's facts cached at the
    lobby's or helper's start, this game's from cheap files), first: a full report still has them."""
    try:
        from . import machine
        for name, text in machine.report_files(sources, meta, bundle.scrubber):
            bundle.add_text(name, text)
            if name == 'machine.json':
                bundle.machine = json.loads(text)
    except (Exception, SystemExit) as error:   # noqa: BLE001 - the report goes out without them
        bundle.manifest.left_out.append({'name': 'machine.json', 'why': f'not made ({type(error).__name__})'})
    try:   # the session's switches as the launcher set them (the overlay's config block: its token is a placeholder)
        from . import reportsummary
        overlay = sources.session[0] if sources.session else None
        text, bundle.config_sha = reportsummary.session_config(overlay)
        if text is not None:
            bundle.add_text('session/config.lua.append', text)
    except (Exception, SystemExit) as error:   # noqa: BLE001
        bundle.manifest.left_out.append({'name': 'session/config.lua.append', 'why': f'not read ({type(error).__name__})'})


def report_summary(bundle, sources, meta, tick=None, desync=None, files=None):
    """summary.json of a report (reportsummary.make), or None when it cannot be made (the report goes without it)."""
    try:
        from . import reportsummary
        run = Path(sources.current) if sources.current is not None else None
        if run is None or not run.is_dir():
            runs = newest_runs(sources.runs, 1)
            run = Path(runs[0]) if runs else None
        log = next((Path(path) for name, path in sources.live if str(name).endswith(LOG_NAME)), None)
        snapshot = sources.session[1] if len(sources.session) > 1 else None
        found = reportsummary.make(bundle.machine, meta, run, log, tick, bundle.config_sha,
                                   reportsummary.base_save(snapshot), desync, local=sources.local)
        if files is not None:
            found['files'] = files
        return found
    except (Exception, SystemExit) as error:   # noqa: BLE001
        bundle.manifest.left_out.append({'name': 'summary.json', 'why': f'not made ({type(error).__name__})'})
        return None


def collect(sources, out_zip, meta, scrubber, cap=REPORT_MAX, runs_kept=RUNS_KEPT, beside=(), told=None):
    """Write the report zip `out_zip` from `sources`, every text through `scrubber`; meta: the report.json fields
    (release, game, slot, kind, note); beside: the replay files (kind, path) that go after it; told: Bundle's. Returns
    the Manifest."""
    bundle = Bundle(out_zip, scrubber, cap)
    bundle.told = told
    manifest = bundle.manifest
    add_machine(bundle, sources, meta)
    local = Path(sources.local)
    tick = sources.desync_tick if isinstance(sources.desync_tick, int) else None
    for path in (local / 'helper.log', local / 'helper-lobby.log', *(path for _name, path in sources.live),
                 *(path for run in newest_runs(sources.runs, runs_kept, sources.current) for path in run_files(run)
                   if not path.name.startswith('x4lan-census-') and path.name != 'native-barrier.json')):
        learn_file(scrubber, path)
    for name in ('helper.log', 'helper-lobby.log', 'perf-timings.jsonl'):
        if (local / name).is_file():
            bundle.add_file(name, local / name)
    try:
        from . import perflog
        install_perf = perflog.read_install_perf(local)
        if install_perf:
            bundle.add_text('install-perf.json', json.dumps(install_perf, indent=1, sort_keys=True) + '\n')
    except Exception:   # noqa: BLE001 - perf files never block a report
        pass
    current = Path(sources.current).resolve() if sources.current is not None else None
    rest, worlds, kept = [], [], set()   # worlds: the game folders' world files, behind every log; kept: (folder, step)
    for path, run in ((path, run) for run in newest_runs(sources.runs, runs_kept, sources.current)
                      for path in run_files(run, rest)):
        relative = path.relative_to(run).as_posix()
        if path.name == 'chat.log' and not scrubber.names:
            manifest.left_out.append({'name': f'runs/{run.name}/{relative}', 'why': 'the chat (names left out)'})
            continue
        if run.name not in manifest.runs:
            manifest.runs.append(run.name)
        this_game = current is not None and run.resolve() == current
        if path.name.startswith('x4lan-census-') and this_game and sources.census_skip:
            found = census_record(path)
            if found is not None and found[0] in sources.census_skip:
                manifest.left_out.append({'name': f'runs/{run.name}/{relative}',
                                          'why': f'census of step {found[0]}: sent with the desync report'})
                continue
        if path.name.startswith('x4lan-census-'):
            worlds.append((f'runs/{run.name}/{relative}', path, this_game))
            continue
        bundle.add_file(f'runs/{run.name}/{relative}', path, 'barrier' if path.name == 'native-barrier.json' else None)
        if (path.name == 'engine-output.log' and this_game and tick is not None and not sources.window_sent
                and path.stat().st_size > FILE_MAX):   # the cut keeps the start and the end: the desync's rows too
            bundle.add_window(f'runs/{run.name}/{Path(relative).parent.as_posix()}/engine-output-desync.log', path, tick)
    for name, path in sources.live:
        path = Path(path)
        if path.is_file():
            bundle.add_file(f'live/{name}', path)
            if name.endswith('engine-output.log') and tick is not None and path.stat().st_size > FILE_MAX:
                bundle.add_window(f'live/{name[:-len("engine-output.log")]}engine-output-desync.log', path, tick,
                                  session=dict(sources.live_from).get(name, 0))
    for name, path, this_game in worlds:   # the first unlike step's: whole, and before every other world file
        if path.name.startswith(FIRST_WORLD) and bundle.add_census(name, path) and this_game:
            kept.add((path.parent.name, (census_record(path) or (None,))[0]))
    for prefix, folder, since in sources.census:   # a running X4's census records (x4ls copies them only at the end)
        for record_tick, path, _complete in ordered_census(census_files(folder, since), tick):
            if (prefix, record_tick) not in kept:
                bundle.add_census(census_name(f'live/{prefix}', record_tick), path)
    for name, path, this_game in worlds:
        if not path.name.startswith(FIRST_WORLD) and not (this_game and (path.parent.name, (census_record(path) or (None,))[0]) in kept):
            bundle.add_file(name, path)
    taken = set()
    for name, path in sources.attach:   # the other players' records (hostreports.py): what fits under the cap
        if not scrubber.names and not scrubber.keep_usernames:
            name = nameless_record(name, taken)
        try:
            if not record_clean(path):
                manifest.left_out.append({'name': name, 'why': 'packed by an older version, which took less out'})
            elif bundle.writer.add_stored(name, path, bundle.reserve):
                manifest.files.append({'name': name, 'size': Path(path).stat().st_size, 'cut': False})
            else:
                manifest.left_out.append({'name': name, 'why': f'the report is full ({cap >> 20} MB)'})
        except OSError as error:
            manifest.left_out.append({'name': name, 'why': f'not readable ({type(error).__name__})'})
    for path in rest[:LEFT_NAMED]:
        name = f'runs/{path.relative_to(sources.runs).as_posix()}' if Path(sources.runs) in path.parents else path.name
        if not scrubber.names and not scrubber.keep_usernames:
            name = nameless_record(name, taken)
        manifest.left_out.append({'name': name, 'why': 'not a kind of file a report takes'})
    if len(rest) > LEFT_NAMED:
        manifest.left_out.append({'name': f'{len(rest) - LEFT_NAMED} more', 'why': 'not a kind of file a report takes'})
    manifest.left_out += [{'name': str(kind), 'why': 'not a kind of file a report takes'} for kind, _path in beside
                          if kind not in REPLAY_NAMES]
    ways = [{'name': REPLAY_NAMES[kind], 'way': 'as it is' if kind in RAW_KINDS else 'cleaned'} for kind, _path in beside
            if kind in REPLAY_NAMES]
    return bundle.finish(meta, {'beside': ways} if ways else None, summary=report_summary(bundle, sources, meta, tick))


def nameless_record(name, taken):
    """A record's place in the report without its player's name: the host's folder has slot<K>-<name>.zip."""
    match = re.fullmatch(r'(.*/)?slot(\d+)-[^/]*\.zip', name)
    if not match:
        return name
    base = f'{match.group(1) or ""}slot{match.group(2)}-player{match.group(2)}'
    out, number = f'{base}.zip', 1
    while out in taken:
        number += 1
        out = f'{base}-{number}.zip'
    taken.add(out)
    return out


def record_clean(path):
    """Whether another player's record was packed by a launcher that takes out what this one does (its report.json's
    'clean'): players of one game may have different small versions."""
    try:
        with zipfile.ZipFile(path) as archive:
            return is_clean(json.loads(archive.read('report.json').decode('utf-8', 'replace')))
    except (zipfile.BadZipFile, KeyError, ValueError, AttributeError):
        return False


DESYNC_PART_MAX = 8 * MIB         # one part of a desync report (sent while the game runs, throttled)
DESYNC_FILE_MAX = 2 * MIB         # ... a game folder's text file in it keeps at most this much (its end)
DESYNC_RUN_FILES = ('desync-status.json', 'perf-timings.jsonl', 'desyncs.log', 'errors.log', 'launcher.log', 'relay.log', 'native-barrier.json')


def collect_desync(sources, out_zip, meta, scrubber, tick, part=1, sent=(), window_at=None, cap=DESYNC_PART_MAX):
    """One part of a desync report (docs/NETPLAY.md "Problem reports"), made while the game runs: the game folder's
    small files (the relay's status and notices when this PC runs the relay, the launcher's log), the running X4's log
    around step `window_at` (default `tick`: the first differing step) with the log's start, its crash note, and the
    census records around `tick` that `sent` (ticks) does not hold yet (pick_census). The chat never. Returns
    (Manifest, {census: {prefix: [ticks]}, window: {name: info}})."""
    bundle = Bundle(out_zip, scrubber, cap)
    manifest = bundle.manifest
    add_machine(bundle, sources, meta)
    info = {'census': {}, 'window': {}}
    run = Path(sources.current) if sources.current is not None else None
    for path in (*(run / name for name in ('summary.json', *DESYNC_RUN_FILES) if run is not None), *(path for _name, path in sources.live)):
        learn_file(scrubber, path, pause=LEARN_PAUSE_S)
    if run is not None and run.is_dir():
        manifest.runs.append(run.name)
        for name in DESYNC_RUN_FILES:
            path = run / name
            if path.is_file():
                bundle.add_file(f'runs/{run.name}/{name}', path, 'barrier' if name == 'native-barrier.json' else None,
                                file_max=DESYNC_FILE_MAX, file_head=64 * 1024)
    for prefix, folder, since in sources.census:
        picked = pick_census(census_files(folder, since), tick, sent)
        for record_tick, path, _complete in picked:
            if bundle.add_census(census_name(f'live/{prefix}', record_tick), path):
                info['census'].setdefault(prefix, []).append(record_tick)
    for name, path in sources.live:
        path = Path(path)
        if not path.is_file():
            continue
        if name.endswith('engine-output.log'):
            found = bundle.add_window(f'live/{name}', path, tick if window_at is None else window_at,
                                      session=dict(sources.live_from).get(name, 0))
            if found is not None:
                info['window'][name] = found
        else:
            bundle.add_file(f'live/{name}', path, file_max=DESYNC_FILE_MAX, file_head=64 * 1024)
    meta = {**meta, 'part': part, 'desync_tick': tick}
    sync_view = meta.get('sync_view') if isinstance(meta.get('sync_view'), dict) else {}
    seen = {'source': meta.get('source'), **{key: sync_view.get(key) for key in ('digests', 'diverged', 'mismatches')
                                             if key in sync_view}}
    return bundle.finish(meta, {'desync': info}, summary=report_summary(bundle, sources, meta, tick, seen)), info


# ---- the game a report belongs to ----
def remember_game(folder, game_id, slot, players=0, mode=''):
    """The game this PC plays now: its id and slot for a report made later (also after X4 started again)."""
    if folder is None or not game_id:
        return
    try:
        Path(folder).mkdir(parents=True, exist_ok=True)
        (Path(folder) / LAST_GAME).write_text(json.dumps({'game_id': game_id, 'slot': int(slot or 0), 'players': players,
                                                          'mode': mode, 'at': time.time()}) + '\n', encoding='utf-8')
    except OSError:
        pass


def recent_game(folder, now=None, max_age=LAST_GAME_S):
    """The game remember_game kept, while it is recent: {game_id, slot, ...} or None."""
    if folder is None:
        return None
    try:
        data = json.loads((Path(folder) / LAST_GAME).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return None
    if not isinstance(data, dict) or not isinstance(data.get('game_id'), str):
        return None
    if (now or time.time()) - float(data.get('at') or 0) > max_age:
        return None
    return data


# ---- sending ----
def clean_note(text):
    """The player's note: one line, no control characters, at most NOTE_MAX_BYTES of whole characters."""
    text = ' '.join(''.join(char if char.isprintable() else ' ' for char in str(text or '')).split())
    data = text.encode('utf-8')[:NOTE_MAX_BYTES]
    return data.decode('utf-8', 'ignore').strip()


def desktop_folder():
    """The player's Desktop (Windows' known folder, OneDrive's too), else ~/Desktop, else the home folder."""
    if os.name == 'nt':
        try:
            import ctypes
            from ctypes import wintypes

            class GUID(ctypes.Structure):
                _fields_ = [('a', wintypes.DWORD), ('b', wintypes.WORD), ('c', wintypes.WORD), ('d', ctypes.c_ubyte * 8)]
            desktop = GUID(0xB4BFCC3A, 0xDB2C, 0x424C, (ctypes.c_ubyte * 8)(0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41))
            found = ctypes.c_wchar_p()
            if ctypes.windll.shell32.SHGetKnownFolderPath(ctypes.byref(desktop), 0, None, ctypes.byref(found)) == 0:
                path = Path(found.value)
                ctypes.windll.ole32.CoTaskMemFree(found)
                if path.is_dir():
                    return path
        except (OSError, AttributeError, ValueError):
            pass
    home = Path(os.path.expanduser('~'))
    return home / 'Desktop' if (home / 'Desktop').is_dir() else home


def show_in_explorer(path):
    if os.name == 'nt':
        subprocess.Popen(['explorer', f'/select,{path}'], creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))


def send_with(master, path, meta, names=False, auto=False, rate=None, hold=None):
    """master.send_report for a report's meta: the desync's step, the part (a desync report), and the reporter's
    username / Steam name (opt-out) go along when known (a master of an older release ignores them); rate: bytes a
    second at most (an upload while a game runs); hold: masterclient.Throttled's."""
    more = {}
    extra = {name: meta[key] for key, name in (('part', 'part'), ('desync_tick', 'tick'))
             if isinstance(meta.get(key), int) and not isinstance(meta.get(key), bool)}
    for key in ('player', 'steam_user'):
        val = meta.get(key)
        if isinstance(val, str) and val.strip():
            extra[key] = val.strip()
    if extra:
        more['extra'] = extra
    if rate:
        more['rate'] = rate
    if hold is not None:
        more['hold'] = hold
    return master.send_report(path, meta.get('game', ''), meta.get('release', ''), meta.get('slot', 0),
                              meta.get('kind', 'ended'), meta.get('note', ''), names, auto=auto, **more)


# ---- a report sent by hand: what its page says of it, and its end (row 299, 30 Dec) ----
# Players saw 'Sending the report...' for minutes and pressed again: the zip took 10 to 50 s to make without a word, then
# 10.6 MB went out at 34 KB/s for 312 s. Now the page says what is done and how much is out, and the report has an end: it
# is in the queue before its first byte goes, so whatever ends the upload (a line that stands, this limit, the launcher
# itself) leaves it there, and it goes by itself later.
HAND_S = 180             # so long it may go at whatever speed
HAND_MORE_S = 300        # ... then on only while the rest needs no longer than this at the speed so far
HAND_END_S = 900         # ... and never longer than this
HAND_HELD_S = 1800       # the queue leaves the entry alone so long: its own sender has it (or died with its launcher)
HAND_LATE_S = 30         # an upload whose answer never came may still be stored this long after we gave it up
RATE_VARIABLE = 'X4MP_REPORT_RATE'   # tests: bytes a second at most for a report sent by hand (a slow line)


class ByHand:
    """Whether a report sent by hand is on its way out: what the launcher sends of itself stands back meanwhile
    (masterclient.Throttled, Counted)."""

    def __init__(self):
        self.lock = threading.Lock()
        self.count = 0

    def __enter__(self):
        with self.lock:
            self.count += 1

    def __exit__(self, *_error):
        with self.lock:
            self.count -= 1

    def going(self):
        return self.count > 0


BY_HAND = ByHand()


def megabytes(size):
    return f'{size / MIB:.1f}'


class Hand:
    """One report sent by hand, as masterclient.Counted asks it: tell(step, **fields) hears 'sending' with the MB out and in
    all, then 'answer' once everything is out."""

    def __init__(self, tell=None, env=os.environ):
        self.tell = tell or (lambda step, **fields: None)
        try:
            self.rate = max(0, int(env.get(RATE_VARIABLE) or 0))
        except ValueError:
            self.rate = 0

    def told(self, sent, total):
        self.tell('answer' if sent >= total else 'sending', sent=megabytes(sent), size=megabytes(total))

    @staticmethod
    def limit(sent, total, seconds):
        left = (total - sent) * seconds / max(1, sent)
        if seconds <= HAND_S or left <= HAND_MORE_S and seconds <= HAND_END_S:
            return ''
        return f'{megabytes(sent)} of {megabytes(total)} MB in {round(seconds / 60)} minutes'


@dataclass
class Outcome:
    state: str                 # 'sent', 'kept' (queued: sent when the server answers), 'saved', 'failed'
    code: str = ''
    path: str = ''
    why: str = ''
    manifest: Manifest | None = None
    others: list = field(default_factory=list)
    token: str = ''            # the master's log_token: the whole X4 log goes after the zip (queue_logs)
    slow: bool = False         # kept, for the line was too slow: why says how far it came


def make_and_send(sources, meta, names=False, master=None, master_url='', work=None, log=print,
                  desktop=None, show=None, errors=(OSError,), keep_usernames=None, tell=None):
    """The whole Send report: collect into work/, send to `master` (a MasterClient or None). With a server configured
    (master_url) the zip is in the queue (.local/reports/queue, a 'manual' entry) before its first byte goes and leaves it
    when the server has it: one the server does not answer or take, one the line is too slow for (Hand.limit) or whose
    launcher ends in the middle is KEPT there, and send_queue sends it (at the next start or within RETRY_S; 18 Dec, a
    Send report from a Steam-started X4 timed out and was gone from the player's view). No server configured, or one that
    will never take it: the zip goes to the Desktop and Explorer shows it. tell(step, **fields) hears what is done:
    'making' (doing), 'sending' and 'answer' (sent, size in MB). Returns an Outcome."""
    desktop = desktop or desktop_folder
    show = show or show_in_explorer
    tell = tell or (lambda step, **fields: None)
    work = Path(work or Path(sources.local) / 'reports')
    work.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime('%Y%m%d-%H%M%S')
    zip_path = work / f'X4-Online-report-{stamp}.zip'
    keep_names = bool(meta.get('player') or meta.get('steam_user')) if keep_usernames is None else bool(keep_usernames)
    extras = [meta.get('player'), meta.get('steam_user')] if keep_names else ()
    scrubber = this_pc_scrubber(keep_ips=master_addresses(master_url), names=names,
                                keep_usernames=keep_names, extra_players=extras)
    tell('making', doing='Reading the logs of your last games')
    manifest = collect(sources, zip_path, meta, scrubber,
                       told=lambda number: tell('making', doing=f'Taking out personal data and packing, file {number}'))
    log(f'report: {zip_path.name} made ({manifest.summary()}; taken out: '
        f'{", ".join(f"{k} {v}" for k, v in sorted(manifest.scrubbed.items())) or "nothing"})')
    why = 'no lobby server is configured'
    kept, refused = None, False
    if master_url:
        try:
            kept = keep_manual(sources.local, zip_path, meta, manifest, names, master_url, held=HAND_HELD_S)
        except OSError as error:
            log(f'report: not kept in the queue ({error}): sent from where it was made')
    if master is not None:
        source, began = kept or zip_path, time.time()
        try:
            size = megabytes(source.stat().st_size)
            master.by_hand = Hand(tell)
            with BY_HAND:
                answer = send_with(master, source, {'kind': 'manual', **meta}, names)
            code = str(answer.get('code') or '')
            log(f'report: sent as {code} ({size} MB in {time.time() - began:.0f} s)')
            let_go(kept, code=code)
            zip_path.unlink(missing_ok=True)
            return Outcome('sent', code=code, manifest=manifest, others=list(answer.get('others') or []),
                           token=answer.get('log_token') if isinstance(answer.get('log_token'), str) else '')
        except errors as error:
            why = str(getattr(error, 'why', '') or error)[:160]
            code = getattr(error, 'code', '')
            log(f'report: the server did not take it: {why}')
            refused = code in FINAL_CODES
            if kept is not None and not refused:
                doubt(kept, error, began)
        finally:
            master.by_hand = None
    elif master_url:
        why = 'the lobby server cannot be reached'
    if kept is not None and not refused:
        slow = master is not None and code == 'slow_line'
        let_go(kept, why=why)
        log(f'report: kept in the queue as {kept.name} ({why}): it is sent when the server answers')
        return Outcome('kept', path=str(kept), why=why, manifest=manifest, slow=slow)
    if kept is not None:   # the server will never take it: the player has the file
        shutil.copyfile(kept, zip_path)
        drop(kept)
    try:
        target = Path(desktop()) / zip_path.name
        target.write_bytes(zip_path.read_bytes())
        zip_path.unlink(missing_ok=True)
        try:
            show(target)
        except OSError:
            pass
        log(f'report: saved on the Desktop as {target.name}')
        return Outcome('saved', path=str(target), why=why, manifest=manifest)
    except OSError as error:
        log(f'report: not saved on the Desktop ({error}); it is {zip_path}')
        try:
            show(zip_path)
        except OSError:
            pass
        return Outcome('saved', path=str(zip_path), why=why, manifest=manifest)


# ---- automatic reports (docs/NETPLAY.md, "Problem reports": sent after every game, ON unless the player turns them off) ----
SETTINGS = 'report-settings.json'
SETTINGS_VERSION = 2   # 2 (0.27.0): 'send' is the player's own choice; a file below it is read as on once
QUEUE = 'reports/queue'
QUEUE_KEEP_S = 7 * 86400          # an auto report the master never took is dropped after a week
RETRY_S = (300, 900, 3600, 4 * 3600)   # waits after a failed send (the last one repeats)
AUTO_KINDS = ('ended', 'desync', 'stop', 'crash', 'error')

SETTINGS_LOCK = threading.Lock()   # the page's clicks and the senders' threads save the same file


READ_TRIES, READ_GAP_S = 20, 0.05       # somebody (a virus scanner, a backup) has the settings file shut for a moment
OFF = {'auto': False, 'notice_release': '', 'last': None, 'host': False, 'report_name': False, 'save': False}


def _read_settings(folder, tries):
    """(what the file holds, 'read' | 'none': there is no file | 'damaged': no settings in it | 'shut': there, but it
    does not open)."""
    for left in reversed(range(tries)):
        try:
            data = json.loads((Path(folder) / SETTINGS).read_text(encoding='utf-8'))
            return (data, 'read') if isinstance(data, dict) else ({}, 'damaged')
        except (FileNotFoundError, NotADirectoryError):
            return {}, 'none'
        except ValueError:   # empty after a power cut, cut short, no text
            return {}, 'damaged'
        except OSError:
            if left:
                time.sleep(READ_GAP_S)
    return {}, 'shut'


def load_settings(folder):
    """{'auto': the player's "Send logs automatically" (on unless they turned it off), 'notice_release': the release
    whose notice the player has seen, 'last': the last auto report {code, kind, game, at}, 'host': "Send problem data
    to the host"}.
    Since 0.27.0 automatic sending is on by default again (the owner's word, 15 Dec: the mod is pre-alpha), for every
    player at the update: a file below SETTINGS_VERSION (0.26.5.x wrote 'send': false whenever it saved, the old
    default as well as a click; releases before 0.26.5.1 wrote 'auto': true) is read as on and written back at once at
    the new version. From then on the file's 'send' is the player's own switch and is kept across updates.
    Only where there is no file are the defaults in force. A file that is there may hold an "off" of the player's: every
    switch is off until the player sets it when the file is 'damaged', and while it does not open: 'unread' then holds the
    switches the player clicks meanwhile (choose), and nothing is written until read_again has read it."""
    data, state = _read_settings(folder, READ_TRIES) if folder is not None else ({}, 'none')
    if state == 'shut':
        return dict(OFF, unread=set())
    if state == 'damaged':
        return dict(OFF, damaged=True)
    settings, current = _settings_of(data)
    if state == 'read' and not current:
        save_settings(folder, settings)   # the update: on, once, at the new version
    return settings


def _settings_of(data):
    version = data.get('version')
    current = isinstance(version, int) and not isinstance(version, bool) and version >= SETTINGS_VERSION
    if current and data.get('send') is not True:   # who had "Send logs automatically" off begins with the one switch off:
        data = dict(data, **dict.fromkeys(('host', 'report_name', 'save'), False))   # nothing of the four goes by itself
    return {'auto': data.get('send') is True if current else True,
            'notice_release': str(data.get('notice_release') or ''),
            'last': data.get('last') if isinstance(data.get('last'), dict) else None,
            'host': data.get('host') is not False,              # "Send problem data to the host" (hostreports.py): on unless turned off
            'report_name': data.get('report_name') is not False,  # "Include username in reports": on unless turned off
            'save': data.get('save') is not False}, current     # "Send save & inputs for replay tests": on unless turned off


def sides_line(settings):
    """The session config's line for a player who has turned the automatic reports off (or whose settings file does not say):
    this PC's ships do not go to the other players' logs behind a split either, whose reports would carry them to us
    (native_gate_split_sides = 'hear': it writes what it hears). Else '': the default sends. The player's own word
    counts, not a test rig's ('saved_auto'); no settings (x4ls play and its tests): the default."""
    if not isinstance(settings, dict) or settings.get('saved_auto', settings.get('auto')):
        return ''
    return "X4LAN_CONFIG.native_gate_split_sides = 'hear'\n"


def choose(settings, name, on):
    """The player's click on one of the page's switches ('auto', 'host', 'report_name', 'save')."""
    with SETTINGS_LOCK:
        settings[name] = bool(on)
        if 'unread' in settings:
            settings['unread'].add(name)


PARTS = ('auto', 'report_name', 'save', 'host')   # what the page's one switch "Send logs and problem reports" holds


def sending(settings):
    """The one switch as the page shows it: {'on', 'left'}. on: something goes by itself. left: the parts the player switched
    off in an older release, which stay off until they press the switch ('report_name', 'save', 'host'; empty while off)."""
    on = bool(settings.get('auto'))
    return {'on': on, 'left': [name for name in PARTS[1:] if on and settings.get(name) is False]}


def choose_all(settings, on):
    """The player's press of the one switch: all four parts."""
    for name in PARTS:
        choose(settings, name, on)


def read_again(folder, settings, rig_auto=None):
    """One more try at a file that would not open (load_settings): True when it did now. The file's values go into
    `settings`, the player's clicks since the start stay, and save_settings writes again. A file that is damaged, or has
    gone meanwhile, leaves everything as it stands: off, but for what the player clicked. `rig_auto`: a test rig's word on
    automatic reports (rig_auto_reports), in force with the file's values and not after them."""
    with SETTINGS_LOCK:
        if 'unread' not in settings:
            return False
        data, state = _read_settings(folder, 1)
        if state == 'shut':
            return False
        clicked = settings['unread'] | {name for name in ('last', 'notice_release') if settings[name]}
        values = _settings_of(data)[0] if state == 'read' else {}
        values = {name: value for name, value in values.items() if name not in clicked}
        if 'auto' in values:
            rig_auto_reports(values, rig_auto)
        settings.update(values)
        del settings['unread']
        return True


def rig_auto_reports(settings, wanted):
    """A test rig's word on automatic reports (`wanted`; None: no word), in memory only: the file keeps the player's."""
    if wanted is not None and wanted != settings['auto']:
        settings['saved_auto'], settings['auto'] = settings['auto'], wanted


def save_settings(folder, settings):
    """The settings as load_settings gives them, written as {'version', 'send', 'notice_release', 'last', 'host',
    'report_name', 'save'} (no 'auto' key). 'saved_auto' (a test rig's launcher, X4MP_AUTO_REPORTS=0: its 'auto' is off
    in memory only) is the player's value to write instead, so a rig never turns a profile's sending off. Nothing is
    written while the file is 'unread' (load_settings): read_again's caller saves once it was read."""
    if folder is None:
        return
    with SETTINGS_LOCK:   # the values are read inside it: the last save holds every click made before it
        if 'unread' in settings:
            return
        send = settings['saved_auto'] if 'saved_auto' in settings else settings.get('auto')
        data = {'version': SETTINGS_VERSION, 'send': send is True,
                'notice_release': str(settings.get('notice_release') or ''),
                'last': settings.get('last') if isinstance(settings.get('last'), dict) else None,
                'host': settings.get('host') is not False,
                'report_name': settings.get('report_name') is not False,
                'save': settings.get('save') is not False}
        try:
            Path(folder).mkdir(parents=True, exist_ok=True)
            path = Path(folder) / SETTINGS
            part = path.with_name(path.name + '.part')
            part.write_text(json.dumps(data, indent=1) + '\n', encoding='utf-8')
            for left in reversed(range(20)):
                try:
                    os.replace(part, path)
                    break
                except PermissionError:   # Windows: somebody has the file open at this moment
                    if not left:
                        raise
                    time.sleep(0.05)
        except OSError:
            pass


def queue_folder(folder):
    return Path(folder) / QUEUE


def queue_path(folder, kind):
    """A new zip name in the queue: the time first (the queue is sent oldest first), then the kind and this process
    (two launchers of one PC queue at the same second at a desync)."""
    folder.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime('%Y%m%d-%H%M%S')
    zip_path = folder / f'{stamp}-{kind}-{os.getpid()}.zip'
    number = 1
    while any(zip_path.with_suffix(suffix).exists() for suffix in ('.zip', '.sending', MAKING)):
        number += 1
        zip_path = folder / f'{stamp}-{kind}-{os.getpid()}-{number}.zip'
    return zip_path


def write_entry(zip_path, entry):
    zip_path.with_suffix('.json').write_text(json.dumps(entry, indent=1) + '\n', encoding='utf-8')


# A queued report is made as <name>.making and becomes <name>.zip only after its <name>.json is written: the helper and
# every lobby of this PC send the queue (send_queue), and one that met a .zip without its .json dropped a report still
# being collected (run ar3, 3 Dec: each of two lobbies on one PC dropped the other's game-end report while it was made;
# on Windows the open file survived the delete, elsewhere it would be gone).
MAKING = '.making'
MAKING_STALE_S = 3600     # a .making file this old is a collect that died with its process: deleted
CLEAN = 2                 # what the scrubber of this release takes out (an entry's 'clean'; 2: the inputs' and the Resync word's
                          # hex, 27 Dec). A report an older launcher packed and did not get away is not sent as it is.
MAKING_GRACE_S = 120      # a .zip without its .json this young may be an older release's writer at work: left alone


def make_queued(zip_path, make):
    """make(path) collects into <name>.making and returns (entry, result); the entry is written, then the zip is
    renamed into the queue. Returns result."""
    making = zip_path.with_suffix(MAKING)
    try:
        entry, result = make(making)
        entry['clean'] = CLEAN
        write_entry(zip_path, entry)
        os.replace(making, zip_path)
    except BaseException:
        making.unlink(missing_ok=True)
        drop(zip_path)
        raise
    return result


# ---- the whole X4 log of a report (docs/NETPLAY.md "Problem reports", "The whole log") ----
# A report's zip keeps a long X4 log's start, its end and the rows around a desync. The whole log goes beside it:
# scrubbed as the zip, xz-compressed and sent after the zip in parts of LOG_PART_MAX to the report's code
# (masterclient.send_log_part), which the master puts together again. The 30600 case of 3 Dec stalled on a friend's
# report whose log had lost its middle: the EVENT_RNG rows where that client fell behind.
LOG_PRESET = 1                 # xz -1: 13.9x at 64 MB/s on a real 55-minute log of 359 MB (gzip -9: 8.3x at 43 MB/s, xz -3:
                               # 14.8x at 16 MB/s); the scrubbing before it takes ~7 MB/s
LOG_PACK_MAX = 64 * MIB        # a packed log at most; past it the log is packed again with the gate's rows only
LOG_PART_MAX = 8 * MIB         # one upload
LOG_BLOCK = 256 * 1024         # read, scrubbed and compressed at a time (the launcher's other threads run in between)
LOG_PAUSE_S = 0.005            # ... and a breath after each block
LEARN_PAUSE_S = 0.002          # ... and after each MiB searched for names while X4 plays
LOG_RATIO_LOW = 8              # a log larger than this many times the cap may pass it: packed with its rows at once
LOG_RATE = 128 * 1024          # bytes a second for the parts, as the desync report's parts
GATE_ROW = '[X4LAN]'           # every row the gate and the probe write (EVENT_RNG, WORLD_HASH, WORKER_LAYOUT, X4_BUILD, ...)
STATUS_ROWS = ('EVENT_RNG', 'WORLD_HASH', 'WORKER_LAYOUT', 'X4_BUILD', 'DESYNC', 'SYNCVIEW', 'STOP', 'SESSION',
               'CRASH', 'ARMED')   # the gate's status rows: kept when even all its rows pass the cap (a lab log)
LOG_NAME = 'engine-output.log'


def gate_row(line):
    return GATE_ROW in line


def status_row(line):
    return GATE_ROW in line and any(tag in line for tag in STATUS_ROWS)


def pack_log(src, out, scrubber, start=0, end=None, cap=LOG_PACK_MAX, block=LOG_BLOCK, pause=LOG_PAUSE_S):
    """The X4 log `src` from byte `start` (a line's start) to `end` (default: its size now, as X4 may still write it;
    a last line without its end is left for later) scrubbed and xz-compressed into `out`, in blocks with a breath
    between them (the scrubbing holds Python's lock: a small block keeps the launcher's other threads going). Past
    `cap` compressed bytes only the gate's rows are kept (mode 'rows'); when even those pass the cap, its status rows
    (STATUS_ROWS: EVENT_RNG, WORLD_HASH, WORKER_LAYOUT, X4_BUILD, desync and stop rows; mode 'status', 'status-cut'
    should they pass it too: they stop there, a block past it). The report's zip keeps the log's start, its end and
    the window around a desync. A log that may pass the cap is packed full and with its rows at once (one read); a
    smaller one is read again in the rare case it does. Returns {mode, start, end, raw, bytes, sha256, lines}: end is
    where the next part of this log starts."""
    src, out = Path(src), Path(out)
    size = src.stat().st_size
    end = size if end is None else min(end, size)
    rows_out = out.with_name(out.name + '.rows')
    both = end - start > cap * LOG_RATIO_LOW
    learn_file(scrubber, src, start, LEARN_PAUSE_S if pause else 0.0)   # a name may stand in it before the row that tells whose it is
    try:
        full, rows = _pack(src, out, rows_out if both else None, scrubber, start, end, cap, block, pause)
        if full is None and rows is None:
            full, rows = _pack(src, None, rows_out, scrubber, start, end, cap, block, pause)
        if full is not None:
            rows_out.unlink(missing_ok=True)
            full['mode'] = 'full'
            return full
        mode = 'rows'
        if rows.pop('cut'):
            _full, rows = _pack(src, None, rows_out, scrubber, start, end, cap, block, pause, keep=status_row)
            mode = 'status-cut' if rows.pop('cut') else 'status'
        os.replace(rows_out, out)
        rows['mode'] = mode
        return rows
    except BaseException:
        rows_out.unlink(missing_ok=True)
        raise


class _Stream:
    """One xz output of pack_log: its compressor, SHA-256 and size; over once past the cap."""

    def __init__(self, path, cap):
        self.path, self.cap = path, cap
        self.sink = path.open('wb')
        self.compressor = lzma.LZMACompressor(format=lzma.FORMAT_XZ, preset=LOG_PRESET)
        self.digest = hashlib.sha256()
        self.bytes = self.lines = 0
        self.end = None
        self.over = False

    def add(self, data, lines, end):
        """A block in (what the compressor took is written, so the xz stays whole); over: past the cap now."""
        packed = self.compressor.compress(data) if data else b''
        self.sink.write(packed)
        self.digest.update(packed)
        self.bytes += len(packed)
        self.lines += lines
        self.end = end
        self.over = self.bytes > self.cap

    def close(self, start):
        tail = self.compressor.flush()
        self.sink.write(tail)
        self.sink.close()
        self.digest.update(tail)
        self.bytes += len(tail)
        end = start if self.end is None else self.end
        return {'start': start, 'end': end, 'raw': end - start, 'bytes': self.bytes, 'sha256': self.digest.hexdigest(),
                'lines': self.lines, 'cut': self.over}


def _pack(src, full_path, rows_path, scrubber, start, end, cap, block, pause, keep=gate_row):
    """pack_log's pass: (full info, or None when it passed the cap or was not asked; info of the rows keep() takes, or
    None)."""
    full = _Stream(full_path, cap) if full_path is not None else None
    rows = _Stream(rows_path, cap) if rows_path is not None else None
    try:
        position, rest = start, b''
        with src.open('rb') as handle:
            handle.seek(start)
            while position < end and (full is not None and not full.over or rows is not None and not rows.over):
                data = handle.read(min(block, end - position))
                if not data:
                    break
                position += len(data)
                data = rest + data
                last = data.rfind(b'\n')
                if last < 0:
                    rest = data
                    continue
                chunk, rest = data[:last + 1], data[last + 1:]
                done = position - len(rest)
                raw = chunk.decode('utf-8', 'replace')
                if full is not None and not full.over:
                    text = scrubber.apply(raw)
                    full.add(text.encode('utf-8'), chunk.count(b'\n'), done)
                else:   # the rows only: picked first, then scrubbed (far less to scrub)
                    text = scrubber.apply(''.join(line for line in raw.splitlines(keepends=True) if keep(line)))
                if rows is not None and not rows.over:
                    kept = [line for line in text.splitlines(keepends=True) if keep(line)]
                    rows.add(''.join(kept).encode('utf-8'), len(kept), done)
                if pause:
                    time.sleep(pause)
        full_info = full.close(start) if full is not None else None
        rows_info = rows.close(start) if rows is not None else None
    except BaseException:
        for stream in (full, rows):
            if stream is not None:
                stream.sink.close()
                stream.path.unlink(missing_ok=True)
        raise
    if full_info is not None and (full_info.pop('cut') or full_info['bytes'] > cap):   # (xz holds some back)
        full_path.unlink(missing_ok=True)
        full_info = None
    return full_info, rows_info


def report_logs(sources, starts=None):
    """The whole X4 logs a report takes: [(name, path, start)]: the running X4's log (live/clientK/engine-output.log)
    and the X4 logs of the current game folder (or the newest one when no game runs), each from the byte `starts`
    names for its client folder (clientK: what a desync report of this game sent already)."""
    starts = dict(starts or {})
    out, seen = [], set()
    for name, path in sources.live:
        if name.endswith('/' + LOG_NAME) and Path(path).is_file():
            client = name.split('/')[0]
            out.append((f'live/{name}', Path(path), int(starts.get(client, 0))))
            seen.add(client)
    newest = newest_runs(sources.runs, 1, sources.current)
    for path in sorted(newest[0].glob(f'client*/{LOG_NAME}')) if newest else ():
        client = path.parent.name
        if client not in seen:
            out.append((f'{log_place(newest[0].name, client)}/{LOG_NAME}', path, int(starts.get(client, 0))))
    return [(name, path, start) for name, path, start in out if path.stat().st_size > start]


EARLIER_X4 = re.compile(r'(client\d+)(-start\d+)')   # netlobby.LobbyGame.end_process: an X4 that ended before the game's own did


def log_place(run, client):
    """The folders a client's log has in a report. The server takes clientK and nothing longer, so the log of an X4 that was
    started before the game's own (client1-start1) was refused by its name in every report: its number stands behind the game's
    folder instead (runs/<game>-start1/client1; tools/dev/fetch_reports.py log_client reads it back)."""
    earlier = EARLIER_X4.fullmatch(client)
    return f'runs/{run}{earlier.group(2)}/{earlier.group(1)}' if earlier else f'runs/{run}/{client}'


LOG_HEAD = 4096   # a log's first bytes: the same log when it is packed later (an X4 started again writes a new one)


def log_head(path):
    with Path(path).open('rb') as handle:
        return hashlib.sha256(handle.read(LOG_HEAD)).hexdigest()


def pending_logs(logs):
    """report_logs' logs as an entry's 'logs', packed when they are sent (pack_entry_logs): up to their size now, and
    only while their start is the same (log_head)."""
    out = []
    for name, path, start in logs:
        try:
            out.append({'name': name + '.xz', 'src': str(path), 'start': start, 'upto': Path(path).stat().st_size,
                        'head': log_head(path), 'sent': []})
        except OSError:
            continue
    return out


def seeded(scrubber, ips):
    """The scrubber with the address pseudonyms an earlier report (or the zip) gave: one address keeps its name in every
    report of a game and in its whole log. Rows of kind 'player': a player's name and its slot-K / name-N."""
    for kind, address, name in ips or ():
        if kind == 'player':
            if searched_name(address) and str(address) not in scrubber.players:
                scrubber.players[str(address)] = str(name)
                scrubber.player_pattern = None
        else:
            scrubber.ips[(str(kind), str(address))] = str(name)
    return scrubber


def scrubbed_ips(scrubber):
    """The zip's address pseudonyms (ip-1, lan-1 ...) and the players' names it learnt (slot-2 ...) for its whole logs
    (pack_entry_logs): one address or name keeps its pseudonym. Kept in the queue's .json on this PC only."""
    return ([[kind, address, name] for (kind, address), name in scrubber.ips.items()]
            + [['player', name, token] for name, token in scrubber.players.items()])


def log_file(zip_path, k):
    return zip_path.with_name(f'{zip_path.stem}.log{k}.xz')


def pack_entry_logs(path, entry, log=print):
    """The entry's logs not packed yet, packed beside its zip (<stem>.log<k>.xz) at this thread's priority. A log whose
    file is gone is left out. Returns True when one was packed (the entry changed)."""
    changed = False
    for k, item in enumerate(entry.get('logs') or ()):
        if item.get('file') or item.get('gone'):
            continue
        target = log_file(path, k)
        scrubber = entry_scrubber(entry, names=bool(entry.get('names')))
        began = time.time()
        try:
            if item.get('head') and (log_head(item['src']) != item['head']
                                     or Path(item['src']).stat().st_size < int(item.get('upto') or 0)):
                raise OSError('the log was written again since')
            info = pack_log(item['src'], target, scrubber, start=int(item.get('start') or 0), end=item.get('upto'))
        except OSError as error:
            log(f'report: the log {item["name"]} was not packed ({error}): left out')
            item['gone'] = str(error)[:160]
            target.unlink(missing_ok=True)
            changed = True
            continue
        item.update(info, file=target.name, parts=max(1, -(-info['bytes'] // LOG_PART_MAX)))
        kept_no_more(item)
        entry['ips'] = scrubbed_ips(scrubber)   # with the log's own addresses: the next report of the game names them so
        for key in ('src', 'upto', 'head'):
            item.pop(key, None)
        changed = True
        log(f'report: the log {item["name"]} packed: {info["raw"] / MIB:.1f} MB -> {info["bytes"] / MIB:.1f} MB '
            f'({info["mode"]}, {item["parts"]} part(s), {time.time() - began:.0f} s)')
    return changed


def logs_left(entry):
    return [item for item in entry.get('logs') or () if not item.get('gone') and not item.get('done')]


# ---- replay save & input journal background transfer (opt-out: report-settings.json 'save') ----
SAVE_MAX = 512 * MIB
SAVE_PART_MAX = 8 * MIB
REPLAY_SMALL_MAX = 1 * MIB
REPLAY_NAMES = {'save': 'session-save.xml.gz', 'recipe': 'play-recipe.json', 'session': 'session.json',
                'journal': 'native-inputs.jsonl', 'relay_log': 'relay.log'}
REPLAY_ORDER = tuple(REPLAY_NAMES)
# THE ONLY FILES THAT LEAVE THIS PC AS THEY ARE (docs/PRIVACY.md, 'Send save & inputs for replay tests'): X4's own save and the
# recorded inputs. Everything else of a report goes through Scrubber.apply first, or stays here and is named in its left_out.
# (Another player's record in a host's report was cleaned so on his own PC: collect asks record_clean before it takes one.)
RAW_KINDS = ('save', 'journal')
GZIP_MAGIC = b'\x1f\x8b'


def report_replay_files(sources):
    """Discover local replay files [(kind, Path)] from sources without copying them into report.zip:
    base session-save.xml.gz, play-recipe.json, session.json, and (when hosted locally) native-inputs.jsonl & relay.log."""
    found = {}
    for kind, path in (sources.replay or ()):
        if kind in REPLAY_ORDER and path is not None:
            p = Path(path)
            try:
                if p.is_file() and p.stat().st_size > 0:
                    found[kind] = p
            except OSError:
                continue
    overlay = Path(sources.session[0]) if sources.session and sources.session[0] is not None else None
    snapshot = Path(sources.session[1]) if len(sources.session) > 1 and sources.session[1] is not None else None
    if 'save' not in found and snapshot is not None:
        try:
            if snapshot.is_file() and snapshot.stat().st_size > 0:
                found['save'] = snapshot
        except OSError:
            pass
    if 'recipe' not in found and overlay is not None:
        recipe = overlay / 'play-recipe.json'
        try:
            if recipe.is_file() and recipe.stat().st_size > 0:
                found['recipe'] = recipe
        except OSError:
            pass
    if 'session' not in found:
        candidates = []
        if overlay is not None:
            candidates.append(overlay / 'session.json')
            candidates.append(overlay.parent / 'session.json')
        if snapshot is not None:
            candidates.append(snapshot.parent / 'session.json')
        for candidate in candidates:
            try:
                if candidate.is_file() and candidate.stat().st_size > 0:
                    found['session'] = candidate
                    break
            except OSError:
                continue
    run = Path(sources.current) if sources.current is not None and Path(sources.current).is_dir() else None
    if run is None:
        runs = newest_runs(sources.runs, 1)
        run = Path(runs[0]) if runs else None
    if run is not None:
        for kind, fname in (('journal', 'native-inputs.jsonl'), ('relay_log', 'relay.log')):
            if kind not in found:
                candidate = run / fname
                try:
                    if candidate.is_file() and candidate.stat().st_size > 0:
                        found[kind] = candidate
                except OSError:
                    continue
    return [(kind, found[kind]) for kind in REPLAY_ORDER if kind in found]


def pending_replay(replay_files):
    """Lightweight queue metadata for replay files (paths only — never copied into report.zip)."""
    return [{'kind': kind, 'src': str(path), 'sent': []} for kind, path in replay_files]


def replay_left(entry):
    return [item for item in entry.get('replay') or () if not item.get('gone') and not item.get('done')]


def replay_file(zip_path, kind):
    return zip_path.with_name(f'{zip_path.stem}.replay-{kind}.{"json" if kind in ("recipe", "session") else "xz"}')


KEPT = '.replay-src-'      # <entry's stem>.replay-src-<...>: what a waiting report keeps of the game (drop() takes it away)
KEPT_NAMES = {'save': 'save.xml.gz', 'recipe': 'recipe.json', 'session': 'session.json', 'journal': 'inputs.jsonl',
              'relay_log': 'relay.log'}
KEPT_MAX = 2 << 30         # all waiting reports together
KEPT_FREE = 4 << 30        # what a copied save must leave free on the disk (a second name takes nothing)


def second_name(src, zip_path, name, copy=False):
    """`src` under a second name beside the queue entry (a hard link; copy: a copy where the disk knows none). OSError: not kept."""
    src, target = Path(src), zip_path.with_name(zip_path.stem + KEPT + name)
    own = src.stat()
    held = {(own.st_dev, own.st_ino): own.st_size}   # the reports of one game share their files
    for path in zip_path.parent.glob(f'*{KEPT}*'):
        try:
            there = path.stat()
        except OSError:
            continue
        held[there.st_dev, there.st_ino] = there.st_size
    if sum(held.values()) > KEPT_MAX:
        raise OSError(f'the waiting reports hold {KEPT_MAX >> 20} MiB')
    try:
        os.link(src, target)
    except OSError:
        if not copy or shutil.disk_usage(target.parent).free < own.st_size + KEPT_FREE:
            raise
        try:
            shutil.copyfile(src, target)
        except OSError:
            target.unlink(missing_ok=True)
            raise
    return target


def keep_files(zip_path, entry, log=print):
    """What a report just queued still needs of its game stays for it beside it: the save, the inputs, the relay's log and the X4
    logs of the game's folder under a second name, recipe and session.json (a few KB) as copies. Their folders do not wait for the
    upload: the next start of the same session makes its folder anew, so the save was gone when its turn came, or was another
    round's (31 Dec 2026: 7 of 11 saves were left out, the logs of the game's folder with them). An X4 log that is still in X4's own
    folder stays there alone: the next X4 writes into it. They go with the report (drop, cancel_entry_replays)."""
    for item in entry.get('replay') or ():
        kind = item['kind']
        try:
            if kind in ('recipe', 'session'):
                target = zip_path.with_name(zip_path.stem + KEPT + KEPT_NAMES[kind])
                if Path(item['src']).stat().st_size > REPLAY_SMALL_MAX:
                    continue   # never sent (prepare_replay_item)
                shutil.copyfile(item['src'], target)
            else:
                target = second_name(item['src'], zip_path, KEPT_NAMES[kind], copy=kind == 'save')
        except OSError as error:
            log(f'report: the {kind} of {zip_path.name} is not kept for it ({error}): it goes if it is still there then')
            continue
        item.update(src=str(target), kept=True)
    for k, item in enumerate(entry.get('logs') or ()):
        if item['name'].startswith('runs/'):
            try:
                item.update(src=str(second_name(item['src'], zip_path, f'log{k}.log')), kept=True)
            except OSError as error:
                log(f'report: the log {item["name"]} of {zip_path.name} is not kept for it ({error}): it goes if it is still there '
                    'then')


def kept_no_more(item):
    """A kept file whose packed form is there now."""
    if item.pop('kept', None):
        try:
            Path(item['src']).unlink(missing_ok=True)
        except OSError:
            pass


def entry_scrubber(entry, names=False):
    """The scrubber of a queued report: its choice of names, and the stand-ins its zip gave."""
    keep_names = bool(entry.get('keep_usernames'))
    meta = entry.get('meta') if isinstance(entry.get('meta'), dict) else {}
    extras = [meta.get('player'), meta.get('steam_user')] if keep_names else ()
    return seeded(this_pc_scrubber(keep_ips=set(entry.get('keep_ips') or ()), names=names, keep_usernames=keep_names,
                                   extra_players=extras), entry.get('ips'))


# play-recipe.json and session.json with 'Include username in reports' off: ONLY the texts at these places leave (a digit is N, a
# list []; .* every key below), all of them X4's words, hashes, ids and our switches (read over 220 real files, 27 Dec). A recipe's
# session has the session's places. The text at any other place becomes '<text>', or the stand-in SIDECAR_TYPED gives it.
SIDECAR_TEXTS = frozenset("""
.base_class .base_start .base_story[] .build .cards.N.base .cards.N.shaN .cards.N.start .companies .continue.format
.continue.from.shaN .continue.kind .continue.mission_keys[][] .continue.new_plots[][] .continue.refs.format .continue.refs.paths[]
.continue.refs.vars[] .continue.slots.N.active[] .continue.slots.N.blueprints[] .continue.slots.N.foot.room
.continue.slots.N.inventory[].ware .continue.slots.N.research[] .continue.slots.N.suit .dlcs.* .fixture_form .format
.gate_dll_sha .gate_so_sha .hulls.N .join_mode .kind .lua_block .mode .mods[].folder .mods[].id .mods[].link .mods[].name
.mods[].shaN .mods[].version .mods[].workshop .player_macro .player_sector .player_ship .relations .role .saved_game.id
.seed .set[] .seta .ships .slots.N.class .slots.N.gamestart .slots.N.hull.equipment[].kind .slots.N.hull.equipment[].macro
.slots.N.hull.equipment[].path .slots.N.hull.macro .slots.N.hull.sector .slots.N.hull.software[] .slots.N.hull.thrusters[]
.slots.N.hull.zone .slots.N.kit.blueprints[] .slots.N.kit.gamestart .slots.N.kit.inventory[].ware
.slots.N.kit.known.sectors[] .slots.N.kit.reputation[].faction .slots.N.kit.research[] .slots.N.sector .slots.N.ship
.slots.N.world_omitted[] .snapshot.path .snapshot.shaN .snapshot_sha .spec_shaN .switches.* .terran_way.station.macro
.terran_way.station.owner .terran_way.station.plan .terran_way.station.sector
""".split()) | {way + field for way in ('.terran_way', '.terran_way_before', '.terran_way_now') for field in """
.shared[].start .station.macro .station.owner .station.plan .station.sector
""".split()} | {plots + field for plots in ('.slots.N.plots[]', '.slots.N.plots_before[]', '.slots.N.plots_now[]',
                                                    '.own_plots[]', '.own_plots_before[]', '.own_plots_now[]') for field in """
.before[] .copy .cue .extension .faction .file .id .keep[] .links.* .module .script .set.* .shaN .shares .sources[][] .target
""".split()}
SIDECAR_TYPED = {'.saved_game.name': '<game name>', '.cards.N.name': '<start name>', '.continue.name': '<save name>',
                 '.continue.from.file': '<save name>'}
SIDECAR_KEY = re.compile(r'[a-z0-9_:]+')     # how our own keys look
DIGITS = re.compile(r'\d+')


def sidecar_texts(value, place=''):
    """`value` with every text that stands at no place of SIDECAR_TEXTS replaced."""
    if isinstance(value, str):
        return value if place in SIDECAR_TEXTS or place.rpartition('.')[0] + '.*' in SIDECAR_TEXTS else SIDECAR_TYPED.get(place, '<text>')
    if isinstance(value, list):
        return [sidecar_texts(item, place + '[]') for item in value]
    if isinstance(value, dict):
        ours = place + '.*' in SIDECAR_TEXTS
        return {key if ours or SIDECAR_KEY.fullmatch(key) else '<key>':
                sidecar_texts(item, '' if key == 'session' and not place else f'{place}.{DIGITS.sub("N", key)}')
                for key, item in value.items()}
    return value


def clean_sidecar(text, scrubber):
    """play-recipe.json or session.json for a report: the save by its file name instead of this PC's folder (as the other players
    get it: netkit.portable_snapshot), without the names' switch only the texts of SIDECAR_TEXTS, every letter as itself (json's
    \\u00fc hides a name), and through the cleaner."""
    from . import netkit
    data = netkit.portable_snapshot(json.loads(text))[0]
    if isinstance(data, dict) and isinstance(data.get('session'), dict):
        data['session'] = netkit.portable_snapshot(data['session'])[0]
    if not scrubber.names and not scrubber.keep_usernames:
        data = sidecar_texts(data)
    text = json.dumps(data, indent=1, ensure_ascii=False) + '\n'
    scrubber.learn_text(text)
    text = scrubber.apply(text)
    json.loads(text)       # (a replay reads it: rather none than a broken one)
    return text


def _sha256_file(path):
    digest = hashlib.sha256()
    size = 0
    with Path(path).open('rb') as handle:
        while True:
            block = handle.read(1 << 20)
            if not block:
                break
            digest.update(block)
            size += len(block)
    return size, digest.hexdigest()


def pack_replay_xz(src, out, scrubber=None, block=LOG_BLOCK, pause=LOG_PAUSE_S):
    """Stream-compress `src` into xz `out` (optionally scrubbing text lines with `scrubber`). Returns {bytes, sha256}."""
    src, out = Path(src), Path(out)
    compressor = lzma.LZMACompressor(format=lzma.FORMAT_XZ, preset=LOG_PRESET)
    digest = hashlib.sha256()
    written = 0
    try:
        with src.open('rb') as handle, out.open('wb') as sink:
            rest = b''
            while True:
                data = handle.read(block)
                if not data:
                    break
                if scrubber is not None:
                    data = rest + data
                    last = data.rfind(b'\n')
                    if last < 0:
                        rest = data
                        continue
                    chunk, rest = data[:last + 1], data[last + 1:]
                    payload = scrubber.apply(chunk.decode('utf-8', 'replace')).encode('utf-8')
                else:
                    payload = data
                packed = compressor.compress(payload)
                if packed:
                    sink.write(packed)
                    digest.update(packed)
                    written += len(packed)
                if pause:
                    time.sleep(pause)
            if scrubber is not None and rest:
                payload = scrubber.apply(rest.decode('utf-8', 'replace')).encode('utf-8')
                packed = compressor.compress(payload)
                if packed:
                    sink.write(packed)
                    digest.update(packed)
                    written += len(packed)
            tail = compressor.flush()
            if tail:
                sink.write(tail)
                digest.update(tail)
                written += len(tail)
    except BaseException:
        out.unlink(missing_ok=True)
        raise
    return {'bytes': written, 'sha256': digest.hexdigest()}


def prepare_replay_item(path, item, entry, log=print):
    """One replay file made ready (size, SHA-256): the RAW_KINDS as they are (the journal packed), the others cleaned, beside the
    queue entry. A kind this function does not know stays here."""
    if item.get('sha256') and item.get('bytes'):
        return False
    kind = item['kind']
    src = Path(item['src'])
    if not src.is_file():
        raise OSError('replay source file is gone')
    if kind == 'save':
        with src.open('rb') as handle:
            if handle.read(2) != GZIP_MAGIC:
                raise OSError('save is not a gzip file')
        size, sha = _sha256_file(src)
        if not 0 < size <= SAVE_MAX:
            raise OSError(f'save size {size} out of bounds')
        item.update(bytes=size, sha256=sha, parts=max(1, -(-size // SAVE_PART_MAX)))
        return True
    if kind in ('recipe', 'session'):
        target, scrubber = replay_file(path, kind), entry_scrubber(entry)
        size = src.stat().st_size
        if not 0 < size <= REPLAY_SMALL_MAX:
            raise OSError(f'{kind} size {size} out of bounds')
        try:
            data = clean_sidecar(src.read_text(encoding='utf-8'), scrubber).encode('utf-8')
        except ValueError:
            raise OSError(f'{kind} is not JSON') from None
        target.write_bytes(data)
        entry['ips'] = scrubbed_ips(scrubber)
        item.update(bytes=len(data), sha256=hashlib.sha256(data).hexdigest(), file=target.name,
                    parts=max(1, -(-len(data) // SAVE_PART_MAX)))
        return True
    if kind in ('journal', 'relay_log'):
        target = replay_file(path, kind)
        scrubber = None
        if kind == 'relay_log':
            keep = entry.get('keep_ips') or ()
            scrubber = seeded(this_pc_scrubber(keep_ips=set(keep), names=False), entry.get('ips'))
        info = pack_replay_xz(src, target, scrubber=scrubber)
        if scrubber is not None:
            entry['ips'] = scrubbed_ips(scrubber)
        item.update(bytes=info['bytes'], sha256=info['sha256'], file=target.name,
                    parts=max(1, -(-info['bytes'] // SAVE_PART_MAX)))
        kept_no_more(item)
        return True
    raise OSError(f'unknown replay kind {kind!r}')


def cancel_entry_replays(path, entry, reason='save reports turned off'):
    """Immediately cancel any pending replay items and clean up temporary packed files."""
    left = replay_left(entry)
    if not left:
        return False
    for item in left:
        item['gone'] = reason
        for own in (item.get('file') and Path(path).parent / item['file'], item.get('kept') and Path(item['src'])):
            if own:
                try:
                    own.unlink(missing_ok=True)
                except OSError:
                    pass
    return True


def queue_report(sources, meta, master_url='', log=print, logs=None, keep_usernames=None,
                 save_enabled=False, replay_files=None):
    """An auto report into the queue (.local/reports/queue/<time>-<kind>-<pid>.zip and its .json): made now, while the
    game folder is fresh, sent by send_queue when nobody plays. The chat never goes into an auto report. logs:
    report_logs' logs (default: those of sources), packed and sent after the zip. When save_enabled is True, local
    replay file paths (base save, recipe, session, local journal/relay_log) are recorded in the queue entry metadata
    only (never copied into report.zip); they stay beside the entry for it (keep_files)."""
    kind = meta.get('kind') if meta.get('kind') in AUTO_KINDS else 'ended'
    zip_path = queue_path(queue_folder(sources.local), kind)
    keep = master_addresses(master_url)
    keep_names = bool(meta.get('player') or meta.get('steam_user')) if keep_usernames is None else bool(keep_usernames)
    extras = [meta.get('player'), meta.get('steam_user')] if keep_names else ()
    scrubber = seeded(this_pc_scrubber(keep_ips=keep, names=False, keep_usernames=keep_names, extra_players=extras), sources.ips)
    logs = report_logs(sources, dict(sources.log_from)) if logs is None else logs
    given = (sources.replay if replay_files is None else replay_files) or ()
    strange = [(which, path) for which, path in given if which not in REPLAY_NAMES] if save_enabled else []
    replays = (report_replay_files(sources) if replay_files is None else
               [(which, path) for which, path in given if which in REPLAY_NAMES]) if save_enabled else []

    def make(path):
        manifest = collect(sources, path, {**meta, 'kind': kind, 'auto': True}, scrubber, beside=[*replays, *strange])
        entry = {'meta': {**meta, 'kind': kind}, 'made': time.time(), 'tries': 0, 'next_at': 0,
                 'what': manifest.summary(), 'keep_ips': sorted(keep), 'keep_usernames': keep_names,
                 'logs': pending_logs(logs), 'ips': scrubbed_ips(scrubber)}
        if replays:
            entry['replay'] = pending_replay(replays)
        keep_files(zip_path, entry, log)
        return entry, manifest
    manifest = make_queued(zip_path, make)
    log(f'report: auto report {zip_path.name} queued ({manifest.summary()}'
        + (f'; the whole X4 log{"s" if len(logs) > 1 else ""} after it' if logs else '')
        + (f'; {len(replays)} replay file(s) queued' if replays else '') + ')')
    return zip_path


def queue_desync(sources, meta, tick, part=1, sent=(), window_at=None, master_url='', log=print, logs=(), keep_usernames=None):
    """One part of a desync report into the queue (collect_desync), to be sent at once (send_entry with a rate) while
    the game runs; one the master does not take now waits in the queue as any auto report. logs: report_logs' logs,
    packed now (pack_entry_logs) and sent after the zip. Returns (zip path, entry, info)."""
    zip_path = queue_path(queue_folder(sources.local), 'desync')
    keep = master_addresses(master_url)
    keep_names = bool(meta.get('player') or meta.get('steam_user')) if keep_usernames is None else bool(keep_usernames)
    extras = [meta.get('player'), meta.get('steam_user')] if keep_names else ()
    scrubber = seeded(this_pc_scrubber(keep_ips=keep, names=False, keep_usernames=keep_names, extra_players=extras), sources.ips)
    meta = {**meta, 'kind': 'desync', 'part': part, 'desync_tick': tick}
    entry = {}

    def make(path):
        manifest, info = collect_desync(sources, path, {**meta, 'auto': True}, scrubber, tick, part, sent, window_at)
        entry.update({'meta': meta, 'made': time.time(), 'tries': 0, 'next_at': 0, 'what': manifest.summary(),
                      'live': True, 'census': info['census'], 'keep_ips': sorted(keep), 'keep_usernames': keep_names,
                      'logs': pending_logs(logs), 'ips': scrubbed_ips(scrubber)})
        pack_entry_logs(path.with_suffix('.zip'), entry, log)
        return entry, (manifest, info)
    manifest, info = make_queued(zip_path, make)
    log(f'report: desync report part {part} {zip_path.name} queued ({manifest.summary()}; census '
        + (', '.join(f'{prefix} {ticks}' for prefix, ticks in sorted(info['census'].items())) or 'none') + ')')
    return zip_path, entry, info


def keep_manual(local, zip_path, meta, manifest, names=False, master_url='', held=0):
    """A Send report the server did not take now, into the queue as a 'manual' entry (send_queue sends it as the player
    made it: names as chosen, not as an auto report; even with automatic sending off). held: it is on its way out now, so
    send_queue leaves it alone for so many seconds (let_go gives it free). Returns the queued zip."""
    target = queue_path(queue_folder(local), 'manual')

    def make(path):
        shutil.copyfile(zip_path, path)
        return {'meta': {'kind': 'manual', **meta}, 'made': time.time(), 'tries': 0, 'next_at': time.time() + held if held else 0,
                'what': manifest.summary() if manifest else 'a report', 'manual': True, 'names': bool(names),
                'keep_ips': sorted(master_addresses(master_url))}, None
    make_queued(target, make)
    Path(zip_path).unlink(missing_ok=True)
    return target


def let_go(path, code='', why=''):
    """The queue's entry of a report sent by hand once its own sender is through with it: out of the queue with its code (first
    in the entry: a zip somebody has open for a moment is never sent again), or free for send_queue."""
    if path is None:
        return
    try:
        entry = json.loads(path.with_suffix('.json').read_text(encoding='utf-8'))
        write_entry(path, {**entry, 'code': code} if code else {**entry, 'next_at': 0, 'why': why})
    except (OSError, ValueError):
        pass   # as it is, it goes after HAND_HELD_S
    if code:
        drop(path)


def doubt(path, error, began):
    """An upload ended without an answer. When all of it was out (MasterError.unsure) the server may have the report: the entry
    says when that was, and arrived() asks before it goes once more."""
    if not getattr(error, 'unsure', False):
        return
    try:
        entry = json.loads(path.with_suffix('.json').read_text(encoding='utf-8'))
        write_entry(path, {**entry, 'unsure': [began, time.time() + HAND_LATE_S]})
    except (OSError, ValueError):
        pass


def arrived(master, entry, now=None):
    """True when the server lists a report of this entry's game, slot and kind from the very time of a try whose answer never
    came (the ages are the server's own, so no clock is compared). Without a game nothing can be asked, and a desync's report
    has others of its kind beside it: those go once more, for one too many is better than none."""
    times, meta = entry.get('unsure'), entry.get('meta') or {}
    asked = getattr(master, 'game_reports', None)
    if not times or not meta.get('game') or meta.get('kind') == 'desync' or not callable(asked):
        return False
    now = now or time.time()
    try:
        rows = asked(meta['game'])
    except Exception:   # noqa: BLE001 - not asked: it goes once more
        return False
    return any(isinstance(row, dict) and row.get('slot') == meta.get('slot') and row.get('kind') == meta.get('kind')
               and times[0] - 2 <= now - float(row.get('age_s') or 0) <= times[1] for row in rows)


def queue_logs(local, code, token, meta, logs, names=False, master_url='', log=print, keep_usernames=None):
    """The whole logs of a report sent already (Send report): a queue entry with the code and no zip to send (an
    empty zip holds its place), so the queue sends them as any auto report's. Returns its path."""
    zip_path = queue_path(queue_folder(local), 'logs')
    keep_names = bool(meta.get('player') or meta.get('steam_user')) if keep_usernames is None else bool(keep_usernames)

    def make(path):
        with zipfile.ZipFile(path, 'w'):
            pass
        return {'meta': meta, 'made': time.time(), 'tries': 0, 'next_at': 0, 'what': f'the whole log of {code}',
                'code': code, 'log_token': token, 'manual': True, 'names': bool(names), 'keep_usernames': keep_names,
                'keep_ips': sorted(master_addresses(master_url)), 'logs': pending_logs(logs)}, None
    make_queued(zip_path, make)
    log(f'report: the whole X4 log{"s" if len(logs) > 1 else ""} of {code} queued')
    return zip_path


CLAIM_STALE_S = 3600   # a .sending file this old is a send that died with its process: queued again


def queued(folder, now=None):
    """The queued auto reports, oldest first: [(zip path, entry)]. A report being sent by another process of this PC
    (the helper and a lobby share the queue) is <name>.sending and not listed. One packed by a launcher that took less
    out (CLEAN) is dropped."""
    out = []
    now = now or time.time()
    try:
        for claim in queue_folder(folder).glob('*.sending'):
            if now - claim.stat().st_mtime > CLAIM_STALE_S:
                os.replace(claim, claim.with_suffix('.zip'))
        for making in queue_folder(folder).glob('*' + MAKING):
            if now - making.stat().st_mtime > MAKING_STALE_S:
                drop(making)
    except OSError:
        pass
    try:
        paths = sorted(queue_folder(folder).glob('*.zip'))
    except OSError:
        return out
    for path in paths:
        try:
            entry = json.loads(path.with_suffix('.json').read_text(encoding='utf-8'))
        except (OSError, ValueError):
            entry = None
        if isinstance(entry, dict) and not is_clean(entry):
            drop(path)
            continue
        out.append((path, entry if isinstance(entry, dict) else None))
    return out


def is_clean(entry):
    return isinstance(entry.get('clean'), int) and entry['clean'] >= CLEAN


def young(path, now):
    """A .zip without its .json this young may still be written (by an older release's writer): left alone."""
    try:
        return now - path.stat().st_mtime < MAKING_GRACE_S
    except OSError:
        return True


def drop(path):
    """A queued report gone: its zip (or claim), its .json, its packed logs, and any temp packed replay files."""
    path = Path(path)
    for gone in (path, path.with_suffix('.json'), *path.parent.glob(glob.escape(path.stem) + '.log*.xz'),
                 *path.parent.glob(glob.escape(path.stem) + '.replay-*')):
        try:
            gone.unlink()
        except OSError:
            pass


FINAL_CODES = ('too_large', 'bad_request', 'not_zip')   # the master will never take such a report
LOG_FINAL_CODES = FINAL_CODES + ('bad_log', 'not_found', 'forbidden')   # ... nor this part of a log
SAVE_FINAL_CODES = FINAL_CODES + ('bad_save', 'not_gzip', 'forbidden')  # ... nor this replay file
SAVE_TRIES = 6   # a save of which not one part more got through in so many tries (over nine hours) is left out; the small files
                 # wait as long as the report does
OLDER_SERVER_CODES = ('not_found', 'http_404', 'bad_method')            # 404 on /save: older server without replay endpoint
WAIT_ALL_CODES = ('unreachable', 'slow_line', 'rate_limited', 'server_full')   # the rest of the queue waits as well


def send_entry(path, entry, master, log=print, now=None, errors=(OSError,), rate=None, logs=True, log_rate=LOG_RATE,
               may_go=lambda: True, on_sent=None, saves_allowed=lambda: True):
    """One queued report to `master`: its zip (unless an earlier call sent it: entry['code']), then with logs=True its
    whole logs (packed now if they are not yet, sent in parts at log_rate while may_go()), then any queued replay files
    while saves_allowed() and may_go(). Answers ('sent', code) (the zip went now; on_sent(code) heard it at once),
    ('done', code) (only logs/replays were left and they went), ('pending', code) (logs/replays are left: may_go() said
    no, or logs=False), ('arrived', '') (an earlier try's answer was lost: arrived()), ('dropped', why),
    ('wait', error code, why) or ('busy', '')."""
    now = now or time.time()
    meta = entry.get('meta') or {}
    claim = path.with_suffix('.sending')
    try:
        os.rename(path, claim)   # this process sends it (another one that tries now does not find it)
        os.utime(claim)
    except OSError:
        return ('busy', '')
    stage, sent_now = 'zip', False
    try:
        if not entry.get('code') and arrived(master, entry):
            log(f'report: {path.name} is at the server already (only its answer was lost): not sent again')
            drop(claim)
            return ('arrived', '')
        began = time.time()
        if not entry.get('code'):
            answer = send_with(master, claim, meta, bool(entry.get('names')), auto=not entry.get('manual'), rate=rate)
            entry['code'] = str(answer.get('code') or '')
            entry['log_token'] = answer.get('log_token') if isinstance(answer.get('log_token'), str) else ''
            sent_now = True
            log(f'report: auto report {path.name} sent as {entry["code"]}')
            write_entry(path, entry)
            if on_sent is not None:
                on_sent(entry['code'])
        code = entry['code']
        if logs_left(entry) and not entry.get('log_token'):
            log(f'report: the server takes no whole logs (an older release): {code} goes without them')
            for item in logs_left(entry):
                item['gone'] = 'the server takes no logs'
        stage = 'log'
        if logs:
            send_entry_logs(claim, path, entry, master, log, log_rate, may_go)
        stage = 'replay'
        if logs and not logs_left(entry) and replay_left(entry):
            send_entry_replay(claim, path, entry, master, log, log_rate, may_go, saves_allowed)
    except errors as error:
        why = str(getattr(error, 'why', '') or error)[:160]
        code = getattr(error, 'code', '')
        if stage == 'zip' and code in FINAL_CODES:
            log(f'report: auto report {path.name} refused ({why}): dropped')
            drop(claim)
            return ('dropped', why)
        try:
            os.rename(claim, path)
        except OSError:
            pass
        if stage == 'zip' and getattr(error, 'unsure', False):
            entry['unsure'] = [began, time.time() + HAND_LATE_S]
        tries = int(entry.get('tries') or 0) + 1
        entry.update(tries=tries, next_at=now + RETRY_S[min(tries, len(RETRY_S)) - 1], why=why)
        try:
            write_entry(path, entry)
        except OSError:
            pass
        if stage == 'zip':
            log(f'report: auto report {path.name} not sent ({why}); try {tries + 1} later')
        else:   # until 31 Dec 2026 this said 'not sent' as well, of a report that had arrived
            log(f'report: {entry["code"]} is at the server; its {"X4 log" if stage == "log" else "save or replay files"} did not '
                f'go yet ({why}); try {tries + 1} later')
        if sent_now:
            return ('sent', entry['code'])
        return ('wait', code, why)
    if not logs_left(entry) and not replay_left(entry):
        drop(claim)
        return ('sent' if sent_now else 'done', code)
    try:
        os.rename(claim, path)
    except OSError:
        pass
    write_entry(path, entry)
    return ('sent' if sent_now else 'pending', code)


def send_entry_logs(claim, path, entry, master, log, rate, may_go):
    """The entry's whole logs in parts (send_entry): packed first when they are not yet; each part sent is noted in the
    entry (a later call goes on from there). True: none left. A part the master will never take leaves its log out."""
    if pack_entry_logs(path, entry, log):
        write_entry(path, entry)
    code, token = entry['code'], entry.get('log_token') or ''
    for item in logs_left(entry):
        source = claim.parent / item['file']
        for index in range(int(item['parts'])):
            if index in item['sent']:
                continue
            if not may_go():
                return False
            offset = index * LOG_PART_MAX
            try:
                master.send_log_part(code, token, item['name'], index, int(item['parts']), source, offset,
                                     min(LOG_PART_MAX, int(item['bytes']) - offset), int(item['bytes']),
                                     item['sha256'], info={key: item.get(key) for key in ('mode', 'start', 'end', 'raw',
                                                                                         'lines')}, rate=rate)
            except Exception as error:
                if getattr(error, 'code', '') in LOG_FINAL_CODES:
                    log(f'report: the log {item["name"]} of {code} was refused ({getattr(error, "why", error)}): '
                        'left out')
                    item['gone'] = str(getattr(error, 'why', '') or error)[:160]
                    write_entry(path, entry)
                    break
                raise
            item['sent'].append(index)
            write_entry(path, entry)
            os.utime(claim)   # still sending (not a claim that died: CLAIM_STALE_S)
        else:
            item['done'] = True
            write_entry(path, entry)
            log(f'report: the whole log {item["name"]} of {code} sent ({item["parts"]} part(s), '
                f'{int(item["bytes"]) / MIB:.1f} MB, {item["mode"]})')
    return not logs_left(entry)


def _is_older_server_error(error):
    return getattr(error, 'status', 0) == 404 or getattr(error, 'code', '') in OLDER_SERVER_CODES


def replay_refused(error, kind):
    """The server will never take this file. 'server_full' says it of a save alone (its store of saves makes no room); for the small
    files it is the store of the reports, full for the moment."""
    code = getattr(error, 'code', '')
    return code in SAVE_FINAL_CODES or code == 'server_full' and kind == 'save'


def send_entry_replay(claim, path, entry, master, log, rate, may_go, saves_allowed):
    """Upload queued replay files (deduplicated save, recipe, session, journal.xz, scrubbed relay.log.xz) in 8 MiB
    chunks after the report zip and whole logs, ONLY while saves_allowed() and may_go() are True."""
    code, token = entry['code'], entry.get('log_token') or ''
    if not saves_allowed():
        if cancel_entry_replays(path, entry, 'save reports turned off'):
            write_entry(path, entry)
            log(f'report: replay upload for {code} cancelled (save reports turned off)')
        return True
    has_save = getattr(master, 'has_report_save', None)
    send_part = getattr(master, 'send_save_part', None)
    if not token or not callable(has_save) or not callable(send_part):
        if cancel_entry_replays(path, entry, 'the server takes no replay files'):
            write_entry(path, entry)
            log(f'report: replay upload for {code} skipped (server/client does not support /save)')
        return True
    left = replay_left(entry)
    saves = [item for item in left if item['kind'] == 'save']
    # first the question whether the server has the save (an older one takes no replay files at all), then the small files, the
    # save itself last: nothing waits for it
    for item, asked_only in [*((item, True) for item in saves), *((item, False) for item in left if item not in saves),
                             *((item, False) for item in saves)]:
        if item.get('done') or item.get('gone'):
            continue
        if not saves_allowed():
            cancel_entry_replays(path, entry, 'save reports turned off')
            write_entry(path, entry)
            log(f'report: replay upload for {code} cancelled (save reports turned off)')
            return True
        if not may_go():
            return False
        try:
            if prepare_replay_item(path, item, entry, log):
                write_entry(path, entry)
        except OSError as error:
            log(f'report: replay {item["kind"]} of {code} not ready ({error}): left out')
            item['gone'] = str(error)[:160]
            write_entry(path, entry)
            continue
        kind = item['kind']
        if kind == 'save' and not item.get('checked_have'):
            try:
                answer = has_save(code, token, item['sha256'], link=True)
            except Exception as error:
                if _is_older_server_error(error):
                    cancel_entry_replays(path, entry, 'the server takes no replay files')
                    write_entry(path, entry)
                    log(f'report: the server takes no replay saves (404): {code} goes without them')
                    return True
                if replay_refused(error, kind):
                    item['gone'] = str(getattr(error, 'why', '') or error)[:160]
                    write_entry(path, entry)
                    continue
                raise
            if answer.get('have'):
                item['done'] = True
                item['already_have'] = True
                item['checked_have'] = True
                write_entry(path, entry)
                log(f'report: save {item["sha256"][:12]} of {code} already on server (deduplicated, skipped upload)')
                continue
            item['checked_have'] = True
            write_entry(path, entry)
        if asked_only:
            continue
        source = (claim.parent / item['file']) if item.get('file') else Path(item['src'])
        if not source.is_file():
            item['gone'] = 'source file is gone'
            write_entry(path, entry)
            continue
        total = int(item['bytes'])
        parts = int(item['parts'])
        for index in range(parts):
            if index in item['sent']:
                continue
            if not saves_allowed():
                cancel_entry_replays(path, entry, 'save reports turned off')
                write_entry(path, entry)
                log(f'report: replay upload for {code} cancelled (save reports turned off)')
                return True
            if not may_go():
                return False
            offset = index * SAVE_PART_MAX
            length = min(SAVE_PART_MAX, total - offset)
            try:
                answer = send_part(code, token, kind, index, parts, source, offset, length, total,
                                   item['sha256'], rate=rate)
            except Exception as error:
                if _is_older_server_error(error):
                    cancel_entry_replays(path, entry, 'the server takes no replay files')
                    write_entry(path, entry)
                    log(f'report: the server takes no replay files (404): {code} goes without them')
                    return True
                if replay_refused(error, kind):
                    log(f'report: replay {kind} of {code} was refused ({getattr(error, "why", error)}): left out')
                    item['gone'] = str(getattr(error, 'why', '') or error)[:160]
                    write_entry(path, entry)
                    break
                if kind == 'save':
                    item['tries'] = int(item.get('tries') or 0) + 1
                if kind == 'save' and item['tries'] >= SAVE_TRIES:
                    log(f'report: replay {kind} of {code} did not go in {item["tries"]} tries ({getattr(error, "why", error)}): '
                        'left out')
                    item['gone'] = f'did not go in {item["tries"]} tries'
                    write_entry(path, entry)
                    break
                raise
            item.pop('tries', None)
            if answer.get('already_have'):
                item['done'] = True
                item['already_have'] = True
                write_entry(path, entry)
                log(f'report: save {item["sha256"][:12]} of {code} already on server (deduplicated)')
                break
            item['sent'].append(index)
            write_entry(path, entry)
            os.utime(claim)
        else:
            item['done'] = True
            write_entry(path, entry)
            log(f'report: replay {kind} of {code} sent ({parts} part(s), {total / MIB:.1f} MB)')
    return not replay_left(entry)


def send_queue(folder, master, log=print, now=None, errors=(OSError,), may_send=lambda: True, logs=True,
               only=lambda entry: True, saves_allowed=lambda: True, there=lambda entry: None):
    """Every queued report that is due goes to `master` (a MasterClient, or None: nothing is sent), its whole logs
    after it (logs=False: they wait), and its replay files while saves_allowed(); one the master does not take waits
    RETRY_S and is tried again, one older than QUEUE_KEEP_S is dropped. Returns the reports sent [(code, entry)].
    may_send() is asked before each one and before each part (False: a game started; the rest waits); only(entry):
    which entries go; there(entry): one the server had already (arrived())."""
    now = now or time.time()
    sent = []
    for path, entry in queued(folder):
        if entry is None and young(path, now):
            continue
        if entry is None or now - float(entry.get('made') or 0) > QUEUE_KEEP_S:
            log(f'report: auto report {path.name} dropped ({"no description" if entry is None else "older than 7 days"})')
            drop(path)
            continue
        if master is None or now < float(entry.get('next_at') or 0) or not may_send() or not only(entry):
            continue
        if entry.get('code') and not logs:
            continue
        outcome = send_entry(path, entry, master, log, now, errors, logs=logs, may_go=may_send,
                             saves_allowed=saves_allowed)
        if outcome[0] == 'sent':
            sent.append((outcome[1], entry))
        elif outcome[0] == 'arrived':
            there(entry)
        elif outcome[0] == 'wait' and outcome[1] in WAIT_ALL_CODES:
            break
    return sent


def low_priority():
    """This thread at the lowest priority (the auto report is collected and sent beside other programs). Only for a thread
    of its own that starts no X4: on Linux it stays so for good, and what it starts has it too."""
    if os.name != 'nt':
        if sys.platform.startswith('linux'):   # a thread has a nice value of its own there
            try:
                os.setpriority(os.PRIO_PROCESS, threading.get_native_id(), 19)
            except OSError:
                pass
        return
    try:
        import ctypes
        kernel = ctypes.windll.kernel32
        kernel.SetThreadPriority(kernel.GetCurrentThread(), -2)   # THREAD_PRIORITY_LOWEST
    except (OSError, AttributeError):
        pass


def crash_noted(result, run_dir):
    """A client's crash note that tells of a crash: its X4 did not end with 0 (an exception code such as 0xC0000005, or
    no exit known), or the note has the last-chance filter's own row (exitwhy.CRASH: a fault nobody handled), or it ends
    inside X4's own crash reporter (exitwhy.hung_reporter). Every other row is a diagnostic of a game that went on, whatever its name: first-chance faults that X4 or a guarded read handled,
    the step watch, the exit notes, a late join's JOIN_*, the leak scan's. This was a list of the harmless names until 24
    Dec, and each new diagnostic turned normal ends into crash reports (five times; the leak scan's rows in 45 of 54).
    A client whose session ended on its page (session_ended: the host left, the player left, a gate stop, the restart
    after a desync) and whose X4 has no exit known was paused there and closed by its launcher or its player after the
    session's end: no crash by its exit (8 Dec, hlm1: the joiner after the host left); its note still counts. The same for a
    session that ended for a restart nobody goes on from (a server's STOP, FRESH START: saved, then its X4 is closed; 31 Dec)."""
    from . import exitwhy
    exited = result.get('exited') if isinstance(result.get('exited'), dict) else {}
    ended = result.get('session_ended') if isinstance(result.get('session_ended'), dict) else {}
    for note in sorted(Path(run_dir).glob('client*/x4lan-crash.txt')):
        client = note.parent.name
        code = exited.get(client)
        try:
            lines = note.read_text(encoding='utf-8', errors='replace').splitlines()
        except OSError:
            return True
        if code is None and (ended.get(client) or result.get('ended') == 'restart after a desync'):
            pass   # paused on its ended page, then closed after the session's end: its note decides
        elif code != 0 and not ended_outside(code, lines):
            return True
        if any(exitwhy.CRASH.search(line) for line in lines):
            return True
        if not any(exitwhy.PROCESS_EXIT.search(line) for line in lines) and exitwhy.hung_reporter('\n'.join(lines)):
            return True   # X4 stood in its own crash reporter to the note's end, whatever code it ended with
    return False


def ended_outside(code, lines):
    """X4 was ended from outside without a fault: exit code 1 (Task Manager's or the taskbar's End task, taskkill /F),
    no exit row (it never reached its own end) and no crash row. Not a crash: no fault happened in X4 (18 Dec, reports I,
    N, Q, W, AI, D: one host's seven 'crashes' were all this, each after a save he asked). Code 9 is this launcher's
    own end (exitwhy.OURS) and stays a crash (a stall it ended). A fault whose crash reporter hung until somebody ended
    X4 is a crash too (exitwhy.hung_reporter, 24 Dec)."""
    from . import exitwhy
    if exitwhy.unsigned(code) != 1:
        return False
    if any(exitwhy.PROCESS_EXIT.search(line) or exitwhy.CRASH.search(line) for line in lines):
        return False
    return exitwhy.hung_reporter('\n'.join(lines)) is None


def outside_end_why(result, run_dir):
    """{client: the why line} of the clients whose X4 was ended from outside (ended_outside), from the result's
    exit_why (session.monitor_play's rows) or else read again from the crash note; {} when none was."""
    from . import exitwhy
    result = result if isinstance(result, dict) else {}
    if isinstance(result.get('rejoin'), dict):   # ended for the next round: its launcher closed X4
        return {}
    exited = result.get('exited') if isinstance(result.get('exited'), dict) else {}
    whys = result.get('exit_why') if isinstance(result.get('exit_why'), dict) else {}
    found = {}
    if run_dir is None:
        return found
    for note in sorted(Path(run_dir).glob('client*/x4lan-crash.txt')):
        client = note.parent.name
        code = exited.get(client)
        if code is None:
            continue
        text = exitwhy.note_text(note)
        if ended_outside(code, text.splitlines()):
            found[client] = str(whys.get(client) or exitwhy.reason(code, text))
    return found


# The page's plain words for an X4 ended from outside (outside_end_why): what happened, that the saves are kept, how to
# leave instead.
OUTSIDE_END_LINES = ('X4 was closed from outside (Task Manager, End task or a tool that ends programs), not by a crash: '
                     'your saves are kept.',
                     'To leave a game, use Escape > Quit or the window\'s close button and wait about 10 seconds for X4 '
                     'to close.')


def frame_generation_end(result, run_dir):
    """The clients whose X4 ended itself in its own frame generation (exitwhy.in_frame_generation), by the crash notes of
    those that have exited; the page then says so (framegen.END_LINES)."""
    from . import exitwhy
    exited = result.get('exited') if isinstance(result, dict) and isinstance(result.get('exited'), dict) else {}
    if run_dir is None:
        return []
    return [note.parent.name for note in sorted(Path(run_dir).glob('client*/x4lan-crash.txt'))
            if exited.get(note.parent.name) not in (None, 0)
            and exitwhy.in_frame_generation(exitwhy.note_text(note), exited[note.parent.name])]


def game_end_kind(result, run_dir=None, seen=None):
    """What a finished session's result (session.monitor_play's, netlobby's) says happened: crash (a client's crash
    note that tells of one, crash_noted), desync (a digest mismatch, or the session ended for the restart after one), stop (a client's gate stopped), error (it
    failed), else ended. seen: the first unlike step this PC's launcher was told of, None = none."""
    result = result if isinstance(result, dict) else {}
    again = result.get('rejoin')
    if isinstance(again, dict):   # ended for the next round: X4 was closed by its launcher, no crash
        # The host may press Resync in a game that is in step: that is no desync (25 Dec 2026, the first report of 0.29.3:
        # both players' reports called it one and six people looked for it). The watch says which: its first unlike
        # step, None = none known (rejoin.Watch.result); a result without that word is an older one, a desync's.
        unlike = [again.get('desync', 'older'), result.get('first_desync'), result.get('first_digest_mismatch'), seen]
        return 'desync' if any(step is not None for step in unlike) else 'ended'
    if run_dir is not None and crash_noted(result, run_dir):
        return 'crash'
    if result.get('first_desync') is not None or result.get('first_digest_mismatch') is not None:
        return 'desync'
    if result.get('outcome') == 'failed':
        return 'error'
    stopped = result.get('stopped') or {}
    # 6: X4 was asked to end the game or its window was closed (leave.h): the player's wish, like 'left' (25 Dec 2026).
    if isinstance(stopped, dict) and any(value not in ('left', 1, 6) for value in stopped.values()):
        return 'stop'
    return 'ended'
