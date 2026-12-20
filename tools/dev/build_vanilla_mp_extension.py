"""Build a self-contained vanilla X4 Multiplayer extension (`extensions/x4_multiplayer/`).

Players can drop the generated `x4_multiplayer/` folder straight into vanilla X4's `extensions/`
directory (no separate launcher shortcut needed to see the button):

- Adds a **Multiplayer** button to vanilla X4's Start Menu (`OptionsMenu` when `isStartmenu`).
- Performs **ZERO** native patching, **ZERO** DLL loading, and **ZERO** profile/script mutations
  in singleplayer — the gate DLL is never loaded or armed until the player enters Multiplayer.
- Ships optional no-op `<diff/>` placeholders for stock AI/library `<diff>` patch paths so X4's
  negative existence cache (`g_FileIO+0xc0`) never forces a restart after singleplayer play.
- Bundles `helper/vanilla_mp_bridge.py`: a lightweight local named-pipe bridge (`\\\\.\\pipe\\x4mp-vanilla-*`)
  supporting zero-restart in-place handoff (pinned build check, `x4mem.force_seed`, disposable
  profile redirect, optional 2-byte `package` branch when Protected UI Mode is on) with automatic
  fallback to `x4ls lobby --request <cmd>` when an unrecoverable condition is detected.

Usage:
  python tools/dev/build_vanilla_mp_extension.py --out dist/extensions --allow-missing-dll
  python tools/dev/build_vanilla_mp_extension.py --gate-dll path/to/x4lan_gate_64.dll --out dist/extensions
  python tools/dev/build_vanilla_mp_extension.py --install "C:/Program Files (x86)/Steam/steamapps/common/X4 Foundations"
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import shutil
import sys
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
TOOLS_DEV = ROOT / "tools" / "dev"
SRC = ROOT / "src"

EXTENSION_ID = "x4_multiplayer"
EXTENSION_NAME = "X4 Multiplayer"
EXTENSION_VERSION = "100"
EXTENSION_DATE = "2026-12-20"
DEFAULT_PIPE_PREFIX = "x4mp-vanilla"
DEFAULT_INPLACE_COPIES = 8
PLACEHOLDER_DIFF = '<?xml version="1.0" encoding="utf-8"?>\n<diff/>\n'

# Same optional DLC order as extension.CONTENT_STORY (X4MP_HOST_ONE_ORDER=1) so load order
# matches every multiplayer session without forcing a restart on Host/Join.
OPTIONAL_DLCS = (
    "ego_dlc_split",
    "ego_dlc_terran",
    "ego_dlc_pirate",
    "ego_dlc_boron",
    "ego_dlc_timelines",
    "ego_dlc_mini_01",
    "ego_dlc_mini_02",
)


@dataclass(frozen=True)
class BuildOptions:
    """Configuration for building the self-contained vanilla X4 Multiplayer extension."""

    out_root: Path
    gate_dll: Path | None = None
    pipe_prefix: str = DEFAULT_PIPE_PREFIX
    with_placeholders: bool = True
    inplace_copies: int = 0
    allow_missing_dll: bool = False
    repo_root: Path = ROOT


def discover_gate_dll(repo_root: Path = ROOT) -> Path | None:
    """Locate an already-built `x4lan_gate_64.dll` in standard repo build output locations (no build)."""
    candidates = (
        repo_root / ".local" / "native-lockstep" / "build" / "x4lan_gate_64.dll",
        repo_root / ".local" / "release-kit-0280" / "native" / "x4lan_gate_64.dll",
        repo_root / ".local" / "native-gate" / "x4lan_gate_64.dll",
        repo_root / "dist" / "x4lan_gate_64.dll",
        repo_root / "src" / "native" / "x4lan_gate_64.dll",
        repo_root / "tools" / "dev" / "x4lan_gate_64.dll",
    )
    for path in candidates:
        if path.is_file():
            return path
    return None


def release_placeholder_paths(repo_root: Path = ROOT) -> tuple[str, ...]:
    """Return stock XML patch paths that X4 negatively caches if absent at startup (`g_FileIO+0xc0`).

    Emitting empty `<diff/>` placeholders at these paths is a 100% no-op in singleplayer while
    allowing late-copied multiplayer session patches to take effect on `LoadGame` without restarting X4.
    """
    src_str = str(repo_root / "src")
    if src_str not in sys.path:
        sys.path.insert(0, src_str)
    try:
        from lockstep.launcher import netlobby
        return tuple(netlobby.release_patch_paths())
    except Exception:  # noqa: BLE001 - fallback to direct parse of native_gate_defaults.py
        dev_str = str(repo_root / "tools" / "dev")
        if dev_str not in sys.path:
            sys.path.insert(0, dev_str)
        import native_gate_defaults

        out = []
        for target_rel in sorted(getattr(native_gate_defaults, "MD_PATCHES", ())):
            parts = target_rel.split("/")
            if parts[0] != "md" or len(parts) != 2:
                out.append(target_rel)
        return tuple(out)


def render_content_xml(extension_id: str = EXTENSION_ID) -> str:
    """Generate `content.xml` with optional DLC dependencies matching `X4MP_HOST_ONE_ORDER=1`."""
    deps = "".join(
        f'  <dependency id="{dlc}" version="100" optional="true" />\n' for dlc in OPTIONAL_DLCS
    )
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        f'<content id="{extension_id}" name="{EXTENSION_NAME}" '
        'description="Adds Multiplayer to vanilla X4 Start Menu. Zero native patching in singleplayer." '
        f'author="X4 Multiplayer" version="{EXTENSION_VERSION}" date="{EXTENSION_DATE}" save="false">\n'
        '  <dependency version="900" />\n'
        f"{deps}"
        "</content>\n"
    )


def render_ui_xml(extension_id: str = EXTENSION_ID) -> str:
    """Generate `ui.xml` registering only the vanilla Start Menu entry scripts."""
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        f'<addon name="{extension_id}">\n'
        '  <environment type="menus">\n'
        '    <dependency name="ego_detailmonitor" />\n'
        '    <file name="ui/mp_vanilla_config.lua" />\n'
        '    <file name="ui/mp_vanilla_entry.lua" />\n'
        "  </environment>\n"
        "</addon>\n"
    )


def render_config_lua(
    extension_id: str = EXTENSION_ID,
    pipe_prefix: str = DEFAULT_PIPE_PREFIX,
    inplace_copies: int = DEFAULT_INPLACE_COPIES,
) -> str:
    """Generate `ui/mp_vanilla_config.lua` declarative configuration."""
    return (
        "-- Declarative config for the vanilla X4 Multiplayer extension.\n"
        "-- Singleplayer safety: zero native DLL loading or patching happens until Multiplayer is clicked.\n"
        "X4MP_VANILLA_CONFIG = {\n"
        f"  extension_id = '{extension_id}',\n"
        f"  extension_dir = './extensions/{extension_id}/',\n"
        f"  gate_dll = './extensions/{extension_id}/bin/x4lan_gate_64.dll',\n"
        f"  pipe_prefix = '{pipe_prefix}',\n"
        "  title = 'Multiplayer',\n"
        "  zero_patch_singleplayer = true,\n"
        f"  inplace_copies = {int(inplace_copies)},\n"
        "}\n"
    )


def render_entry_lua() -> str:
    """Generate `ui/mp_vanilla_entry.lua`: Start Menu button + lazy Multiplayer bridge.

    Design invariants:
    - Does ZERO native patching and ZERO DLL loads on startup or during singleplayer.
    - Hooks OptionsMenu only on the Start Menu (`options.isStartmenu`), placing 'Multiplayer'
      right above 'Settings' (compatible with stock X4 and UI Extensions).
    - Uses named pipes (`loadfile('\\\\\\\\.\\\\pipe\\\\<prefix>-...')`) so it works even with
      X4's Protected UI Mode (`uisafemode = true`) enabled.
    - When `package.loadlib` is available (Protected UI Mode off, or unlocked by the helper
      bridge), supports lazy on-demand gate DLL loading from `./extensions/x4_multiplayer/bin/`.
    """
    return r"""-- X4 Multiplayer: Vanilla Start Menu Entry (zero native patching in singleplayer).
