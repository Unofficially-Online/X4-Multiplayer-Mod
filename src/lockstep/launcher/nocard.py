"""A server without a graphics card (docs/NETPLAY.md "Headless server"): X4 takes Vulkan and the pads by ordinary imports, so
two small libraries of ours beside the X4.exe it is started from stand in for them (src/native/vk_null): `vulkan-1.dll`
answers every call and draws nothing, `XINPUT1_3.dll` says that no pad is there, for a Windows that has none.

They go into the server's own view alone (game.create_view: a folder of second names for X4's files, made anew at each
start). The player's X4 folder never holds them, and no file of X4 is changed. Only a kit that carries them (native/no-card,
the server package) has a server without a card; the players' own kit does not carry them.

Wine has a vulkan-1.dll of its own (Proton on Linux, CrossOver on a Mac): there the X4s of this launcher, and no other program
of that prefix or bottle, are told by their environment to take the one beside X4.exe."""
import os
from pathlib import Path
import shutil

FOLDER = Path('native') / 'no-card'   # below the kit's folder
VULKAN, PADS = 'vulkan-1.dll', 'XINPUT1_3.dll'
ENV = 'X4LS_NO_CARD'        # the folder of the two, for every X4 this launcher starts (also the one that makes the world)
WINE_ENV, WINE_WORD = 'WINEDLLOVERRIDES', 'vulkan-1=n,b'


def folder_of(kit_root):
    """The kit's folder with the two libraries, or None when it carries none."""
    folder = Path(kit_root) / FOLDER
    return folder if (folder / VULKAN).is_file() and (folder / PADS).is_file() else None


def wine():
    """X4 runs in Wine here: this launcher too (CrossOver), or it starts X4 with Proton."""
    from . import wineplat
    return os.name != 'nt' or wineplat.wanted()


def use(environ, kit_root, card=False, in_wine=None):
    """x4ls server: this process and the X4s it starts do without a graphics card when the kit can. card: the person wants the
    PC's own card to draw (--graphics-card). True: without."""
    from . import linuxplat
    folder = None if card or linuxplat.is_native_linux(environ) else folder_of(kit_root)
    if folder is None:
        environ.pop(ENV, None)
        return False
    environ[ENV] = str(folder)
    if wine() if in_wine is None else in_wine:
        others = [word for word in environ.get(WINE_ENV, '').split(';') if word and not word.startswith('vulkan-1=')]
        environ[WINE_ENV] = ';'.join([*others, WINE_WORD])
    return True


def pads_missing(environ, system=None):
    """This Windows has no XINPUT1_3.dll (a fresh Windows Server); Wine has its own."""
    if os.name != 'nt' and system is None:
        return False
    return not (Path(system or Path(environ.get('SystemRoot') or r'C:\Windows') / 'System32') / PADS).is_file()


def lay(view, environ=os.environ, system=None):
    """The two libraries into a view that was just made (X4's own files there are second names: one of ours takes the place of
    the name, never of the file behind it). Returns the names laid; () without X4LS_NO_CARD."""
    if not environ.get(ENV):
        return ()
    source, view = Path(environ[ENV]), Path(view)
    names = (VULKAN, PADS) if pads_missing(environ, system) else (VULKAN,)
    for name in names:
        target = view / name
        target.unlink(missing_ok=True)   # the name alone: a copy written through a second name would change X4's own file
        shutil.copyfile(source / name, target)
    return names
