"""Floating Minecraft-style player nametags (tools/dev/native_gate_nametags_core.lua & native_gate_nametags.lua).

Tests:
- 3D Anark-to-screen coordinate projection (Y-axis inversion, centered origin -> top-left Helper coords)
- Ship hull bounding-box upward offset & on-foot avatar head offset
- Behind-camera culling (onScreen=false), cross-sector culling, and distance limits (80 km space, 250 m cross-container foot)
- Distance formatting (m, km, omitted < 50 m when standing nearby on foot)
- Overlap de-cluttering when two peers stand/fly near each other on screen
- HUD & menu visibility: hides on start menu, cutscene, HUD-hide (IsHUDActive=false / onHUDRenderStateChanged),
  non-map fullscreen menus (Encyclopedia, Player Info, Station Build, Options); switches cleanly to Map mode in MapMenu
- MapMenu support: presentation-only MapMenu.getContainerNameAndColors badges for remote ships AND stations with
  walking players (never mutating simulation names), plus 3D holomap projection pins and the hover pin, the name alone.
  No text says where a player is (owner, 31 Dec); the old row of pills that did stands only behind map_bar, for tests
- Split Companies (factions) vs Co-op (cyan/green) color palettes
- Opt-out config flag (native_gate_nametags=false), default ON, table config, and live /nametags chat toggle
- View.maxFrames yielding, transparent click-through frame (no frame background), headless Linux graceful no-op
- LuaJIT compilation, UI_FILES bundling, and native_gate_lobby.lua <= 200 top-level locals budget
"""
import math
import re
import sys
import unittest
from pathlib import Path

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
sys.path.insert(0, str(Path(__file__).resolve().parent))

import native_gate_defaults as defaults  # noqa: E402
import test_native_gate_chat as chat_tests  # noqa: E402

CORE_LUA = (DEV / 'native_gate_nametags_core.lua').read_text(encoding='utf-8')
MOD_LUA = (DEV / 'native_gate_nametags.lua').read_text(encoding='utf-8')


class FakeNametagsEnv:
    """Minimal LuaJIT X4 UI/FFI/Helper/View/MapMenu test harness for X4LAN_NAMETAGS."""

    def __init__(self, headless=False, with_map_menu=True):
        self.lua = LuaRuntime(unpack_returned_tuples=True)
        self.g = self.lua.globals()
        self.lua.execute(r"""
            logs = {}
            events = {}
            clock = 10.0
            DebugError = function(s) logs[#logs + 1] = tostring(s) end
            GetCurRealTime = function() return clock end
            getElapsedTime = function() return clock end
            RegisterEvent = function(name, fn) events[name] = fn end
            ConvertIDTo64Bit = function(id) return tonumber(id) or 0 end
            ConvertStringTo64Bit = function(s) return tonumber(s) or 0 end
            ConvertStringToLuaID = function(s) return tostring(s) end

            -- Mock world state
            state = {
                startmenu = false,
                cutscene = false,
                hud_active = true,
                fs_any = false,
                fs_map = false,
                local_ship = 1001,
                local_container = 1001,
                local_player = 9001,
                picked_map = 0,
                mouse_x = 0,
                mouse_y = 0,
                operational = {},
                sectors = {},
                stations = {},
                ships = {},
                classes = {},
                sizes = {},
                distances = {},
                screen = {},
                names = {},
            }
            GetLocalMousePosition = function() return state.mouse_x, state.mouse_y end
            GetComponentData = function(id, prop)
                if prop == 'name' then return state.names[tostring(id)] end
                return nil
            end

            -- Mock FFI C surface
            mock_C = {
                IsStartmenu = function() return state.startmenu end,
                IsFullscreenCutsceneActive = function() return state.cutscene end,
                IsHUDActive = function() return state.hud_active end,
                IsFullscreenMenuDisplayed = function(any, name)
                    if any then return state.fs_any end
                    if name == 'MapMenu' then return state.fs_map end
                    return false
                end,
                GetPlayerOccupiedShipID = function() return state.local_ship or 0 end,
                GetPlayerContainerID = function() return state.local_container or 0 end,
                GetPlayerID = function() return state.local_player or 0 end,
                IsComponentOperational = function(id)
                    local v = state.operational[tostring(id)]
                    if v == nil then return true end
                    return v
                end,
                GetContextByClass = function(id, cls, inc)
                    local k = tostring(id)
                    if cls == 'sector' then return state.sectors[k] or 0 end
                    if cls == 'station' then return state.stations[k] or 0 end
                    if cls == 'ship' then return state.ships[k] or 0 end
                    return 0
                end,
                IsComponentClass = function(id, cls)
                    return state.classes[tostring(id)] == cls
                end,
                GetComponentCollidableSize = function(id)
                    return state.sizes[tostring(id)] or 24.0
                end,
                GetDistanceBetween = function(a, b)
                    local key = tostring(a) .. ':' .. tostring(b)
                    return state.distances[key] or state.distances[tostring(b)] or 500.0
                end,
                GetComponentScreenPosition = function(id, on_sz, off_sz)
                    local sp = state.screen[tostring(id)]
                    if sp then return sp end
                    return {x = 0, y = 0, onScreen = false}
                end,
                GetTextWidth = function(text, font, sz)
                    return #tostring(text) * (tonumber(sz) or 10) * 0.6
                end,
                GetPickedMapComponent = function(holo)
                    return state.picked_map or 0
                end,
            }
            cdef_calls = 0
            mock_ffi = {
                cdef = function() cdef_calls = cdef_calls + 1 end,
                new = function(t, v) return tonumber(v) or 0 end,
                C = mock_C,
            }
            require = function(name)
                if name == 'ffi' then return mock_ffi end
                error('unexpected require ' .. tostring(name))
            end

            -- Mock chat names
            chat_names = { [1] = 'HostPilot', [2] = 'Nightowl', [3] = 'Mara', [4] = 'Vex' }
            X4LAN_CHAT = {
                section = {
                    name_of = function(slot) return chat_names[slot] end
                }
            }

            -- Mock gate
            gate_state = { ships = {}, entities = {}, foot_places = {}, holomap_project = nil }
            gate = {
                pilot_ship = function(k) return gate_state.ships[k] end,
                ui_inventory_player = function(k) return gate_state.entities[k] end,
                pilot_foot_place = function(k, container)
                    local p = gate_state.foot_places[k]
                    if p and (p.container == nil or p.container == container) then
                        return p.x, p.y, p.z, 0, 1
                    end
                    return nil
                end,
            }
        """)

        if not headless:
            self.lua.execute(r"""
                frames_built = {}
                frames_cleared = 0
                View = {
                    currentFrames = 0,
                    maxFrames = 5,
                    menus = {},
                    registerMenu = function(id, kind, cb, clear, descs, name, props)
                        local n = 0
                        for _ in pairs(descs or {}) do n = n + 1 end
                        local replaced = 0
                        for i, v in ipairs(View.menus) do
                            if v.id == id then
                                replaced = v.numframes or 0
                                View.menus[i] = {id = id, name = name, numframes = n, properties = props}
                                View.currentFrames = View.currentFrames - replaced + n
                                return
                            end
                        end
                        if View.currentFrames + n > View.maxFrames then return end
                        View.menus[#View.menus + 1] = {id = id, name = name, numframes = n, properties = props}
                        View.currentFrames = View.currentFrames + n
                    end,
                }
                Helper = {
                    viewWidth = 1920,
                    viewHeight = 1080,
                    uiScale = 1.0,
                    minimizedMenu = 'KeepMe',
                    scaleX = function(v) return v end,
                    scaleY = function(v) return v end,
                    scaleFont = function(font, sz) return sz end,
                    registerMenu = function(m) m.registered = true end,
                    clearDataForRefresh = function(m, layer) end,
                    clearFrame = function(m, layer)
                        frames_cleared = frames_cleared + 1
                        for i = #View.menus, 1, -1 do
                            if View.menus[i].id == 'Helper' .. layer then
                                View.currentFrames = View.currentFrames - (View.menus[i].numframes or 1)
                                table.remove(View.menus, i)
                            end
                        end
                    end,
                    createFrameHandle = function(m, props)
                        local f = {
                            menu = m,
                            properties = props,
                            background_set = false,
                            tables = {},
                            setBackground = function(self, ...) self.background_set = true end,
                            addTable = function(self, cols, tprops)
                                local tbl = {
                                    cols = cols,
                                    props = tprops,
                                    rows = {},
                                    addRow = function(s, sel, rprops)
                                        local row = { props = rprops, cells = {} }
                                        row[1] = {
                                            createText = function(c, text, cprops)
                                                row.cells[1] = {text = text, props = cprops}
                                            end
                                        }
                                        s.rows[#s.rows + 1] = row
                                        return row
                                    end,
                                }
                                self.tables[#self.tables + 1] = tbl
                                return tbl
                            end,
                            display = function(self)
                                assert(Helper.minimizedMenu == nil, 'minimizedMenu must be preserved around display')
                                frames_built[#frames_built + 1] = self
                                View.registerMenu('Helper' .. self.properties.layer, self.properties.viewHelperType,
                                    nil, nil, {[self.properties.layer] = true}, self.menu.name, self.properties)
                            end,
                        }
                        return f
                    end,
                }
            """)

        if with_map_menu:
            self.lua.execute(r"""
                MapMenu = {
                    name = 'MapMenu',
                    shown = false,
                    holomap = 0,
                    getContainerNameAndColors = function(container)
                        local base = state.names[tostring(container)] or ('Ship ' .. tostring(container))
                        return base, {r = 255, g = 255, b = 255, a = 100}, {r = 0, g = 0, b = 0, a = 50}, 'Zekton', '', ''
                    end,
                }
                Menus = { MapMenu }
            """)
        else:
            self.lua.execute("Menus = {}")

        self.lua.execute(CORE_LUA)
        self.lua.execute(MOD_LUA)

    def run(self, code):
        return self.lua.execute(code)