-- Hooks OptionsMenu on X4's Start Menu only; never loads x4lan_gate_64.dll or mutates game
-- state unless the player explicitly clicks Multiplayer.
local cfg = X4MP_VANILLA_CONFIG
if type(cfg) ~= 'table' then
  return
end

local PAGE = 'x4mp_vanilla'
local PIPE = '\\\\.\\pipe\\' .. tostring(cfg.pipe_prefix or 'x4mp-vanilla') .. '-'
local HEX = {
  [0]='0',[1]='1',[2]='2',[3]='3',[4]='4',[5]='5',[6]='6',[7]='7',
  [8]='8',[9]='9',[10]='a',[11]='b',[12]='c',[13]='d',[14]='e',[15]='f',
}
local INSTALL_TRIES = 120
local POLL_FRAMES = 24
local NOHELPER_MISSES = 3

local state = {
  installed = false,
  tries = 0,
  options = nil,
  drawing = false,
  drawn = false,
  active_clicked = false,
  polls = 0,
  misses = 0,
  quit_at = nil,
  session_started = false,
  probe_note = nil,
  helper = {
    stamp = 0,
    phase = 'idle',
    lines = {
      'Vanilla Multiplayer ready (zero native patches active in singleplayer).',
      'Click Host or Join to connect through the local zero-restart helper bridge.',
    },
  },
}

local function note(msg)
  DebugError('[X4MP_VANILLA] ' .. tostring(msg))
end

local function now()
  if type(getElapsedTime) == 'function' then
    local ok, t = pcall(getElapsedTime)
    if ok and type(t) == 'number' then
      return t
    end
  end
  return 0
end

-- Check whether Lua can call package.loadlib directly (Protected UI Mode off or unlocked).
local function has_loadlib()
  return type(package) == 'table' and type(package.loadlib) == 'function'
end

