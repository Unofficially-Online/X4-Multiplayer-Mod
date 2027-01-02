"""A kit as a Windows installer: python tools/make_playtest_msi.py --kit KIT --out FILE.msi

The .msi installs a kit folder for the current user, without administrator rights:

  %LOCALAPPDATA%\\<folder>\\      default kit folder (or any drive/folder chosen in the installer UI or INSTALLDIR=...)
  Desktop and Start menu          a shortcut "<name>" that runs PLAY.cmd

A kit with a server and a bundled Python is installed for "Play in Steam" instead (lockstep/launcher/steamplay.py): the
installer starts the kit's helper, registers it to start with Windows (HKCU ...\\Run) and puts one Start menu entry
there that starts it again. The helper puts the Multiplayer entry into X4. A removal stops the helper and takes the
entry out of X4.

Two kinds of kit, two products (a newer installer replaces an older one of the same product only):

- A playtest kit (tools/make_playtest_kit.py), "X4 Multiplayer Playtest". Built for a kit with a server and a bundled
  Python (make_playtest_kit.py --server ADDRESS --python-embed ZIP): the player installs, starts the shortcut and
  chooses Multiplayer, Join in X4's main menu. Nothing else is needed but X4.
- A release kit (tools/make_release_kit.py, it has release.json), "Silver's Multiplayer Mod" (until January 2027 "X4 Online",
  which its folder and registry keys are still called: what a player has lies there; shortcuts of the old name are found
  and replaced: old_names): always for "Play in Steam", so it needs
  its bundled Python (--python-embed). Its version is the release's number (--version 0.23.0, shown in Apps; the
  GitHub tag is v0.23.0), else it comes from release.json's build time. The kit must match its
  manifest and hold nothing private (make_release_kit.verify and private_files), or no installer is made. Its
  ready-made host sessions (make_release_kit.py --sessions, --prebuild-sessions: the manifest's files under sessions/)
  are installed; sessions the kit folder made or downloaded while playing are not. Start menu: "<name>" and
  "<name> (play)" (X4 in its multiplayer profile on the Multiplayer page: no restart to host or join) and
  "<name> (second window)"; on the desktop "<name>" (as "(play)", in its own Permanent component so upgrades
  update the shortcut in place and preserve Windows Explorer's icon position without recreating one the player deleted).
  When an install with a window ends, a window
  of the launcher's own says the version (updated from which), where the icon is, and offers "Start <name>
  now" (through Explorer and the installed shortcut INSTALLED_WINDOW, helper.pyw --installed; a silent install
  shows nothing, and nothing starts X4 by itself). An uninstall (not an upgrade) also takes out what
  the mod put into Steam (its library entry, X4's launch options put back; Steam is closed and started again for it),
  the desktop shortcut, and the game views (helper.pyw --remove --uninstall). Start menu: "Remove <name>" and "<name> (repair
  Steam Play)" (helper.pyw --fix-steam). An upgrade first sets the kept host sessions of the installed release aside
  (KeepSessions: sessions\\host-* renamed host-*.kept, so that the old release's removal does not delete the ready-made
  ones it installed); the new helper takes back those of its own gate DLL (netkit.restore_kept_sessions) and removes
  the rest.

- Every install, upgrade and uninstall first ends the kit's running programs (StopRunning, before Windows looks for
  files in use; no Restart Manager; run by the installed kit's own Python, no PowerShell and no script host), removes an older kit inside its own transaction (a failed install puts it back)
  and empties the kit's folders before writing (docs/NETPLAY.md "Install, upgrade and uninstall without questions").

- Interactive installs show a minimal folder/drive picker (one click "Install" for the default or remembered upgrade
  folder, or "Browse..." to choose any drive or folder). Silent (/qn) and basic UI (/qb) installs run without prompts,
  and INSTALLDIR=... overrides the destination from the command line.
  Removing it (Settings, Apps) leaves the run folders the games made in repo\\.local.
- The file is not signed, so Windows may warn about an unknown publisher when it was downloaded.
- This tool runs on Windows with Python 3.12 or older: it uses msilib, which left the standard library in 3.13.
- The kit's files are installed as they are: nothing of X4 is in a kit, and a playtest kit's server.json (the
  server's address and key) is part of the installer, so it goes to the players only."""
import argparse
import json
import os
import re
import sys
import time
import uuid
import warnings
from datetime import datetime, timezone
from pathlib import Path
from typing import NamedTuple

UPGRADE_CODE = '{5E0C2F1B-6A4D-4C8E-9B7F-3D2A1C0E9F84}'   # the same for every playtest kit: a new installer replaces the old one
NAME = 'X4 Multiplayer Playtest'
RELEASE_UPGRADE_CODE = '{8D3B6E2A-41C7-4F95-A0E8-6B19C2D74F31}'   # the same for every release; never a playtest kit's
RELEASE_NAME = "Silver's Multiplayer Mod"   # what a player reads (src/lockstep/launcher/modname.py; brand.py compares them)
RELEASE_OLD_NAMES = ('X4 Online',)          # ... and read until January 2027: shortcuts of those versions are called so
RELEASE_FOLDER = 'X4 Online'                # the install folder: never another one, a player's saves and settings lie in it
BS = chr(92)
RUN_KEY = 'Software' + BS + 'Microsoft' + BS + 'Windows' + BS + 'CurrentVersion' + BS + 'Run'
# HKCU: one value per installed kit, its install folder = its version (progresswin.VERSION_KEY reads it back)
KIT_VERSION_KEY = 'Software' + BS + 'X4 Online' + BS + 'Kits'
# HKCU: one value per product (product.run_value -> INSTALLDIR), so upgrades and uninstalls remember custom drives
INSTALL_DIR_KEY = 'Software' + BS + 'X4 Online' + BS + 'InstallDir'
# HKCU: KeyPath marker for the Permanent release desktop shortcut component (cleaned on real uninstall by helper.pyw)
DESKTOP_SHORTCUT_KEY = 'Software' + BS + 'X4 Online' + BS + 'DesktopShortcut'
DESKTOP_SHORTCUT_COMPONENT = 'PlayOnlineDesktop'
DESKTOP_SHORTCUT_COMPONENT_ID = '{A4C7E291-5B83-4D6E-9F12-7E3A8C5D4B20}'
DESKTOP_SHORTCUT_KEY_ID = 'DesktopShortcutKey'
DESKTOP_SHORTCUT_EXISTS = 'DESKTOP_SHORTCUT_EXISTS'
DESKTOP_SHORTCUT_CONDITION = 'NOT OLDPRODUCTS OR ' + DESKTOP_SHORTCUT_EXISTS
ICON = 'X4Online.ico'   # the Icon table's row: the picture on the shortcuts and in Windows' list of installed apps
ICON_FILE = Path(__file__).resolve().parent / 'pictures' / 'x4-online.ico'   # our own drawing, 16 to 256 pixels
COMPONENT_REGISTRY_KEYPATH = 0x0004   # msidbComponentAttributesRegistryKeyPath
COMPONENT_PERMANENT = 0x0010          # msidbComponentAttributesPermanent
COMPONENT_64BIT = 0x0100              # msidbComponentAttributes64bit (matches msilib.Directory.start_component)
NOT_INSTALLED = ('__pycache__', '.local')            # folders a PC makes while playing: caches, run folders
NOT_INSTALLED_RELEASE = NOT_INSTALLED + ('sessions',)   # ... and a release kit's session cache
MISSING_DIALOGS = ('ExitDialog',)   # omitted on purpose: ShowInstalled replaces a redundant MSI ExitDialog


class Product(NamedTuple):
    """What an installer is called and where it puts things."""
    name: str               # what a player reads: the shortcuts, Apps, the installer's own windows
    folder: str             # the install folder under %LOCALAPPDATA%
    upgrade_code: str
    manufacturer: str
    feature_title: str
    short_name: str         # the 8.3 name of the install folder and of the Start menu entry
    second_short_name: str  # ... of the "(second window)" entry
    run_value: str          # the helper's value under HKCU ...\Run
    comments: str           # Apps: which kit or release this is
    not_installed: tuple    # folder names whose files are left out
    listed: frozenset = frozenset()   # a release's ready-made sessions: the manifest's files under sessions/, installed
    play_short_name: str = 'X4ONPLAY'  # ... of a release's "(play)" entry
    remove_short_name: str = 'X4ONREM'  # ... of the "Remove <name>" entry
    old_names: tuple = ()   # names of older versions of the same product: their shortcuts give way to these


