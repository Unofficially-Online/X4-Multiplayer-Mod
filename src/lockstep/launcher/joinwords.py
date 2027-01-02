"""What a player reads while the game reloads because a friend joins it (the owner, 2 Jan 2027: "when someone is joining a game
it shouldn't say resync it should say hotjoin").

The safe way to join (letin.py) goes by a Resync's own steps: everybody saves and loads once, with the friend in it. On every
screen that is a Hotjoin. A Resync is what the games need when they differ, or what somebody asked for; a friend who comes in
with one of those is named in its words.

Which of the two it is comes with the press, never from a guess. The host's X4 asks for the waiting room with RESYNC|join
(native_gate_chat.lua M.room_news). The other players' X4s have heard the host's line in the chat (line(), said before every such
press) and write it into the row their launcher reads (RESYNC_WORD ... join=hot, or join=too behind a split). The word between
the PCs stays as it was: the relays that run take no other one. Names are for the screen: no row, request or file has them.

Logs, files, switches and requests keep the name resync. Nothing here changes what happens."""
import re

RELOAD = [None]   # the newest reload this PC heard of: None: a Resync; else {'hot': a Hotjoin, 'who': 'Tom is'}
SAVED = 'Resync: the game is saved and restarted for everyone.'
# (a Resync's words, a Hotjoin's), first these, then the word alone (WORD). "Press Resync" is a button's name and stays.
WORDS = (
    (' Press Resync to try again.', " It is tried again in about five minutes, or at once with 'Let them in now'."),
    ('type /resync earlier, or Escape', 'Escape'),
    ('Resync held: the game is in sync again.', 'Hotjoin done: the game is in sync.'),
    ('The Resync did not hold: out of sync again at step', 'Out of sync after the Hotjoin, at step'),
    ('Press Resync once more.', 'Press Resync.'),
    ('Out of sync again after the Resync', 'Out of sync after the Hotjoin'),
    ('Applying resync save delta', 'Applying what is new in the save'),
    ('Back in sync.', 'In sync.'),
)
WORD = re.compile(r'(?<=\b[Tt]he )[Rr]esync\b|(?<=\b[Aa] )resync\b|(?<!pressed )\bResync(?=: )')


def who(names=()):
    """'Tom is', 'Tom and Ann are', '3 friends are'; 'a friend is' for nobody known by name."""
    names = [str(name or '') or 'a friend' for name in names or ()]
    if len(names) > 2:
        return f'{len(names)} friends are'
    return (' and '.join(names) or 'a friend') + (' are' if len(names) > 1 else ' is')


def line(names=()):
    """The one sentence of a Hotjoin, the same everywhere (native_gate_chat.lua M.JOIN_LINE reads it)."""
    return f'Hotjoin: {who(names)} joining, the game reloads for everybody.'


def begins(hot, names=None):
    """This PC hears of a reload now. hot: for a friend alone; else a Resync, with these friends (names None: nobody)."""
    RELOAD[0] = {'hot': bool(hot), 'who': who(names)} if hot or names is not None else None


def hot():
    return bool(RELOAD[0] and RELOAD[0]['hot'])


def word():
    return 'Hotjoin' if hot() else 'Resync'


def presence():
    """The phase of this reload for Discord (discord_rpc.build_activity)."""
    return 'hotjoin' if hot() else 'resyncing'


def of(text):
    """A Resync's text as this reload says it."""
    now = RELOAD[0]
    if now is None or not isinstance(text, str):
        return text
    if not now['hot']:
        return text.replace(SAVED, f"{SAVED} {now['who'][:1].upper()}{now['who'][1:]} joining.")
    text = text.replace(SAVED, f"Hotjoin: {now['who']} joining, the game reloads for everybody.")
    for a, b in WORDS:
        text = text.replace(a, b)
    return WORD.sub('Hotjoin', text)