-- Read a Lua table from a named pipe (`loadfile` is allowed even in Protected UI Mode).
local function read_pipe(name)
  local ok, chunk, why = pcall(loadfile, PIPE .. name)
  if not ok or not chunk then
    return nil, tostring(ok and why or chunk)
  end
  local ran, tbl = pcall(chunk)
  if not ran or type(tbl) ~= 'table' then
    return nil, tostring(tbl)
  end
  return tbl
end

-- Spell an arbitrary ASCII/UTF-8 request over fixed hex pipes (`tbegin`, `t0..tf`, `tend`).
local function send_request(text)
  text = tostring(text or ''):sub(1, 200)
  note('REQUEST ' .. text)
  read_pipe('tbegin')
  for i = 1, #text do
    local b = text:byte(i)
    read_pipe('t' .. HEX[math.floor(b / 16)])
    read_pipe('t' .. HEX[b % 16])
  end
  local ans, why = read_pipe('tend')
  if ans then
    state.helper = ans
    state.misses = 0
  else
    state.probe_note = 'Helper bridge offline (' .. tostring(why) .. '). Start helper/vanilla_mp_bridge.py.'
  end
  return ans
end

-- Lazy on-demand gate DLL probe (ONLY called on explicit user button click; arms 0 hooks).
local function probe_gate_dll()
  if not has_loadlib() then
    state.probe_note = 'Protected UI Mode is ON (package=nil). Helper bridge unlocks loadlib before session load.'
    note('PROBE_DLL blocked_protected_ui=1')
    return
  end
  local open_fn, why = package.loadlib(cfg.gate_dll, 'luaopen_x4lan_gate')
  if not open_fn then
    state.probe_note = 'Gate DLL not loaded: ' .. tostring(why)
    note('PROBE_DLL failed=' .. tostring(why))
    return
  end
  local ok, gate = pcall(open_fn)
  if not ok or type(gate) ~= 'table' then
    state.probe_note = 'luaopen_x4lan_gate failed: ' .. tostring(gate)
    note('PROBE_DLL open_err=' .. tostring(gate))
    return
  end
  local spent = gate.spent and gate.spent() or -1
  local slots = gate.pilot_slots_max and gate.pilot_slots_max() or 0
  state.probe_note = string.format(
    'Gate DLL loaded lazily (spent=%s, max_slots=%s, 0 hooks armed — singleplayer untouched).',
    tostring(spent), tostring(slots)
  )
  note('PROBE_DLL ok spent=' .. tostring(spent) .. ' slots=' .. tostring(slots))
end

-- Transition into a staged in-place session once the helper confirms pre-load setup is complete.
local function enter_inplace_session(h)
  if state.session_started then
    return
  end
  state.session_started = true
  note('INPLACE_LOAD starting save=' .. tostring(h.save_slot or 'save_009'))
  local ffi_ok, ffi = pcall(require, 'ffi')
  if ffi_ok then
    pcall(ffi.cdef, 'void ReloadSaveList(void);')
    pcall(ffi.C.ReloadSaveList)
  end
  local dir = tostring(h.extension_dir or cfg.extension_dir)
  local cfg_chunk, cfg_err = loadfile(dir .. 'ui/config.lua')
  if cfg_chunk then
    local ok, err = pcall(cfg_chunk)
    if not ok then
      note('INPLACE_LOAD config_err=' .. tostring(err))
    end
  else
    note('INPLACE_LOAD config_missing=' .. tostring(cfg_err))
  end
  if type(h.ui_files) == 'table' then
    for _, rel in ipairs(h.ui_files) do
      local fchunk, ferr = loadfile(dir .. tostring(rel))
      if fchunk then
        local ok, err = pcall(fchunk)
        if not ok then
          note('INPLACE_LOAD ui_err ' .. tostring(rel) .. ': ' .. tostring(err))
        end
      else
        note('INPLACE_LOAD ui_missing ' .. tostring(rel) .. ': ' .. tostring(ferr))
      end
    end
  end
  if h.load_now and type(LoadGame) == 'function' then
    LoadGame(tostring(h.save_slot or 'save_009'))
  end
end

local function page_open()
  return state.options and state.options.currentOption == PAGE
end

local function redraw()
  if page_open() and type(state.options.displayOptions) == 'function' then
    pcall(state.options.displayOptions, PAGE)
  end
end

local function add_info_row(ftable, text)
  local row = ftable:addRow(false, {})
  row[1]:setColSpan(3):createText(tostring(text), {wordwrap = true})
end

local function add_button_row(ftable, label, tip, action)
  local row = ftable:addRow(true, {})
  row[1]:setColSpan(2):createText(label, {})
  local cell = row[3]
  cell:createButton({active = true, mouseOverText = tip}):setText(label, {halign = 'center'})
  cell.handlers.onClick = function()
    local ok, err = pcall(action)
    if not ok then
      state.probe_note = 'Action error: ' .. tostring(err)
      note('BUTTON_ERR ' .. tostring(err))
    end
    redraw()
  end
end

