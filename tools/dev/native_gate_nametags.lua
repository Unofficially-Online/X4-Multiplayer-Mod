-- Floating Minecraft-style player nametags (native_gate_nametags, ON BY DEFAULT):
-- 100% PRESENTATION-ONLY — ZERO lockstep / simulation / RNG / world_hash impact!
--
-- Renders crisp floating player nametags across ALL THREE player views:
--   1. In space (ships & spacesuits): floated cleanly above each remote player's hull in the same sector,
--      projected via X4's built-in ffi.C.GetComponentScreenPosition (exact active camera, zero native hooks).
--   2. On foot (inside stations & ship interiors): floated right above each remote player's walking avatar head.
--   3. In X4's in-game Map (MapMenu): presentation-only [PlayerName] badges in MapMenu's object/property lists
--      (via MapMenu.getContainerNameAndColors, never mutating simulation names) and the name above the ship or station
--      under the mouse. No text says where a player is; the old row that did: native_gate_nametags={map_bar=true}, tests only.
--
-- Respects HUD visibility (IsHUDActive), start menu (IsStartmenu), cutscenes (IsFullscreenCutsceneActive),
-- non-map fullscreen menus (Encyclopedia, Player Info, Station Build, Options), and View.maxFrames yielding.
-- Cleanly no-ops on headless Linux (no Helper / FFI). Live toggle via /nametags in chat.
X4LAN_NAMETAGS = X4LAN_NAMETAGS or {}
local M = X4LAN_NAMETAGS

M.LAYER = 0                     -- Layer 0: free during gameplay (only ego_debuglog uses it); draws over 3D world & MapMenu
M.MENU_NAME = 'X4LanNametags'
M.VIEW_TYPE = 'nametags'
M.FONT = 'Zekton bold'
M.STATUS_S = 60

local function core()
  return X4LAN_NAMETAGS_CORE
end

local function log(text)
  if type(DebugError) == 'function' then
    pcall(DebugError, '[X4LAN] ' .. tostring(text))
  end
end

function M.now()
  if type(M.clock) == 'function' then
    return M.clock()
  end
  if type(GetCurRealTime) == 'function' then
    local ok, t = pcall(GetCurRealTime)
    if ok and type(t) == 'number' then return t end
  end
  if type(getElapsedTime) == 'function' then
    local ok, t = pcall(getElapsedTime)
    if ok and type(t) == 'number' then return t end
  end
  return 0
end

-- One-time LuaJIT FFI setup (NEVER call require('ffi') or ffi.cdef per frame: see syncview.lua:1742).
function M.ffi_lib()
  if M.ffi == nil then
    local ok, f = pcall(require, 'ffi')
    M.ffi = (ok and type(f) == 'table') and f or false
  end
  if M.ffi and not M.declared then
    M.declared = true
    local defs = {
      'typedef uint64_t UniverseID;',
      'typedef struct { float x; float y; bool onScreen; } X4LAN_NT_ScreenPos;',
      'X4LAN_NT_ScreenPos GetComponentScreenPosition(const UniverseID componentid, const uint32_t iconsizeonscreen, const uint32_t iconsizeoffscreen);',
      'float GetComponentCollidableSize(UniverseID componentid);',
      'float GetDistanceBetween(UniverseID component1id, UniverseID component2id);',
      'UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);',
      'bool IsComponentClass(UniverseID componentid, const char* classname);',
      'bool IsComponentOperational(UniverseID componentid);',
      'bool IsHUDActive(void);',
      'bool IsStartmenu(void);',
      'bool IsFullscreenMenuDisplayed(bool anymenu, const char* menuname);',
      'bool IsFullscreenCutsceneActive(void);',
      'float GetTextWidth(const char*const text, const char*const fontname, const float fontsize);',
      'UniverseID GetPickedMapComponent(UniverseID holomapid);',
      'UniverseID GetPlayerOccupiedShipID(void);',
      'UniverseID GetPlayerContainerID(void);',
      'UniverseID GetPlayerID(void);',
    }
    for _, line in ipairs(defs) do
      pcall(M.ffi.cdef, line)
    end
  end
  return M.ffi or nil
end

local function C_call(name, ...)
  local f = M.ffi_lib()
  if not (f and f.C) then return false, nil end
  local args = {...}
  return pcall(function() return f.C[name](unpack(args)) end)
end

local function is_nonzero_id(id)
  if id == nil or id == false or id == 0 or id == '' or id == '0' then
    return false
  end
  local n = tonumber(id)
  if n ~= nil then
    return n ~= 0
  end
  local s = tostring(id):gsub('ULL$', ''):gsub('LL$', '')
  return s ~= '' and s ~= '0' and s ~= '0x0'
end

local function id_key(id)
  if not is_nonzero_id(id) then return nil end
  if type(id) == 'number' then
    return string.format('%.0f', id)
  end
  local s = tostring(id):gsub('ULL$', ''):gsub('LL$', '')
  return s:match('^%d+$') and s or nil
end