def version_now(now=None):
    """Installer versions are major.minor.build (255.255.65535): year, month, minute of the month. Later is higher."""
    now = now or time.gmtime()
    return f'{now.tm_year % 100}.{now.tm_mon}.{(now.tm_mday - 1) * 1440 + now.tm_hour * 60 + now.tm_min}'


def release_version(text):
    """A release's version number MAJOR.MINOR.PATCH ('0.23.0'), or a hotfix's MAJOR.MINOR.PATCH.HOTFIX ('0.26.5.1'); a
    leading 'v' is dropped; checked against the installer's limits (255.255.65535.65535). The mod counts
    0.<release line>.<patch>: the release line rk23 is 0.23.0. A hotfix's fourth field is shown (Apps, the installed
    window) but Windows Installer compares only three: 0.26.5.1 is 0.26.5 to it. That is safe because the Upgrade row
    has no upper bound (add_properties): every install replaces any other version, the same three fields included.
    An experimental pre-release keeps its ending ('0.29.9.9-experimental') in the installer's comments; Windows Installer
    itself takes numbers alone (build), and the launcher reads the ending from the kit's release.json."""
    m = re.fullmatch(r'v?(\d{1,3})\.(\d{1,3})\.(\d{1,5})(?:\.(\d{1,5}))?(-experimental\d*)?', str(text).strip())
    if not m or int(m[1]) > 255 or int(m[2]) > 255 or int(m[3]) > 65535 or int(m[4] or 0) > 65535:
        raise SystemExit(f'{text!r} is no version number MAJOR.MINOR.PATCH or MAJOR.MINOR.PATCH.HOTFIX '
                         '(at most 255.255.65535.65535), e.g. 0.23.0 or 0.26.5.1, a pre-release with -experimental')
    return '.'.join(str(int(part)) for part in m.groups()[:4] if part is not None) + (m[5] or '')


def version_of_release(built):
    """A release's installer version: version_now of release.json's build time (ISO 8601), so it is the same for every
    installer made from one kit."""
    moment = datetime.fromisoformat(built.replace('Z', '+00:00'))
    if moment.tzinfo is None:
        moment = moment.replace(tzinfo=timezone.utc)
    return version_now(moment.astimezone(timezone.utc).timetuple())


def load_msilib():
    try:
        with warnings.catch_warnings():
            warnings.simplefilter('ignore', DeprecationWarning)
            import msilib
            from msilib import schema, sequence, text
    except ImportError:
        raise SystemExit('this tool needs Windows and Python 3.12 or older (msilib left the standard library in 3.13)')
    return msilib, schema, sequence, text


def release_tools():
    """tools/make_release_kit.py (beside this file): the release kit's manifest check and private-file rules."""
    tools = str(Path(__file__).resolve().parent)
    if tools not in sys.path:
        sys.path.insert(0, tools)
    import make_release_kit
    return make_release_kit


def playtest_product(kit, name):
    if not (kit / 'kit-manifest.json').is_file() or not (kit / 'PLAY.cmd').is_file():
        raise SystemExit(f'{kit} is not a kit with PLAY.cmd (tools/make_playtest_kit.py, an overlay without open slots)')
    manifest = json.loads((kit / 'kit-manifest.json').read_text(encoding='utf-8'))
    product = Product(name=name or NAME, folder=name or NAME, upgrade_code=UPGRADE_CODE, manufacturer='X4 lockstep playtest',
                      feature_title='The playtest kit', short_name='X4MPPLAY', second_short_name='X4MPSEC',
                      run_value='X4MultiplayerPlaytest', comments=f'kit {manifest["commit"][:12]}',
                      not_installed=NOT_INSTALLED, remove_short_name='X4MPREM')
    return product, None


def release_product(kit, name):
    """A release kit's product; refused unless the kit is whole, unchanged, private-free and has its own Python."""
    tools = release_tools()
    if not (kit / 'kit-manifest.json').is_file():
        raise SystemExit(f'{kit} has release.json but no kit-manifest.json (tools/make_release_kit.py)')
    release = json.loads((kit / 'release.json').read_text(encoding='utf-8'))
    if not tools.RELEASE_PATTERN.fullmatch(str(release.get('release', ''))):
        raise SystemExit(f'{kit}: release.json has no valid release ({release.get("release")!r})')
    try:
        version_of_release(str(release.get('built')))
    except ValueError:
        raise SystemExit(f'{kit}: release.json has no valid build time ({release.get("built")!r})')
    if not (kit / 'helper.pyw').is_file() or not (kit / 'python' / 'pythonw.exe').is_file():
        raise SystemExit(f'{kit}: an installer of a release needs its helper and its own Python '
                         '(make_release_kit.py --python-embed)')
    _, problems = tools.verify(kit)
    if problems:
        raise SystemExit(f'{kit} does not match its manifest ({len(problems)} differences): ' + '; '.join(problems[:10]))
    found = tools.private_files(kit, skip=NOT_INSTALLED_RELEASE)
    manifest = json.loads((kit / 'kit-manifest.json').read_text(encoding='utf-8'))
    listed = frozenset(path for path in manifest.get('files', {}) if path.startswith(tools.SESSIONS + '/'))
    found += [(path, why) for path in sorted(listed) if (why := tools.shipped_session_reason(kit, path))]
    if found:
        raise SystemExit(f'{kit} holds private files: ' + '; '.join(f'{path} ({why})' for path, why in found[:10]))
    # --name (a test's own copy) is both its name and its folder, and it leaves a player's old shortcuts alone
    product = Product(name=name or RELEASE_NAME, folder=name or RELEASE_FOLDER, upgrade_code=RELEASE_UPGRADE_CODE,
                      manufacturer=RELEASE_NAME, feature_title='The release of the mod', short_name='X4ONLINE',
                      second_short_name='X4ONSEC', run_value='X4Online', comments=f'release {release["release"]}',
                      not_installed=NOT_INSTALLED_RELEASE, listed=listed, old_names=() if name else RELEASE_OLD_NAMES)
    return product, release


KIT_PYTHON = 'KITPYTHON'                   # resolved path to the installed kit's python\pythonw.exe, when present
KIT_PYTHON_SAVED = 'KITPYTHON_SAVED'       # AppSearch: pythonw.exe inside SAVED_INSTALLDIR (any drive/folder)
KIT_PYTHON_DEFAULT = 'KITPYTHON_DEFAULT'   # AppSearch: fallback in %LOCALAPPDATA%\<folder>\python (v0.28.14 and older)
SAVED_INSTALLDIR = 'SAVED_INSTALLDIR'      # AppSearch: remembered INSTALLDIR from HKCU INSTALL_DIR_KEY


def stop_code():
    """StopRunning's Python, run by the installed kit's own pythonw.exe (python -c): it ends every process of the kit
    folder (on any drive or custom folder name): first politely (the installed helper's own --stop, waited for up to
    45 s), then every process whose EXECUTABLE lies in the kit folder (never by name or command line: 9 Dec, a match by
    command line ended programs that only named the folder), its own process skipped; then half a second for Windows to
    let go of the files, exit 0.

    Plain, readable text in the MSI (an antivirus heuristic flagged the PowerShell with a hidden window, a policy bypass
    and a base64 command that StopRunning was before 0.27.0): an MSI formatted string, so no [ ] { } and no double
    quotes. Only the standard library and ctypes, from Python 3.8 on: the Python of the OLD kit runs it (0.26.5.9 and
    older ship embedded 3.12 with _ctypes). The kit folder is the one two levels above that pythonw, verified to hold
    both helper.pyw and kit-manifest.json: anything else ends nothing."""
    return ';'.join((
        'import os,sys,time,ctypes as c,subprocess as s,itertools as t',
        'd=os.path.dirname(os.path.dirname(os.path.realpath(sys.executable)))',
        "h=os.path.join(d,'helper.pyw')",
        "ok=os.path.isfile(h) and os.path.isfile(os.path.join(d,'kit-manifest.json'))",
        # the helper's own --stop first (it ends its parts in order); polled, so no exception path
        "w=ok and s.Popen((sys.executable,h,'--stop'),cwd=d)",
        'any(w.poll() is not None or time.sleep(0.5) for i in range(90)) if w else 0',
        "r=os.path.normcase(d)+os.sep if ok else '|'",         # '|' starts no path: nothing matches
        'k=c.windll.kernel32',
        'k.OpenProcess.restype=c.c_void_p',
        'k.OpenProcess.argtypes=(c.c_ulong,c.c_int,c.c_ulong)',
        'k.QueryFullProcessImageNameW.argtypes=(c.c_void_p,c.c_ulong,c.c_void_p,c.POINTER(c.c_ulong))',
        'k.TerminateProcess.argtypes=(c.c_void_p,c.c_uint)',
        'k.CloseHandle.argtypes=(c.c_void_p,)',
        'a=(c.c_ulong*65536)()',
        'n=c.c_ulong()',
        'k.K32EnumProcesses(a,c.sizeof(a),c.byref(n))',
        'b=c.create_unicode_buffer(32768)',
        # PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION; the full Win32 path of the process's executable
        'q=lambda p:p and (k.QueryFullProcessImageNameW(p,0,b,c.byref(c.c_ulong(32768))) and '
        'os.path.normcase(b.value).startswith(r) and k.TerminateProcess(p,1),k.CloseHandle(p))',
        'list(q(k.OpenProcess(0x1001,0,i)) for i in t.islice(a,n.value//4) if i and i!=os.getpid())',
        'time.sleep(0.5)',
    ))


