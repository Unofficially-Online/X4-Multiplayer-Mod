"""What the mod is called, in one place (the owner, 1 Jan 2027: "make sure the mod is in our code called Silver's Multiplayer
Mod"). Every text a player reads takes the name from here; the second time in one text 'the mod' reads better.

Who cannot import this module has the name once more, and tools/dev/brand.py --check compares them: progresswin.py (a program
of its own), X4's Lua (UI.NAME in tools/dev/native_gate_lobby.lua, M.MOD_NAME in native_gate_syncview.lua), the installer and
the scripts for Linux, the Mac and the repair.

The folder %LOCALAPPDATA%\\X4 Online, the registry keys, ids, file names and the rows of our logs keep the old words, so that
nobody loses what they have: brand.py --allowed lists them, each with its reason."""
MOD_NAME = "Silver's Multiplayer Mod"
OLD_NAMES = ('X4 Online',)             # icons, Steam entries and saves of older versions carry it: they are still found by it
NAMES = (MOD_NAME, *OLD_NAMES)