local function to_u64(id)
  if not is_nonzero_id(id) then return nil end
  local f = M.ffi_lib()
  if type(id) == 'cdata' then return id end
  local key = id_key(id)
  if not key then
    if type(ConvertIDTo64Bit) == 'function' then
      local ok, c = pcall(ConvertIDTo64Bit, id)
      if ok and is_nonzero_id(c) then
        if type(c) == 'cdata' then return c end
        key = id_key(c)
      end
    end
    if not key then return nil end
  end
  if type(ConvertStringTo64Bit) == 'function' then
    local ok, c = pcall(ConvertStringTo64Bit, key)
    if ok and is_nonzero_id(c) then return c end
  end
  if f and type(f.new) == 'function' then
    local ok, c = pcall(f.new, 'UniverseID', tonumber(key) or 0)
    if ok and is_nonzero_id(c) then return c end
  end
  return tonumber(key)
end

local function to_lua_id(raw)
  local key = id_key(raw)
  if not key then return nil end
  if type(ConvertStringToLuaID) == 'function' then
    local ok, lid = pcall(ConvertStringToLuaID, key)
    if ok and is_nonzero_id(lid) then return lid end
  end
  return raw
end

local function comp_prop(raw_id, prop)
  if type(GetComponentData) ~= 'function' then return nil end
  local lid = to_lua_id(raw_id)
  if not lid then return nil end
  local ok, val = pcall(GetComponentData, lid, prop)
  return ok and val or nil
end

local function is_operational(id)
  local u = to_u64(id)
  if not u then return false end
  local ok, op = C_call('IsComponentOperational', u)
  if ok and type(op) == 'boolean' then return op end
  return true
end

local function context_of(id, class_name, include_self)
  local u = to_u64(id)
  if not u then return nil end
  local ok, ctx = C_call('GetContextByClass', u, class_name, include_self == true)
  if ok and is_nonzero_id(ctx) then return ctx end
  return nil
end

local function is_class(id, class_name)
  local u = to_u64(id)
  if not u then return false end
  local ok, res = C_call('IsComponentClass', u, class_name)
  return ok and res == true
end

-- ---- Menu & HUD Visibility -----------------------------------------------------------------------------------------

local NON_HUD_MENUS = {
  OptionsMenu = true,
  StartMenu = true,
  EncyclopediaMenu = true,
  PlayerInfoMenu = true,
  StationConfigurationMenu = true,
  StationOverviewMenu = true,
  ShipConfigurationMenu = true,
  ResearchMenu = true,
  DiplomacyMenu = true,
  TerraformingMenu = true,
  TransactionLogMenu = true,
  TimelineMenu = true,
  ScenarioSelectionMenu = true,
  ScenarioDebriefingMenu = true,
  HelpMenu = true,
  TradeMenu = true,
  TraderInventoryMenu = true,
  CraftingMenu = true,
}

function M.find_map_menu()
  if type(Menus) == 'table' then
    for _, m in ipairs(Menus) do
      if type(m) == 'table' and m.name == 'MapMenu' then
        return m
      end
    end
  end
  return nil
end

function M.read_ui_state()
  local map_menu = M.find_map_menu()
  local map_open = type(map_menu) == 'table' and map_menu.shown == true

  local ok_sm, startmenu = C_call('IsStartmenu')
  local ok_cs, cutscene = C_call('IsFullscreenCutsceneActive')
  local ok_hud, hud_active = C_call('IsHUDActive')
  local ok_fs, fs_any = C_call('IsFullscreenMenuDisplayed', true, '')
  local ok_map, fs_map = C_call('IsFullscreenMenuDisplayed', false, 'MapMenu')

  if ok_map and fs_map == true then
    map_open = true
  end

  local fullscreen_other = false
  if ok_fs and fs_any == true and not map_open then
    fullscreen_other = true
  end
  if not fullscreen_other and type(Menus) == 'table' then
    for _, m in ipairs(Menus) do
      if type(m) == 'table' and m.shown == true and NON_HUD_MENUS[m.name] then
        fullscreen_other = true
        break
      end
    end
  end

  local hud = true
  if ok_hud and type(hud_active) == 'boolean' then
    hud = hud_active
  elseif M.hud_event_state ~= nil then
    hud = M.hud_event_state == true
  end

  return {
    enabled = M.enabled == true,
    show_on_map = M.show_on_map ~= false,
    startmenu = ok_sm and startmenu == true or false,
    cutscene = ok_cs and cutscene == true or false,
    hud_active = hud,
    map_open = map_open,
    map_menu = map_menu,
    fullscreen_menu = fullscreen_other,
  }
end

-- ---- Peer Discovery (100% read-only) -------------------------------------------------------------------------------

function M.slot_name(slot)
  local chat = X4LAN_CHAT
  if type(chat) == 'table' and type(chat.section) == 'table' and type(chat.section.name_of) == 'function' then
    local ok, n = pcall(chat.section.shown or chat.section.name_of, slot)
    if ok and type(n) == 'string' and n ~= '' then
      return n
    end
  end
  return 'Player ' .. tostring(slot)
end