def stop_command():
    """StopRunning's command line: the installed kit's own pythonw.exe (found by AppSearch, KITPYTHON) runs stop_code.
    It runs before InstallValidate in an install, an upgrade and an uninstall, so Windows finds no file of the kit in
    use: no "files in use" question, no Restart Manager closing Python. No kit Python on disk: nothing of a kit can run,
    and the action (condition KITPYTHON) does not start at all, as in a first install. No PowerShell, no script host,
    no hidden window, nothing encoded: the whole program is readable in the MSI's CustomAction table."""
    return '"[' + KIT_PYTHON + ']" -c "' + stop_code() + '"'


def confirm_uninstall_code(name):
    """ConfirmUninstall's Python (run by KITPYTHON on interactive, non-upgrade uninstalls): shows a native Windows
    MessageBox with 'No' as the default button (MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 = 0x134). If the user clicks
    anything other than Yes (IDYES = 6), exits 1 so Windows Installer aborts the uninstall before StopRunning or
    InstallValidate touches the installation. Plain readable text; MSI formatted string (no [ ] { } or double quotes). An
    apostrophe in the name would end the Python text around it: it is written as \\x27 there."""
    if any(ch in name for ch in '"[]{}\\'):
        raise ValueError(f'a product name ConfirmUninstall cannot carry: {name!r}')
    name = name.replace("'", BS + 'x27')
    msg = (
        f'Are you sure you want to uninstall {name}?\\n\\n'
        f'To launch or update {name} instead, click No.\\n'
        '(Your multiplayer saves are kept.)'
    )
    return (
        'import sys,ctypes as c;'
        f"sys.exit(0 if c.windll.user32.MessageBoxW(0,'{msg}','Uninstall {name}?',0x134)==6 else 1)"
    )


def confirm_uninstall_command(name):
    return '"[' + KIT_PYTHON + ']" -c "' + confirm_uninstall_code(name) + '"'


CONFIRM_UNINSTALL_CONDITION = KIT_PYTHON + ' AND REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE AND UILevel > 2'
ALREADY_INSTALLED_CONDITION = 'NOT Installed OR REMOVE OR REINSTALL OR UPGRADINGPRODUCTCODE'


RESTORE_INSTALLDIR_CONDITION = SAVED_INSTALLDIR + ' AND NOT INSTALLDIR'


def add_kit_python_search(msilib, db, product, helper=True, release_kit=False):
    """AppSearch (a standard action, 400: before CostInitialize and StopRunning):
    1. Reads SAVED_INSTALLDIR from HKCU INSTALL_DIR_KEY (RegLocator type 0: verifies the directory still exists on disk
       and appends a trailing separator, so an unplugged drive falls back cleanly to %LOCALAPPDATA%\\<name>).
    2. When helper is bundled, searches for python\\pythonw.exe inside SAVED_INSTALLDIR first (KITPYTHON_SAVED) and
       falls back to %LOCALAPPDATA%\\<folder>\\python\\pythonw.exe (KITPYTHON_DEFAULT, upgrades from v0.28.14 and older).
    3. For release kits, checks whether [DesktopFolder]<name>.lnk exists before RemoveExistingProducts runs
       (DESKTOP_SHORTCUT_EXISTS) so upgrades update an existing desktop icon in place without recreating one the player
       intentionally deleted. An icon with an older version's name (product.old_names) counts as well: one search each, all
       for the one property, which Windows Installer sets when any of them finds its file."""
    msilib.add_data(db, 'RegLocator', [('SavedInstallDir', 1, INSTALL_DIR_KEY, product.run_value, 0)])
    msilib.add_data(db, 'AppSearch', [(SAVED_INSTALLDIR, 'SavedInstallDir')])
    if helper:
        signatures = [
            ('KitPythonSaved', 'pythonw.exe', None, None, None, None, None, None, None),
            ('KitPythonDefault', 'pythonw.exe', None, None, None, None, None, None, None),
        ]
        locators = [
            ('KitPythonSaved', 'SavedInstallDir', 'python', 0),
            ('KitPythonDefault', None, '[LocalAppDataFolder]' + product.folder + BS + 'python', 0),
        ]
        searches = [
            (KIT_PYTHON_SAVED, 'KitPythonSaved'),
            (KIT_PYTHON_DEFAULT, 'KitPythonDefault'),
        ]
        if release_kit:
            for index, name in enumerate((product.name, *product.old_names)):
                signature = 'DesktopShortcutFile' + (f'Old{index}' if index else '')
                signatures.append((signature, product.short_name + '.lnk|' + name + '.lnk',
                                   None, None, None, None, None, None, None))
                locators.append((signature, None, '[DesktopFolder]', 0))
                searches.append((DESKTOP_SHORTCUT_EXISTS, signature))
        msilib.add_data(db, 'Signature', signatures)
        msilib.add_data(db, 'DrLocator', locators)
        msilib.add_data(db, 'AppSearch', searches)


MSI_ERRORS = [
    (0, '{{Fatal error: }}'),
    (1, '{{Error [1]. }}'),
    (2, 'Warning [1]. '),
    (4, 'Info [1]. '),
    (5, 'The installer has encountered an unexpected error installing this package. '
        'The error code is [1]. {{The arguments are: [2], [3], [4]}}'),
    (7, '{{Disk full: }}'),
    (8, 'Action [Time]: [1]. [2]'),
    (9, '[ProductName]'),
    (10, '{[2]}{, [3]}{, [4]}'),
    (11, 'Message type: [1], Argument: [2]'),
    (12, '=== Logging started: [Date]  [Time] ==='),
    (13, '=== Logging stopped: [Date]  [Time] ==='),
    (14, 'Action start [Time]: [1].'),
    (15, 'Action ended [Time]: [1]. Return value [2].'),
    (16, 'Time remaining: {[1] minutes }{[2] seconds}'),
    (17, 'Out of memory. Shut down other applications before retrying.'),
    (18, 'Installer is no longer responding.'),
    (19, 'Installer stopped prematurely.'),
    (20, 'Please wait while Windows configures [ProductName]'),
    (21, 'Gathering required information...'),
    (22, 'Removing older versions of this application...'),
    (23, 'Preparing to remove older versions of this application...'),
    (32, '{[ProductName] }Setup completed successfully.'),
    (33, '{[ProductName] }Setup failed.'),
    (1303, 'The installer has insufficient privileges to access this directory: [2]. The installation cannot continue.'),
    (1304, 'Error writing to file: [2]. Verify that you have access to that directory.'),
    (1306, "Another application has exclusive access to the file '[2]'. Please shut down all other applications, then click Retry."),
    (1307, 'There is not enough disk space to install this file: [2]. Free some disk space and click Retry, or click Cancel to exit.'),
    (1309, 'Error reading from file: [3]. {{System error [2].}} Verify that the file exists and that you can access it.'),
    (1310, 'Error writing to file: [3]. {{System error [2].}} Verify that you have access to that directory.'),
    (1312, "Cannot create the directory '[2]'. A file with this name already exists. Please rename or remove the file and click Retry, or click Cancel to exit."),
    (1314, "The specified path '[2]' is unavailable."),
    (1315, 'Unable to write to the specified folder: [2].'),
    (1316, 'A network error occurred while attempting to read from the file: [2].'),
    (1317, 'An error occurred while attempting to create the directory: [2].'),
    (1321, 'The installer has insufficient privileges to modify this file: [2].'),
    (1324, "The folder path '[2]' contains an invalid character."),
    (1325, "'[2]' is not a valid short file name."),
    (1327, 'Invalid drive: [2]'),
    (1602, 'Are you sure you want to cancel?'),
    (1706, 'An installation package for the product [2] cannot be found.'),
    (1707, 'Installation completed successfully.'),
    (1708, 'Installation failed.'),
    (1713, '[2] cannot install one of its required products.'),
    (1714, 'The older version of [2] cannot be removed.'),
    (1721, 'There is a problem with this Windows Installer package. A program required for this install to complete could not be run.'),
    (1722, 'There is a problem with this Windows Installer package. A program run as part of the setup did not finish as expected.'),
    (1801, 'The path [2] is not valid. Please specify a valid path.'),
    (1802, 'Out of memory. Shut down other applications before retrying.'),
    (1803, 'There is no disk in drive [2]. Please insert one and click Retry, or click Cancel to return to the previous volume.'),
    (1804, 'There is no disk in drive [2]. Please insert one and click Retry, or click Cancel to select a different volume.'),
    (1805, 'The folder [2] does not exist. Please enter a path to an existing folder.'),
    (1806, 'You have insufficient privileges to read this folder.'),
    (1807, 'A valid destination folder for the install could not be determined.'),
]