class CoreProjectionAndLayoutTests(unittest.TestCase):
    def setUp(self):
        self.lua = LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute(CORE_LUA)
        self.K = self.lua.globals().X4LAN_NAMETAGS_CORE

    def test_anark_to_screen_flips_y_and_centers_origin(self):
        # Center (0, 0) -> (960, 540)
        sx, sy = self.K.anark_to_screen(0, 0, 1920, 1080)
        self.assertEqual((sx, sy), (960.0, 540.0))
        # Above center (+100 Anark Y) -> smaller Helper Y (440)
        sx, sy = self.K.anark_to_screen(120, 100, 1920, 1080)
        self.assertEqual((sx, sy), (1080.0, 440.0))
        # Below center (-100 Anark Y) -> larger Helper Y (640)
        sx, sy = self.K.anark_to_screen(-200, -100, 1920, 1080)
        self.assertEqual((sx, sy), (760.0, 640.0))

    def test_vertical_offset_scales_for_ship_size_and_avatar_head(self):
        # Small fighter vs capital ship at same distance -> capital ship tag floats higher
        small = self.K.vertical_offset_px(self.lua.eval('{view_h=1080, scale=1, dist_m=1500, size_m=20, on_foot=false}'))
        large = self.K.vertical_offset_px(self.lua.eval('{view_h=1080, scale=1, dist_m=1500, size_m=400, on_foot=false}'))
        self.assertGreater(large, small)
        self.assertGreaterEqual(small, self.K.SHIP_MIN_OFFSET_PX)
        self.assertLessEqual(large, self.K.SHIP_MAX_OFFSET_PX)

        # On-foot avatar at 3m floats cleanly above head (larger offset than at 30m)
        near_foot = self.K.vertical_offset_px(self.lua.eval('{view_h=1080, scale=1, dist_m=3, on_foot=true}'))
        far_foot = self.K.vertical_offset_px(self.lua.eval('{view_h=1080, scale=1, dist_m=30, on_foot=true}'))
        self.assertGreater(near_foot, far_foot)
        self.assertLessEqual(near_foot, self.K.FOOT_MAX_OFFSET_PX)
        self.assertGreaterEqual(far_foot, self.K.FOOT_MIN_OFFSET_PX)

    def test_distance_formatting_and_near_foot_label(self):
        self.assertEqual(self.K.format_distance(12.4), '12 m')
        self.assertEqual(self.K.format_distance(420), '420 m')
        self.assertEqual(self.K.format_distance(1240), '1.2 km')
        self.assertEqual(self.K.format_distance(24600), '25 km')
        self.assertIsNone(self.K.format_distance(-5))

        # 24 letters, not bytes, and the number behind a name X4 has no letters for stays
        far = '\u73a9' * 20
        self.assertEqual(self.K.clean_name(far + ' (player 2)', 2), far + ' (player 2)')
        self.assertEqual(self.K.clean_name('\u73a9' * 30 + ' (player 2)', 2), '\u73a9' * 24 + ' (player 2)')
        self.assertEqual(self.K.clean_name('x' * 30, 2), 'x' * 24)

        # Standing nearby on foot (< 50 m): crisp name only (no distance clutter)
        plain, colored = self.K.format_label(
            self.lua.eval('{slot=2, name="Nightowl", dist_m=8, on_foot=true}'),
            self.lua.eval('{mode="world", show_distance=true, color_mode="coop"}'),
        )
        self.assertEqual(plain, 'Nightowl')
        self.assertIn('Nightowl', colored)
        self.assertNotIn('8 m', plain)

        # In space at 1.2 km: Name · 1.2 km
        plain_space, _ = self.K.format_label(
            self.lua.eval('{slot=2, name="Nightowl", dist_m=1200, on_foot=false}'),
            self.lua.eval('{mode="world", show_distance=true, color_mode="coop"}'),
        )
        self.assertEqual(plain_space, 'Nightowl · 1.2 km')

        # Fallback name when blank
        plain_fb, _ = self.K.format_label(
            self.lua.eval('{slot=3, name="", dist_m=300, on_foot=false}'),
            self.lua.eval('{mode="world", show_distance=true}'),
        )
        self.assertEqual(plain_fb, 'Player 3 · 300 m')

    def test_coop_vs_factions_color_mapping(self):
        self.assertEqual(self.K.color_mode(self.lua.eval('{company="coop"}')), 'coop')
        self.assertEqual(self.K.color_mode(self.lua.eval('{company="own"}')), 'factions')
        self.assertEqual(self.K.color_mode(self.lua.eval('{native_gate_player_identity_plan={mode="factions"}}')), 'factions')

        # the player's own colour (/color) goes before both sets, the slot's own of the mode where the chat has none
        self.assertEqual(self.K.player_color(2, 'coop').r, self.K.slot_color(2, 'coop').r)
        self.lua.execute('X4LAN_CHAT={color_of=function(k) return k==2 and {r=190,g=110,b=40} or nil end}')
        c = self.K.player_color(2, 'coop')
        self.assertEqual((c.r, c.g, c.b), (190, 110, 40))
        self.assertEqual(self.K.player_color(3, 'factions').r, self.K.slot_color(3, 'factions').r)
        self.lua.execute('X4LAN_CHAT=nil')
        c_coop = self.K.slot_color(2, 'coop')
        c_fact = self.K.slot_color(2, 'factions')
        # Co-op slot 2 is crisp cyan (high g & b), Factions slot 2 is violet (165, 85, 235)
        self.assertGreater(c_coop.g, 200)
        self.assertGreater(c_coop.b, 200)
        self.assertEqual((c_fact.r, c_fact.g, c_fact.b), (165, 85, 235))

    def test_culling_behind_camera_cross_sector_distance_and_local_slot(self):
        tags, bounds = self.lua.eval("""
            X4LAN_NAMETAGS_CORE.layout_world_tags({
                {slot=1, name='Self', sector='100', dist_m=0, screen={x=0, y=0, on_screen=true}},
                {slot=2, name='Visible', sector='100', dist_m=1500, size_m=30, screen={x=100, y=50, on_screen=true}},
                {slot=3, name='BehindCam', sector='100', dist_m=500, size_m=30, screen={x=0, y=0, on_screen=false}},
                {slot=4, name='OtherSector', sector='200', dist_m=500, size_m=30, screen={x=0, y=0, on_screen=true}},
                {slot=5, name='TooFar', sector='100', dist_m=95000, size_m=30, screen={x=0, y=0, on_screen=true}},
                {slot=6, name='FootNearSame', sector='100', container='50', dist_m=4, on_foot=true, screen={x=-80, y=20, on_screen=true}},
                {slot=7, name='FootFarOther', sector='100', container='99', dist_m=400, on_foot=true, screen={x=40, y=20, on_screen=true}},
            }, {
                local_slot=1, local_sector='100', local_container='50',
                view_w=1920, view_h=1080, scale=1, max_dist_m=80000, max_foot_dist_m=250,
            })
        """)
        slots = [tags[i].slot for i in range(1, len(tags) + 1)]
        # Nearest first: slot 6 (4m on foot) then slot 2 (1500m in space); all others culled!
        self.assertEqual(slots, [6, 2])
        self.assertIsNotNone(bounds)
        self.assertGreater(bounds.w, 0)
        self.assertGreater(bounds.h, 0)

    def test_overlap_decluttering_separates_colliding_tags(self):
        tags, _ = self.lua.eval("""
            X4LAN_NAMETAGS_CORE.layout_world_tags({
                {slot=2, name='Nightowl', sector='100', dist_m=200, size_m=25, screen={x=0, y=0, on_screen=true}},
                {slot=3, name='Mara', sector='100', dist_m=210, size_m=25, screen={x=2, y=1, on_screen=true}},
            }, {
                local_slot=1, local_sector='100', view_w=1920, view_h=1080, scale=1,
            })
        """)
        self.assertEqual(len(tags), 2)
        t1, t2 = tags[1], tags[2]
        # Second tag must be nudged cleanly outside t1's vertical span
        non_overlapping = (t2.y + t2.h <= t1.y) or (t2.y >= t1.y + t1.h)
        self.assertTrue(non_overlapping, f'Overlapping tags: t1=({t1.x},{t1.y},{t1.w},{t1.h}) t2=({t2.x},{t2.y},{t2.w},{t2.h})')

    def test_resolve_view_mode_rules(self):
        self.assertEqual(self.K.resolve_view_mode(self.lua.eval('{enabled=true, hud_active=true}')), 'world')
        self.assertEqual(self.K.resolve_view_mode(self.lua.eval('{enabled=false, hud_active=true}')), 'hidden')
        self.assertEqual(self.K.resolve_view_mode(self.lua.eval('{enabled=true, startmenu=true, hud_active=true}')), 'hidden')
        self.assertEqual(self.K.resolve_view_mode(self.lua.eval('{enabled=true, cutscene=true, hud_active=true}')), 'hidden')
        self.assertEqual(self.K.resolve_view_mode(self.lua.eval('{enabled=true, hud_active=false}')), 'hidden')
        self.assertEqual(self.K.resolve_view_mode(self.lua.eval('{enabled=true, fullscreen_menu=true, hud_active=true}')), 'hidden')
        # MapMenu open -> switches cleanly to 'map' mode (even when HUD is inactive behind the map!)
        self.assertEqual(self.K.resolve_view_mode(self.lua.eval('{enabled=true, map_open=true, hud_active=false, show_on_map=true}')), 'map')
        self.assertEqual(self.K.resolve_view_mode(self.lua.eval('{enabled=true, map_open=true, show_on_map=false}')), 'hidden')

    def test_map_row_badge_is_idempotent(self):
        res = self.K.format_map_row_name(
            'Discoverer Vanguard (ABC-123)',
            self.lua.eval('{{slot=2, name="Nightowl", color={r=76, g=232, b=245}}}'),
        )
        self.assertIn('Nightowl', res)
        self.assertIn('Discoverer Vanguard (ABC-123)', res)
        # Calling again never doubles the prefix
        res2 = self.K.format_map_row_name(
            res,
            self.lua.eval('{{slot=2, name="Nightowl", color={r=76, g=232, b=245}}}'),
        )
        self.assertEqual(res2, res)