function M.local_context()
  local ship, container, player
  local ok_s, s = C_call('GetPlayerOccupiedShipID')
  if ok_s and is_nonzero_id(s) then ship = s end
  local ok_c, c = C_call('GetPlayerContainerID')
  if ok_c and is_nonzero_id(c) then container = c end
  local ok_p, p = C_call('GetPlayerID')
  if ok_p and is_nonzero_id(p) then player = p end

  local anchor = ship or container or player
  if not anchor and M.gate and type(M.gate.pilot_ship) == 'function' and M.slot then
    local ok, ps = pcall(M.gate.pilot_ship, M.slot)
    if ok and is_nonzero_id(ps) then anchor = ps end
  end
  local sector = anchor and context_of(anchor, 'sector', true) or nil
  local host = container or (anchor and (context_of(anchor, 'station', true) or context_of(anchor, 'ship', true))) or nil
  -- On foot a distance is measured from the walker: a station's own place is its centre, up to kilometres away. X4's player
  -- object is player 1's on every PC; the gate knows this PC's own.
  local walker
  if not ship and M.gate and type(M.gate.ui_inventory_player) == 'function' then
    local ok, e = pcall(M.gate.ui_inventory_player, tonumber(M.slot) or 1)
    if ok and is_nonzero_id(e) then walker = e end
  end
  return {
    anchor = anchor,
    walker = walker,
    sector = id_key(sector),
    container = id_key(host),
  }
end

local function distance_to(local_ctx, id)
  for _, from in ipairs({local_ctx.walker or local_ctx.anchor, local_ctx.anchor}) do
    local ok, d = C_call('GetDistanceBetween', to_u64(from), to_u64(id))
    if ok and type(d) == 'number' and d >= 0 then return d end
  end
end

local function peer_is_walking(slot, fig_id, fig_container, pilot_ship)
  if not is_nonzero_id(fig_id) or not is_operational(fig_id) then
    return false
  end
  local g = M.gate
  if g and type(g.pilot_foot_place) == 'function' and is_nonzero_id(fig_container) then
    local ck = tonumber(id_key(fig_container))
    if ck then
      local ok, x = pcall(g.pilot_foot_place, slot, ck)
      if ok and x ~= nil then
        return true
      end
    end
  end
  -- Fallback when pilot_foot_place is unavailable: operational avatar while not occupying a ship.
  return not is_nonzero_id(pilot_ship)
end

