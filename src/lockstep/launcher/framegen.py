"""X4's own frame generation (AMD FSR 3) on a Linux PC: one line in that player's chat, and the page's words when X4
ended in it (gate row 235; the owner, 29 Dec 2026: "can we put a warning in the text chat if FSR is enabled on linux").

Why: three games of two players on Linux ended so (0.29.2 and 0.29.5.6): X4 ended itself with exit code 3, called out of
AMD's frame generation through Proton's Vulkan layer; no part of X4 Online stood above that call. Nobody has shown that
the switch cures it, so the words only say what happened and where the switch is. FSR's upscaling alone is not meant.
On Windows our own game with an AMD card fell in the same call (29 Dec 2026): what follows such an end is for both, the
chat's warning before it for Linux.

What: chat_line gives the session config of THIS PC one line (native_gate_chat_told: the chat shows its text once for
one id, tools/dev/native_gate_chat.lua). Nothing of it reaches the step, the relay or another player. The switch is read
from the config.xml of the profile X4 plays with, reading only; a change during a game is seen at the next start.
The id is this launcher's start: a Resync does not say the line again, the next evening does.

After such an end (gate row 239; "any way we can fix the fsr crash?"): the multiplayer X4's next start has the switch off.
- ended() keeps it for this install, FILE {'off', 'at', 'written', 'told', 'line'}.
- kept_off() gives profile.prepare the one setting to write over the import into the MULTIPLAYER profile's config.xml.
  The player's own X4 and its settings are read, never written.
- The player is told: on the Multiplayer page (OFF_LINES) and once in their chat (OFF_TEXT).
- They put it back in X4's own display settings, in multiplayer: a start that finds the setting on in the profile where the
  last one wrote off takes it as their word. The page has no switch for it (the owner, 1 Jan 2027: "get rid of the fsr
  setting"); the request of older pages, FRAMEGEN|0/1, still does what it says (choose).
Whether X4 stays up without it is not known yet; no words here say so."""
import json
import os
import sys
import threading
import time
from pathlib import Path

TAG = 'fsr3g'                       # config.xml: 'on' or 'off' (X4's own default: off)
OFF = ('', 'off', 'false', 'none', '0')
WHERE = 'Settings, Display Settings, AMD FSR, Frame Generation'    # X4 9.00's own words in English
CHAT_TEXT = ('AMD FSR Frame Generation is on. On Linux it has crashed X4 for some players. You can turn it off in X4: '
             f'{WHERE}.')
END_LINES = ('X4 closed by itself inside its own AMD FSR Frame Generation. This has happened to some players.',
             f'The switch is in X4: {WHERE}. Whether X4 stays up without it is not known yet.')
FILE = 'framegen.json'              # beside player.json; a file of its own: it is written without a click, right behind a
                                    # crash, and never puts the player's name, keys and choices at risk
TRIES, TRY_S = 5, 0.2
OFF_LINES = (END_LINES[0], f'It is off in multiplayer now. To turn it on again, here in multiplayer: {WHERE}.')
OFF_TEXT = ('X4 closed inside its AMD FSR Frame Generation, so it is off in multiplayer now. You can turn it on again here '
            f'in multiplayer: {WHERE}.')
START = int(time.time())
not_written = False                 # a note this launcher could not write yet


def on_linux(platform=None):
    """X4 plays on a Linux PC: the Linux package's launcher. (Under a Mac's Wine the launcher is a Windows program.)"""
    return (sys.platform if platform is None else platform).startswith('linux')


def is_on(profile_dir):
    """The frame generation switch of the X4 that plays with this profile; False for no file or no word."""
    from . import ownsettings
    try:
        data = ownsettings.read_limited(profile_dir / 'config.xml')
    except (OSError, ValueError):
        return False
    return (ownsettings.config_value(data, TAG) or '').lower() not in OFF


def _file(path=None):
    from . import playername
    return Path(path or playername.player_file().with_name(FILE))


def _write(kept, path):
    """The note into its file (None: the file away), a few tries: somebody may hold it for a moment. OSError: not done."""
    for tried in range(TRIES):
        temp = path.with_name(f'{path.name}.{os.getpid()}-{threading.get_ident()}.tmp')
        try:
            if kept is None:
                path.unlink(missing_ok=True)
                return
            path.parent.mkdir(parents=True, exist_ok=True)
            temp.write_text(json.dumps(kept, indent=1), encoding='utf-8')
            os.replace(temp, path)
            return
        except OSError:
            if tried + 1 == TRIES:
                try:
                    temp.unlink(missing_ok=True)
                except OSError:
                    pass
                raise
            time.sleep(TRY_S)