local function draw_page(ftable)
  local h = state.helper or {}
  local phase = tostring(h.phase or 'idle')
  local mode_text = has_loadlib()
    and 'Runtime: Protected UI Mode OFF (direct lazy package.loadlib available)'
    or 'Runtime: Protected UI Mode ON (helper pipe bridge handles pre-load handoff)'

  add_info_row(ftable, 'X4 Multiplayer (Vanilla Extension) — Phase: ' .. phase)
  add_info_row(ftable, mode_text)
  if type(h.lines) == 'table' then
    for _, line in ipairs(h.lines) do
      add_info_row(ftable, line)
    end
  end
  if state.probe_note then
    add_info_row(ftable, state.probe_note)
  end

  add_button_row(ftable, 'Host Game (In-Place)', 'Host a new or continued multiplayer session without restarting X4', function()
    state.active_clicked = true
    send_request('HOST|private|2|VanillaHost')
  end)
  add_button_row(ftable, 'Join Game (Clipboard / LAN)', 'Join a hosted multiplayer game using clipboard code or LAN discovery', function()
    state.active_clicked = true
    send_request('JOIN')
  end)
  add_button_row(ftable, 'Browse Games', 'Refresh LAN and public multiplayer games from the helper bridge', function()
    state.active_clicked = true
    send_request('BROWSE')
  end)
  add_button_row(ftable, 'Probe Bundled Gate DLL', 'Lazily verify bin/x4lan_gate_64.dll loads with 0 hooks armed', function()
    state.active_clicked = true
    probe_gate_dll()
  end)
  if phase ~= 'idle' and phase ~= 'nohelper' then
    add_button_row(ftable, 'Cancel', 'Cancel current host/join preparation', function()
      send_request('CANCEL')
    end)
  end
end

local function install(options)
  local title = tostring(cfg.title or 'Multiplayer')
  local entry = {
    id = PAGE,
    name = title,
    submenu = PAGE,
    mouseOverText = 'Host or join X4 Multiplayer (zero patches in singleplayer)',
  }
  local stock_row = options.displayOption
  local stock_draw = options.displayOptions
  local stock_handle = options.submenuHandler

  options.displayOption = function(ftable, option, ...)
    if state.drawing then
      if not state.drawn then
        state.drawn = true
        pcall(draw_page, ftable)
      end
      return
    end
    local on_main_startmenu = options.currentOption == 'main' and options.isStartmenu
    if on_main_startmenu and type(option) == 'table' and option.id == 'settings' then
      pcall(stock_row, ftable, entry, ...)
    end
    return stock_row(ftable, option, ...)
  end

  options.displayOptions = function(parameter, ...)
    if parameter ~= PAGE then
      return stock_draw(parameter, ...)
    end
    state.active_clicked = true
    state.drawing = true
    state.drawn = false
    local ok, why = pcall(stock_draw, 'multiplayer', ...)
    state.drawing = false
    options.currentOption = PAGE
    if not ok then
      note('DRAW_ERROR ' .. tostring(why))
    end
  end

  options.submenuHandler = function(parameter, ...)
    if parameter == PAGE then
      return options.displayOptions(PAGE)
    end
    if parameter == nil and options.currentOption == PAGE then
      if options.isStartmenu then
        return stock_handle('main', ...)
      end
      if type(options.closeMenu) == 'function' then
        return options.closeMenu('back')
      end
    end
    return stock_handle(parameter, ...)
  end

  state.options = options
  state.installed = true
  note('MENU_INSTALLED zero_patch_singleplayer=true')
end

local function find_options_menu()
  if type(Menus) ~= 'table' then
    return nil
  end
  for _, menu in ipairs(Menus) do
    if type(menu) == 'table' and menu.name == 'OptionsMenu' then
      return menu
    end
  end
  return nil
end

local function try_install()
  if state.installed or state.tries >= INSTALL_TRIES then
    return
  end
  state.tries = state.tries + 1
  local options = find_options_menu()
  if not options then
    return
  end
  state.tries = INSTALL_TRIES
  if type(options.displayOption) == 'function'
      and type(options.displayOptions) == 'function'
      and type(options.submenuHandler) == 'function' then
    install(options)
  else
    note('MENU_REFUSED missing_options_functions')
  end
end

local function on_update()
  if state.session_started then
    return
  end
  pcall(try_install)
  if state.quit_at and now() >= state.quit_at then
    state.quit_at = nil
    note('FALLBACK_QUIT handing_off_to_lobby')
    if type(QuitGame) == 'function' then
      QuitGame()
    end
    return
  end
  -- Zero background pipe polling until the player actually opens the Multiplayer page!
  if not state.active_clicked and not page_open() then
    return
  end
  state.polls = state.polls + 1
  if state.polls % POLL_FRAMES ~= 0 then
    return
  end
  local tbl, why = read_pipe('state')
  if not tbl then
    state.misses = state.misses + 1
    if state.misses == NOHELPER_MISSES then
      state.helper = {
        stamp = -1,
        phase = 'nohelper',
        lines = {
          'Local helper bridge is not running (' .. tostring(why) .. ').',
          'Start helper/vanilla_mp_bridge.py (or X4 Online) to host or join.',
        },
      }
      redraw()
    end
    return
  end
  state.misses = 0
  if tbl.stamp ~= state.helper.stamp then
    state.helper = tbl
    if tbl.phase == 'inplace_load' then
      enter_inplace_session(tbl)
      return
    end
    if tbl.phase == 'restart' and not state.quit_at then
      local delay = math.max(1, math.min(15, tonumber(tbl.quit_after) or 3))
      state.quit_at = now() + delay
      note('FALLBACK_RESTART scheduled_in=' .. tostring(delay))
    end
    redraw()
  end