-- Gather remote peers for world or map presentation; also refreshes M.map_container_peers for MapMenu row badges.
function M.collect_peers(view_mode, local_ctx, ui_state)
  local K = core()
  local g = M.gate
  local n = tonumber(M.clients) or 0
  local own = tonumber(M.slot) or 1
  local peers = {}
  local map_rows = {}
  local color_mode = K.color_mode(M.cfg)
  local map_menu = ui_state and ui_state.map_menu or nil
  local holomap = (type(map_menu) == 'table' and is_nonzero_id(map_menu.holomap)) and map_menu.holomap or nil
  local picked_key = nil
  if view_mode == 'map' and holomap then
    local ok_pk, pk = C_call('GetPickedMapComponent', to_u64(holomap))
    if ok_pk and is_nonzero_id(pk) then picked_key = id_key(pk) end
  end

  local function register_map_row(container_id, slot, name, accent)
    local key = id_key(container_id)
    if not key then return end
    local bucket = map_rows[key]
    if not bucket then
      bucket = {}
      map_rows[key] = bucket
    end
    bucket[#bucket + 1] = {slot = slot, name = name, color = accent}
  end

  for k = 1, n do
    if k ~= own then
      local ship_id, entity_id, fig_id
      if g and type(g.pilot_ship) == 'function' then
        local ok, sid = pcall(g.pilot_ship, k)
        if ok and is_nonzero_id(sid) then ship_id = sid end
      end
      if g and type(g.ui_inventory_player) == 'function' then
        local ok, eid = pcall(g.ui_inventory_player, k)
        if ok and is_nonzero_id(eid) then entity_id = eid end
      end
      if type(M.foot_figures) == 'table' and is_nonzero_id(M.foot_figures[k]) then
        fig_id = M.foot_figures[k]
      end

      -- Determine host container if figure or player entity is standing on a station/ship.
      local fig_container
      if is_nonzero_id(fig_id) then
        fig_container = context_of(fig_id, 'station', false) or context_of(fig_id, 'ship', false)
      end
      if not is_nonzero_id(fig_container) and is_nonzero_id(entity_id) then
        fig_container = context_of(entity_id, 'station', false) or context_of(entity_id, 'ship', false)
      end

      local walking = peer_is_walking(k, fig_id, fig_container, ship_id)
      local ship_ok = is_nonzero_id(ship_id) and is_operational(ship_id)
      local name = M.slot_name(k)
      local accent = K.player_color(k, color_mode)

      -- MapMenu row badge ownership: label both active ship and any station/ship the player walks on.
      if ship_ok then
        register_map_row(ship_id, k, name, accent)
      end
      if walking and is_nonzero_id(fig_container) then
        register_map_row(fig_container, k, name, accent)
      end

      local target_id, on_foot, on_container, spacesuit = nil, false, false, false
      if view_mode == 'map' then
        if walking and is_nonzero_id(fig_container) then
          target_id, on_foot, on_container = fig_container, true, true
        elseif ship_ok then
          target_id, spacesuit = ship_id, is_class(ship_id, 'spacesuit')
        elseif is_nonzero_id(fig_container) then
          target_id, on_foot, on_container = fig_container, true, true
        end
      else
        if walking then
          on_foot = true
          local fig_dist = distance_to(local_ctx, fig_id)
          local same_c = local_ctx.container ~= nil and id_key(fig_container) == local_ctx.container
          if same_c or (fig_dist ~= nil and fig_dist <= (M.max_foot_dist_m or K.MAX_FOOT_DIST_M)) then
            target_id = fig_id
          elseif is_nonzero_id(fig_container) and is_operational(fig_container) then
            target_id, on_container = fig_container, true
          elseif ship_ok then
            target_id, on_container = ship_id, true
          end
        elseif ship_ok then
          target_id = ship_id
          spacesuit = is_class(ship_id, 'spacesuit')
        elseif is_nonzero_id(entity_id) then
          local inside_ship = context_of(entity_id, 'ship', false)
          if is_nonzero_id(inside_ship) and is_operational(inside_ship) then
            target_id = inside_ship
            spacesuit = is_class(inside_ship, 'spacesuit')
          end
        end
      end

      if is_nonzero_id(target_id) then
        local sec_id = context_of(target_id, 'sector', true)
        local sec_key = id_key(sec_id)
        local dist_m, size_m, screen, map_screen

        if view_mode == 'world' then
          -- Skip projection work entirely if remote player is in another sector.
          if local_ctx.sector == nil or sec_key == nil or sec_key == local_ctx.sector then
            dist_m = distance_to(local_ctx, target_id)
            if not (on_foot and not on_container) then
              local ok_sz, sz = C_call('GetComponentCollidableSize', to_u64(target_id))
              if ok_sz and type(sz) == 'number' and sz > 0 then size_m = sz end
            end
            local ok_sp, sp = C_call('GetComponentScreenPosition', to_u64(target_id), 32, 32)
            if ok_sp and sp ~= nil then
              screen = {x = tonumber(sp.x) or 0, y = tonumber(sp.y) or 0, on_screen = sp.onScreen == true}
            end
          end
        elseif view_mode == 'map' then
          -- Optional exact native 3D holomap projection when exposed by the gate.
          if holomap and g and type(g.holomap_project) == 'function' then
            local ok_mp, mx, my, mvis = pcall(g.holomap_project, to_u64(holomap), to_u64(target_id))
            if ok_mp and mvis == true and type(mx) == 'number' and type(my) == 'number' then
              map_screen = {x = mx, y = my, visible = true}
            end
          elseif picked_key and id_key(target_id) == picked_key and type(GetLocalMousePosition) == 'function' then
            local ok_m, mx, my = pcall(GetLocalMousePosition)
            if ok_m and type(mx) == 'number' and type(my) == 'number' then
              local vw = (type(Helper) == 'table' and Helper.viewWidth) or 1920
              local vh = (type(Helper) == 'table' and Helper.viewHeight) or 1080
              map_screen = {x = vw * 0.5 + mx, y = vh * 0.5 - my, visible = true}
            end
          end
        end

        local sec_name
        if view_mode == 'map' and M.map_bar and is_nonzero_id(sec_id) then
          local sn = comp_prop(sec_id, 'name')
          if type(sn) == 'string' and sn ~= '' then sec_name = sn end
        end

        peers[#peers + 1] = {
          slot = k,
          name = name,
          color = accent,
          target_id = id_key(target_id),
          sector = sec_key,
          sector_name = sec_name,
          container = id_key(fig_container),
          on_foot = on_foot,
          on_container = on_container,
          spacesuit = spacesuit,
          dist_m = dist_m,
          size_m = size_m,
          screen = screen,
          map_screen = map_screen,
        }
      end
    end
  end

  M.map_container_peers = map_rows
  return peers
end

-- ---- MapMenu Row Badge Wrapper (100% presentation-only) ------------------------------------------------------------

function M.wrap_map_menu()
  local map = M.find_map_menu()
  if not map or map.x4lan_nametags_wrapped or type(map.getContainerNameAndColors) ~= 'function' then
    return false
  end
  local orig = map.getContainerNameAndColors
  map.x4lan_nametags_wrapped = true
  map.getContainerNameAndColors = function(container, ...)
    local r = (function(...) return {n = select('#', ...), ...} end)(orig(container, ...))
    if M.started and M.enabled and M.show_on_map ~= false and type(r[1]) == 'string' and r[1] ~= '' then
      local key = id_key(container)
      local entries = key and M.map_container_peers and M.map_container_peers[key]
      if entries and #entries > 0 then
        local K = core()
        r[1] = K.format_map_row_name(r[1], entries)
      end
    end
    return unpack(r, 1, r.n)
  end
  log('NAMETAGS_MAP_WRAPPED menu=MapMenu')
  return true
end

-- ---- Helper Frame Presentation (Layer 0, transparent click-through) ------------------------------------------------

local function menu()
  if M.menu then return M.menu end
  local m = {name = M.MENU_NAME, frames = {}}
  if type(Helper) == 'table' and type(Helper.registerMenu) == 'function' then
    Helper.registerMenu(m)
  end
  m.frames = m.frames or {}
  function m.viewCreated(layer, ...) end
  function m.onCloseElement(why, layer)
    if layer ~= nil and layer ~= M.LAYER then return end
    M.shown, M.frame, M.sig = nil, nil, nil
  end
  function m.cleanup() end
  M.menu = m
  return m
end

local function layer_owner()
  if type(View) ~= 'table' or type(View.menus) ~= 'table' then
    return 'unknown'
  end
  for _, v in ipairs(View.menus) do
    if v.id == 'Helper' .. M.LAYER then
      return v.name == M.MENU_NAME and 'ours' or 'other'
    end
  end
  return 'none'
end

-- X4's own menus are at rest: a frame of ours may come or go (native_gate_chat.lua X4LAN_VIEW_REST).
local function may()
  return type(X4LAN_VIEW_REST) ~= 'table' or X4LAN_VIEW_REST.free('tags')
end
local function room()
  if type(View) ~= 'table' or not View.currentFrames or not View.maxFrames then
    return true
  end
  return layer_owner() == 'ours' or View.currentFrames + 1 <= View.maxFrames
end

-- X4 leaves out every key and click of its menus while a new frame waits to be drawn: beside a menu that can be clicked (the
-- docked menu, a talk, the map) the tags are drawn anew this often a second at most, not with every movement.
M.BESIDE_HZ = 2
local function beside_menu()
  for _, v in ipairs(type(View) == 'table' and View.menus or {}) do
    if v.name ~= 'TopLevelMenu' and not (type(X4LAN_VIEW_REST) == 'table' and X4LAN_VIEW_REST.ours[v.name]) then
      return true
    end
  end
  return false
end

-- Yield Layer 0 gracefully if another menu needs all View.maxFrames (same discipline as syncview/chat).
function M.watch_view()
  if M.view_watched or type(View) ~= 'table' or type(View.registerMenu) ~= 'function' then
    return
  end
  M.view_watched = true
  local stock = View.registerMenu
  View.registerMenu = function(id, kind, callback, clear, descriptors, name, properties)
    if id ~= 'Helper' .. M.LAYER and M.shown and View.currentFrames and View.maxFrames and layer_owner() == 'ours' then
      local n, replaced = 0, 0
      for _ in pairs(descriptors or {}) do n = n + 1 end
      for _, v in ipairs(View.menus or {}) do
        if v.id == id then replaced = v.numframes or 0 end
      end
      if n + View.currentFrames - replaced > View.maxFrames then
        M.hide(true)
      end
    end
    return stock(id, kind, callback, clear, descriptors, name, properties)
  end
end

local function measure_text(text, fontsize)
  if type(M.measure) == 'function' then
    return M.measure(text, fontsize)
  end
  local drawn = (type(Helper) == 'table' and type(Helper.scaleFont) == 'function')
    and Helper.scaleFont(M.FONT, fontsize) or fontsize
  local ok, w = C_call('GetTextWidth', text, M.FONT, drawn)
  if ok and type(w) == 'number' and w > 0 then
    return w
  end
  return nil
end

local function build(tags, bounds)
  if type(Helper) ~= 'table' or type(Helper.createFrameHandle) ~= 'function' then
    return false
  end
  local m = menu()
  if m.frames and m.frames[M.LAYER] and type(Helper.clearDataForRefresh) == 'function' then
    Helper.clearDataForRefresh(m, M.LAYER)
  end
  -- Transparent frame sized strictly to the bounding box of visible pills (no frame:setBackground -> click-through!).
  local frame = Helper.createFrameHandle(m, {
    layer = M.LAYER,
    x = bounds.x,
    y = bounds.y,
    width = bounds.w,
    height = bounds.h,
    standardButtons = {},
    startAnimation = false,
    blurBackground = false,
    playerControls = true,
    useMiniWidgetSystem = false,
    keepHUDVisible = true,
    keepCrosshairVisible = true,
    enableDefaultInteractions = false,
    closeOnUnhandledClick = false,
    viewHelperType = M.VIEW_TYPE,
  })
  for _, tag in ipairs(tags) do
    local tbl = frame:addTable(1, {
      tabOrder = 0,
      x = math.max(0, tag.x - bounds.x),
      y = math.max(0, tag.y - bounds.y),
      width = tag.w,
      highlightMode = 'off',
      reserveScrollBar = false,
      borderEnabled = false,
    })
    -- The tag is laid out in the screen's own pixels (K.layout_*_tags, with X4's UI scale in it): X4 must not scale it once
    -- more. It did: at any scale above 1 the row was higher than its table and X4 left the tag out, with an error in the log.
    local row = tbl:addRow(false, {bgColor = tag.bg})
    row[1]:createText(tag.colored, {
      scaling = false,
      font = M.FONT,
      fontsize = type(Helper.scaleFont) == 'function' and Helper.scaleFont(M.FONT, tag.fontsize) or tag.fontsize,
      minRowHeight = tag.h,
      halign = 'center',
      color = {r = tag.color.r, g = tag.color.g, b = tag.color.b, a = 100},
      cellBGColor = tag.bg,
    })
  end
  -- Preserve minimized menus (same safety guard as syncview.lua / chat.lua).
  local minimized = Helper.minimizedMenu
  Helper.minimizedMenu = nil
  local ok, why = pcall(frame.display, frame)
  Helper.minimizedMenu = minimized
  if not ok then
    error(why, 0)
  end
  M.frame = frame
  return true