class RuntimeNametagsTests(unittest.TestCase):
    def test_space_and_on_foot_avatars_render_cleanly_in_transparent_layer0_frame(self):
        env = FakeNametagsEnv()
        env.run("""
            state.sectors['1001'] = 500
            state.sectors['2002'] = 500
            state.sectors['3003'] = 500
            state.sectors['4004'] = 600  -- different sector
            state.stations['3003'] = 7000
            state.local_container = 7000
            state.sizes['2002'] = 32
            state.distances['1001:2002'] = 1520
            state.distances['1001:3003'] = 12
            state.screen['2002'] = {x = 120, y = 40, onScreen = true}
            state.screen['3003'] = {x = -200, y = 10, onScreen = true}
            state.screen['4004'] = {x = 0, y = 0, onScreen = true}

            gate_state.ships[2] = 2002
            gate_state.ships[4] = 4004
            gate_state.foot_places[3] = {container = 7000, x = 1, y = 0, z = 2}

            X4LAN_NAMETAGS.start{cfg = {}, gate = gate, slot = 1, clients = 4, foot_figures = {[3] = 3003}}
            X4LAN_NAMETAGS.update()
        """)
        self.assertTrue(env.g.X4LAN_NAMETAGS.shown)
        self.assertEqual(env.g.X4LAN_NAMETAGS.mode, 'world')
        self.assertEqual(len(env.g.frames_built), 1)
        frame = env.g.frames_built[1]
        # Transparent click-through frame on Layer 0 with playerControls=true, no frame background
        self.assertEqual(frame.properties.layer, 0)
        self.assertFalse(frame.background_set)
        self.assertTrue(frame.properties.playerControls)
        self.assertFalse(frame.properties.enableDefaultInteractions)
        self.assertEqual(env.g.Helper.minimizedMenu, 'KeepMe')
        # Two visible peers: Mara (slot 3, on foot, 12m -> no distance suffix) & Nightowl (slot 2, ship, 1.5 km)
        self.assertEqual(len(frame.tables), 2)
        plains = [env.g.X4LAN_NAMETAGS.last_tags[i].plain for i in range(1, len(env.g.X4LAN_NAMETAGS.last_tags) + 1)]
        self.assertEqual(plains, ['Mara', 'Nightowl · 1.5 km'])
        # Zero extra ffi.cdef calls on subsequent frames
        before_cdefs = env.g.cdef_calls
        env.run("clock = clock + 1; X4LAN_NAMETAGS.update()")
        self.assertEqual(env.g.cdef_calls, before_cdefs)
        # Stationary tags -> signature unchanged -> no redundant frame rebuild!
        self.assertEqual(len(env.g.frames_built), 1)

    def test_on_foot_the_distance_is_measured_from_the_walker_and_not_from_the_stations_centre(self):
        """doorlook-0298q10-a, 31 December: 'A 3.0 km' over a player eight metres away, in a station three kilometres wide."""
        for slot, other, entity in ((1, 2, 9101), (2, 1, 9102)):
            for reading, label in ((8, 'NAME'), (-1, 'NAME \u00b7 3.0 km')):      # X4 gives no distance: the station's, as before
                env = FakeNametagsEnv()
                env.run(f"""
                    state.local_ship, state.local_container, state.local_player = 0, 7000, 9101
                    for _, id in ipairs({{'7000', '3003', '9101', '9102'}}) do state.sectors[id] = 500 end
                    state.stations['3003'] = 7000
                    state.distances['7000:3003'], state.distances['{entity}:3003'] = 3041, {reading}
                    state.screen['3003'] = {{x = -200, y = 10, onScreen = true}}
                    gate_state.entities[1], gate_state.entities[2] = 9101, 9102
                    gate_state.foot_places[{other}] = {{container = 7000, x = 3026, y = -4, z = 321}}
                    X4LAN_NAMETAGS.start{{cfg = {{}}, gate = gate, slot = {slot}, clients = 2, foot_figures = {{[{other}] = 3003}}}}
                    X4LAN_NAMETAGS.update()
                """)
                tags = env.g.X4LAN_NAMETAGS.last_tags
                name = {1: 'HostPilot', 2: 'Nightowl'}[other]
                self.assertEqual([tags[i].plain for i in range(1, len(tags) + 1)], [label.replace('NAME', name)], (slot, reading))

    def test_the_tags_wait_for_x4s_menus_at_rest_and_never_ask_for_the_small_set(self):
        """25 Dec: the tags' frame that asked for X4's small set of menu parts, left alone while the map closed, cost the
        map its tables for good (native_gate_chat.lua X4LAN_VIEW_REST)."""
        env = FakeNametagsEnv()
        env.run("""
            state.sectors['1001'] = 500
            state.sectors['2002'] = 500
            state.distances['1001:2002'] = 800
            state.screen['2002'] = {x = 0, y = 0, onScreen = true}
            gate_state.ships[2] = 2002
            rest, pictures = false, 0
            X4LAN_VIEW_REST = {ours = {X4LanNametags = true}, picture = function() pictures = pictures + 1 end, free = function() return rest end}
            X4LAN_NAMETAGS.start{cfg = {}, gate = gate, slot = 1, clients = 2}
            function step(x) state.screen['2002'].x = x; clock = clock + 0.05; X4LAN_NAMETAGS.update() end
            step(0)
        """)
        tags = env.g.X4LAN_NAMETAGS
        built = lambda: len(env.g.frames_built)
        self.assertEqual((bool(tags.shown), built(), env.g.pictures), (False, 0, 1))
        env.run("rest = true; step(0)")
        self.assertEqual((tags.shown, built()), (True, 1))
        self.assertFalse(env.g.frames_built[1].properties.useMiniWidgetSystem)
        env.run("rest = false; step(100)")             # up: drawn again at any time
        self.assertEqual(built(), 2)
        env.run("state.hud_active = false; step(100)")   # it goes at rest only
        self.assertEqual((tags.shown, env.g.frames_cleared), (True, 0))
        env.run("rest = true; step(100)")
        self.assertEqual((bool(tags.shown), env.g.frames_cleared), (False, 1))
        # beside a menu that takes clicks: twice a second, not with every movement
        env.run("state.hud_active = true; View.menus[1] = {id = 'Helper4', name = 'DockedMenu', numframes = 1}; View.currentFrames = 1; step(0)")
        before = built()
        env.run("for i = 1, 20 do step(i * 10) end")
        self.assertIn(built() - before, (2, 3))
        env.run("View.menus[1].name = 'TopLevelMenu'")
        before = built()
        env.run("for i = 1, 20 do step(i * 10) end")
        self.assertGreater(built() - before, 15)

    def flying(self, cfg='{}', small=True, bar=True):
        """Two ships in sight and X4's top bar in the view, with X4's drawing functions (tests/test_native_gate_chat.py)."""
        env = FakeNametagsEnv()
        env.run(chat_tests.ANARK)
        env.run("""
            state.sectors['1001'], state.sectors['2002'], state.sectors['3003'] = 500, 500, 500
            state.distances['1001:2002'], state.distances['1001:3003'] = 800, 1520
            state.screen['2002'] = {x = 101, y = 40, onScreen = true}
            state.screen['3003'] = {x = -300, y = -60, onScreen = true}
            gate_state.ships[2], gate_state.ships[3] = 2002, 3003
            function step(n) for _ = 1, n or 1 do clock = clock + 0.05; X4LAN_NAMETAGS.update() end end
            logs = {}
            DebugError = function(s) logs[#logs + 1] = s end
            View.unregisterMenu = function(id)
                for i, v in ipairs(View.menus) do
                    if v.id == id then View.currentFrames = View.currentFrames - v.numframes; table.remove(View.menus, i); return end
                end
            end
        """)
        if bar:
            env.run(f"top_bar({'true' if small else 'false'})")
        env.run(f"X4LAN_NAMETAGS.start{{cfg = {cfg}, gate = gate, slot = 1, clients = 3}} step()")
        return env

    def cells(self, env):
        """(text, middle, upper edge) of every tag cell that shows, in Helper's pixels."""
        out = []
        if env.g.x4_slide() != 'miniwidgets':
            return out
        for c in (env.g.X4LAN_NAMETAGS.own.cells or {}).values():
            if c.cell.slide == 'text':
                a, t = c.cell.attributes, c.text.attributes
                out.append((t.textstring, a['position.x'] + t['position.x'] + 960, 540 - a['position.y'] - t['position.y']))
        return out

    def way(self, env):
        tags = env.g.X4LAN_NAMETAGS
        return bool(tags.shown), tags.way, len(env.g.frames_built)

    def test_in_flight_the_tags_stand_without_a_frame_where_the_frames_stood(self):
        """25 Dec, measured: a frame for the tags turned X4's full pool of menu parts on, 6 to 15 ms a step while another
        player was in sight."""
        env, old = self.flying(), self.flying('{native_gate_nametags = {own_cells = false}}')
        self.assertEqual((self.way(env), self.way(old)), ((True, 'own', 0), (True, 'frame', 1)))
        self.assertEqual((env.g.x4_slide(), old.g.x4_slide()), ('miniwidgets', 'widgets'))
        frame = old.g.frames_built[1]
        rows = []
        for table in frame.tables.values():
            cell = table.rows[1].cells[1]
            x, y = frame.properties.x + table.props.x, frame.properties.y + table.props.y
            rows.append((cell.text, x + table.props.width / 2 + 2, y))    # 2: half of the text's margin of 5, never half a pixel
        self.assertEqual(self.cells(env), rows)
        self.assertEqual(len(rows), 2)
        text, props = env.g.X4LAN_NAMETAGS.own.cells[1].text.attributes, frame.tables[1].rows[1].cells[1].props
        self.assertEqual((text.font, text.size, text.horzalign, text.wordwrap), (props.font, props.fontsize, 1, False))
        self.assertEqual((text['textcolor.r'], text['textcolor.g'], text['textcolor.b'], text.opacity),
                         (props.color.r, props.color.g, props.color.b, props.color.a))
        self.assertAlmostEqual(text.boxwidth, (frame.tables[1].props.width - 5) / 880)
        self.assertEqual([line for line in env.g.logs.values() if 'NAMETAGS_WAY' in line],
                         ['[X4LAN] NAMETAGS_WAY way=own pool=small mode=world tags=2'])
        # nothing moved: nothing is written; one ship moved: its place alone
        before = (env.g.writes, env.g.slide_calls)
        env.run('step(100)')
        self.assertEqual((env.g.writes, env.g.slide_calls), before)
        env.run("state.screen['2002'].x = 111; step()")
        self.assertEqual((env.g.writes, env.g.slide_calls), (before[0] + 1, before[1]))
        env.run("state.screen['2002'].y = 60; state.distances['1001:2002'] = 900; step()")
        self.assertEqual(env.g.writes, before[0] + 3)
        self.assertIn('900 m', self.cells(env)[0][0])
        self.assertEqual((env.g.late_slides, self.way(env)), (0, (True, 'own', 0)))

    def test_a_tag_in_a_frame_fits_its_table_at_every_ui_scale(self):
        """30 Dec, two players' logs: 'Vertical space left (36) ... required min height: 72' at every tag beside the open
        map (24 and 32 on the other PC): the tag's height, scaled already, was scaled once more, and X4 left the tag out."""
        for scale in (1, 4 / 3, 2):
            with self.subTest(scale=scale):
                env = self.flying('{native_gate_nametags = {own_cells = false}}')
                env.run(f"""
                    Helper.uiScale = {scale}
                    Helper.scaleX = function(x, on) return math.floor((on ~= false and x * Helper.uiScale or x) + 0.5) end
                    Helper.scaleFont = function(_, size) return math.ceil(size * Helper.uiScale) end
                    state.distances['1001:2002'] = 900
                    step(40)
                """)
                frame = env.g.frames_built[len(env.g.frames_built)]
                tags = env.g.X4LAN_NAMETAGS.last_tags
                self.assertEqual(len(frame.tables), 2)
                for i in (1, 2):
                    table, props = frame.tables[i], frame.tables[i].rows[1].cells[1].props
                    needed = props.minRowHeight * (1 if props.scaling is False else scale)
                    self.assertLessEqual(needed, frame.properties.height - table.props.y)
                    self.assertEqual(needed, tags[i].h)
                    self.assertEqual(props.fontsize, math.ceil(tags[i].fontsize * scale))

    def test_a_ship_out_of_sight_takes_its_cell_along_and_so_do_the_switches(self):
        env = self.flying()
        env.run("state.screen['3003'].onScreen = false; step()")
        self.assertEqual([c[0] for c in self.cells(env)], [env.g.X4LAN_NAMETAGS.last_tags[1].colored])
        env.run("state.screen['3003'].onScreen = true; step()")
        self.assertEqual(len(self.cells(env)), 2)
        for off, on in (("state.screen['2002'].onScreen, state.screen['3003'].onScreen = false, false",
                         "state.screen['2002'].onScreen, state.screen['3003'].onScreen = true, true"),
                        ("X4LAN_NAMETAGS.toggle('off')", "X4LAN_NAMETAGS.toggle('on')"),
                        ("state.hud_active = false", "state.hud_active = true"),
                        ("state.cutscene = true; state.fs_any = true", "state.cutscene = false; state.fs_any = false")):
            env.run(off + '; step(3)')
            self.assertEqual((self.cells(env), bool(env.g.X4LAN_NAMETAGS.shown)), ([], False), off)
            writes = env.g.writes
            env.run('step(50)')
            self.assertEqual(env.g.writes, writes)
            env.run(on + '; step(3)')
            self.assertEqual((len(self.cells(env)), self.way(env)), (2, (True, 'own', 0)), on)
        self.assertEqual((env.g.late_slides, env.g.frames_cleared), (0, 0))

    def test_a_menu_or_a_help_box_takes_the_tags_into_the_frame_and_gives_them_back(self):
        env = self.flying()
        for _ in range(3):
            env.run("View.registerMenu('Helper6', 'Helper', nil, nil, {[6] = true}, 'HelpTextMenu', {}); local n = #frames_built; step(3); made = #frames_built - n")
            self.assertEqual((env.g.X4LAN_NAMETAGS.way, env.g.made, self.cells(env)), ('frame', 1, []))
            self.assertEqual([c.text.attributes.textstring for c in env.g.X4LAN_NAMETAGS.own.cells.values()], ['', ''])
            env.run("View.unregisterMenu('Helper6'); step(3)")
            self.assertEqual((env.g.X4LAN_NAMETAGS.way, len(self.cells(env)), env.g.x4_slide()), ('own', 2, 'miniwidgets'))
        self.assertEqual((env.g.late_slides, env.g.frames_cleared), (0, 3))
        # The frame stays while X4's menus are not at rest: no cells beside it.
        env.run("View.registerMenu('Helper6', 'Helper', nil, nil, {[6] = true}, 'HelpTextMenu', {}); step(2)")
        env.run("X4LAN_VIEW_REST = {ours = {X4LanNametags = true}, picture = function() end, free = function() return rest end}; View.unregisterMenu('Helper6'); step(3)")
        self.assertEqual((env.g.X4LAN_NAMETAGS.way, self.cells(env)), ('frame', []))
        env.run('rest = true; step(3)')
        self.assertEqual((env.g.X4LAN_NAMETAGS.way, len(self.cells(env))), ('own', 2))

    def test_a_ship_that_goes_while_the_small_pool_is_away_leaves_no_name_behind(self):
        env = self.flying()
        texts = lambda: [c.text.attributes.textstring for c in env.g.X4LAN_NAMETAGS.own.cells.values()]
        env.run("stuck = true; step(3); state.screen['3003'].onScreen = false; step(3); stuck = false; step(3)")
        self.assertEqual((len(self.cells(env)), texts()[1]), (1, ''))
        env.run("X4LAN_NAMETAGS.toggle('off'); step(3)")
        self.assertEqual((self.cells(env), texts()), ([], ['', '']))
        env.run("X4LAN_NAMETAGS.toggle('on'); state.screen['3003'].onScreen = true; step(3); stuck = true; step(3); X4LAN_NAMETAGS.toggle('off'); stuck = false; step(3)")
        self.assertEqual((texts(), env.g.late_slides), (['', ''], 0))   # emptied while the pool was away: nothing to be seen

    def test_the_chats_lines_and_the_tags_do_not_keep_each_other_in_their_frames(self):
        env = self.flying()
        both = '''
            X4LAN_CHAT = {MENU_NAME = 'X4LanChat', shown = 'hud', own = {}, section = X4LAN_CHAT and X4LAN_CHAT.section}
            View.registerMenu('Helper4', 'Helper', nil, nil, {[4] = true}, 'DockedMenu', {})
            View.registerMenu('Helper3', 'Helper', nil, nil, {[3] = true}, 'X4LanChat', {})
            step(3)
            was = X4LAN_NAMETAGS.way
            View.unregisterMenu('Helper4')
            step(3)'''
        env.run(both)
        self.assertEqual((env.g.was, env.g.X4LAN_NAMETAGS.way), ('frame', 'own'))   # the tags go first ...
        env.run("View.unregisterMenu('Helper3'); step(3)")                              # ... and the lines behind them
        self.assertEqual((len(self.cells(env)), env.g.x4_slide()), (2, 'miniwidgets'))
        for held in ("X4LAN_CHAT.shown = 'input'", 'X4LAN_CHAT.own.no = true', 'X4LAN_CHAT.own.off = true'):
            env.run(both + f"; {held}; X4LAN_NAMETAGS.toggle('off'); X4LAN_NAMETAGS.toggle('on'); step(3)")
            self.assertEqual(env.g.X4LAN_NAMETAGS.way, 'frame', held)                   # an open box, a frame that stays: full

    def test_without_the_small_pool_the_tags_are_the_frame(self):
        self.assertEqual(self.way(self.flying(bar=False)), (True, 'frame', 1))      # on foot: no menu, X4 draws no panel
        self.assertEqual(self.way(self.flying(small=False)), (True, 'frame', 1))
        env = self.flying(bar=False)
        env.run("clone = function() error('no such element') end; X4LAN_NAMETAGS.hide(); top_bar(true); step(4)")
        self.assertEqual(self.way(env)[:2], (True, 'frame'))
        env.run('step(50)')
        off = [line for line in env.g.logs.values() if 'NAMETAGS_OWN off' in line]
        self.assertEqual(len(off), 1)
        self.assertIn('no such element', off[0])
        env = self.flying()
        env.run('stuck = true; step(130)')                                            # the panel does not do as the view says
        self.assertEqual(self.way(env), (True, 'frame', 1))
        self.assertTrue(any('NAMETAGS_OWN off why=the small pool stays off' in line for line in env.g.logs.values()))

    def test_hides_on_hud_hide_startmenu_and_non_map_fullscreen_menus(self):
        env = FakeNametagsEnv()
        env.run("""
            state.sectors['1001'] = 500
            state.sectors['2002'] = 500
            state.distances['1001:2002'] = 800
            state.screen['2002'] = {x = 0, y = 0, onScreen = true}
            gate_state.ships[2] = 2002
            X4LAN_NAMETAGS.start{cfg = {}, gate = gate, slot = 1, clients = 2}
            X4LAN_NAMETAGS.update()
        """)
        self.assertTrue(env.g.X4LAN_NAMETAGS.shown)

        # HUD-hide (Shift+H -> IsHUDActive() == false) hides nametags
        env.run("state.hud_active = false; clock = clock + 1; X4LAN_NAMETAGS.update()")
        self.assertFalse(bool(env.g.X4LAN_NAMETAGS.shown))
        self.assertEqual(env.g.X4LAN_NAMETAGS.mode, 'hidden')

        # HUD back on -> reappears
        env.run("state.hud_active = true; clock = clock + 1; X4LAN_NAMETAGS.update()")
        self.assertTrue(bool(env.g.X4LAN_NAMETAGS.shown))

        # Fullscreen non-map menu (e.g. Encyclopedia / Player Info / Station Build) -> hides
        env.run("state.fs_any = true; clock = clock + 1; X4LAN_NAMETAGS.update()")
        self.assertFalse(bool(env.g.X4LAN_NAMETAGS.shown))

        # Start menu -> hides
        env.run("state.fs_any = false; state.startmenu = true; clock = clock + 1; X4LAN_NAMETAGS.update()")
        self.assertFalse(bool(env.g.X4LAN_NAMETAGS.shown))

        # onHUDRenderStateChanged(false) immediately hides
        env.run("state.startmenu = false; clock = clock + 1; X4LAN_NAMETAGS.update()")
        self.assertTrue(bool(env.g.X4LAN_NAMETAGS.shown))
        env.run("events['onHUDRenderStateChanged'](nil, false)")
        self.assertFalse(bool(env.g.X4LAN_NAMETAGS.shown))

    def test_map_menu_row_badges_and_holomap_tags_for_ships_and_walking_stations(self):
        env = FakeNametagsEnv()
        env.run("""
            state.sectors['1001'] = 500
            state.sectors['2002'] = 500
            state.sectors['3003'] = 600
            state.sectors['7000'] = 600
            state.stations['3003'] = 7000
            state.names['500'] = 'Argon Prime'
            state.names['600'] = 'Second Contact'
            state.names['2002'] = 'Discoverer Vanguard (ABC-123)'
            state.names['7000'] = 'Argon Wharf (XYZ-789)'
            gate_state.ships[2] = 2002
            gate_state.foot_places[3] = {container = 7000, x = 1, y = 0, z = 2}

            X4LAN_NAMETAGS.start{cfg = {company = 'own'}, gate = gate, slot = 1, clients = 3, foot_figures = {[3] = 3003}}
            MapMenu.shown = true
            MapMenu.holomap = 9999
            state.fs_any = true
            state.fs_map = true
            state.hud_active = false
            X4LAN_NAMETAGS.update()
        """)
        self.assertEqual(env.g.X4LAN_NAMETAGS.mode, 'map')
        # Owner, 31 Dec: the map shows no text of where the players are. The row under its top bar ("Nightowl · Argon Prime",
        # "Mara · Second Contact · On Foot") was that and nothing else, so with nothing under the mouse there is no tag at all.
        self.assertFalse(bool(env.g.X4LAN_NAMETAGS.shown))
        self.assertEqual(len(env.g.X4LAN_NAMETAGS.last_tags), 0)

        # Presentation-only MapMenu.getContainerNameAndColors badges for remote ship AND station where player walks!
        ship_row = env.run("return (MapMenu.getContainerNameAndColors(2002))")
        station_row = env.run("return (MapMenu.getContainerNameAndColors(7000))")
        self.assertIn('Nightowl', ship_row)
        self.assertIn('Discoverer Vanguard (ABC-123)', ship_row)
        self.assertIn('Mara', station_row)
        self.assertIn('Argon Wharf (XYZ-789)', station_row)
        # Underlying mock simulation name was NEVER mutated!
        self.assertEqual(env.run("return state.names['2002']"), 'Discoverer Vanguard (ABC-123)')
        self.assertEqual(env.run("return state.names['7000']"), 'Argon Wharf (XYZ-789)')

        def plains():
            tags = env.g.X4LAN_NAMETAGS.last_tags
            return [tags[i].plain for i in range(1, len(tags) + 1)]

        # The ship or station under the mouse: the player's name alone, no sector and no 'On Foot'.
        env.run("state.picked_map, state.mouse_x, state.mouse_y = 7000, 100, 50; clock = clock + 1; X4LAN_NAMETAGS.update()")
        self.assertEqual(plains(), ['Mara'])
        env.run("state.picked_map = 0; clock = clock + 1; X4LAN_NAMETAGS.update()")
        self.assertEqual(plains(), [])
        self.assertFalse(bool(env.g.X4LAN_NAMETAGS.shown))

        # The old row, for tests only.
        env.run("X4LAN_NAMETAGS.start{cfg = {company = 'own', native_gate_nametags = {map_bar = true}}, gate = gate, slot = 1, "
                "clients = 3, foot_figures = {[3] = 3003}}; clock = clock + 1; X4LAN_NAMETAGS.update()")
        self.assertEqual(plains(), ['Nightowl · Argon Prime', 'Mara · Second Contact · On Foot'])

        # When gate.holomap_project is available, tags pin directly to exact 3D holomap icon positions!
        env.run("""
            gate.holomap_project = function(holo, target)
                if target == 2002 then return 640, 420, true end
                if target == 7000 then return 1120, 560, true end
                return 0, 0, false
            end
            clock = clock + 1
            X4LAN_NAMETAGS.update()
        """)
        tags = env.g.X4LAN_NAMETAGS.last_tags
        self.assertEqual(len(tags), 2)
        self.assertEqual(tags[1].kind, 'map_pin')
        self.assertEqual(tags[2].kind, 'map_pin')
        self.assertEqual(plains(), ['Nightowl', 'Mara'])
        self.assertLess(tags[1].y, 420)   # floats cleanly above map icon at y=420
        self.assertLess(tags[2].y, 560)   # floats cleanly above station icon at y=560

    def test_config_opt_out_and_live_chat_nametags_toggle(self):
        # Opt-out via cfg.native_gate_nametags = false starts disabled
        env = FakeNametagsEnv()
        env.run("""
            state.sectors['1001'] = 500
            state.sectors['2002'] = 500
            state.screen['2002'] = {x = 0, y = 0, onScreen = true}
            gate_state.ships[2] = 2002
            X4LAN_NAMETAGS.start{cfg = {native_gate_nametags = false}, gate = gate, slot = 1, clients = 2}
            X4LAN_NAMETAGS.update()
        """)
        self.assertFalse(bool(env.g.X4LAN_NAMETAGS.enabled))
        self.assertFalse(bool(env.g.X4LAN_NAMETAGS.shown))

        # Wire live X4LAN_CHAT /nametags command in FakeX4
        x = chat_tests.FakeX4(self)
        x.lua.execute(CORE_LUA)
        x.lua.execute(MOD_LUA)
        x.run("X4LAN_NAMETAGS.start{cfg = {}, gate = {}, slot = 1, clients = 2}")
        self.assertTrue(bool(x.g.X4LAN_NAMETAGS.enabled))

        ok, why = x.run("return X4LAN_CHAT.submit('/nametags off')")
        self.assertTrue(ok)
        self.assertEqual(why, 'nametags')
        self.assertFalse(bool(x.g.X4LAN_NAMETAGS.enabled))

        ok2, _ = x.run("return X4LAN_CHAT.submit('/nametags')")
        self.assertTrue(ok2)
        self.assertTrue(bool(x.g.X4LAN_NAMETAGS.enabled))

        ok3, _ = x.run("return X4LAN_CHAT.submit('/nametags map')")
        self.assertTrue(ok3)
        self.assertFalse(bool(x.g.X4LAN_NAMETAGS.show_on_map))
        self.assertFalse(bool(x.g.X4LAN_NAMETAGS.map_bar))      # no command brings the row of places back

        ok4, why4 = x.run("return X4LAN_CHAT.submit('/nametags bogus')")
        self.assertFalse(ok4)
        self.assertEqual(why4, 'nametags_arg')

    def test_view_max_frames_yield_and_headless_linux_noop(self):
        # Yield cleanly when View.registerMenu needs all View.maxFrames
        env = FakeNametagsEnv()
        env.run("""
            state.sectors['1001'] = 500
            state.sectors['2002'] = 500
            state.screen['2002'] = {x = 0, y = 0, onScreen = true}
            gate_state.ships[2] = 2002
            X4LAN_NAMETAGS.start{cfg = {}, gate = gate, slot = 1, clients = 2}
            X4LAN_NAMETAGS.update()
        """)
        self.assertTrue(bool(env.g.X4LAN_NAMETAGS.shown))
        # Another menu asks for 5 frames (View.maxFrames = 5) -> nametags must yield Layer 0 immediately!
        env.run("View.registerMenu('BigMenu', 'Helper', nil, nil, {1, 2, 3, 4, 5}, 'BigMenu', {})")
        self.assertFalse(bool(env.g.X4LAN_NAMETAGS.shown))

        # Headless Linux (no Helper table) -> clean no-op, zero errors
        headless = FakeNametagsEnv(headless=True)
        headless.run("""
            X4LAN_NAMETAGS.start{cfg = {}, gate = gate, slot = 1, clients = 2}
            X4LAN_NAMETAGS.update()
        """)
        self.assertFalse(bool(headless.g.X4LAN_NAMETAGS.shown))
        self.assertEqual(headless.g.X4LAN_NAMETAGS.frames, 1)


