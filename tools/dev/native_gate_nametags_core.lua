-- Floating player nametags: pure logic (no X4 / FFI / Helper calls).
-- 100% PRESENTATION-ONLY: never mutates simulation state, object names, RNG, or world_hash.
-- Used by tools/dev/native_gate_nametags.lua (X4LAN_NAMETAGS) for 3D space (ships/spacesuits),
-- on-foot avatars (stations/ship interiors), and in-game MapMenu views.
X4LAN_NAMETAGS_CORE = X4LAN_NAMETAGS_CORE or {}
local K = X4LAN_NAMETAGS_CORE

K.MAX_SPACE_DIST_M = 80000          -- 80 km max nametag range in space
K.MAX_FOOT_DIST_M = 250             -- 250 m max cross-container on-foot avatar range (e.g. open dock pad from cockpit)
K.NEAR_FOOT_HIDE_DIST_M = 50        -- hide distance suffix when standing nearby on foot (< 50 m)
K.DEFAULT_FOV_Y_DEG = 60            -- approximate vertical FOV for angular hull/head offset projection
K.AVATAR_HEAD_M = 1.25              -- vertical offset (meters) above avatar origin to float neatly above head
K.SHIP_OFFSET_FACTOR = 0.65         -- fraction of projected half-size above ship center
K.SHIP_MIN_OFFSET_PX = 18           -- minimum pixels above ship center (1080p)
K.SHIP_MAX_OFFSET_PX = 120          -- maximum pixels above ship center (1080p)
K.FOOT_MIN_OFFSET_PX = 22           -- minimum pixels above walking avatar anchor (1080p)
K.FOOT_MAX_OFFSET_PX = 150          -- maximum pixels above walking avatar anchor (1080p)
K.MAP_ICON_OFFSET_PX = 18           -- pixels above map icon center when projected on 3D holomap
K.SCREEN_MARGIN_PX = 12             -- viewport edge clamp margin (1080p)
K.MAP_BAR_TOP_Y = 58                -- top Y of the row of players and places over the map (map_bar, off)
K.MAP_BAR_GAP_PX = 8                -- horizontal gap between its pills
K.OVERLAP_GAP_PX = 4                -- vertical spacing when nudging overlapping nametags apart
K.MOVE_DEADZONE_PX = 2              -- screen quantization/deadzone to prevent sub-pixel rebuild churn
K.DEFAULT_REFRESH_HZ = 30           -- default update cadence while tags move on screen
K.BASE_FONT_SIZE = 10               -- crisp readable Minecraft-style tag font size
K.NAME_CHARS = 24                   -- matches native_gate_chat_core.lua K.NAME_CHARS

-- Sleek dark translucent Minecraft-style pill background & muted distance color (X4 alpha is 0..100).
K.PILL_BG = {r = 10, g = 14, b = 20, a = 74}
K.PILL_BG_MAP = {r = 10, g = 16, b = 26, a = 84}
K.DIST_COLOR = {r = 185, g = 198, b = 212, a = 90}

-- Split Companies (factions mode): canonical 8-slot X4 Online palette (synced with X4LAN_UI_REPLAY_CORE.PLAYER_PALETTE).
K.FACTION_PALETTE = (type(X4LAN_UI_REPLAY_CORE) == 'table' and type(X4LAN_UI_REPLAY_CORE.PLAYER_PALETTE) == 'table'
  and X4LAN_UI_REPLAY_CORE.PLAYER_PALETTE) or {
  {name = 'lime',      r = 190, g = 245, b = 0},
  {name = 'violet',    r = 165, g = 85,  b = 235},
  {name = 'rose',      r = 255, g = 60,  b = 135},
  {name = 'mint',      r = 90,  g = 235, b = 170},
  {name = 'lavender',  r = 195, g = 170, b = 255},
  {name = 'teal',      r = 0,   g = 160, b = 120},
  {name = 'blue',      r = 95,  g = 100, b = 255},
  {name = 'raspberry', r = 200, g = 40,  b = 110},
}