end

-- ---- The tags without a frame (own_cells, ON BY DEFAULT; native_gate_nametags={own_cells=false}: always the frame) ------
--
-- X4 keeps two pools of ready-made menu parts (native_gate_chat.lua, M.own): a small one while the view holds one menu that
-- asks for no more, as its top bar in flight, and the full one (170 rows of 13 cells and all the rest) for anything else. It
-- walks the whole pool that is on in every step. A frame for the tags is a second menu: it turned the full pool on for as
-- long as another player was in sight, and it was made anew with every movement. Measured on 25 Dec: X4's interface took 9 to
-- 10 ms a step with a tag in sight and 2 to 3 without one, 16 to 20 while the tag moved.
-- Here a tag is one cell cloned from the small pool's own, where the frame's cell would stand, written only where it changed.
-- With the full pool on anyway (a menu, a help box, the map) the tags are the frame as before, and on foot too: no menu is in
-- the view then and X4 does not draw the panel. Any error, or a panel that is not as expected: the frame for the rest of the
-- session (row NAMETAGS_OWN off).
M.own = M.own or {cells = {}, misses = 0, ways = 0}
M.OWN_MISSES = 120              -- pictures the small pool may stay off while the view says it is on (a view that opens or closes)
M.NATIVE_WIDTH = 880            -- X4's native width of a presentation: a text's box width is given in it