def add_ui(msilib, text_tables, db):
    """Minimal native Windows Installer UI: one-click InstallDirDlg (with BrowseDlg for choosing any drive or folder),
    modeless ProgressDlg, CancelDlg, ErrorDlg, WaitForCostingDlg, FilesInUse, FatalError and UserExit. No ExitDialog:
    ShowInstalled pops up right after InstallFinalize on interactive installs."""
    for table in text_tables.tables:
        msilib.add_data(db, table, getattr(text_tables, table))
    msilib.add_data(db, 'Error', MSI_ERRORS)
    msilib.add_data(db, 'TextStyle', [
        ('DlgFont8', 'Segoe UI', 9, None, 0),
        ('DlgFontBold8', 'Segoe UI', 9, None, 1),
        ('DlgTitleFont', 'Segoe UI', 12, None, 1),
    ])

    # Common control attribute bitmasks
    txt = 1 | 2 | 65536             # Visible | Enabled | Transparent
    txt_raw = txt | 131072          # + NoPrefix (safe for paths and dynamic text)
    btn = 1 | 2                     # Visible | Enabled
    sunken = 1 | 2 | 4              # Visible | Enabled | Sunken
    indirect_sunken = sunken | 8    # + Indirect (uses _BrowseProperty -> INSTALLDIR)
    combo_attr = 1 | 2 | 8 | 65536 | 262144 | 524288   # Visible|Enabled|Indirect|Removable|Fixed|Remote

    # 1. InstallDirDlg: one click to install into default/remembered folder, or Browse... to pick any drive/folder
    d = msilib.Dialog(db, 'InstallDirDlg', 50, 50, 360, 165, 1 | 2 | 4, '[ProductName] Setup', 'Folder', 'Install', 'Cancel')
    d.text('Title', 15, 12, 330, 20, txt, r'{\DlgTitleFont}Install [ProductName] [ProductVersion]')
    d.text('Description', 15, 36, 330, 24, txt,
           'Choose where to install [ProductName]. Click Install to continue, or Browse to pick another drive or folder.')
    d.line('BannerLine', 0, 64, 360, 0)
    d.text('FolderLabel', 15, 76, 330, 14, txt, '&Destination folder:')
    d.control('Folder', 'PathEdit', 15, 92, 255, 18, sunken, 'INSTALLDIR', None, 'Browse', None)
    browse = d.pushbutton('Browse', 278, 92, 67, 18, btn, '&Browse...', 'Install')
    browse.event('[_BrowseProperty]', 'INSTALLDIR', '1', 1)
    browse.event('SpawnDialog', 'BrowseDlg', '1', 2)
    d.line('BottomLine', 0, 126, 360, 0)
    install_btn = d.pushbutton('Install', 204, 136, 67, 18, btn, '&Install', 'Cancel')
    install_btn.event('SetTargetPath', 'INSTALLDIR', '1', 1)
    install_btn.event('EndDialog', 'Return', '1', 2)
    cancel_btn = d.pushbutton('Cancel', 278, 136, 67, 18, btn, 'Cancel', 'Folder')
    cancel_btn.event('SpawnDialog', 'CancelDlg', '1', 1)

    # 2. BrowseDlg: native drive/volume dropdown + folder tree + Up / New Folder (text buttons, no Binary icons)
    b = msilib.Dialog(db, 'BrowseDlg', 50, 50, 370, 270, 1 | 2, 'Change Destination Folder', 'PathEdit', 'OK', 'Cancel')
    b.text('Title', 15, 10, 340, 18, txt, r'{\DlgTitleFont}Change Destination Folder')
    b.text('Description', 15, 28, 340, 16, txt, 'Choose the drive and folder for [ProductName].')
    b.line('BannerLine', 0, 46, 370, 0)
    b.text('ComboLabel', 15, 58, 55, 14, txt, '&Look in:')
    b.control('DirectoryCombo', 'DirectoryCombo', 72, 55, 178, 80, combo_attr, '_BrowseProperty', None, 'Up', None)
    up_btn = b.pushbutton('Up', 256, 55, 38, 18, btn, '&Up', 'NewFolder')
    up_btn.event('DirectoryListUp', '0', '1', 1)
    new_btn = b.pushbutton('NewFolder', 298, 55, 57, 18, btn, '&New Folder', 'DirectoryList')
    new_btn.event('DirectoryListNew', '0', '1', 1)
    b.control('DirectoryList', 'DirectoryList', 15, 78, 340, 110, indirect_sunken, '_BrowseProperty', None, 'PathEdit', None)
    b.text('PathLabel', 15, 196, 60, 14, txt, '&Folder name:')
    b.control('PathEdit', 'PathEdit', 78, 194, 277, 18, indirect_sunken, '_BrowseProperty', None, 'OK', None)
    b.line('BottomLine', 0, 224, 370, 0)
    ok_btn = b.pushbutton('OK', 228, 236, 60, 18, btn, 'OK', 'Cancel')
    ok_btn.event('SetTargetPath', '[_BrowseProperty]', '1', 1)
    ok_btn.event('EndDialog', 'Return', '1', 2)
    bcancel = b.pushbutton('Cancel', 295, 236, 60, 18, btn, 'Cancel', 'DirectoryCombo')
    bcancel.event('Reset', '0', '1', 1)
    bcancel.event('EndDialog', 'Return', '1', 2)

    # 3. ProgressDlg: modeless (no Modal bit!) so ExecuteAction runs while it displays live progress
    p = msilib.Dialog(db, 'ProgressDlg', 50, 50, 360, 145, 1 | 4, '[ProductName] Setup', 'Cancel', 'Cancel', 'Cancel')
    t_inst = p.text('TitleInstall', 15, 12, 330, 20, txt, r'{\DlgTitleFont}Installing [ProductName] [ProductVersion]')
    t_inst.condition('Hide', 'REMOVE')
    t_rem = p.text('TitleRemove', 15, 12, 330, 20, 2 | 65536, r'{\DlgTitleFont}Removing [ProductName] [ProductVersion]')
    t_rem.condition('Show', 'REMOVE')
    p.text('StatusLabel', 15, 38, 330, 14, txt, 'Please wait while Windows Installer configures [ProductName].')
    act_text = p.text('ActionText', 15, 60, 330, 14, txt_raw, None)
    act_text.mapping('ActionText', 'Text')
    pbar = p.control('ProgressBar', 'ProgressBar', 15, 78, 330, 14, 1 | 65536, None, 'Progress done', None, None)
    pbar.mapping('SetProgress', 'Progress')
    act_data = p.text('ActionData', 15, 96, 330, 14, txt_raw, None)
    act_data.mapping('ActionData', 'Text')
    p.line('BottomLine', 0, 114, 360, 0)
    pcancel = p.pushbutton('Cancel', 285, 122, 60, 18, btn, 'Cancel', 'Cancel')
    pcancel.event('SpawnDialog', 'CancelDlg', '1', 1)

    # 4. CancelDlg: confirmation when clicking Cancel on InstallDirDlg or ProgressDlg
    c = msilib.Dialog(db, 'CancelDlg', 50, 50, 260, 85, 1 | 2 | 16, '[ProductName] Setup', 'No', 'No', 'No')
    c.text('Text', 18, 15, 224, 30, txt, 'Are you sure you want to cancel [ProductName] setup?')
    yes_btn = c.pushbutton('Yes', 72, 56, 56, 18, btn, '&Yes', 'No')
    yes_btn.event('EndDialog', 'Exit', '1', 1)
    no_btn = c.pushbutton('No', 134, 56, 56, 18, btn, '&No', 'Yes')
    no_btn.event('EndDialog', 'Return', '1', 1)

    # 5. ErrorDlg: required ErrorDialog (bit 0x10000); MSI dynamically positions/shows the needed buttons
    e = msilib.Dialog(db, 'ErrorDlg', 50, 50, 270, 105, 65536 | 1 | 2 | 16, '[ProductName] Setup', 'ErrorText', None, None)
    e.text('ErrorText', 18, 15, 234, 52, txt_raw, None)
    for cname, label, arg in (
        ('Y', '&Yes', 'ErrorYes'), ('A', '&Abort', 'ErrorAbort'), ('C', '&Cancel', 'ErrorCancel'),
        ('I', '&Ignore', 'ErrorIgnore'), ('N', '&No', 'ErrorNo'), ('O', '&OK', 'ErrorOk'),
        ('R', '&Retry', 'ErrorRetry'),
    ):
        ebtn = e.pushbutton(cname, 100, 80, 56, 18, btn, label, None)
        ebtn.event('EndDialog', arg, '1', 1)

    # 6. WaitForCostingDlg: shown by MSI if folder dialog opens before costing finishes
    w = msilib.Dialog(db, 'WaitForCostingDlg', 50, 50, 260, 85, 1 | 2 | 16, '[ProductName] Setup', 'Return', 'Return', 'Return')
    w.text('Text', 18, 15, 224, 30, txt, 'Please wait while the installer finishes determining your disk space requirements.')
    wret = w.pushbutton('Return', 102, 56, 56, 18, btn, '&Return', 'Return')
    wret.event('EndDialog', 'Return', '1', 1)

    # 7. FilesInUse: shown if an external process holds a file open
    f = msilib.Dialog(db, 'FilesInUse', 50, 50, 370, 230, 1 | 2 | 16, '[ProductName] Setup', 'Retry', 'Retry', 'Exit')
    f.text('Title', 15, 10, 340, 18, txt, r'{\DlgTitleFont}Files in Use')
    f.text('Description', 15, 30, 340, 24, txt,
           'The following applications are using files that need to be updated by this setup. Close them and click Retry.')
    f.control('List', 'ListBox', 15, 60, 340, 122, sunken, 'FileInUseProcess', None, 'Retry', None)
    f.line('BottomLine', 0, 192, 370, 0)
    fretry = f.pushbutton('Retry', 165, 202, 60, 18, btn, '&Retry', 'Ignore')
    fretry.event('EndDialog', 'Retry', '1', 1)
    fignore = f.pushbutton('Ignore', 230, 202, 60, 18, btn, '&Ignore', 'Exit')
    fignore.event('EndDialog', 'Ignore', '1', 1)
    fexit = f.pushbutton('Exit', 295, 202, 60, 18, btn, '&Exit', 'List')
    fexit.event('EndDialog', 'Exit', '1', 1)

    # 8. FatalError (-3) and UserExit (-2)
    fe = msilib.Dialog(db, 'FatalError', 50, 50, 340, 135, 1 | 2 | 4, '[ProductName] Setup', 'Finish', 'Finish', 'Finish')
    fe.text('Title', 15, 12, 310, 20, txt, r'{\DlgTitleFont}Setup Ended Prematurely')   # one line, and the window's title says whose
    fe.text('Description', 15, 40, 310, 44, txt,
            '[ProductName] setup ended prematurely because of an error. Your system has not been modified. '
            'To install this program at a later time, run the installer again.')
    fe.line('BottomLine', 0, 98, 340, 0)
    fefin = fe.pushbutton('Finish', 265, 108, 60, 18, btn, '&Finish', 'Finish')
    fefin.event('EndDialog', 'Exit', '1', 1)

    ue = msilib.Dialog(db, 'UserExit', 50, 50, 340, 135, 1 | 2 | 4, '[ProductName] Setup', 'Finish', 'Finish', 'Finish')
    ue.text('Title', 15, 12, 310, 20, txt, r'{\DlgTitleFont}[ProductName] Setup Canceled')
    ue.text('Description', 15, 40, 310, 44, txt,
            '[ProductName] setup was interrupted. Your system has not been modified. '
            'You can run the installer again at another time.')
    ue.line('BottomLine', 0, 98, 340, 0)
    uefin = ue.pushbutton('Finish', 265, 108, 60, 18, btn, '&Finish', 'Finish')
    uefin.event('EndDialog', 'Exit', '1', 1)