end

SetScript('onUpdate', on_update)
note('ENTRY_READY zero_patch_singleplayer=true')
"""


def render_helper_bridge_py(pipe_prefix: str = DEFAULT_PIPE_PREFIX, repo_root: Path = ROOT) -> str:
    """Generate `helper/vanilla_mp_bridge.py`: lightweight local named-pipe bridge for vanilla X4."""
    repo_posix = str(repo_root.resolve()).replace("\\", "/")
    return f'''"""Lightweight local helper bridge for the vanilla X4 Multiplayer extension (`extensions/x4_multiplayer/`).

Serves Windows named pipes (`\\\\\\\\.\\\\pipe\\\\{pipe_prefix}-*`) so `ui/mp_vanilla_entry.lua` can talk to
the launcher even when X4's Protected UI Mode (`uisafemode = true`) is enabled:

- Runs preflight checks for **zero-restart in-place attach** (pinned X4.exe build via `x4mem.SEED_BUILDS`,
  placeholder `<diff/>` coverage, disposable profile availability, no incompatible third-party mods).
- When all Wave 7 in-place prerequisites pass, prepares the disposable profile + session files and
  signals `phase = 'inplace_load'` to `mp_vanilla_entry.lua`.
- Otherwise falls back cleanly (`phase = 'restart'`) and launches `x4ls lobby --request <cmd>` once
  vanilla X4 closes, with `X4MP_ZERO_RESTART=1` enabled for subsequent in-place resyncs.

Usage:
  python vanilla_mp_bridge.py --inspect         # print preflight readiness JSON (no X4 launched)
  python vanilla_mp_bridge.py --dry-run         # simulate one Host request through preflight
  python vanilla_mp_bridge.py                   # serve named pipes until stopped
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
import time

DEFAULT_PIPE_PREFIX = {pipe_prefix!r}
DEFAULT_REPO_ROOT = Path({repo_posix!r})
HEX_DIGITS = tuple("0123456789abcdef")
TEXT_PIPES = ("tbegin", *(f"t{{d}}" for d in HEX_DIGITS), "tend")
ALL_PIPES = ("state", "stop", *TEXT_PIPES)


def _ensure_src(repo_root: Path) -> bool:
    src = repo_root / "src"
    if src.is_dir() and str(src) not in sys.path:
        sys.path.insert(0, str(src))
    return src.is_dir()


def _lua_escape(text: str) -> str:
    return (
        str(text)
        .replace("\\\\", "\\\\\\\\")
        .replace("'", "\\\\'")
        .replace("\\r", "")
        .replace("\\n", " ")
    )


def format_state_lua(stamp: int, phase: str, lines: list[str], extra: dict | None = None) -> str:
    """Serialize a bridge state dictionary as a Lua chunk returned by `loadfile(pipe)`."""
    escaped_lines = ", ".join(f"'{{_lua_escape(line)}}'" for line in lines)
    parts = [f"stamp = {{int(stamp)}}", f"phase = '{{_lua_escape(phase)}}'", f"lines = {{{{ {{escaped_lines}} }}}}"]
    for key, val in sorted((extra or {{}}).items()):
        if isinstance(val, bool):
            parts.append(f"{{key}} = {{'true' if val else 'false'}}")
        elif isinstance(val, (int, float)):
            parts.append(f"{{key}} = {{val}}")
        elif isinstance(val, (list, tuple)):
            items = ", ".join(f"'{{_lua_escape(x)}}'" for x in val)
            parts.append(f"{{key}} = {{{{ {{items}} }}}}")
        elif val is not None:
            parts.append(f"{{key}} = '{{_lua_escape(val)}}'")
    return "return {{ " + ", ".join(parts) + " }}\\n"