local function own_off(why)
  M.own.off = true
  log('NAMETAGS_OWN off why=' .. tostring(why))
end

-- The chat's lines in a frame, which stand without one as soon as ours is gone: not a menu to wait for, or each of us
-- would keep the other in its frame.
local function chat_follows(v)
  local chat = X4LAN_CHAT
  return type(chat) == 'table' and v.name == chat.MENU_NAME and chat.shown == 'hud' and type(chat.own) == 'table'
    and not chat.own.no and not chat.own.off
end

-- Which pool X4 has on for the menus that are not ours: 'small', 'full', or 'none' (no menu: the panel is off).
local function pool()
  if type(View) ~= 'table' or type(View.menus) ~= 'table' then
    return 'full'
  end
  local n, small = 0, false
  for _, v in ipairs(View.menus) do
    if not (v.id == 'Helper' .. M.LAYER and v.name == M.MENU_NAME) and not chat_follows(v) then
      n = n + 1
      small = type(v.properties) == 'table' and v.properties.useMiniWidgetSystem == true
    end
  end
  return n == 0 and 'none' or (n == 1 and small) and 'small' or 'full'
end

-- The scene and the small pool's own cell, found at the first tag.
local function own_scene()
  local own = M.own
  if own.master then return true end
  for name, f in pairs({getElement = getElement or 0, setAttribute = setAttribute or 0, goToSlide = goToSlide or 0,
      getCurrentSlide = getCurrentSlide or 0, clone = clone or 0}) do
    if type(f) ~= 'function' then
      own_off('no ' .. name)
      return false
    end
  end
  local ok, err = pcall(function()
    own.scene = assert(getElement('Scene'), 'no scene')
    local root = assert(getElement('Layer.ui_anchor.miniwidgetsystem', own.scene), 'no small pool')
    own.master = assert(getElement('table_cell', root), 'no cell')
  end)
  if not ok then
    own.master = nil
    own_off(err)
  end
  return ok
end

-- One tag into its cell. X4's own arithmetic for a centred text in a cell without a background (setUpFontString): the text
-- hangs from the cell's top edge, half the text's margin right of the middle, never on half a pixel.
local function own_put(i, tag)
  local own = M.own
  local c = own.cells[i]
  if not c then
    local cell = clone(own.master, 'x4lan_tag' .. i)
    c = {cell = cell, text = assert(getElement('Text', cell), 'no text')}
    own.cells[i] = c
  end
  local x = tag.x + tag.w / 2 - (Helper.viewWidth or 1920) / 2
  local y = (Helper.viewHeight or 1080) / 2 - tag.y - tag.h / 2
  if c.x ~= x then
    c.x = x
    setAttribute(c.cell, 'position.x', x)
  end
  if c.y ~= y then
    c.y = y
    setAttribute(c.cell, 'position.y', y)
  end
  local size = type(Helper.scaleFont) == 'function' and Helper.scaleFont(M.FONT, tag.fontsize) or tag.fontsize
  local look = table.concat({tag.w, tag.h, size, tag.color.r, tag.color.g, tag.color.b}, '/')
  if c.look ~= look then
    c.look = look
    local margin = type(Helper.scaleX) == 'function' and Helper.scaleX(Helper.standardTextOffsetx or 5) or 5
    setAttribute(c.text, 'position.x', math.floor(margin / 2))
    setAttribute(c.text, 'position.y', tag.h / 2)
    setAttribute(c.text, 'horzalign', 1)
    setAttribute(c.text, 'wordwrap', false)
    setAttribute(c.text, 'font', M.FONT)
    setAttribute(c.text, 'size', size)
    setAttribute(c.text, 'boxwidth', (tag.w - margin) / M.NATIVE_WIDTH)
    setAttribute(c.text, 'textcolor.r', tag.color.r)
    setAttribute(c.text, 'textcolor.g', tag.color.g)
    setAttribute(c.text, 'textcolor.b', tag.color.b)
    setAttribute(c.text, 'opacity', 100)
    setAttribute(c.text, 'glowfactor', 0)
  end
  if c.said ~= tag.colored then
    c.said = tag.colored
    setAttribute(c.text, 'textstring', tag.colored)
  end
  if not c.on then
    c.on = true
    goToSlide(c.cell, 'text')
  end
