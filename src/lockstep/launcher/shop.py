"""Which shop this PC's X4 comes from: Steam's or GOG's X4: Foundations (docs/LAUNCHER.md).

Both are the same X4 build with the same game data; X4.exe is another file (GOG's knows no Steam). The table of builds
(x4_builds.py) names every X4.exe by its SHA-256, and each row its shop, so the shop is known from X4.exe itself at
every start (game.shop_of): a player may install, move or update either, or have both. Only an X4.exe no row names is
asked by its folder (by_place), and that decides nothing but the words of its refusal.

HERE is the shop of the X4 this process plays with (game.locate, game.verify_exe say it); words() gives a sentence
written for Steam's players as GOG's players need it. For Steam's X4 every sentence stays exactly as it is.
"""
import os
from pathlib import Path

from .modname import MOD_NAME

STEAM, GOG = 'steam', 'gog'
NAMES = {STEAM: 'Steam', GOG: 'GOG'}
HERE = STEAM   # until an X4 was found: the sentences as they always were
GALAXY = 'GOG Galaxy'

# GOG's own list of installed games: one key per game or DLC, by GOG Galaxy and by gog.com's installers alike.
GOG_KEYS = (r'SOFTWARE\WOW6432Node\GOG.com\Games', r'SOFTWARE\GOG.com\Games')


def here(shop):
    """The shop of the X4 this process plays with from now on (None: not known, the last one stays)."""
    global HERE
    if shop in NAMES:
        HERE = shop
    return HERE


def of_build(build):
    """The shop of a row of the build table: the one it names, else GOG for a row with the Steam build 0 (Steam never had
    that X4.exe), else Steam. None without a row."""
    return None if build is None else build.get('shop') or (GOG if build.get('steam') == 0 else STEAM)


def by_place(folder):
    """The shop an X4 folder looks to be from, for an X4.exe the table does not name: GOG leaves a goggame-<id>.info
    beside the game, Steam keeps it in steamapps/common. None: neither."""
    folder = Path(folder)
    try:
        if any(folder.glob('goggame-*.info')):
            return GOG
    except OSError:
        pass
    parts = [part.lower() for part in folder.parts]
    return STEAM if 'steamapps' in parts or (folder / 'steam_api64.dll').is_file() else None


def gog_paths():
    """The folders of GOG's list of installed games, in its order (Windows' registry; [] elsewhere, or without GOG).
    A game's DLCs name its folder again: each folder once."""
    if os.name != 'nt':
        return []
    import winreg
    found, seen = [], set()
    for hive in (winreg.HKEY_LOCAL_MACHINE, winreg.HKEY_CURRENT_USER):
        for name in GOG_KEYS:
            try:
                with winreg.OpenKey(hive, name) as games:
                    for index in range(winreg.QueryInfoKey(games)[0]):
                        try:
                            with winreg.OpenKey(games, winreg.EnumKey(games, index)) as entry:
                                path = str(winreg.QueryValueEx(entry, 'path')[0]).strip().strip('"')
                        except OSError:   # an entry without a folder, or one that went while this read
                            continue
                        key = os.path.normcase(os.path.normpath(path)) if path else ''
                        if key and key not in seen:
                            seen.add(key)
                            found.append(Path(path))
            except OSError:
                continue
    return found


