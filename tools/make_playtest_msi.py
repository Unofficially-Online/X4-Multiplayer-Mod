"""A kit as a Windows installer: python tools/make_playtest_msi.py --kit KIT --out FILE.msi

The .msi installs a kit folder for the current user, without administrator rights:

  %LOCALAPPDATA%\\<name>\\        the kit: repo, overlay, snapshot, PLAY.cmd, and python\\ when the kit bundles one
  Desktop and Start menu          a shortcut "<name>" that runs PLAY.cmd

A kit with a server and a bundled Python is installed for "Play in Steam" instead (lockstep/launcher/steamplay.py): the
installer starts the kit's helper, registers it to start with Windows (HKCU ...\\Run) and puts one Start menu entry
there that starts it again. The helper puts the Multiplayer entry into X4. A removal stops the helper and takes the
entry out of X4.

Two kinds of kit, two products (a newer installer replaces an older one of the same product only):

- A playtest kit (tools/make_playtest_kit.py), "X4 Multiplayer Playtest". Built for a kit with a server and a bundled
  Python (make_playtest_kit.py --server ADDRESS --python-embed ZIP): the player installs, starts the shortcut and
  chooses Multiplayer, Join in X4's main menu. Nothing else is needed but X4.
- A release kit (tools/make_release_kit.py, it has release.json), "X4 Online": always for "Play in Steam", so it needs
  its bundled Python (--python-embed). Its version is the release's number (--version 0.23.0, shown in Apps; the
  GitHub tag is v0.23.0), else it comes from release.json's build time. The kit must match its
  manifest and hold nothing private (make_release_kit.verify and private_files), or no installer is made. Its
  ready-made host sessions (make_release_kit.py --sessions, --prebuild-sessions: the manifest's files under sessions/)
  are installed; sessions the kit folder made or downloaded while playing are not. Start menu: "X4 Online" (the
  helper), "X4 Online (play)" (X4 in its multiplayer profile on the Multiplayer page: no restart to host or join) and
  "X4 Online (second window)"; on the desktop "X4 Online" (as "(play)"). When an install with a window ends, a window
  of the launcher's own says the version (updated from which), where the X4 Online icon is, and offers "Start X4 Online
  now" (through Explorer and the installed shortcut "X4 Online (installed)", helper.pyw --installed; a silent install
  shows nothing, and nothing starts X4 by itself). An uninstall (not an upgrade) also takes out what
  X4 Online put into Steam (its library entry, X4's launch options put back; Steam is closed and started again for it)
  and the game views (helper.pyw --remove --uninstall). Start menu: "Remove X4 Online" and "X4 Online (repair Steam
  Play)" (helper.pyw --fix-steam). An upgrade first sets the kept host sessions of the installed release aside
  (KeepSessions: sessions\\host-* renamed host-*.kept, so that the old release's removal does not delete the ready-made
  ones it installed); the new helper takes back those of its own gate DLL (netkit.restore_kept_sessions) and removes
  the rest.

- Every install, upgrade and uninstall first ends the kit's running programs (StopRunning, before Windows looks for
  files in use; no Restart Manager; run by the installed kit's own Python, no PowerShell and no script host), removes an older kit inside its own transaction (a failed install puts it back)
  and empties the kit's folders before writing (docs/NETPLAY.md "Install, upgrade and uninstall without questions").

- Windows shows the installer's progress bar only (no pages to click through).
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
RELEASE_NAME = 'X4 Online'
BS = chr(92)
RUN_KEY = 'Software' + BS + 'Microsoft' + BS + 'Windows' + BS + 'CurrentVersion' + BS + 'Run'
# HKCU: one value per installed kit, its install folder = its version (progresswin.VERSION_KEY reads it back)
KIT_VERSION_KEY = 'Software' + BS + 'X4 Online' + BS + 'Kits'
NOT_INSTALLED = ('__pycache__', '.local')            # folders a PC makes while playing: caches, run folders
NOT_INSTALLED_RELEASE = NOT_INSTALLED + ('sessions',)   # ... and a release kit's session cache
MISSING_DIALOGS = ('ExitDialog', 'FatalError', 'UserExit')   # named by msilib's sequences but not defined


class Product(NamedTuple):
    """What an installer is called and where it puts things."""
    name: str               # the install folder, the Start menu entry, Apps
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


def version_now(now=None):
    """Installer versions are major.minor.build (255.255.65535): year, month, minute of the month. Later is higher."""
    now = now or time.gmtime()
    return f'{now.tm_year % 100}.{now.tm_mon}.{(now.tm_mday - 1) * 1440 + now.tm_hour * 60 + now.tm_min}'


def release_version(text):
    """A release's version number MAJOR.MINOR.PATCH ('0.23.0'), or a hotfix's MAJOR.MINOR.PATCH.HOTFIX ('0.26.5.1'); a
    leading 'v' is dropped; checked against the installer's limits (255.255.65535.65535). X4 Online counts
    0.<release line>.<patch>: the release line rk23 is 0.23.0. A hotfix's fourth field is shown (Apps, the installed
    window) but Windows Installer compares only three: 0.26.5.1 is 0.26.5 to it. That is safe because the Upgrade row
    has no upper bound (add_properties): every install replaces any other X4 Online, the same three fields included."""
    m = re.fullmatch(r'v?(\d{1,3})\.(\d{1,3})\.(\d{1,5})(?:\.(\d{1,5}))?', str(text).strip())
    if not m or int(m[1]) > 255 or int(m[2]) > 255 or int(m[3]) > 65535 or int(m[4] or 0) > 65535:
        raise SystemExit(f'{text!r} is no version number MAJOR.MINOR.PATCH or MAJOR.MINOR.PATCH.HOTFIX '
                         '(at most 255.255.65535.65535), e.g. 0.23.0 or 0.26.5.1')
    return '.'.join(str(int(part)) for part in m.groups() if part is not None)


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
            from msilib import schema, sequence
    except ImportError:
        raise SystemExit('this tool needs Windows and Python 3.12 or older (msilib left the standard library in 3.13)')
    return msilib, schema, sequence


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
    product = Product(name=name or NAME, upgrade_code=UPGRADE_CODE, manufacturer='X4 lockstep playtest',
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
    product = Product(name=name or RELEASE_NAME, upgrade_code=RELEASE_UPGRADE_CODE, manufacturer='X4 Online',
                      feature_title='The X4 Online release', short_name='X4ONLINE', second_short_name='X4ONSEC',
                      run_value='X4Online', comments=f'release {release["release"]}',
                      not_installed=NOT_INSTALLED_RELEASE, listed=listed)
    return product, release


KIT_PYTHON = 'KITPYTHON'   # AppSearch: the installed kit's python\pythonw.exe, when there is one


def stop_code(name):
    """StopRunning's Python, run by the installed kit's own pythonw.exe (python -c): it ends every process of the kit
    %LOCALAPPDATA%\\<name>: first politely (the installed helper's own --stop, waited for up to 45 s), then every
    process whose EXECUTABLE lies in the kit folder (never by name or command line: 9 Dec, a match by command line
    ended programs that only named the folder), its own process skipped; then half a second for Windows to let go of
    the files, exit 0.

    Plain, readable text in the MSI (an antivirus heuristic flagged the PowerShell with a hidden window, a policy bypass
    and a base64 command that StopRunning was before 0.27.0): an MSI formatted string, so no [ ] { } and no double
    quotes. Only the standard library and ctypes, from Python 3.8 on: the Python of the OLD kit runs it (0.26.5.9 and
    older ship embedded 3.12 with _ctypes). The kit folder is the one two levels above that pythonw, and only when its
    name is the product's: anything else ends nothing."""
    if any(ch in name for ch in '\'"[]{}\\'):
        raise ValueError(f'a product name StopRunning cannot carry: {name!r}')
    return ';'.join((
        'import os,sys,time,ctypes as c,subprocess as s,itertools as t',
        'd=os.path.dirname(os.path.dirname(os.path.realpath(sys.executable)))',
        f"h=os.path.basename(d).lower()=='{name.lower()}' and os.path.join(d,'helper.pyw')",
        # the helper's own --stop first (it ends its X4 Online parts in order); polled, so no exception path
        "w=h and os.path.isfile(h) and s.Popen((sys.executable,h,'--stop'),cwd=d)",
        'any(w.poll() is not None or time.sleep(0.5) for i in range(90)) if w else 0',
        "r=os.path.normcase(d)+os.sep if h else '|'",          # '|' starts no path: nothing matches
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


def stop_command(name):
    """StopRunning's command line: the installed kit's own pythonw.exe (found by AppSearch, KITPYTHON) runs stop_code.
    It runs before InstallValidate in an install, an upgrade and an uninstall, so Windows finds no file of the kit in
    use: no "files in use" question, no Restart Manager closing Python. No kit Python on disk: nothing of a kit can run,
    and the action (condition KITPYTHON) does not start at all, as in a first install. No PowerShell, no script host,
    no hidden window, nothing encoded: the whole program is readable in the MSI's CustomAction table."""
    return '"[' + KIT_PYTHON + ']" -c "' + stop_code(name) + '"'


def confirm_uninstall_code(name):
    """ConfirmUninstall's Python (run by KITPYTHON on interactive, non-upgrade uninstalls): shows a native Windows
    MessageBox with 'No' as the default button (MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 = 0x134). If the user clicks
    anything other than Yes (IDYES = 6), exits 1 so Windows Installer aborts the uninstall before StopRunning or
    InstallValidate touches the installation. Plain readable text; MSI formatted string (no [ ] { } or double quotes)."""
    if any(ch in name for ch in '\'"[]{}\\'):
        raise ValueError(f'a product name ConfirmUninstall cannot carry: {name!r}')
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


def add_kit_python_search(msilib, db, product):
    """AppSearch (a standard action, 400: before StopRunning) sets KITPYTHON to the full path of
    %LOCALAPPDATA%\\<name>\\python\\pythonw.exe when that file exists, whether or not a product is registered for it."""
    msilib.add_data(db, 'Signature', [('KitPython', 'pythonw.exe', None, None, None, None, None, None, None)])
    msilib.add_data(db, 'DrLocator', [('KitPython', None, '[LocalAppDataFolder]' + product.name + BS + 'python', 0)])
    msilib.add_data(db, 'AppSearch', [(KIT_PYTHON, 'KitPython')])


def add_sequences(msilib, sequence, db, helper, release_kit=False):
    """The standard actions, without the dialogs msilib names but does not define."""
    for table in sequence.tables:
        rows = [row for row in getattr(sequence, table) if row[0] not in MISSING_DIALOGS]
        if table == 'InstallExecuteSequence':
            # An older kit is removed inside the new install's transaction (after InstallInitialize): its removal stops
            # its helper and takes its menu extension out, and when the new install fails, Windows puts the old kit
            # back. (Before 0.23.1 it was removed first and on its own: a failed install then left no X4 Online at all,
            # and X4's Steam Play pointing into a folder that was gone.)
            rows = [(action, condition, 1510 if action == 'RemoveExistingProducts' else number)
                    for action, condition, number in rows]
            if helper:   # nothing of the kit in use when Windows looks (InstallValidate, 1400); no kit Python: nothing runs
                rows += [('PerfStart', 'NOT REMOVE', 1380),
                         ('ConfirmUninstall', CONFIRM_UNINSTALL_CONDITION, 1385),
                         ('StopRunning', KIT_PYTHON, 1390),
                         ('PerfAfterStop', 'NOT REMOVE', 1395)]
            if helper and release_kit:
                # before the older release goes: its kept host sessions set aside (its removal would delete the
                # ready-made ones it installed; the new helper takes back those of its gate DLL)
                rows += [('KeepSessions', 'OLDPRODUCTS AND NOT REMOVE', KEEP_SESSIONS_SEQUENCE),
                         ('PerfAfterKeep', 'OLDPRODUCTS AND NOT REMOVE', KEEP_SESSIONS_SEQUENCE + 5)]
                # an upgrade's removal only stops the old helper; a real uninstall also takes X4 Online out of Steam and
                # removes the game views. The last step of an install shows the launcher's own window "X4 Online is
                # installed" (the version, where the icon is, a "Start X4 Online now" button): whenever the install
                # has a UI at all (UILevel 3 and up: LIMITUI makes a double-clicked install the basic UI, level 3, so
                # the older condition "UILevel > 3" never held and the install ended without a word). A silent install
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


INSTALLED_WINDOW = 'X4 Online (installed)'   # the installed shortcut the last step of an install opens (helper.pyw --installed)
SHOW_INSTALLED_CONDITION = 'NOT REMOVE AND UILevel > 2'   # any install with a window (basic UI is 3), never a silent one
# helper.pyw --installed's arguments: this version and the older product an upgrade replaced (empty for a first install)
INSTALLED_ARGUMENTS = '"[INSTALLDIR]helper.pyw" --installed [ProductVersion] --upgrade [OLDPRODUCTS]'
KEEP_SESSIONS_SEQUENCE = 1440   # before RemoveExistingProducts (1510, inside the transaction): the older release's files are still there
# KeepSessions' Python, run by the installed (older) release's own pythonw.exe: every sessions\host-* folder renamed
# host-*.kept (netkit.KEPT_SUFFIX). An MSI formatted string: no [ ] { } but the property. A missing Python, folder or
# session changes nothing (the action's result is ignored).
KEEP_SESSIONS_CODE = ("import pathlib as p;r=p.Path(r'[INSTALLDIR]sessions');"
                      "list(d.rename(str(d)+'.kept') for d in sorted(r.glob('host-*')) if d.is_dir() and not d.name.endswith('.kept'))")


def record_install_perf_command(run_helper, file_count=0):
    """Post-install timing recorder (Type 34 | 0x40: synchronous, result ignored): writes repo/.local/install-perf.json
    with MSI stage durations (zero PII, zero script host, works on first install, upgrade, and silent install)."""
    return (f'{run_helper} --install-perf --version [ProductVersion] --upgrade "[OLDPRODUCTS]" '
            f'--files {int(file_count)} --t-start "[PERF_START]" --t-stop "[PERF_STOP]" '
            '--t-keep "[PERF_KEEP]" --t-files "[PERF_FILES]"')


def add_helper_actions(msilib, db, product, run_helper, release_kit=False, file_count=0):
    msilib.add_data(db, 'CustomAction', [
        # Type 51 (SetProperty): in-process MSI timestamp stamps, zero external processes, zero AV heuristics.
        ('PerfStart', 51, 'PERF_START', '[Time]'),
        ('PerfAfterStop', 51, 'PERF_STOP', '[Time]'),
        ('PerfAfterFiles', 51, 'PERF_FILES', '[Time]'),
        # Type 34 (no 0x40): synchronous + check exit code, so clicking No (exit 1) cancels the uninstall cleanly.
        ('ConfirmUninstall', 34, 'LocalAppDataFolder', confirm_uninstall_command(product.name)),
        ('StopRunning', 34 | 0x40, 'LocalAppDataFolder', stop_command(product.name)),   # waits; result does not matter
        ('StopHelper', 34 | 0x40, 'INSTALLDIR', run_helper + ' --remove'),    # waits for it; its result does not matter
        ('RecordInstallPerf', 34 | 0x40, 'INSTALLDIR', record_install_perf_command(run_helper, file_count)),
        # Started and left running, through Explorer and the Start menu entry: what the installer starts itself
        # inherits its redirection guard and cannot follow the folder links of a game view (Win32 error 448 in X4).
        ('StartHelper', 34 | 0xC0, 'INSTALLDIR',
         '"[WindowsFolder]explorer.exe" "[ProgramMenuFolder]' + product.name + '.lnk"'),
    ])
    if release_kit:
        msilib.add_data(db, 'CustomAction', [
            ('KeepSessions', 34 | 0x40, 'INSTALLDIR',
             '"[INSTALLDIR]python' + BS + 'pythonw.exe" -c "' + KEEP_SESSIONS_CODE + '"'),
            ('PerfAfterKeep', 51, 'PERF_KEEP', '[Time]'),
            # --ui: a silent removal (msiexec /qn) shows no message box when Steam cannot be closed
            ('UninstallHelper', 34 | 0x40, 'INSTALLDIR', run_helper + ' --remove --uninstall --ui [UILevel]'),
            # the window "X4 Online is installed", as the installer's last step: through Explorer and an installed
            # shortcut, so that neither the window nor the X4 its button starts is a child of the installer (the
            # redirection guard, as StartHelper)
            ('ShowInstalled', 34 | 0xC0, 'INSTALLDIR', '"[WindowsFolder]explorer.exe" "[INSTALLDIR]' + INSTALLED_WINDOW + '.lnk"'),
        ])


def add_properties(msilib, db, product):
    msilib.add_data(db, 'Property', [
        ('UpgradeCode', product.upgrade_code), ('ALLUSERS', '2'), ('MSIINSTALLPERUSER', '1'),   # for this user, no elevation
        ('LIMITUI', '1'),                                                                       # the progress bar, no pages
        ('ARPNOMODIFY', '1'), ('ARPNOREPAIR', '1'), ('SecureCustomProperties', 'OLDPRODUCTS;' + KIT_PYTHON),
        # no Restart Manager: it asked to close "Python" (the helper) twice, once for this installer and once for the
        # old one's removal; StopRunning ends the kit's programs before Windows looks for files in use
        ('MSIRESTARTMANAGERCONTROL', 'Disable'),
        ('ARPCOMMENTS', product.comments),
    ])
    # Block re-running the exact same already-installed MSI (e.g. double-clicking it in Downloads thinking it launches
    # the game): with LIMITUI=1 Windows Installer otherwise enters maintenance/uninstall mode. Upgrades (new ProductCode
    # or UPGRADINGPRODUCTCODE), explicit repairs (REINSTALL) and intentional uninstalls (REMOVE) proceed normally.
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


def add_shortcuts(msilib, db, kit, product, install, helper, run_helper, release_kit=False):
    msilib.add_data(db, 'Directory', [('DesktopFolder', 'TARGETDIR', 'Desktop'), ('ProgramMenuFolder', 'TARGETDIR', 'Programs')])
    short = product.short_name + '|' + product.name
    pythonw = '[INSTALLDIR]python' + BS + 'pythonw.exe'
    # "Remove X4 Online": the same removal as Settings, Apps (msiexec /x of this product)
    msilib.add_data(db, 'Shortcut', [
        ('RemoveMenu', 'ProgramMenuFolder', product.remove_short_name + '|Remove ' + product.name, install.component,
         '[SystemFolder]msiexec.exe', '/x [ProductCode]', 'Uninstall ' + product.name, None, None, None, 1, None)])
    if helper and release_kit:   # X4's own Play in Steam again, without uninstalling (a leftover of an older install)
        msilib.add_data(db, 'Shortcut', [
            ('FixSteamMenu', 'ProgramMenuFolder', 'X4ONFIX|' + product.name + ' (repair Steam Play)', install.component,
             pythonw, '"[INSTALLDIR]helper.pyw" --fix-steam',
             "X4's Play in Steam starts X4 again; X4 Online leaves the Steam library", None, None, None, 1, 'INSTALLDIR')])
    if helper:   # the player presses Play in Steam; the helper starts with Windows, and from the Start menu when it was ended
        msilib.add_data(db, 'Registry', [('HelperRun', 1, RUN_KEY, product.run_value, run_helper + ' --quiet',
                                          install.component),
                                         # the installed version, for the launcher's window (progresswin.kit_version):
                                         # the install folder is the value's name, so a dev tree finds none
                                         ('KitVersion', 1, KIT_VERSION_KEY, '[INSTALLDIR]', '[ProductVersion]',
                                          install.component)])
        msilib.add_data(db, 'Shortcut', [
            ('HelperMenu', 'ProgramMenuFolder', short, install.component, pythonw,
             '"[INSTALLDIR]helper.pyw"', 'Start the multiplayer helper (then press Play in Steam)', None, None, None, 1, 'INSTALLDIR')])
        if release_kit:   # X4 in its multiplayer profile on the Multiplayer page: host or join there without a restart
            play = '"[INSTALLDIR]helper.pyw" --play'
            msilib.add_data(db, 'Shortcut', [
                ('PlayProfileMenu', 'ProgramMenuFolder', product.play_short_name + '|' + product.name + ' (play)',
                 install.component, pythonw, play, 'X4 in its multiplayer profile, on the Multiplayer page', None, None,
                 None, 1, 'INSTALLDIR'),
                ('PlayOnlineDesktop', 'DesktopFolder', short, install.component, pythonw, play,
                 'X4 in its multiplayer profile, on the Multiplayer page', None, None, None, 1, 'INSTALLDIR'),
                ('InstalledWindow', 'INSTALLDIR', 'X4INST|' + INSTALLED_WINDOW, install.component, pythonw,
                 INSTALLED_ARGUMENTS, 'The window that says X4 Online is installed, when the installer finishes',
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


REMOVE_ON_INSTALL_AND_REMOVE = 3   # RemoveFile.InstallMode: when the component is installed, and when it is removed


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
    msilib, schema, sequence = load_msilib()
    kit = Path(kit).resolve()
    out = Path(out).resolve()
    if version is not None:
        version = release_version(version)
    if (kit / 'release.json').is_file():
        product, release = release_product(kit, name)
        if version is not None:
            product = product._replace(comments=f'{product.name} {version}, {product.comments}')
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
    if helper:
        add_kit_python_search(msilib, db, product)
    add_properties(msilib, db, product)

    cab = msilib.CAB('kit')
    feature = msilib.Feature(db, 'Kit', product.name, product.feature_title, 1, directory='INSTALLDIR')
    feature.set_current()
    root = msilib.Directory(db, cab, None, str(kit), 'TARGETDIR', 'SourceDir')
    local = msilib.Directory(db, cab, root, '', 'LocalAppDataFolder', 'LocalAppDataFolder')
    install = msilib.Directory(db, cab, local, '', 'INSTALLDIR', f'{product.short_name}|{product.name}')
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
    if helper:
        add_helper_actions(msilib, db, product, run_helper, release_kit=release is not None, file_count=files)
    add_cleanup(msilib, db, install, folders)
    folders.clear()   # its folders hold the database open
    add_shortcuts(msilib, db, kit, product, install, helper, run_helper, release_kit=release is not None)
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
    p.add_argument('--name', help=f'the folder and shortcut name (default "{NAME}", a release kit "{RELEASE_NAME}")')
    p.add_argument('--version', metavar='X.Y.Z[.W]',
                   help='the version number of a release, shown in Apps (X4 Online counts 0.<release line>.<patch>, '
                        'a hotfix 0.<release line>.<patch>.<hotfix>; the GitHub tag is v<version>); default: the build '
                        'time of the kit')
    args = p.parse_args(argv)
    made = build(args.kit, args.out, args.name, args.version)
    print(f'{made["msi"]}: {made["files"]} files, {made["size"] // (1024 * 1024)} MiB, version {made["version"]}, product {made["product"]}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