-- Co-op mode: crisp friendly cyan/green accents differentiated cleanly per slot.
K.COOP_PALETTE = {
  {name = 'emerald',  r = 88,  g = 240, b = 156},
  {name = 'cyan',     r = 76,  g = 232, b = 245},
  {name = 'mint',     r = 122, g = 245, b = 196},
  {name = 'sky',      r = 107, g = 200, b = 255},
  {name = 'spring',   r = 152, g = 245, b = 122},
  {name = 'aqua',     r = 64,  g = 224, b = 208},
  {name = 'ice',      r = 138, g = 230, b = 255},
  {name = 'seafoam',  r = 102, g = 224, b = 163},
}

local function clamp(v, lo, hi)
  if v < lo then return lo end
  if v > hi then return hi end
  return v
end

-- Parse cfg.native_gate_nametags (default ON; false or {enabled=false} disables).
function K.parse_config(cfg)
  cfg = type(cfg) == 'table' and cfg or {}
  local raw = cfg.native_gate_nametags
  local out = {
    enabled = true,
    max_dist_m = K.MAX_SPACE_DIST_M,
    max_foot_dist_m = K.MAX_FOOT_DIST_M,
    show_distance = true,
    show_on_map = true,
    map_bar = false,
    own_cells = true,
    refresh_hz = K.DEFAULT_REFRESH_HZ,
  }
  if raw == false or raw == 'off' then
    out.enabled = false
  elseif type(raw) == 'table' then
    if raw.enabled == false then out.enabled = false end
    if tonumber(raw.max_dist_m) and tonumber(raw.max_dist_m) > 0 then
      out.max_dist_m = tonumber(raw.max_dist_m)
    end
    if tonumber(raw.max_foot_dist_m) and tonumber(raw.max_foot_dist_m) > 0 then
      out.max_foot_dist_m = tonumber(raw.max_foot_dist_m)
    end
    if raw.show_distance == false then out.show_distance = false end
    if raw.show_on_map == false then out.show_on_map = false end
    if raw.map_bar == true then out.map_bar = true end
    if raw.own_cells == false then out.own_cells = false end
    if tonumber(raw.refresh_hz) and tonumber(raw.refresh_hz) >= 1 then
      out.refresh_hz = clamp(tonumber(raw.refresh_hz), 1, 120)
    end
  end
  return out
end

-- Determine palette mode: 'factions' for Split Companies (Own Companies), 'coop' otherwise.
function K.color_mode(cfg)
  if type(cfg) ~= 'table' then
    return 'coop'
  end
  if cfg.company == 'own' or cfg.company == 'factions' then
    return 'factions'
  end
  local plan = cfg.native_gate_player_identity_plan
  if type(plan) == 'table' and plan.mode == 'factions' then
    return 'factions'
  end
  return 'coop'
end

-- The color {r, g, b} of player `slot`: its own (the chat, the HUD and the map draw the same; /color changes it), else the
-- slot's of the mode's palette (a session whose chat has no colors).
function K.player_color(slot, mode)
  local own = type(X4LAN_CHAT) == 'table' and type(X4LAN_CHAT.color_of) == 'function' and X4LAN_CHAT.color_of(slot)
  if own then return {r = own.r, g = own.g, b = own.b} end
  return K.slot_color(slot, mode)
end