def add_sequences(msilib, sequence, db, helper, release_kit=False):
    """The standard actions, plus the folder-picker UI sequence and install/upgrade/uninstall actions."""
    for table in sequence.tables:
        rows = [row for row in getattr(sequence, table) if row[0] not in MISSING_DIALOGS]
        if table == 'InstallUISequence':
            rows = [(action, ALREADY_INSTALLED_CONDITION if action == 'FatalError' else condition, number)
                    for action, condition, number in rows]
            rows += [
                ('RestoreInstallDir', RESTORE_INSTALLDIR_CONDITION, 420),
                ('InstallDirDlg', 'NOT Installed AND NOT REMOVE', 1250),
                ('ProgressDlg', None, 1280),
            ]
        if table == 'InstallExecuteSequence':
            # An older kit is removed inside the new install's transaction (after InstallInitialize): its removal stops
            # its helper and takes its menu extension out, and when the new install fails, Windows puts the old kit
            # back. (Before 0.23.1 it was removed first and on its own: a failed install then left nothing of the mod at all,
            # and X4's Steam Play pointing into a folder that was gone.)
            rows = [(action, condition, 1510 if action == 'RemoveExistingProducts' else number)
                    for action, condition, number in rows]
            # Restore remembered custom INSTALLDIR after AppSearch (400) and before CostInitialize (800), unless the
            # user passed INSTALLDIR=... on the command line or chose a folder in InstallDirDlg.
            rows += [('RestoreInstallDir', RESTORE_INSTALLDIR_CONDITION, 420)]
            if helper:   # nothing of the kit in use when Windows looks (InstallValidate, 1400); no kit Python: nothing runs
                rows += [('SetKitPythonSaved', f'NOT {KIT_PYTHON} AND {KIT_PYTHON_SAVED}', 410),
                         ('SetKitPythonDefault', f'NOT {KIT_PYTHON} AND {KIT_PYTHON_DEFAULT}', 415),
                         ('PerfStart', 'NOT REMOVE', 1380),
                         ('ConfirmUninstall', CONFIRM_UNINSTALL_CONDITION, 1385),
                         ('StopRunning', KIT_PYTHON, 1390),
                         ('PerfAfterStop', 'NOT REMOVE', 1395)]
            if helper and release_kit:
                # right after StopRunning (1390) and before InstallValidate (1400) / RemoveExistingProducts (1510):
                # its kept host sessions set aside by atomic same-volume rename (its removal would delete any
                # ready-made ones it installed; the new helper takes back those of its gate DLL). Running before
                # InstallValidate keeps PerfAfterKeep - PerfAfterStop measuring only KeepSessions, not file costing.
                rows += [('KeepSessions', f'OLDPRODUCTS AND NOT REMOVE AND {KIT_PYTHON}', KEEP_SESSIONS_SEQUENCE),
                         ('PerfAfterKeep', 'OLDPRODUCTS AND NOT REMOVE', KEEP_SESSIONS_SEQUENCE + 2)]
                # an upgrade's removal only stops the old helper; a real uninstall also takes the mod out of Steam and
                # removes the game views. The last step of an install shows the launcher's own window "<name> is
                # installed" (the version, where the icon is, a "Start <name> now" button): whenever the install
                # has a UI at all (UILevel 3 and up: basic UI /qb is 3, full UI is 5). A silent install
                # (msiexec /qn: UILevel 2) shows nothing, and nothing starts X4 by itself.
                rows += [('StopHelper', 'REMOVE="ALL" AND UPGRADINGPRODUCTCODE', 1600),
                         ('UninstallHelper', 'REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE', 1601),
                         ('PerfAfterFiles', 'NOT REMOVE', 6610),
                         ('RecordInstallPerf', 'NOT REMOVE', 6640),
                         ('StartHelper', 'NOT REMOVE', 6650), ('ShowInstalled', SHOW_INSTALLED_CONDITION, 6660)]
            elif helper:
                rows += [('StopHelper', 'REMOVE="ALL"', 1600),
                         ('PerfAfterFiles', 'NOT REMOVE', 6610),
                         ('RecordInstallPerf', 'NOT REMOVE', 6640),
                         ('StartHelper', 'NOT REMOVE', 6650)]
        msilib.add_data(db, table, rows)