end

-- The cells from `first` on, empty. X4 leaves a slide change out (and logs it) while the pool is off: an empty text is unseen.
local function own_clear(first, on)
  for i = first, #M.own.cells do
    local c = M.own.cells[i]
    if c.on or (c.said or '') ~= '' then      -- on: not told yet; said: its slide was forgotten while the pool was away
      c.on, c.said = nil, ''
      setAttribute(c.text, 'textstring', '')
      if on then goToSlide(c.cell, 'inactive') end
    end
  end
end

local function own_on()
  local _, name = getCurrentSlide(M.own.scene)
  return type(name) == 'string' and name:find('miniwidgets', 1, true) ~= nil
end

-- The tags of one picture without a frame: true, or false when the frame has to take over.
local function own_draw(tags)
  local own = M.own
  local ok, err = pcall(function()
    local on = own_on()
    own.misses = on and 0 or own.misses + 1
    if on then
      if not own.was_on then      -- X4 put its pool away and brought it back: every cell's slide is asked for again
        for _, c in ipairs(own.cells) do c.on = nil end
      end
      for i, tag in ipairs(tags) do own_put(i, tag) end
      own_clear(#tags + 1, true)
    end
    own.was_on = on
  end)
  if ok and own.misses > M.OWN_MISSES then
    ok, err = false, 'the small pool stays off'
  end
  if not ok then own_off(err) end
  return ok
end

local function own_hide()
  local own = M.own
  if not own.master then return end
  local ok, err = pcall(function() own_clear(1, own_on()) end)
  own.was_on, own.misses = nil, 0
  if not ok then own_off(err) end
end

-- The tags of one picture as cells of our own, where that can be: true when they are up.
local function own_way(mode, tags)
  local own = M.own
  if mode ~= 'world' or own.no or own.off or pool() ~= 'small' or not own_scene() then
    return false
  end
  if M.shown and M.way ~= 'own' and M.hide() == false then
    return false                  -- our frame is still up and may not go in this picture: it is drawn on
  end
  if not own_draw(tags) then
    own_hide()
    M.shown, M.way = nil, nil
    return false
  end
  M.shown = true
  return true
end

-- One line when the way changes (the first twenty): the proof of which one a game had.
local function said_way(way)
  if M.way == way then return end
  M.way = way
  M.own.ways = M.own.ways + 1
  if M.own.ways <= 20 then
    log('NAMETAGS_WAY way=' .. way .. ' pool=' .. pool() .. ' mode=' .. tostring(M.mode) .. ' tags=' .. #M.last_tags)
  end
end

-- False: not in this picture (may), the next one asks again. at_once: X4 needs the place.
function M.hide(at_once)
  if M.way == 'own' then
    own_hide()
    M.shown, M.way, M.sig = nil, nil, nil
    return
  end
  if not at_once and M.shown and layer_owner() == 'ours' and not may() then
    return false
  end
  if M.shown and M.menu and layer_owner() == 'ours' and type(Helper) == 'table' and type(Helper.clearFrame) == 'function' then
    pcall(Helper.clearFrame, M.menu, M.LAYER)
  end
  M.shown, M.frame, M.sig, M.way = nil, nil, nil, nil
end

function M.display(tags, bounds, sig)
  M.watch_view()
  if layer_owner() == 'other' or not room() then
    return false
  end
  if layer_owner() == 'none' and not may() then
    return false
  end
  if (M.failures or 0) >= 3 and (M.frames or 0) < (M.retry_at or 0) then
    return false
  end
  local ok, res = pcall(build, tags, bounds)
  if ok and res == false then
    return false
  end
  if ok and layer_owner() == 'none' then
    ok, res = false, 'the view helper did not take the frame'
  end
  if not ok then
    M.failures = (M.failures or 0) + 1
    if M.failures >= 3 then
      M.retry_at = (M.frames or 0) + 600
    end
    log('NAMETAGS_FRAME_ERROR ' .. tostring(res))
    M.shown, M.frame, M.sig = nil, nil, nil
    return false
  end
  M.failures = 0
  M.shown = true
  M.sig = sig
  M.shows = (M.shows or 0) + 1
  return true
end

-- ---- Live Toggle & Lifecycle ---------------------------------------------------------------------------------------

function M.set_enabled(on, by)
  local next_on = on == true
  if M.enabled == next_on then
    return M.enabled
  end
  M.enabled = next_on
  log('NAMETAGS_TOGGLE enabled=' .. tostring(M.enabled) .. ' by=' .. tostring(by or 'api'))
  if not M.enabled then
    M.hide()
    M.last_tags = {}
  end
  return M.enabled
end

function M.toggle(which, by)
  local w = tostring(which or ''):lower():gsub('^%s+', ''):gsub('%s+$', '')
  if w == '' or w == 'toggle' then
    return M.set_enabled(not M.enabled, by), 'toggle'
  elseif w == 'on' or w == '1' or w == 'true' then
    return M.set_enabled(true, by), 'on'
  elseif w == 'off' or w == '0' or w == 'false' then
    return M.set_enabled(false, by), 'off'
  elseif w == 'map' then
    M.show_on_map = not M.show_on_map
    M.sig = nil
    log('NAMETAGS_MAP_TOGGLE show_on_map=' .. tostring(M.show_on_map) .. ' by=' .. tostring(by or 'api'))
    return M.show_on_map, 'map'
  end
  return nil, 'invalid'
end

function M.bind_figures(figures_table)
  if type(figures_table) == 'table' then
    M.foot_figures = figures_table
  end
end

function M.update()
  if not M.started then
    return
  end
  M.frames = (M.frames or 0) + 1
  -- Headless Linux / no-UI clean no-op: never errors when Helper is absent.
  if type(Helper) ~= 'table' or type(Helper.createFrameHandle) ~= 'function' then
    return
  end
  M.wrap_map_menu()
  -- A frame comes or goes only while X4's own menus are at rest, see native_gate_chat.lua.
  if type(X4LAN_VIEW_REST) == 'table' then X4LAN_VIEW_REST.picture('tags') end

  local t = M.now()
  local min_dt = 1 / (tonumber(M.refresh_hz) or 30)
  if M.last_t and t >= M.last_t and (t - M.last_t) < min_dt then
    return
  end
  M.last_t = t

  local K = core()
  if not K then return end

  local ui = M.read_ui_state()
  local mode = K.resolve_view_mode(ui)
  M.mode = mode

  if mode == 'hidden' then
    if M.shown then M.hide() end
    M.last_tags = {}
    return
  end

  local local_ctx = M.local_context()
  local peers = M.collect_peers(mode, local_ctx, ui)
  local vw = Helper.viewWidth or 1920
  local vh = Helper.viewHeight or 1080
  local scale = (type(Helper.scaleX) == 'function' and Helper.scaleX(100) / 100) or (vh / 1080)
  local layout_ctx = {
    local_slot = M.slot,
    local_sector = local_ctx.sector,
    local_container = local_ctx.container,
    view_w = vw,
    view_h = vh,
    scale = scale,
    max_dist_m = M.max_dist_m,
    max_foot_dist_m = M.max_foot_dist_m,
    show_distance = M.show_distance,
    color_mode = K.color_mode(M.cfg),
    map_bar = M.map_bar == true,
    measure_text = measure_text,
  }

  local tags, bounds
  if mode == 'map' then
    tags, bounds = K.layout_map_tags(peers, layout_ctx)
  else
    tags, bounds = K.layout_world_tags(peers, layout_ctx)
  end
  M.last_tags = tags

  local owner = layer_owner()
  if M.shown and M.way ~= 'own' and (owner == 'none' or owner == 'other') then
    M.shown, M.frame, M.sig = nil, nil, nil
  end

  if #tags == 0 or not bounds then
    if M.shown then M.hide() end
    return
  end

  if own_way(mode, tags) then
    said_way('own')
    return
  end
  if M.way == 'own' then M.hide() end   -- X4 opened something: its full pool is on, the frame takes over

  local sig = K.signature(mode, tags, K.MOVE_DEADZONE_PX)
  if M.shown and sig == M.sig then
    return
  end
  if M.shown and M.drawn_at and t >= M.drawn_at and t - M.drawn_at < 1 / M.BESIDE_HZ and beside_menu() then
    return
  end
  if M.display(tags, bounds, sig) then
    said_way('frame')
    M.drawn_at = t
  end
end

-- o: {cfg, gate, slot, clients, foot_figures}
function M.start(o)
  o = type(o) == 'table' and o or {}
  local K = core()
  M.cfg = o.cfg or {}
  M.gate = o.gate
  M.slot = tonumber(o.slot) or 1
  M.clients = tonumber(o.clients) or 0
  if type(o.foot_figures) == 'table' then
    M.foot_figures = o.foot_figures
  end
  local parsed = K and K.parse_config(M.cfg) or {enabled = true, max_dist_m = 80000, max_foot_dist_m = 250, show_distance = true, show_on_map = true, refresh_hz = 30}
  M.enabled = parsed.enabled
  M.max_dist_m = parsed.max_dist_m
  M.max_foot_dist_m = parsed.max_foot_dist_m
  M.show_distance = parsed.show_distance
  M.show_on_map = parsed.show_on_map
  M.map_bar = parsed.map_bar == true
  M.refresh_hz = parsed.refresh_hz
  M.frames, M.shows, M.failures, M.retry_at = 0, 0, 0, 0
  if M.way == 'own' then M.hide() end
  M.own.no = parsed.own_cells == false or nil
  M.last_t, M.sig, M.shown, M.frame, M.way, M.mode = nil, nil, nil, nil, nil, 'hidden'
  M.last_tags = {}
  M.map_container_peers = {}
  M.started = true

  -- Subscribe to X4's HUD render state toggle event if RegisterEvent exists (Shift+H HUD-hide).
  if not M.hud_event_registered and type(RegisterEvent) == 'function' then
    M.hud_event_registered = true
    pcall(RegisterEvent, 'onHUDRenderStateChanged', function(_, state)
      M.hud_event_state = state == true
      if not M.hud_event_state and M.shown then
        M.hide()
      end
    end)
  end

  log(string.format('NAMETAGS_START enabled=%s slot=%d clients=%d mode=%s max_dist=%d',
    tostring(M.enabled), M.slot, M.clients, K and K.color_mode(M.cfg) or 'coop', M.max_dist_m))
  return M
end

return M