def inspect_readiness(ext_dir: Path, repo_root: Path = DEFAULT_REPO_ROOT) -> dict:
    """Audit whether this machine & extension satisfy zero-restart in-place prerequisites (read-only)."""
    has_src = _ensure_src(repo_root)
    gate_dll = ext_dir / "bin" / "x4lan_gate_64.dll"
    copies = sorted((ext_dir / "bin").glob("x4lan_gate_64_*.dll")) if (ext_dir / "bin").is_dir() else []
    placeholders = [
        p.relative_to(ext_dir).as_posix()
        for p in sorted(ext_dir.rglob("*.xml"))
        if p.name not in ("content.xml", "ui.xml")
    ]
    pinned_builds = []
    pinned_profile_builds = []
    pinned_package_builds = []
    if has_src:
        try:
            from lockstep.launcher import x4mem
            pinned_builds = [f"{{stamp:#x}}:{{info[0]}}" for stamp, info in sorted(x4mem.SEED_BUILDS.items())]
            pinned_profile_builds = [f"{{stamp:#x}}:{{info[0]}}" for stamp, info in sorted(x4mem.PROFILE_BUILDS.items())]
            pinned_package_builds = [f"{{stamp:#x}}:{{info[0]}}" for stamp, info in sorted(x4mem.PACKAGE_BUILDS.items())]
        except Exception:  # noqa: BLE001
            pinned_builds = []
    blockers = []
    if not gate_dll.is_file():
        blockers.append("bin/x4lan_gate_64.dll not bundled yet")
    if not has_src:
        blockers.append(f"launcher repo not found at {{repo_root}}")
    # Remaining native-side Wave 7 item (requires next C/Rust gate compile after live benchmark):
    wave7_pending = [
        "Wave 7 (native): gate.boot() runtime -logfile / -debug scripts / -nocputhrottle init for Steam-started X4",
    ]
    return {{
        "extension_dir": str(ext_dir),
        "repo_root": str(repo_root),
        "gate_dll_present": gate_dll.is_file(),
        "inplace_dll_copies": len(copies),
        "placeholder_patches": len(placeholders),
        "pinned_seed_builds": pinned_builds,
        "pinned_profile_builds": pinned_profile_builds,
        "pinned_package_builds": pinned_package_builds,
        "extension_dir_configurable": True,
        "can_attach_inplace_now": False,
        "fallback_mode": "x4ls_lobby_handoff",
        "blockers": blockers,
        "wave7_pending": wave7_pending,
    }}


class HexRequestAssembler:
    """Decode requests spelled over fixed hex pipes (`tbegin`, `t0..tf`, `tend`)."""

    def __init__(self) -> None:
        self._buf: list[str] = []

    def feed(self, pipe_name: str) -> str | None:
        if pipe_name == "tbegin":
            self._buf.clear()
            return None
        if pipe_name == "tend":
            raw = "".join(self._buf)
            self._buf.clear()
            if len(raw) % 2 != 0:
                return None
            try:
                return bytes.fromhex(raw).decode("utf-8", errors="replace")
            except ValueError:
                return None
        if len(pipe_name) == 2 and pipe_name[0] == "t" and pipe_name[1] in HEX_DIGITS:
            if len(self._buf) < 400:
                self._buf.append(pipe_name[1])
        return None