# Two shortcuts in the install folder itself: the programs open them by these names (nobody else sees them), so they stay.
INSTALLED_WINDOW = 'X4 Online (installed)'   # the one the last step of an install opens (helper.pyw --installed)
SHOW_INSTALLED_CONDITION = 'NOT REMOVE AND UILevel > 2'   # any install with a window (basic UI is 3), never a silent one
# helper.pyw --installed's arguments: this version and the older product an upgrade replaced (empty for a first install)
INSTALLED_ARGUMENTS = '"[INSTALLDIR]helper.pyw" --installed [ProductVersion] --upgrade [OLDPRODUCTS]'
HELPER_ONLY = 'X4 Online (helper)'   # the one that starts a release's helper alone (steamplay.helper_shortcut)
KEEP_SESSIONS_SEQUENCE = 1396   # right after StopRunning (1390) / PerfAfterStop (1395), before InstallValidate (1400) and RemoveExistingProducts (1510)
# KeepSessions' Python, run by the installed (older) release's own pythonw.exe (KITPYTHON): every sessions\host-*
# folder in SAVED_INSTALLDIR, INSTALLDIR, or KITPYTHON's own kit root is atomically renamed host-*.kept in-place
# (same-volume rename, <0.2s, zero copying; netkit.KEPT_SUFFIX). Uses os.scandir + os.rename (no pathlib import),
# deduplicates case-folded roots, and skips any folder whose .kept target already exists so a leftover .kept from
# an interrupted upgrade never aborts keeping remaining sessions. An MSI formatted string: no [ ] { } other than
# property names, and no double quotes. A missing folder changes nothing.
KEEP_SESSIONS_CODE = (
    "import os,sys;"
    "k=os.path.dirname(os.path.dirname(os.path.realpath(sys.executable)));"
    "rs=set(os.path.normcase(os.path.abspath(r)) for r in (r'[SAVED_INSTALLDIR]sessions',r'[INSTALLDIR]sessions',os.path.join(k,'sessions')) if r!='sessions' and os.path.isdir(r));"
    "list(os.rename(e.path,e.path+'.kept') for r in sorted(rs) "
    "for e in sorted(os.scandir(r),key=lambda x:x.name) "
    "if e.name.startswith('host-') and not e.name.endswith('.kept') "
    "and e.is_dir(follow_symlinks=False) and not os.path.exists(e.path+'.kept'))"
)


def record_install_perf_command(run_helper, file_count=0):
    """Post-install timing recorder (Type 34 | 0x40: synchronous, result ignored): writes repo/.local/install-perf.json
    with MSI stage durations (zero PII, zero script host, works on first install, upgrade, and silent install)."""
    return (f'{run_helper} --install-perf --version [ProductVersion] --upgrade "[OLDPRODUCTS]" '
            f'--files {int(file_count)} --t-start "[PERF_START]" --t-stop "[PERF_STOP]" '
            '--t-keep "[PERF_KEEP]" --t-files "[PERF_FILES]"')


def add_install_dir_actions(msilib, db, helper=False):
    rows = [('RestoreInstallDir', 51, 'INSTALLDIR', '[' + SAVED_INSTALLDIR + ']')]
    if helper:
        rows += [
            ('SetKitPythonSaved', 51, KIT_PYTHON, '[' + KIT_PYTHON_SAVED + ']'),
            ('SetKitPythonDefault', 51, KIT_PYTHON, '[' + KIT_PYTHON_DEFAULT + ']'),
        ]
    msilib.add_data(db, 'CustomAction', rows)


def add_helper_actions(msilib, db, product, run_helper, release_kit=False, file_count=0):
    msilib.add_data(db, 'CustomAction', [
        # Type 51 (SetProperty): in-process MSI timestamp stamps, zero external processes, zero AV heuristics.
        ('PerfStart', 51, 'PERF_START', '[Time]'),
        ('PerfAfterStop', 51, 'PERF_STOP', '[Time]'),
        ('PerfAfterFiles', 51, 'PERF_FILES', '[Time]'),
        # Type 34 (no 0x40): synchronous + check exit code, so clicking No (exit 1) cancels the uninstall cleanly.
        ('ConfirmUninstall', 34, 'LocalAppDataFolder', confirm_uninstall_command(product.name)),
        ('StopRunning', 34 | 0x40, 'LocalAppDataFolder', stop_command()),   # waits; result does not matter
        ('StopHelper', 34 | 0x40, 'INSTALLDIR', run_helper + ' --remove'),    # waits for it; its result does not matter
        ('RecordInstallPerf', 34 | 0x40, 'INSTALLDIR', record_install_perf_command(run_helper, file_count)),
        # Started and left running, through Explorer and an installed shortcut: what the installer starts itself
        # inherits its redirection guard and cannot follow the folder links of a game view (Win32 error 448 in X4).
        # A release's Start menu entry opens X4: its helper has a shortcut of its own, in the install folder.
        ('StartHelper', 34 | 0xC0, 'INSTALLDIR', '"[WindowsFolder]explorer.exe" "' +
         ('[INSTALLDIR]' + HELPER_ONLY if release_kit else '[ProgramMenuFolder]' + product.name) + '.lnk"'),
    ])
    if release_kit:
        msilib.add_data(db, 'CustomAction', [
            ('KeepSessions', 34 | 0x40, 'LocalAppDataFolder',
             '"[' + KIT_PYTHON + ']" -c "' + KEEP_SESSIONS_CODE + '"'),
            ('PerfAfterKeep', 51, 'PERF_KEEP', '[Time]'),
            # --ui: a silent removal (msiexec /qn) shows no message box when Steam cannot be closed
            ('UninstallHelper', 34 | 0x40, 'INSTALLDIR', run_helper + ' --remove --uninstall --ui [UILevel]'),
            # the window "<name> is installed", as the installer's last step: through Explorer and an installed
            # shortcut, so that neither the window nor the X4 its button starts is a child of the installer (the
            # redirection guard, as StartHelper)
            ('ShowInstalled', 34 | 0xC0, 'INSTALLDIR', '"[WindowsFolder]explorer.exe" "[INSTALLDIR]' + INSTALLED_WINDOW + '.lnk"'),
        ])


def add_properties(msilib, db, product):
    secure_props = ';'.join(('OLDPRODUCTS', KIT_PYTHON, KIT_PYTHON_SAVED, KIT_PYTHON_DEFAULT,
                             'INSTALLDIR', SAVED_INSTALLDIR, DESKTOP_SHORTCUT_EXISTS))
    msilib.add_data(db, 'Property', [
        ('UpgradeCode', product.upgrade_code), ('ALLUSERS', '2'), ('MSIINSTALLPERUSER', '1'),   # for this user, no elevation
        ('ARPNOMODIFY', '1'), ('ARPNOREPAIR', '1'), ('SecureCustomProperties', secure_props),
        ('DefaultUIFont', 'DlgFont8'), ('ErrorDialog', 'ErrorDlg'), ('_BrowseProperty', 'INSTALLDIR'),
        # no Restart Manager: it asked to close "Python" (the helper) twice, once for this installer and once for the
        # old one's removal; StopRunning ends the kit's programs before Windows looks for files in use
        ('MSIRESTARTMANAGERCONTROL', 'Disable'),
        ('ARPCOMMENTS', product.comments),
    ])
    # Block re-running the exact same already-installed MSI (e.g. double-clicking it in Downloads thinking it launches
    # the game): Windows Installer otherwise enters maintenance/uninstall mode. Upgrades (new ProductCode or
    # UPGRADINGPRODUCTCODE), explicit repairs (REINSTALL) and intentional uninstalls (REMOVE) proceed normally.
    msilib.add_data(db, 'LaunchCondition', [(
        ALREADY_INSTALLED_CONDITION,
        f'{product.name} [ProductVersion] is already installed on this PC. '
        f'To launch it, use the {product.name} icon on your Desktop or Start menu (or Play in Steam). '
        'To uninstall, use Windows Settings > Apps > Installed apps.'
    )])
    # any other installer of this product goes: VersionMin 0.0.0 inclusive (256) and NO VersionMax, so FindRelatedProducts
    # finds every installed one, older, newer and of the same three fields (a hotfix 0.26.5.1 over 0.26.5, which Windows
    # Installer compares as equal); each build has a new ProductCode, so it is always a replacement, never a repair
    msilib.add_data(db, 'Upgrade', [(product.upgrade_code, '0.0.0', None, None, 256, None, 'OLDPRODUCTS')])
    summary = db.GetSummaryInformation(20)
    summary.SetProperty(msilib.PID_WORDCOUNT, 2 | 8)   # compressed; 8: no administrator rights needed
    summary.SetProperty(msilib.PID_SUBJECT, product.name)
    summary.Persist()