def note(path=None):
    """The kept note while the setting is held off for multiplayer, else {}. A file that is there says so by itself: one that
    cannot be read now is {'off': True, 'unread': True}, one that is no note {.., 'unread': 'broken'}: nothing is concluded
    from either."""
    path = _file(path)
    for tried in range(TRIES):
        try:
            kept = json.loads(path.read_text(encoding='utf-8'))
        except FileNotFoundError:
            return {}
        except OSError:
            if tried + 1 < TRIES:
                time.sleep(TRY_S)
            continue
        except ValueError:
            break
        if isinstance(kept, dict) and kept.get('off') is True:
            return kept
        break
    else:
        return {'off': True, 'unread': True}
    return {'off': True, 'unread': 'broken'}


def ended(clients, log=None, path=None):
    """X4 ended inside its frame generation (report.frame_generation_end's clients): off from the next start on. Returns
    whether it is kept so; a note that could not be written is tried again at this launcher's next start of X4."""
    global not_written
    if not clients:
        return False
    try:
        _write({'off': True, 'at': int(time.time())}, _file(path))
    except OSError as error:
        not_written = True
        if log:
            log(f'x4: AMD FSR Frame Generation could not be kept off for multiplayer ({error.strerror or "the file"}): '
                'tried again at the next start of X4')
        return False
    not_written = False
    if log:
        log('x4: AMD FSR Frame Generation is off in the multiplayer profile from the next start of X4 on')
    return True


def choose(on, path=None):
    """FRAMEGEN|0/1, the switch of older pages: on takes the note away, off keeps it (without a word in the chat: they know)."""
    global not_written
    _write(None if on else {'off': True, 'at': int(time.time()), 'told': START}, _file(path))
    not_written = False


def kept_off(profile_dir, path=None):
    """([(setting, value)], words for the log) for the multiplayer profile about to be made (profile.prepare, before the old
    one is wiped); nothing without a note, or when the player has turned the setting on again in a multiplayer game."""
    path = _file(path)
    if not_written:
        ended(['before'], path=path)
    held = note(path)
    if not held and not not_written:
        return [], ''
    if held.get('written') and is_on(Path(profile_dir)):
        try:
            _write(None, path)
        except OSError:
            pass        # the next start sees the same and tries again
        return [], 'AMD FSR Frame Generation turned on again in a multiplayer game'
    return [(TAG, 'off')], 'AMD FSR Frame Generation off (X4 closed inside it)' + (
        ', its note cannot be read' if held.get('unread') else ', its note is not written yet' if not_written else '')


def wrote_off(path=None):
    """The profile is made with kept_off's setting: from now on an 'on' in it is the player's own."""
    path = _file(path)
    held = note(path)
    if held.get('unread') == 'broken':   # a whole one in its place, without a word in the chat: else X4's settings could
        held = {'off': True, 'at': int(time.time()), 'told': START}        # never turn it on again
    if held and not held.get('written') and not held.get('unread'):
        try:
            _write({**held, 'written': True}, path)
        except OSError:
            pass        # the next start writes 'off' once more


def off_text(path=None):
    """OFF_TEXT for the first launcher that starts a game after the crash (its Resyncs give the same id), else ''."""
    path = _file(path)
    held = note(path)
    if not held or held.get('unread') or held.get('told', START) != START:
        return ''
    if 'told' not in held:
        try:
            _write({**held, 'told': START, 'line': True}, path)
        except OSError:
            return ''
        return OFF_TEXT
    return OFF_TEXT if held.get('line') else ''


def chat_line(profile_dir, log=None, platform=None):
    """The session config's line for this player's chat, or '': the switch is on (on Linux only), or it was turned off for
    multiplayer after a crash (once)."""
    if is_on(profile_dir):
        text = CHAT_TEXT if on_linux(platform) else ''
        why = "is on in this player's X4"
    else:
        text, why = off_text(), 'is held off for multiplayer after a crash'
    if not text:
        return ''
    if log:
        log(f'x4: AMD FSR Frame Generation {why} ({TAG}): their chat says so once')
    text = text.replace('\\', '\\\\').replace("'", "\\'")
    return f"X4LAN_CONFIG.native_gate_chat_told = {{id = {START}, text = '{text}'}}\n"