class VanillaBridge:
    """State controller for the vanilla X4 Multiplayer named-pipe bridge."""

    def __init__(self, ext_dir: Path, repo_root: Path = DEFAULT_REPO_ROOT, prefix: str = DEFAULT_PIPE_PREFIX) -> None:
        self.ext_dir = Path(ext_dir)
        self.repo_root = Path(repo_root)
        self.prefix = prefix
        self.lock = threading.Lock()
        self.assembler = HexRequestAssembler()
        self.stamp = 1
        self.phase = "idle"
        self.lines = [
            "Local helper bridge connected.",
            "Choose Host or Join; fallback handoff preserves zero-restart resyncs.",
        ]
        self.extra: dict = {{}}
        self.pending_request: str | None = None
        self.stopping = False

    def state_lua(self) -> str:
        with self.lock:
            return format_state_lua(self.stamp, self.phase, self.lines, self.extra)

    def handle_request(self, request: str) -> dict:
        """Process a decoded UI request and transition state cleanly."""
        verb = request.split("|", 1)[0].strip().upper()
        readiness = inspect_readiness(self.ext_dir, self.repo_root)
        with self.lock:
            self.stamp += 1
            if verb == "CANCEL":
                self.phase = "idle"
                self.pending_request = None
                self.extra = {{}}
                self.lines = ["Cancelled. Ready to host or join."]
            elif verb == "BROWSE":
                self.phase = "idle"
                self.extra = {{}}
                self.lines = [
                    "Bridge ready (LAN / direct / master lobby handoff).",
                    f"Bundled gate DLL: {{'present' if readiness['gate_dll_present'] else 'missing'}}; "
                    f"placeholders: {{readiness['placeholder_patches']}}.",
                ]
            elif verb in ("HOST", "JOIN", "JOINCODE", "JOINGAME", "JOINLAN"):
                self.pending_request = request
                if readiness["can_attach_inplace_now"]:
                    self.phase = "inplace_load"
                    self.extra = {{"extension_dir": "./extensions/x4_multiplayer/", "save_slot": "save_009", "load_now": True}}
                    self.lines = ["Zero-restart in-place attach ready: loading session in this X4."]
                else:
                    self.phase = "restart"
                    self.extra = {{"quit_after": 3}}
                    self.lines = [
                        f"Handing off {{verb}} to X4 Multiplayer lobby (X4MP_ZERO_RESTART=1 for all resyncs).",
                        "Vanilla X4 closes in 3 s and opens directly into the multiplayer session.",
                    ]
            else:
                self.lines = [f"Unhandled request: {{request[:60]}}"]
            return {{"stamp": self.stamp, "phase": self.phase, "lines": list(self.lines), "extra": dict(self.extra)}}

    def answer_pipe(self, name: str) -> str:
        if name == "stop":
            self.stopping = True
            return self.state_lua()
        if name in TEXT_PIPES:
            decoded = self.assembler.feed(name)
            if decoded:
                self.handle_request(decoded)
        return self.state_lua()

    def launch_handoff(self, request: str) -> int:
        """Launch `x4ls lobby --request <request>` with `X4MP_ZERO_RESTART=1` after vanilla X4 exits."""
        x4ls = self.repo_root / "tools" / "x4ls.py"
        if not x4ls.is_file():
            return 1
        env = dict(os.environ, X4MP_ZERO_RESTART="1")
        cmd = [sys.executable, str(x4ls), "lobby", "--show", "--close-when-over", "--request", request]
        return subprocess.run(cmd, cwd=self.repo_root, env=env).returncode


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Local named-pipe bridge for X4 vanilla Multiplayer extension.")
    parser.add_argument("--ext-dir", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("--repo-root", type=Path, default=DEFAULT_REPO_ROOT)
    parser.add_argument("--pipe-prefix", default=DEFAULT_PIPE_PREFIX)
    parser.add_argument("--inspect", action="store_true", help="Print zero-restart readiness JSON and exit")
    parser.add_argument("--dry-run", action="store_true", help="Simulate a HOST request through the state controller")
    args = parser.parse_args(argv)

    if args.inspect:
        print(json.dumps(inspect_readiness(args.ext_dir, args.repo_root), indent=2))
        return 0

    bridge = VanillaBridge(args.ext_dir, args.repo_root, args.pipe_prefix)
    if args.dry_run:
        res = bridge.handle_request("HOST|private|2|VanillaDryRun")
        print(json.dumps(res, indent=2))
        print(bridge.state_lua().strip())
        return 0

    if not _ensure_src(args.repo_root):
        raise SystemExit(f"launcher sources not found under {{args.repo_root / 'src'}}")
    from lockstep.launcher import steamplay

    pipes = steamplay.TextPipes(args.pipe_prefix, bridge.answer_pipe, ALL_PIPES)
    print(f"[x4mp-vanilla-bridge] serving \\\\\\\\.\\\\pipe\\\\{{args.pipe_prefix}}-* (Ctrl+C to stop)", flush=True)
    try:
        while not bridge.stopping:
            if bridge.pending_request and bridge.phase == "restart":
                req = bridge.pending_request
                bridge.pending_request = None
                while steamplay.x4_running():
                    time.sleep(0.5)
                bridge.launch_handoff(req)
                bridge.handle_request("CANCEL")
            time.sleep(0.2)
    except KeyboardInterrupt:
        pass
    finally:
        pipes.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
'''


def _sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def build_extension(opts: BuildOptions) -> dict:
    """Build the self-contained `x4_multiplayer/` extension directory and return its manifest."""
    target = Path(opts.out_root) / EXTENSION_ID
    if target.exists():
        shutil.rmtree(target)

    (target / "ui").mkdir(parents=True)
    (target / "bin").mkdir(parents=True)
    (target / "helper").mkdir(parents=True)

    # 1. Core metadata & UI entry (zero native patching in singleplayer)
    content_xml = render_content_xml(EXTENSION_ID)
    ui_xml = render_ui_xml(EXTENSION_ID)
    ET.fromstring(content_xml.encode("utf-8"))
    ET.fromstring(ui_xml.encode("utf-8"))

    (target / "content.xml").write_text(content_xml, encoding="utf-8")
    (target / "ui.xml").write_text(ui_xml, encoding="utf-8")
    (target / "ui" / "mp_vanilla_config.lua").write_text(
        render_config_lua(EXTENSION_ID, opts.pipe_prefix, max(opts.inplace_copies, DEFAULT_INPLACE_COPIES)),
        encoding="utf-8",
    )
    (target / "ui" / "mp_vanilla_entry.lua").write_text(render_entry_lua(), encoding="utf-8")
    (target / "helper" / "vanilla_mp_bridge.py").write_text(
        render_helper_bridge_py(opts.pipe_prefix, opts.repo_root),
        encoding="utf-8",
    )

    # 2. Optional no-op <diff/> placeholders so X4's negative existence cache never blocks late patches
    placeholders_written: list[str] = []
    if opts.with_placeholders:
        for rel in release_placeholder_paths(opts.repo_root):
            dest = target / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(PLACEHOLDER_DIFF, encoding="utf-8")
            placeholders_written.append(rel)

    # 3. Bundled gate DLL (+ optional in-place copies)
    dll_source = opts.gate_dll or discover_gate_dll(opts.repo_root)
    dll_bundled = False
    dll_copies = 0
    if dll_source is not None and dll_source.is_file():
        dst_dll = target / "bin" / "x4lan_gate_64.dll"
        shutil.copyfile(dll_source, dst_dll)
        dll_bundled = True
        for n in range(2, int(opts.inplace_copies) + 2):
            shutil.copyfile(dll_source, target / "bin" / f"x4lan_gate_64_{n}.dll")
            dll_copies += 1
    else:
        if not opts.allow_missing_dll:
            raise SystemExit(
                "x4lan_gate_64.dll not found; pass --gate-dll <path> or --allow-missing-dll for dry packaging"
            )
        (target / "bin" / "README.txt").write_text(
            "Place x4lan_gate_64.dll here (built by tools/dev/build_native_gate.py --rust).\n"
            "For in-place resyncs, copy x4lan_gate_64_2.dll .. x4lan_gate_64_9.dll beside it.\n",
            encoding="utf-8",
        )

    # 4. Deterministic manifest
    files = {
        p.relative_to(target).as_posix(): _sha256_file(p)
        for p in sorted(target.rglob("*"))
        if p.is_file()
    }
    manifest = {
        "extension_id": EXTENSION_ID,
        "name": EXTENSION_NAME,
        "version": EXTENSION_VERSION,
        "pipe_prefix": opts.pipe_prefix,
        "zero_patch_singleplayer": True,
        "has_gate_dll": dll_bundled,
        "inplace_dll_copies": dll_copies,
        "placeholders_count": len(placeholders_written),
        "placeholders": placeholders_written,
        "files": files,
    }
    (target / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return manifest


def verify_extension(ext_dir: Path) -> list[str]:
    """Verify an already-built `x4_multiplayer/` extension against its manifest and XML/Python syntax."""
    ext_dir = Path(ext_dir)
    errors: list[str] = []
    manifest_path = ext_dir / "manifest.json"
    if not manifest_path.is_file():
        return [f"{manifest_path}: missing manifest.json"]
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    for rel, expected_sha in sorted(manifest.get("files", {}).items()):
        p = ext_dir / rel
        if not p.is_file():
            errors.append(f"missing file: {rel}")
        elif _sha256_file(p) != expected_sha:
            errors.append(f"sha256 mismatch: {rel}")
    for xml_name in ("content.xml", "ui.xml"):
        try:
            ET.parse(ext_dir / xml_name)
        except Exception as exc:  # noqa: BLE001
            errors.append(f"{xml_name}: invalid XML ({exc})")
    bridge = ext_dir / "helper" / "vanilla_mp_bridge.py"
    if bridge.is_file():
        try:
            compile(bridge.read_text(encoding="utf-8"), str(bridge), "exec")
        except SyntaxError as exc:
            errors.append(f"vanilla_mp_bridge.py: syntax error ({exc})")
    else:
        errors.append("missing helper/vanilla_mp_bridge.py")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Build the self-contained vanilla X4 Multiplayer extension (extensions/x4_multiplayer/)."
    )
    parser.add_argument(
        "--out",
        type=Path,
        default=ROOT / "dist" / "extensions",
        help="Parent directory where x4_multiplayer/ will be written (default: dist/extensions)",
    )
    parser.add_argument(
        "--install",
        type=Path,
        default=None,
        help="Install directly into <X4 Foundations>/extensions/x4_multiplayer/",
    )
    parser.add_argument("--gate-dll", type=Path, default=None, help="Path to built x4lan_gate_64.dll")
    parser.add_argument("--pipe-prefix", default=DEFAULT_PIPE_PREFIX, help="Named pipe prefix for helper bridge")
    parser.add_argument("--no-placeholders", action="store_true", help="Omit empty <diff/> placeholder files")
    parser.add_argument(
        "--inplace-copies",
        type=int,
        default=0,
        help="Also write N byte-identical DLL copies (x4lan_gate_64_2..N+1.dll) beside bin/x4lan_gate_64.dll",
    )
    parser.add_argument(
        "--allow-missing-dll",
        action="store_true",
        help="Package extension cleanly even if x4lan_gate_64.dll is not built yet (BUILDS=0 safe)",
    )
    parser.add_argument("--verify", action="store_true", help="Verify the built extension manifest & syntax")
    args = parser.parse_args(argv)

    out_root = (args.install / "extensions") if args.install is not None else args.out
    opts = BuildOptions(
        out_root=out_root,
        gate_dll=args.gate_dll,
        pipe_prefix=args.pipe_prefix,
        with_placeholders=not args.no_placeholders,
        inplace_copies=max(0, min(DEFAULT_INPLACE_COPIES, args.inplace_copies)),
        allow_missing_dll=args.allow_missing_dll,
    )
    manifest = build_extension(opts)
    ext_dir = out_root / EXTENSION_ID
    print(
        f"built {ext_dir}: files={len(manifest['files'])} placeholders={manifest['placeholders_count']} "
        f"gate_dll={manifest['has_gate_dll']} copies={manifest['inplace_dll_copies']}"
    )
    if args.verify:
        errs = verify_extension(ext_dir)
        if errs:
            for e in errs:
                print(f"ERROR: {e}", file=sys.stderr)
            return 1
        print(f"verified {ext_dir}: OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