class PackagingAndConstraintsTests(unittest.TestCase):
    def test_shipped_in_default_ui_files_in_load_order(self):
        ui = defaults.UI_FILES
        self.assertIn('ui/native_gate_nametags_core.lua', ui)
        self.assertIn('ui/native_gate_nametags.lua', ui)
        self.assertLess(ui.index('ui/native_gate_nametags_core.lua'), ui.index('ui/native_gate_nametags.lua'))

    def test_lobby_and_nametags_compile_under_luajit_200_local_limit(self):
        lua = LuaRuntime()
        compile_fn = lua.eval('function(s, n) local f, e = loadstring(s, n) if f then return "ok" end return e end')
        for fname in ('native_gate_lobby.lua', 'native_gate_nametags_core.lua', 'native_gate_nametags.lua'):
            text = (DEV / fname).read_text(encoding='utf-8')
            self.assertEqual(compile_fn(text, '@' + fname), 'ok', fname)
        # Nametags files stay tiny and modular (well under 50 locals each)
        for fname in ('native_gate_nametags_core.lua', 'native_gate_nametags.lua'):
            text = (DEV / fname).read_text(encoding='utf-8')
            top_locals = sum(1 for line in text.splitlines() if re.match(r'^local\s+', line))
            self.assertLessEqual(top_locals, 50, fname)


if __name__ == '__main__':
    unittest.main()