REMOVE_ON_INSTALL = 1   # RemoveFile.InstallMode: when the component is installed (2, with its removal: drop_legacy_pyc_removals)


def old_shortcuts(product, component):
    """RemoveFile rows that take away the shortcuts an older version made under its name (product.old_names): the desktop's
    with the component that makes the new one, the Start menu's with the kit's."""
    rows = []
    for index, old in enumerate(product.old_names, 1):
        rows.append((f'OldDesktop{index}', DESKTOP_SHORTCUT_COMPONENT, f'{product.short_name}.lnk|{old}.lnk', 'DesktopFolder',
                     REMOVE_ON_INSTALL))
        for key, short, name in (('Helper', product.short_name, old), ('Play', product.play_short_name, f'{old} (play)'),
                                 ('Second', product.second_short_name, f'{old} (second window)'),
                                 ('Fix', 'X4ONFIX', f'{old} (repair Steam Play)'),
                                 ('Remove', product.remove_short_name, f'Remove {old}')):
            rows.append((f'Old{key}Menu{index}', component, f'{short}.lnk|{name}.lnk', 'ProgramMenuFolder', REMOVE_ON_INSTALL))
    return rows


def add_shortcuts(msilib, db, kit, product, install, helper, run_helper, release_kit=False):
    msilib.add_data(db, 'Directory', [('DesktopFolder', 'TARGETDIR', 'Desktop'), ('ProgramMenuFolder', 'TARGETDIR', 'Programs')])
    short = product.short_name + '|' + product.name
    pythonw = '[INSTALLDIR]python' + BS + 'pythonw.exe'
    # "Remove <name>": the same removal as Settings, Apps (msiexec /x of this product)
    msilib.add_data(db, 'Shortcut', [
        ('RemoveMenu', 'ProgramMenuFolder', product.remove_short_name + '|Remove ' + product.name, install.component,
         '[SystemFolder]msiexec.exe', '/x [ProductCode]', 'Uninstall ' + product.name, None, None, None, 1, None)])
    if helper and release_kit:   # X4's own Play in Steam again, without uninstalling (a leftover of an older install)
        msilib.add_data(db, 'Shortcut', [
            ('FixSteamMenu', 'ProgramMenuFolder', 'X4ONFIX|' + product.name + ' (repair Steam Play)', install.component,
             pythonw, '"[INSTALLDIR]helper.pyw" --fix-steam',
             "X4's Play in Steam starts X4 again; the mod leaves the Steam library", None, None, None, 1, 'INSTALLDIR')])
    # Remember chosen INSTALLDIR per product (product.run_value) so upgrades and uninstalls find custom drives/folders
    msilib.add_data(db, 'Registry', [('InstallDir', 1, INSTALL_DIR_KEY, product.run_value, '[INSTALLDIR]', install.component)])
    if helper:   # the player presses Play in Steam; the helper starts with Windows, and from the Start menu when it was ended
        msilib.add_data(db, 'Registry', [('HelperRun', 1, RUN_KEY, product.run_value, run_helper + ' --quiet',
                                          install.component),
                                         # the installed version, for the launcher's window (progresswin.kit_version):
                                         # the install folder is the value's name, so a dev tree finds none
                                         ('KitVersion', 1, KIT_VERSION_KEY, '[INSTALLDIR]', '[ProductVersion]',
                                          install.component)])
        # A release's "<name>" in the Start menu opens X4 as the desktop's does: as the helper alone it did nothing, for the
        # helper runs since the log-in (31 Dec: a player's X4 had crashed, and the mod "did not start again").
        msilib.add_data(db, 'Shortcut', [
            ('HelperMenu', 'ProgramMenuFolder', short, install.component, pythonw,
             '"[INSTALLDIR]helper.pyw"' + (' --play' if release_kit else ''),
             'X4 in its multiplayer profile, on the Multiplayer page' if release_kit else
             'Start the multiplayer helper (then press Play in Steam)', None, None, None, 1, 'INSTALLDIR')])
        if release_kit:   # X4 in its multiplayer profile on the Multiplayer page: host or join there without a restart
            play = '"[INSTALLDIR]helper.pyw" --play'
            # Dedicated Permanent component with a stable ComponentId and HKCU Registry KeyPath so an upgrade's
            # early RemoveExistingProducts (1510) leaves Desktop\<name>.lnk on disk and CreateShortcuts updates it
            # in place (preserving Explorer's icon position and refreshing the target if INSTALLDIR changed).
            # Conditioned on NOT OLDPRODUCTS OR DESKTOP_SHORTCUT_EXISTS so upgrades do not resurrect a shortcut the
            # player intentionally deleted. Real non-upgrade uninstalls remove the shortcut via UninstallHelper
            # (helper.pyw --remove --uninstall). Non-release PlayDesktop (no helper.pyw / no UninstallHelper) stays in
            # install.component so standard MSI uninstall can still remove it without a script-host custom action.
            # The icon of a version with an old name stays on disk the same way. RemoveFiles (3500) takes it away where
            # this component is installed, so only together with making the new one (4500): one icon, never two, and none
            # for a player who deleted it. The old Start menu entries go with the old product's own removal; the same
            # rows for them are for an old removal that broke off.
            desktop_attrs = COMPONENT_PERMANENT | COMPONENT_REGISTRY_KEYPATH | (COMPONENT_64BIT if msilib.AMD64 else 0)
            msilib.add_data(db, 'Component', [
                (DESKTOP_SHORTCUT_COMPONENT, DESKTOP_SHORTCUT_COMPONENT_ID, 'DesktopFolder',
                 desktop_attrs, DESKTOP_SHORTCUT_CONDITION, DESKTOP_SHORTCUT_KEY_ID),
            ])
            msilib.add_data(db, 'FeatureComponents', [('Kit', DESKTOP_SHORTCUT_COMPONENT)])
            msilib.add_data(db, 'Registry', [
                (DESKTOP_SHORTCUT_KEY_ID, 1, DESKTOP_SHORTCUT_KEY, product.run_value, '[INSTALLDIR]',
                 DESKTOP_SHORTCUT_COMPONENT),
            ])
            msilib.add_data(db, 'RemoveFile', old_shortcuts(product, install.component))
            msilib.add_data(db, 'Shortcut', [
                ('PlayProfileMenu', 'ProgramMenuFolder', product.play_short_name + '|' + product.name + ' (play)',
                 install.component, pythonw, play, 'X4 in its multiplayer profile, on the Multiplayer page', None, None,
                 None, 1, 'INSTALLDIR'),
                ('PlayOnlineDesktop', 'DesktopFolder', short, DESKTOP_SHORTCUT_COMPONENT, pythonw, play,
                 'X4 in its multiplayer profile, on the Multiplayer page', None, None, None, 1, 'INSTALLDIR'),
                ('HelperOnly', 'INSTALLDIR', 'X4HELP|' + HELPER_ONLY, install.component, pythonw,
                 '"[INSTALLDIR]helper.pyw" --quiet', 'The helper behind Play in Steam, when the installer finishes',
                 None, None, None, 1, 'INSTALLDIR'),
                ('InstalledWindow', 'INSTALLDIR', 'X4INST|' + INSTALLED_WINDOW, install.component, pythonw,
                 INSTALLED_ARGUMENTS, 'The window that says the mod is installed, when the installer finishes',
                 None, None, None, 1, 'INSTALLDIR')])
        if (kit / 'second.pyw').is_file():   # a second player on the same PC (Steam starts only one X4)
            msilib.add_data(db, 'Shortcut', [
                ('SecondMenu', 'ProgramMenuFolder', product.second_short_name + '|' + product.name + ' (second window)',
                 install.component, pythonw, '"[INSTALLDIR]second.pyw"',
                 'One more X4 on this PC for the multiplayer session', None, None, None, 1, 'INSTALLDIR')])
    else:
        msilib.add_data(db, 'Shortcut', [
            (key, folder, short, install.component, '[INSTALLDIR]PLAY.cmd', None, "Start X4 with the Multiplayer entry in its main menu",
             None, None, None, 1, 'INSTALLDIR')
            for key, folder in (('PlayDesktop', 'DesktopFolder'), ('PlayMenu', 'ProgramMenuFolder'))])


