# UI keys: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/replay/ui_keys.h`. Newest last.

## Why the gate reads the chat key (27 Nov)

X4's UI Lua cannot call user32: its `ffi.C` namespace holds only X4.exe's exports, so the chat's own
GetAsyncKeyState never resolved in a live game. The gate reads the key for it. This is read only and operating-system
state only: no hook, no X4 access, nothing that reaches the simulation.

- `gate.ui_key(vk)`: GetAsyncKeyState(vk) as a number (bit 15 held, bit 0 pressed since the last read); 0 while
  another process has the foreground window, so with two X4 windows on one PC only the one the person types into
  reacts; nil for a key outside 1..254.
- `gate.ui_foreground()`: 1 while this process has the foreground window, else 0.
- `gate.ui_key_map(code, map)`: MapVirtualKeyW. Map 1 turns a scan code into this layout's virtual key (the '/' key is
  scan code 0x35 on any layout); map 2 turns a virtual key into its character.

## The foreground notice (7 Dec)

A load that ended while another window was in front left the person typing into nothing. gate.ui_foreground lets the
chat show a notice on this client after 5 s away, at most every 2 minutes.

## The cursor after Alt+Tab (7 Dec)

In a hand test, an Alt+Tab while the controls came back left the mouse dead in flight. X4 sets its cursor mode
(hidden and held at the window centre for mouse steering, or free) at every input context change, in the tail of the
context callbacks 0x1252320 and 0x1251fe0. While the window is not active that leaves the cursor free and unclipped.
At its own activation (OnAppActivate 0xeb0f0) X4 sets the mode again only under a flag (global 0x6cf3071). So a
context change made while the person was in another window (controls given back at a load, an undock or a sit-down
that ended meanwhile, a menu that closed) left the mouse dead until the next change.

The fix: on X4's UI thread, the first gate.ui_foreground poll that finds the window in front again after one that did
not runs X4's own refresh of that mode, 0xddb60 (the same evaluation as the callbacks' tail), on X4's input object.
It touches this client's input object and cursor only. `ui_focus_refreshes` counts these refreshes.

## gate.ui_char_key (18 Dec 2026)

The owner: "people can't open the chat with / or \". The chat's two keys were the US keys of '/' and '\' by scan code
(0x35, 0x2b): on German, French, Nordic and other layouts they type other characters, and '/' or '\' sits on another
key with Shift or AltGr, which the chat refused (AltGr holds Ctrl+Alt). X4's UI Lua cannot call user32, so the gate
now answers gate.ui_char_key(code point) with VkKeyScanW on X4's UI thread (the window's layout): the virtual key and
the modifiers it needs. The chat polls that key and opens only with exactly those modifiers.

## 25 Dec: which window is in front

gate.ui_foreground() has a second answer: the kind of window in front (core/front_window.h: 0 this X4's, 1 another
X4's, 2 our launcher's, 3 none, 4 another program's). The chat writes one row FRONT_WINDOW at each change, so a report
says when a player was in another window. Never its title or program.