-- Slot accent color {r, g, b} matching Split Companies in factions mode or crisp cyan/green in Co-op.
function K.slot_color(slot, mode, custom_palette)
  local pal = custom_palette
  if type(pal) ~= 'table' or #pal == 0 then
    pal = (mode == 'factions') and K.FACTION_PALETTE or K.COOP_PALETTE
  end
  local idx = ((math.floor(tonumber(slot) or 1) - 1) % #pal) + 1
  local c = pal[idx] or {r = 76, g = 232, b = 245}
  return {r = c.r or 255, g = c.g or 255, b = c.b or 255}
end

-- X4 inline color escape sequence (\027#AARRGGBB#). alpha_pct is 0..100 (default 100).
function K.color_hex(c, alpha_pct)
  c = type(c) == 'table' and c or {r = 255, g = 255, b = 255}
  local a = clamp(tonumber(alpha_pct or c.a or 100) or 100, 0, 100)
  local a255 = math.floor(a * 255 / 100 + 0.5)
  return string.format('\027#%02x%02x%02x%02x#', a255, clamp(math.floor(c.r or 255), 0, 255),
    clamp(math.floor(c.g or 255), 0, 255), clamp(math.floor(c.b or 255), 0, 255))
end

-- Clean a display name (strip control characters / X4 color escapes, clamp length, fallback 'Player K').
function K.clean_name(name, slot)
  local s = type(name) == 'string' and name or ''
  s = s:gsub('\027#%x+#', ''):gsub('\027X', ''):gsub('[%c]+', ' '):gsub('%s+', ' '):gsub('^%s+', ''):gsub('%s+$', '')
  if s == '' then
    return 'Player ' .. tostring(slot or '?')
  end
  -- at most NAME_CHARS letters (a letter is one to four bytes), and the number behind a name X4 cannot draw stays
  local tail = s:match(' %(player %d%)$') or ''
  local letters, stop = 0, nil
  for at = 1, #s - #tail do
    local byte = s:byte(at)
    if byte < 0x80 or byte >= 0xC0 then
      letters = letters + 1
      if letters > K.NAME_CHARS then
        stop = at - 1
        break
      end
    end
  end
  if stop then
    s = s:sub(1, stop):gsub('%s+$', '') .. tail
  end
  return s ~= '' and s or ('Player ' .. tostring(slot or '?'))
end

-- Format distance cleanly for nametags: '18 m', '420 m', '1.2 km', '24 km'.
function K.format_distance(dist_m)
  local d = tonumber(dist_m)
  if not d or d < 0 or d ~= d or d == math.huge then
    return nil
  end
  if d < 1000 then
    return string.format('%d m', math.floor(d + 0.5))
  end
  if d < 10000 then
    return string.format('%.1f km', d / 1000)
  end
  return string.format('%d km', math.floor(d / 1000 + 0.5))
end

-- Build plain + inline-colored label for a peer nametag.
-- Returns (plain_text, colored_text).
function K.format_label(peer, opts)
  opts = type(opts) == 'table' and opts or {}
  local name = K.clean_name(peer.name, peer.slot)
  local accent = peer.color or K.slot_color(peer.slot, opts.color_mode, opts.palette)
  local suffix = ''

  if opts.mode == 'map_bar' then
    local parts = {}
    if type(peer.sector_name) == 'string' and peer.sector_name ~= '' then
      parts[#parts + 1] = peer.sector_name
    end
    if peer.on_foot then
      parts[#parts + 1] = 'On Foot'
    elseif peer.spacesuit then
      parts[#parts + 1] = 'EVA'
    end
    if #parts > 0 then
      suffix = ' · ' .. table.concat(parts, ' · ')
    end
  elseif opts.mode ~= 'map_pin' then     -- a pin on the map is the name alone
    -- 3D world mode (space / on-foot)
    local show_dist = opts.show_distance ~= false
    local d = tonumber(peer.dist_m)
    local hide_near_foot = peer.on_foot and not peer.on_container and d ~= nil and d < K.NEAR_FOOT_HIDE_DIST_M
    if show_dist and d ~= nil and not hide_near_foot then
      local dist_str = K.format_distance(d)
      if dist_str then
        if peer.on_foot and peer.on_container then
          suffix = ' (On Foot) · ' .. dist_str
        else
          suffix = ' · ' .. dist_str
        end
      end
    elseif peer.on_foot and peer.on_container then
      suffix = ' (On Foot)'
    end
  end

  local plain = name .. suffix
  local colored = K.color_hex(accent, 100) .. name .. '\027X'
  if suffix ~= '' then
    colored = colored .. K.color_hex(K.DIST_COLOR, K.DIST_COLOR.a) .. suffix .. '\027X'
  end
  return plain, colored
end

-- Convert X4 Anark centered screen coordinates (GetComponentScreenPosition: origin center, +X right, +Y up)
-- into Helper top-left pixel coordinates (origin top-left, +X right, +Y down).
function K.anark_to_screen(ax, ay, view_w, view_h)
  view_w = tonumber(view_w) or 1920
  view_h = tonumber(view_h) or 1080
  return view_w * 0.5 + (tonumber(ax) or 0), view_h * 0.5 - (tonumber(ay) or 0)
end

-- Compute vertical screen offset (pixels ABOVE object center) so the nametag floats cleanly above a ship hull or avatar head.
function K.vertical_offset_px(opts)
  opts = type(opts) == 'table' and opts or {}
  local view_h = tonumber(opts.view_h) or 1080
  local scale = tonumber(opts.scale) or (view_h / 1080)
  local dist_m = math.max(tonumber(opts.dist_m) or 1, 0.8)
  local fov_deg = tonumber(opts.fov_deg) or K.DEFAULT_FOV_Y_DEG
  local half_tan = math.tan(math.rad(fov_deg * 0.5))
  local focal_y = (half_tan > 0) and (view_h / (2 * half_tan)) or view_h

  if opts.on_foot and not opts.on_container then
    local head_px = (K.AVATAR_HEAD_M / dist_m) * focal_y + 10 * scale
    return clamp(head_px, K.FOOT_MIN_OFFSET_PX * scale, K.FOOT_MAX_OFFSET_PX * scale)
  end

  local size_m = math.max(tonumber(opts.size_m) or 20, 2)
  local radius_px = ((size_m * 0.5) / dist_m) * focal_y
  local ship_px = radius_px * K.SHIP_OFFSET_FACTOR + 14 * scale
  return clamp(ship_px, K.SHIP_MIN_OFFSET_PX * scale, K.SHIP_MAX_OFFSET_PX * scale)
end

-- Subtle distance-based font scaling so tags remain crisp from 2 m on foot out to 80 km in space.
function K.font_size_for_distance(dist_m, on_foot, base_size)
  local base = tonumber(base_size) or K.BASE_FONT_SIZE
  local d = tonumber(dist_m)
  if not d or on_foot then
    return base
  end
  if d > 25000 then
    return math.max(8, base - 2)
  end
  if d > 5000 then
    return math.max(8, base - 1)
  end
  return base
end

-- Clamp a pill rectangle (centered horizontally at cx, top at top_y) strictly inside the viewport.
function K.clamp_tag_rect(cx, top_y, w, h, view_w, view_h, margin)
  view_w = tonumber(view_w) or 1920
  view_h = tonumber(view_h) or 1080
  margin = tonumber(margin) or K.SCREEN_MARGIN_PX
  local x = clamp(cx - w * 0.5, margin, math.max(margin, view_w - w - margin))
  local y = clamp(top_y, margin, math.max(margin, view_h - h - margin))
  return math.floor(x + 0.5), math.floor(y + 0.5)
end

-- Determine active presentation view mode: 'hidden' | 'world' | 'map'.
-- Enforces HUD visibility, start menu, cutscenes, and non-map fullscreen menu hiding.
function K.resolve_view_mode(state)
  state = type(state) == 'table' and state or {}
  if state.enabled == false then
    return 'hidden'
  end
  if state.startmenu == true or state.cutscene == true then
    return 'hidden'
  end
  if state.map_open == true then
    return (state.show_on_map ~= false) and 'map' or 'hidden'
  end
  if state.fullscreen_menu == true then
    return 'hidden'
  end
  if state.hud_active == false then
    return 'hidden'
  end
  return 'world'
end

-- Nudge overlapping tags gently upward so nearby peers (e.g. standing side-by-side or flying in formation)
-- never obscure one another.
function K.declutter_tags(tags, view_h, margin)
  if #tags <= 1 then
    return tags
  end
  margin = tonumber(margin) or K.SCREEN_MARGIN_PX
  view_h = tonumber(view_h) or 1080
  local placed = {}
  for _, tag in ipairs(tags) do
    local tries = 0
    while tries < 8 do
      local hit = false
      for _, prev in ipairs(placed) do
        local overlap_x = tag.x < (prev.x + prev.w + K.OVERLAP_GAP_PX) and (tag.x + tag.w + K.OVERLAP_GAP_PX) > prev.x
        local overlap_y = tag.y < (prev.y + prev.h + K.OVERLAP_GAP_PX) and (tag.y + tag.h + K.OVERLAP_GAP_PX) > prev.y
        if overlap_x and overlap_y then
          tag.y = math.floor(prev.y - tag.h - K.OVERLAP_GAP_PX)
          if tag.y < margin then
            tag.y = math.min(view_h - tag.h - margin, math.floor(prev.y + prev.h + K.OVERLAP_GAP_PX))
          end
          hit = true
          break
        end
      end
      if not hit then break end
      tries = tries + 1
    end
    placed[#placed + 1] = tag
  end
  return tags
end

-- Compute tight bounding box covering all visible tags (so the transparent Helper frame stays minimal).
function K.bounding_box(tags, view_w, view_h)
  if #tags == 0 then
    return nil
  end
  local x1, y1, x2, y2 = math.huge, math.huge, 0, 0
  for _, t in ipairs(tags) do
    if t.x < x1 then x1 = t.x end
    if t.y < y1 then y1 = t.y end
    if t.x + t.w > x2 then x2 = t.x + t.w end
    if t.y + t.h > y2 then y2 = t.y + t.h end
  end
  x1 = math.max(0, math.floor(x1))
  y1 = math.max(0, math.floor(y1))
  x2 = math.min(math.floor(tonumber(view_w) or 1920), math.ceil(x2))
  y2 = math.min(math.floor(tonumber(view_h) or 1080), math.ceil(y2))
  return {x = x1, y = y1, w = math.max(20, x2 - x1), h = math.max(20, y2 - y1)}
end

-- Layout 3D world nametags (space ships/spacesuits + on-foot avatars).
-- peers: array of {slot, name, sector, container, on_foot, on_container, spacesuit, dist_m, size_m, screen={x,y,on_screen}}
-- ctx: {local_slot, local_sector, local_container, view_w, view_h, scale, max_dist_m, max_foot_dist_m,
--       show_distance, color_mode, palette, measure_text(text, fontsize)}
-- Returns (tags, bounds).
function K.layout_world_tags(peers, ctx)
  ctx = type(ctx) == 'table' and ctx or {}
  local view_w = tonumber(ctx.view_w) or 1920
  local view_h = tonumber(ctx.view_h) or 1080
  local scale = tonumber(ctx.scale) or (view_h / 1080)
  local max_space = tonumber(ctx.max_dist_m) or K.MAX_SPACE_DIST_M
  local max_foot = tonumber(ctx.max_foot_dist_m) or K.MAX_FOOT_DIST_M
  local local_slot = tonumber(ctx.local_slot)
  local local_sector = ctx.local_sector
  local local_container = ctx.local_container
  local margin = math.floor(K.SCREEN_MARGIN_PX * scale + 0.5)
  local pad_x = math.floor(10 * scale + 0.5)
  local tags = {}

  for _, p in ipairs(peers or {}) do
    local skip = false
    if local_slot and tonumber(p.slot) == local_slot then
      skip = true
    elseif local_sector ~= nil and p.sector ~= nil and tostring(p.sector) ~= tostring(local_sector) then
      skip = true
    elseif not (type(p.screen) == 'table' and p.screen.on_screen == true) then
      skip = true
    end

    local dist = tonumber(p.dist_m)
    if not skip and dist ~= nil then
      if p.on_foot and not p.on_container then
        local same_container = local_container ~= nil and p.container ~= nil and tostring(p.container) == tostring(local_container)
        if not same_container and dist > max_foot then
          skip = true
        end
      elseif dist > max_space then
        skip = true
      end
    end

    if not skip then
      local accent = p.color or K.slot_color(p.slot, ctx.color_mode, ctx.palette)
      local fsize = K.font_size_for_distance(dist, p.on_foot and not p.on_container, ctx.base_font_size)
      local plain, colored = K.format_label({
        slot = p.slot, name = p.name, color = accent, dist_m = dist,
        on_foot = p.on_foot, on_container = p.on_container, spacesuit = p.spacesuit,
      }, {mode = 'world', show_distance = ctx.show_distance, color_mode = ctx.color_mode, palette = ctx.palette})

      local tw = type(ctx.measure_text) == 'function' and tonumber(ctx.measure_text(plain, fsize)) or nil
      if not tw or tw <= 0 then
        tw = #plain * (fsize * 0.62 * scale)
      end
      local pill_w = math.floor(clamp(tw + 2 * pad_x, 48 * scale, 340 * scale) + 0.5)
      local pill_h = math.floor(clamp((fsize + 9) * scale, 18 * scale, 30 * scale) + 0.5)

      local sx, sy = K.anark_to_screen(p.screen.x, p.screen.y, view_w, view_h)
      local y_off = K.vertical_offset_px({
        view_h = view_h, scale = scale, dist_m = dist, size_m = p.size_m,
        on_foot = p.on_foot, on_container = p.on_container, fov_deg = ctx.fov_deg,
      })
      local x, y = K.clamp_tag_rect(sx, sy - y_off - pill_h, pill_w, pill_h, view_w, view_h, margin)
      tags[#tags + 1] = {
        slot = p.slot,
        plain = plain,
        colored = colored,
        color = accent,
        bg = K.PILL_BG,
        fontsize = fsize,
        x = x, y = y, w = pill_w, h = pill_h,
        dist_m = dist or 0,
        on_foot = p.on_foot == true,
      }
    end
  end

  -- Sort nearest-first so closer players keep their exact position and farther overlapping ones nudge cleanly upward.
  table.sort(tags, function(a, b)
    if a.dist_m ~= b.dist_m then return a.dist_m < b.dist_m end
    return (tonumber(a.slot) or 0) < (tonumber(b.slot) or 0)
  end)
  K.declutter_tags(tags, view_h, margin)
  return tags, K.bounding_box(tags, view_w, view_h)
end

-- Layout MapMenu nametags:
--   1. Peers with exact 2D holomap coordinates (p.map_screen = {x, y, visible=true}, e.g. from gate.holomap_project or hover)
--      float directly above their ship/station icon on the 3D tactical map: the name alone.
--   2. The others: nothing. Until 0.29.7 a row of pills under the map's top bar said who is where ('Nightowl · Argon Prime');
--      the owner does not want the players' places as text on the map (31 Dec). Its old form only with ctx.map_bar, for tests.
function K.layout_map_tags(peers, ctx)
  ctx = type(ctx) == 'table' and ctx or {}
  local view_w = tonumber(ctx.view_w) or 1920
  local view_h = tonumber(ctx.view_h) or 1080
  local scale = tonumber(ctx.scale) or (view_h / 1080)
  local local_slot = tonumber(ctx.local_slot)
  local margin = math.floor(K.SCREEN_MARGIN_PX * scale + 0.5)
  local pad_x = math.floor(10 * scale + 0.5)
  local fsize = math.max(9, (tonumber(ctx.base_font_size) or K.BASE_FONT_SIZE) - 1)
  local pill_h = math.floor(clamp((fsize + 9) * scale, 18 * scale, 28 * scale) + 0.5)

  local pinned, bar_items = {}, {}
  for _, p in ipairs(peers or {}) do
    if not (local_slot and tonumber(p.slot) == local_slot) then
      local accent = p.color or K.slot_color(p.slot, ctx.color_mode, ctx.palette)
      if type(p.map_screen) == 'table' and p.map_screen.visible == true then
        local plain, colored = K.format_label({
          slot = p.slot, name = p.name, color = accent,
          on_foot = p.on_foot, spacesuit = p.spacesuit,
        }, {mode = 'map_pin', color_mode = ctx.color_mode, palette = ctx.palette})
        local tw = type(ctx.measure_text) == 'function' and tonumber(ctx.measure_text(plain, fsize)) or nil
        if not tw or tw <= 0 then tw = #plain * (fsize * 0.62 * scale) end
        local w = math.floor(clamp(tw + 2 * pad_x, 48 * scale, 280 * scale) + 0.5)
        local x, y = K.clamp_tag_rect(p.map_screen.x, p.map_screen.y - math.floor(K.MAP_ICON_OFFSET_PX * scale) - pill_h,
          w, pill_h, view_w, view_h, margin)
        pinned[#pinned + 1] = {
          slot = p.slot, plain = plain, colored = colored, color = accent,
          bg = K.PILL_BG_MAP, fontsize = fsize, x = x, y = y, w = w, h = pill_h,
          kind = 'map_pin', on_foot = p.on_foot == true,
        }
      elseif ctx.map_bar == true then
        local plain, colored = K.format_label({
          slot = p.slot, name = p.name, color = accent,
          sector_name = p.sector_name, on_foot = p.on_foot, spacesuit = p.spacesuit,
        }, {mode = 'map_bar', color_mode = ctx.color_mode, palette = ctx.palette})
        local tw = type(ctx.measure_text) == 'function' and tonumber(ctx.measure_text(plain, fsize)) or nil
        if not tw or tw <= 0 then tw = #plain * (fsize * 0.62 * scale) end
        local w = math.floor(clamp(tw + 2 * pad_x, 60 * scale, 320 * scale) + 0.5)
        bar_items[#bar_items + 1] = {
          slot = p.slot, plain = plain, colored = colored, color = accent,
          bg = K.PILL_BG_MAP, fontsize = fsize, w = w, h = pill_h,
          kind = 'map_bar', on_foot = p.on_foot == true,
        }
      end
    end
  end

  table.sort(pinned, function(a, b) return (tonumber(a.slot) or 0) < (tonumber(b.slot) or 0) end)
  K.declutter_tags(pinned, view_h, margin)

  -- The row's pills, centered horizontally below X4's top bar.
  if #bar_items > 0 then
    table.sort(bar_items, function(a, b) return (tonumber(a.slot) or 0) < (tonumber(b.slot) or 0) end)
    local gap = math.floor(K.MAP_BAR_GAP_PX * scale + 0.5)
    local total_w = 0
    for i, item in ipairs(bar_items) do
      total_w = total_w + item.w + (i > 1 and gap or 0)
    end
    local cur_x = math.max(margin, math.floor((view_w - total_w) * 0.5))
    local bar_y = math.floor(K.MAP_BAR_TOP_Y * scale + 0.5)
    for _, item in ipairs(bar_items) do
      if cur_x + item.w > view_w - margin then
        cur_x = margin
        bar_y = bar_y + pill_h + math.floor(K.OVERLAP_GAP_PX * scale + 0.5)
      end
      item.x = cur_x
      item.y = math.min(bar_y, view_h - pill_h - margin)
      cur_x = cur_x + item.w + gap
      pinned[#pinned + 1] = item
    end
  end

  return pinned, K.bounding_box(pinned, view_w, view_h)
end

-- Presentation-only MapMenu object/property list row label decorator:
-- Prepends '[Nightowl] ' (or '[Nightowl, Mara] ') idempotently to container row names in MapMenu.
function K.format_map_row_name(base_name, peer_entries)
  if type(base_name) ~= 'string' or base_name == '' or type(peer_entries) ~= 'table' or #peer_entries == 0 then
    return base_name
  end
  local names, colored = {}, {}
  for _, entry in ipairs(peer_entries) do
    local clean = K.clean_name(entry.name, entry.slot)
    names[#names + 1] = clean
    if type(entry.color) == 'table' then
      colored[#colored + 1] = K.color_hex(entry.color, 100) .. clean .. '\027X'
    else
      colored[#colored + 1] = clean
    end
  end
  local plain_prefix = '[' .. table.concat(names, ', ') .. '] '
  if base_name:sub(1, #plain_prefix) == plain_prefix then
    return base_name
  end
  local colored_prefix = '[' .. table.concat(colored, ', ') .. '] '
  if base_name:sub(1, #colored_prefix) == colored_prefix then
    return base_name
  end
  return colored_prefix .. base_name
end

-- Quantized frame signature so stationary / sub-deadzone frames skip rebuilding Helper frames.
function K.signature(mode, tags, deadzone_px)
  if not tags or #tags == 0 then
    return tostring(mode or 'hidden') .. '|0'
  end
  local dz = math.max(1, math.floor(tonumber(deadzone_px) or K.MOVE_DEADZONE_PX))
  local parts = {tostring(mode or 'world'), tostring(#tags)}
  for i, t in ipairs(tags) do
    local qx = math.floor(t.x / dz)
    local qy = math.floor(t.y / dz)
    parts[#parts + 1] = string.format('%d:%d:%d:%d:%d:%s',
      tonumber(t.slot) or i, qx, qy, t.w or 0, t.fontsize or 0, t.colored or t.plain or '')
  end
  return table.concat(parts, '|')
end

return K