def add_icon(msilib, db):
    """Our own picture on every shortcut that opens the mod, and in Windows' list of installed apps (until 1 Jan 2027 they
    showed Python's, for pythonw.exe is what they start). Windows Installer keeps the picture beside the product's own
    files and writes the shortcuts anew on an upgrade, so one of an older version gets it too. "Remove ..." keeps the
    picture of Windows Installer, which it starts."""
    msilib.add_data(db, 'Icon', [(ICON, msilib.Binary(str(ICON_FILE)))])
    msilib.add_data(db, 'Property', [('ARPPRODUCTICON', ICON)])
    view = db.OpenView(f"UPDATE `Shortcut` SET `Icon_` = '{ICON}', `IconIndex` = 0 WHERE `Target` <> '[SystemFolder]msiexec.exe'")
    view.Execute(None)
    view.Close()


REMOVE_ON_INSTALL_AND_REMOVE = 3   # RemoveFile.InstallMode: when the component is installed, and when it is removed


def drop_legacy_pyc_removals(db):
    """Delete msilib.Directory.add_file()'s redundant Python-2 per-.py .pyc/.pyo RemoveFile rows (InstallMode=2).
    add_cleanup() already registers a '*' wildcard RemoveFile (InstallMode=3) on every installed directory plus
    __pycache__ cleanup; eliminating hundreds of per-file RemoveFile rows speeds up InstallValidate and RemoveFiles."""
    view = db.OpenView('DELETE FROM `RemoveFile` WHERE `InstallMode` = 2')
    view.Execute(None)
    view.Close()


def add_cleanup(msilib, db, install, folders):
    """RemoveFile rows: in every folder of the kit (the ready-made sessions and repo\\.local left out, which hold what
    the games made) all files go before the installer writes its own and when the kit is removed, and so does the
    __pycache__ Python writes beside a folder's .py files. So an install never overwrites a file it did not put there
    (Windows then copies that file's owner and permissions onto the new one, and fails with "Error writing to file"
    when the file was made by an elevated program: 1 Dec, master.json), and an uninstall leaves no folder behind
    for compiled Python files."""
    rows, dirs = [], []
    for index, (directory, relative, python) in enumerate(folders):
        if relative.startswith('sessions/') or relative.startswith('repo/.local/'):
            continue
        rows.append((f'RF{index}', install.component, '*', directory.logical, REMOVE_ON_INSTALL_AND_REMOVE))
        if python:
            cache = f'PC{index}'
            dirs.append((cache, directory.logical, 'PYCACHE|__pycache__'))
            rows += [(f'RF{index}c', install.component, '*', cache, REMOVE_ON_INSTALL_AND_REMOVE),
                     (f'RF{index}d', install.component, None, cache, REMOVE_ON_INSTALL_AND_REMOVE)]
    msilib.add_data(db, 'Directory', dirs)
    msilib.add_data(db, 'RemoveFile', rows)


def build(kit, out, name=None, version=None):
    msilib, schema, sequence, text_tables = load_msilib()
    kit = Path(kit).resolve()
    out = Path(out).resolve()
    if version is not None:
        version = release_version(version)
    if (kit / 'release.json').is_file():
        product, release = release_product(kit, name)
        if version is not None:
            product = product._replace(comments=f'{product.name} {version}, {product.comments}')
            version = version.partition('-')[0]   # ProductVersion: numbers alone, the ending of a pre-release is no part of it
        version = version or version_of_release(release['built'])
    else:
        product, release = playtest_product(kit, name)
        version = version or version_now()
    product_code = '{' + str(uuid.uuid4()).upper() + '}'
    out.parent.mkdir(parents=True, exist_ok=True)
    if out.exists():
        out.unlink()
    msilib._directories.clear()   # msilib remembers directory names per process
    db = msilib.init_database(str(out), schema, product.name, product_code, version, product.manufacturer)
    helper = (kit / 'helper.pyw').is_file() and (kit / 'python' / 'pythonw.exe').is_file()   # Play in Steam (steamplay.py)
    run_helper = '"[INSTALLDIR]python' + BS + 'pythonw.exe" "[INSTALLDIR]helper.pyw"'
    add_sequences(msilib, sequence, db, helper, release_kit=release is not None)
    add_ui(msilib, text_tables, db)
    add_kit_python_search(msilib, db, product, helper=helper, release_kit=release is not None)
    add_install_dir_actions(msilib, db, helper=helper)
    add_properties(msilib, db, product)

    cab = msilib.CAB('kit')
    feature = msilib.Feature(db, 'Kit', product.name, product.feature_title, 1, directory='INSTALLDIR')
    feature.set_current()
    root = msilib.Directory(db, cab, None, str(kit), 'TARGETDIR', 'SourceDir')
    local = msilib.Directory(db, cab, root, '', 'LocalAppDataFolder', 'LocalAppDataFolder')
    install = msilib.Directory(db, cab, local, '', 'INSTALLDIR', f'{product.short_name}|{product.folder}')
    files = 0
    folders = []   # (directory, relative path, holds .py files)

    shipped_dirs = {'/'.join(path.split('/')[:depth]) for path in product.listed for depth in range(1, path.count('/') + 1)}

    def add(directory, folder, relative=''):
        nonlocal files
        entries = sorted(os.scandir(folder), key=lambda e: e.name.lower())
        python = False
        for entry in entries:
            path = relative + entry.name
            if entry.is_file() and (not path.startswith('sessions/') or path in product.listed):
                directory.add_file(entry.name)
                files += 1
                python = python or entry.name.endswith('.py')
        folders.append((directory, relative, python))
        for entry in entries:
            path = relative + entry.name
            shipped = path in shipped_dirs   # a release's ready-made sessions (only the manifest's files)
            if entry.is_dir() and (shipped or (entry.name not in product.not_installed and not path.startswith('sessions/'))):
                child = msilib.Directory(db, cab, directory, entry.name, entry.name, f'{directory.make_short(entry.name)}|{entry.name}')
                add(child, entry.path, path + '/')

    add(install, kit)
    drop_legacy_pyc_removals(db)
    if helper:
        add_helper_actions(msilib, db, product, run_helper, release_kit=release is not None, file_count=files)
    add_cleanup(msilib, db, install, folders)
    folders.clear()   # its folders hold the database open
    add_shortcuts(msilib, db, kit, product, install, helper, run_helper, release_kit=release is not None)
    add_icon(msilib, db)
    cab.commit(db)
    db.Commit()
    del db
    return {'msi': str(out), 'product': product_code, 'version': version, 'files': files, 'name': product.name,
            'size': out.stat().st_size, 'helper': bool(helper), 'release': release['release'] if release else None}


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--kit', required=True,
                   help='a kit folder: make_playtest_kit.py (best with --server and --python-embed) or make_release_kit.py')
    p.add_argument('--out', required=True, metavar='FILE.msi')
    p.add_argument('--name', help=f'the folder and shortcut name of a test\'s own copy (default "{NAME}"; a release kit '
                                  f'"{RELEASE_NAME}", in the folder "{RELEASE_FOLDER}")')
    p.add_argument('--version', metavar='X.Y.Z[.W]',
                   help='the version number of a release, shown in Apps (the mod counts 0.<release line>.<patch>, '
                        'a hotfix 0.<release line>.<patch>.<hotfix>; the GitHub tag is v<version>); default: the build '
                        'time of the kit')
    args = p.parse_args(argv)
    made = build(args.kit, args.out, args.name, args.version)
    print(f'{made["msi"]}: {made["files"]} files, {made["size"] // (1024 * 1024)} MiB, version {made["version"]}, product {made["product"]}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
