"""x4ls: start N windowed X4 clients and the lockstep relay on one Windows PC.

Each client runs from its own game view (hard links and junctions into the real
installation, plus a private extensions folder) with its own disposable profile,
so clients can carry different slots and configs. Nothing in the installation or
in a normal profile is changed. See docs/LAUNCHER.md.

Under Wine (a Mac's CrossOver bottle, docs/MAC-CROSSOVER.md) the same launcher runs unchanged but for the few Windows
programs Wine lacks (PowerShell, tasklist, netsh): wineplat.install() puts Windows API versions in their place before
anything runs. On Windows it only asks ntdll whether it is Wine's.

On Linux (docs/LINUX-PROTON.md) the same sources run on the system's python3 and start the Windows X4.exe through
Proton: the Linux package's run script sets X4ONLINE_PLATFORM=linux-proton, and every Python process of the launcher
(they inherit it) then takes linuxplat's Linux versions of the few Windows-only functions before anything runs.
"""
import os as _os
import sys as _sys

if _sys.platform == 'win32':
    from . import wineplat as _wineplat
    if _wineplat.wanted():
        _wineplat.install()
elif _os.environ.get('X4ONLINE_PLATFORM') in ('linux-proton', 'linux-native') and _sys.platform.startswith('linux'):
    from . import linuxplat as _linuxplat
    _linuxplat.install()