# What a sentence for Steam's players says to GOG's (the longest first: a shorter one may be a part of it). Only these
# phrases of our own are changed, never a name or a line that came from somewhere else.
WORDS = (
    ('Checking Steam, X4 and the installed files', 'Checking X4 and the installed files'),
    ('Steam running and signed in, X4 found', 'X4 found'),
    ('the check of Steam and X4', 'the check of X4'),
    ('Make sure Steam is running and you are signed in, then close this window', 'Close this window'),
    ('Make sure Steam is running and you are signed in, then click', 'Click'),
    ('Look for an X4 window or a Steam message on the taskbar. If there is none, make sure Steam is running and click',
     'Look for an X4 window on the taskbar. If there is none, click'),
    ('a message from X4 or Steam may be waiting', 'a message from X4 may be waiting'),
    ('a Steam or X4 message may be waiting', 'a message may be waiting'),
    ('(Play in Steam, then Multiplayer)', '(its icon on the desktop)'),
    ('(desktop, Start menu or Steam library)', '(desktop or Start menu)'),
    ('You do not need to start X4 from Steam', 'You do not need to start X4 from GOG Galaxy'),
    ('Your Steam library shows the new name once Steam has been closed for a moment. If you had pinned', 'If you had pinned'),
    ("Single-player is for an X4 that Steam's Play started: start X4 from Steam for that",
     f'For single-player close X4 and start X4: Foundations itself, without {MOD_NAME}'),
    ("X4 only takes a DLC that Steam names as yours: look under X4's DLC in Steam",
     "X4 only takes a DLC that GOG Galaxy has installed: look there at X4's DLC"),
    ('install them in Steam', 'install them in GOG Galaxy'),
    ('Install them in Steam', 'Install them in GOG Galaxy'),
    ("match the host's DLCs in Steam", "match the host's DLCs in GOG Galaxy"),
    ('turn them off for X4 in Steam (Properties, DLC)', 'turn them off for X4 in GOG Galaxy (Manage installation, '
                                                        'Configure)'),
    ('let Steam update X4 on every PC', 'update X4 on every PC'),
    ('let Steam update X4', 'update X4 in GOG Galaxy'),
    ('Check in Steam that X4 is installed completely (Properties, Installed Files, Verify integrity of game files)',
     'Check in GOG Galaxy that X4 is installed completely (Manage installation, Verify / Repair)'),
    ("Let Steam check X4's files (X4 in the Steam library: Properties, Installed Files, Verify)",
     "Let GOG Galaxy check X4's files (Manage installation, Verify / Repair)"),
    ('(Play in Steam, Multiplayer)', '(its icon on the desktop)'),
    ('the X4 that Steam started holds', 'your own X4 holds'),
    ("join again and say yes to the game's mods (Steam subscribes you; X4 fetches Workshop mods itself when it starts)",
     "X4 from GOG cannot download Workshop mods. Look whether the mod's author offers it somewhere else too, for example "
     "on Nexus Mods, take the same version as the host and put it into X4's extensions folder, then join again"),
    ('X4 updates Workshop mods itself when it starts',
     "X4 from GOG cannot download Workshop mods: look whether the mod's author offers the host's version somewhere else "
     "too, for example on Nexus Mods"),
)


# GOG Galaxy is Windows' only: on Linux the program that runs X4 (Heroic, Lutris) does these things, each with words of its own.
GALAXY_STEPS = (
    ("Let GOG Galaxy check X4's files (Manage installation, Verify / Repair)", "Let {program} check X4's files"),
    ('In GOG Galaxy: X4: Foundations, the settings button beside Play, Manage installation. Check for updates, then Verify / Repair; '
     'beta channels off.', 'In {program}: X4: Foundations: check for updates, then let it verify or repair the files.'),
    (' (Manage installation, Verify / Repair)', ''), (' (Manage installation, Configure)', ''),
    ('(its icon on the desktop)', '(x4-online in the application menu)'), ('(desktop or Start menu)', '(x4-online in the application menu)'))
LINUX_PROGRAM = 'Heroic or Lutris'


def program():
    """The program that installs and updates GOG's X4 on this PC (linuxplat puts Linux' answer here; '': the player's own folder)."""
    return GALAXY


def manager():
    """That program's name for a sentence."""
    return program() or LINUX_PROGRAM


def said(text):
    """A sentence of ours about GOG Galaxy as this PC's players need it."""
    return text if program() == GALAXY else on_linux(text, manager())


def linux_words():
    """WORDS as a player on Linux needs them: no GOG Galaxy there."""
    return tuple((steam, on_linux(gog)) for steam, gog in WORDS)


def on_linux(text, name=LINUX_PROGRAM):
    for galaxy, linux in GALAXY_STEPS:
        text = text.replace(galaxy, linux.format(program=name))
    return text.replace(GALAXY, name)


def words(value, shop=None):
    """A sentence (or a list, tuple or dict of them) as the players of this shop's X4 read it (default: HERE's)."""
    if (shop or HERE) != GOG:
        return value
    if isinstance(value, str):
        if 'Steam' in value or 'Workshop' in value:
            for steam, gog in WORDS:
                value = value.replace(steam, gog)
        return value
    if isinstance(value, dict):
        return {key: words(item, GOG) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return type(value)(words(item, GOG) for item in value)
    return value
