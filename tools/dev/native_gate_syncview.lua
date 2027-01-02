-- Sync & network view (native_gate_sync_view, ON BY DEFAULT; docs/NETPLAY.md "Sync view"): PRESENTATION ONLY. Nothing
-- here is read by the simulation, the wire or the declared state; it reads the gate's counters and the relay's sync view
-- (gate.sync_view: the relay's NGSYNC once a second) and draws them.
--
-- What a player sees: Ctrl+Shift+S toggles a small box at the top right of the HUD (the owner, 1 Jan 2027: plain words, in
-- the look of the Multiplayer pages): 'In sync' or 'Out of sync, resyncs in 4:12'; the steps and pictures of the last second;
-- a row a player with colour, name, a word only when it matters, and the ping. An amber row: everybody waits for that player.
-- Pressed again it is its first line alone, for a video; then it is off. Every number there is stands on the page Advanced
-- stats (Escape -> Multiplayer session; X4LAN_MP_UI.stats_view, from M.stats_lines):
--   IN SYNC  step 12 345 (compared 12 340)   or   OUT OF SYNC since step 12 001  (mismatches 3)
--   digests  1:3fa9c1d2  2:3fa9c1d2   (every client's short world digest of the compared step, from the relay)
--   game 06:51.2   steps/s 30.0 / 30   fps 58
--   window k 2  pilot 4   relay | direct | LAN (region)   (the connection's kind, never an address: M.mode_text)
--   players: slot, name in the slot's colour, ping
--   uptime 06:52   Silver's Multiplayer Mod 0.24.0 (gate 1a2b3c4d)
--   the performance: speed, whom the game waits for, where this PC's step goes (below), measured while that page is open
-- The box is off by default; native_gate_sync_view = {overlay = true} shows it from the start (showcase, streaming).
-- The verdict is the relay's: it compares every client's digest of every step. A relay of an older release sends no
-- sync view: "sync unknown (older relay)". Rows: SYNCVIEW_START, SYNCVIEW_SHOWN, SYNCVIEW_TOGGLE, SYNCVIEW_FRAME_ERROR,
-- SYNCVIEW_STATUS (once a minute: frames, fps, the FFI's ctype table (M.ffi_lib), who holds the box's layer),
-- SYNCVIEW_YIELD (a menu needs the box's frame), SYNCVIEW_OUT (once: the relay's first differing step, M.note_out).
X4LAN_SYNCVIEW = X4LAN_SYNCVIEW or {}
local M = X4LAN_SYNCVIEW

-- Layer 1, X4's help text layer (ego_helptext, HelpTextMenu): over the top bar and the context menus (2), the chat (3)
-- and the menus (4..6). A help text takes the layer while it shows; the box gives way and comes back after. Not layer 2
-- (0.24.1): X4's TopLevelMenu, the HUD's top bar, holds layer 2 in every flight (menu_toplevel.lua config.layer = 2), so
-- that box was shown at the load and gone for good at the first frame of the top bar (live 2 Dec: shows=1, never again).
M.LAYER = 1
M.MENU_NAME = 'X4LanSyncView'
M.VIEW_TYPE = 'syncview'
M.FONT = 'Zekton bold fixed'   -- one width per character: digits stay in place from one frame to the next
M.FONTSIZE = 9
M.ROW_HEIGHT = 16
M.BOX_WIDTH = 300              -- the box, 1080p pixels; its columns: colour, name, word, ping
M.BOX_COLUMNS = {20, 102, 118}
M.BOX_HEAD, M.BOX_ROW = 24, 20
M.BOX_S = 1                    -- the box's words are made again this often, and X4 draws it anew only when one is another
M.BOX_GOOD, M.BOX_BAD = {r = 16, g = 44, b = 36, a = 92}, {r = 58, g = 46, b = 18, a = 92}   -- behind the first line; behind who is waited for
M.WIDTH = 544                  -- 1080p pixels (Helper.scaleX scales them with X4's UI scale): ~73 characters + inner pad
M.MARGIN = 16
M.REFRESH_S = 0.25             -- the view's numbers are read again this often
M.STATUS_S = 60                -- a SYNCVIEW_STATUS row this often (real seconds)
M.STALE_S = 5                  -- a sync view older than this: "no word from the relay"
M.VK_SHIFT, M.VK_CONTROL, M.VK_S = 0x10, 0x11, 0x53

-- Corner network-health status icon (hidden when healthy; appears only on sustained bad ping, packet loss, or wait stall).
-- Controlled by cfg.native_gate_net_icon (default ON; set false to disable). Yields to the full Ctrl+Shift+S sync box.
M.NET_PING_WARN = 160          -- ms RTT -> amber warning
M.NET_PING_BAD = 280           -- ms RTT -> red critical
M.NET_LOSS_WARN = 5.0          -- % resend rate in rolling window -> amber warning
M.NET_LOSS_BAD = 12.0          -- % resend rate in rolling window -> red critical
M.NET_RESENDS_WARN = 10        -- minimum resends in window to trigger warn (ignores brief CPU/step hiccups)
M.NET_RESENDS_BAD = 20         -- minimum resends in window to trigger bad
M.NET_LOSS_WINDOW_S = 6.0      -- rolling window (seconds) for resend/loss rate
M.NET_LOCAL_RTT_MS = 20        -- RTT <= this (localhost / LAN) requires >= NET_LOCAL_RESENDS_MIN to flag Loss
M.NET_LOCAL_RESENDS_MIN = 20   -- minimum resends in window before flagging Loss on localhost / LAN
M.NET_WAIT_BAD_MS = 1500       -- ms waiting on network permit -> red critical Wait
M.NET_SHOW_S = 3.0             -- sustained unhealthy seconds before showing (anti-flicker)
M.NET_HIDE_S = 3.0             -- sustained healthy seconds before hiding (anti-flicker)
M.NET_ESCALATE_S = 1.0         -- sustained critical seconds to escalate warn -> bad
M.NET_DEESCALATE_S = 2.0       -- sustained warn seconds to de-escalate bad -> warn
M.NET_WIDTH = 92               -- compact 1080p px width (icon + short metric pill)
M.NET_ICON_SIZE = 16           -- icon px (1080p, scaled with Helper.scaleY)
M.NET_ROW_HEIGHT = 20          -- row px (1080p)
M.MOD_NAME = "Silver's Multiplayer Mod"   -- UI.NAME of the Multiplayer page once more: a session may run without that file
M.PRESENCE_POLL_S = 5.0        -- seconds between read-only live sector/activity UI queries
M.PRESENCE_LOG_S = 5.0         -- minimum seconds between PRESENCE_STATE bridge log rows
M.STEAM_REFRESH_S = 15.0       -- minimum seconds between identical Steam Rich Presence refreshes
M.WEBMAP_POLL_S = 2.0          -- opt-in X4MP_WEBMAP_FILE presentation-only export cadence (inert when unset)

local function log(text)
  if type(DebugError) == 'function' then
    DebugError('[X4LAN] ' .. tostring(text))
  end
end

function M.now()
  if type(getElapsedTime) == 'function' then
    local ok, t = pcall(getElapsedTime)
    if ok and type(t) == 'number' then
      return t
    end
  end
  return 0
end

-- 12345 -> '12 345' (digits in groups: easy to read in a video).
function M.grouped(n)
  n = tonumber(n)
  if not n then
    return '-'
  end
  local text = tostring(math.floor(n))
  local out = text:reverse():gsub('(%d%d%d)', '%1 '):reverse()
  return (out:gsub('^ ', ''))
end

function M.clock(seconds, tenths)
  seconds = tonumber(seconds)
  if not seconds or seconds < 0 then
    return '--:--'
  end
  local h = math.floor(seconds / 3600)
  local m = math.floor(seconds / 60) % 60
  local s = seconds % 60
  local text = tenths and string.format('%02d:%04.1f', m, s) or string.format('%02d:%02d', m, math.floor(s))
  return h > 0 and (string.format('%d:', h) .. text) or text
end

local function pairs_of(text)
  local out = {}
  for slot, value in tostring(text or ''):gmatch('(%d+):([%w]+)') do
    out[tonumber(slot)] = value
  end
  return out
end

-- NGSYNC's held field ('1:0,2:413'): {slot = percent of the last seconds the game waited for that player}.
function M.shares(text)
  local out = {}
  for slot, value in pairs(pairs_of(text)) do
    out[slot] = (tonumber(value) or 0) / 10
  end
  return out
end

-- NGSYNC's rate field ('25:2:a', the dynamic step rate): {hz, slot (the PC with the least room), why (a that PC, b the
-- connection, c the most allowed, d it rises)}.
function M.rate_of(text)
  local hz, slot, why = tostring(text or ''):match('^(%d+):(%d+):([a-d])$')
  return hz and {hz = tonumber(hz), slot = tonumber(slot), why = why} or nil
end

-- NGSYNC's busy field ('1:23', after the step times or after the rate on an older relay): {slot = seconds} of the players whose game told the relay it is
-- inside a long step (the gate's step watch, NGBUSY): the relay holds them, up to 2 minutes, instead of dropping them.
function M.busy_of(text)
  local out = {}
  for slot, value in pairs(pairs_of(text)) do
    out[slot] = tonumber(value)
  end
  return out
end

-- The other player the game waits for because its game is busy now: (slot, seconds) or nil.
function M.busy_other(view)
  local sync = view.sync
  if not sync or sync.age > M.STALE_S or not sync.busy then
    return nil
  end
  local slot
  for s in pairs(sync.busy) do
    if s ~= view.slot and (not slot or s < slot) then
      slot = s
    end
  end
  return slot, slot and sync.busy[slot]
end

-- Player slot's name in a sentence: as the chat draws it (view.shown), else as told.
function M.name_in(view, slot, none)
  return tostring(view.shown and view.shown[slot] or view.names and view.names[slot] or ((none or 'Player ') .. slot))
end

-- The first `bytes` bytes of a text, a letter of several bytes whole or not at all: X4 stops drawing at half a letter.
function M.cut(text, bytes)
  text = tostring(text)
  while bytes > 0 and bytes < #text and text:byte(bytes + 1) >= 0x80 and text:byte(bytes + 1) < 0xC0 do
    bytes = bytes - 1
  end
  return text:sub(1, bytes)
end

function M.busy_text(view)
  if view.sync and view.sync.own_line and view.sync.age <= M.STALE_S then
    return 'your internet connection is down: waiting for it'
  end
  local slot, seconds = M.busy_other(view)
  if not slot then
    return nil
  end
  return string.format('waiting for %s: its game is busy (%d s)',
    M.name_in(view, slot), seconds or 0)
end

-- What sets the step rate now, in words; nil without the dynamic step rate.
function M.rate_text(view)
  local rate = view.sync and view.sync.age <= M.STALE_S and view.sync.rate
  if not rate then
    return nil
  end
  local text = ''
  if rate.why == 'a' and rate.slot == view.slot then
    text = '   as fast as this PC can'
  elseif rate.why == 'a' and rate.slot > 0 then
    text = '   as fast as ' .. M.name_in(view, rate.slot, 'player ') .. "'s PC can"
  elseif rate.why == 'b' then
    text = '   as fast as the connection allows'
  elseif rate.why == 'c' then
    text = '   the most'
  end
  return rate.hz .. ' steps a second (automatic)' .. text
end

-- gate.sync_view()'s text ("age_ms=.. count=.. refused=.. view=<NGSYNC fields>") as a table, nil without one.
function M.parse(text)
  if type(text) ~= 'string' then
    return nil
  end
  local age = tonumber(text:match('age_ms=(%d+)'))
  local view = text:match('view=(.*)$')
  if not age or not view then
    return nil
  end
  local f = {}
  for field in (view .. '|'):gmatch('([^|]*)|') do
    f[#f + 1] = field
  end
  if #f < 8 then
    return nil
  end
  local rtt = {}
  for slot, ms in pairs(pairs_of(f[6])) do
    rtt[slot] = tonumber(ms)
  end
  -- (11 Dec, the relay's SYNC_SPLIT_PLAYERS) the newest split 'first:last', the network round trips, the PCs' step times
  local s1, s2 = tostring(f[11] or ''):match('^(%d+):(%d+)$')
  local function numbers(text)
    if text == nil then
      return nil
    end
    local out = {}
    for slot, ms in pairs(pairs_of(text)) do
      out[slot] = tonumber(ms)
    end
    return out
  end
  return {age = age / 1000, count = tonumber(text:match('count=(%d+)')), compared = tonumber(f[1]),
    mismatches = tonumber(f[2]) or 0, first = tonumber(f[3]), diverged = f[4] == '1', digests = pairs_of(f[5]), rtt = rtt,
    k = tonumber(f[7]), pilot = tonumber(f[8]), held = f[9] and M.shares(f[9]) or nil, rate = M.rate_of(f[10]),
    busy = M.busy_of(f[14] or (#f < 13 and f[11]) or ''),
    own_line = view:match('|c,%d+,[1-8,]+$') ~= nil,   -- the relay's word to the host alone: this PC's own line is down
    split = f[13] and s1 and {start = tonumber(s1), last = tonumber(s2)} or nil, net = numbers(f[12]), step_ms = numbers(f[13])}
end

-- ---- the split rule (11 Dec) --------------------------------------------------------------------------------------
-- The owner's games of 11 Dec: three times one step differed (only the pilot part of the check) and the next step was
-- equal again, and the page said OUT OF SYNC for good ("will not come back together"), the host's PC wrote a 54 MB desync
-- save. A split is a run of differing steps (the relay compares every client's digest of every step); each one is judged
-- on its own (the relay's field 'first:last' of the newest split; an older relay: the compared step when the count rose):
--   healed    equal again: no differing step for HEAL_STEPS compared steps after its last one. A quiet note, in sync.
--             A ship's place joins the digest at one step in SHIP_ROUND only (the ships take turns), so ships that stay
--             apart are equal for 63 steps between two differing ones: a heal needs more than one whole round (25 Dec, a
--             player's game: healed after 60, told 'in sync' twice while two ships were apart).
--   apart     a real desync, told as before (the host's Resync, the desync save): still differing CHECK_STEPS after its
--             first step, or differing again that long after it before it healed; not healed CHECK_MAX_STEPS after it (digests equal at single steps only, 9 Dec, are no heal); a
--             split at a census step (first % the census stride: the world census joins the digest at that one step
--             only, so a census difference is ONE differing step: real at once); or FLAP_SPLITS healed splits within
--             FLAP_STEPS (a game that keeps parting). Apart stays apart until a resync, but for this one:
--   back      (31 Dec, the owner's round on a server: told 'real, stays' at 3,430, alike again from 3,740 on, and the page
--             said OUT OF SYNC for as long as they played.) Only where sectors have owners: there a part of a ship may come
--             late to one PC and be put right by its owner. A split told as 'stays' that is then equal for HEAL_STEPS
--             compared steps, and at the next census step as well, is told as in sync again, BACK_MAX times within half an
--             hour (1 Jan; once in a game before: a second one stood on the page while the games were equal): the next one
--             within that time is 'often', a game that keeps parting, and stays. An unlike step meanwhile begins the count
--             anew; a save, a join or a resync meanwhile ends it (X4LAN_SPLIT_ENDS): it stays apart. For this view it is 'healed' with healed_split.back; its row says kind=back, for it is no heal to who counts splits.
--             (The world census is compared at its own steps alone: one that is unlike inside the split is one unlike step like
--             any other, and the steps behind it are alike although the world is not.)
--   checking  until one of those: nothing told yet (two to four seconds).
-- X4LAN_SPLIT_JUDGE is the one rule of every reader (this view, the probe's notices and desync save); the launcher's
-- rejoin.py and netplay.py read the same verdict (this file's SYNCVIEW_SPLIT rows, the relay's DESYNC / RESYNC rows).
M.CHECK_STEPS = 60
M.SHIP_ROUND = 64
M.HEAL_STEPS = M.SHIP_ROUND + 1
M.CHECK_MAX_STEPS = 600
M.FLAP_SPLITS = 3
M.FLAP_STEPS = 1800
M.BACK_MAX = 3
M.BACK_WITHIN_S = 1800
M.CENSUS_STRIDE = 1800

-- A save of a person's, of the clock or a milestone, a join, a resync: what the PCs were at that step goes on from there.
M.ends = 0
function X4LAN_SPLIT_ENDS(why)
  M.ends, M.ended_by = M.ends + 1, why
end

-- So many splits told as apart came back within the last half hour.
local function backs_lately(st)
  local now, count = tonumber(M.now()) or 0, 0
  for _, at in ipairs(st.backs or {}) do
    if now - at < M.BACK_WITHIN_S then
      count = count + 1
    end
  end
  return count
end

-- The split told as apart is equal again (the rule's 'back'): 'healed', or 'apart' as before.
local function comes_back(st, sync, stride)
  local a, c = st.apart, type(sync) == 'table' and tonumber(sync.compared)
  if not c or type(a) ~= 'table' or a.why ~= 'stays' or a.final or not (M.cfg and M.cfg.native_gate_sector_owner) then
    return 'apart'
  end
  local n = tonumber(sync.mismatches) or 0
  local split = type(sync.split) == 'table' and sync.split or nil
  if (a.ends or M.ends) ~= M.ends then
    a.final = true
    return 'apart'
  end
  if n > (st.count or 0) then
    a.last, a.steps, st.count = split and split.last or c, n - (st.base or 0), n
  end
  if sync.diverged or c - a.last < M.HEAL_STEPS then
    return 'apart'
  end
  stride = tonumber(stride) or M.CENSUS_STRIDE
  if stride > 0 and math.floor(c / stride) <= math.floor(a.last / stride) then
    return 'apart'   -- the world itself has not been compared since
  end
  st.backs = st.backs or {}
  st.backs[#st.backs + 1] = tonumber(M.now()) or 0
  -- came_back: the newest one's start; the probe's split_gate holds the checks that would end the session from then on
  st.came_back, st.base, st.open, st.apart = a.start, n, nil, nil
  st.healed_split = {start = a.start, last = a.last, steps = a.steps, exact = a.exact, back = true}
  st.kind = 'healed'
  return 'healed'
end

-- st: the caller's state table; sync: M.parse's table; stride: the census stride (native_gate_world_hash_stride).
-- Returns the verdict ('in_sync', 'checking', 'healed', 'apart'); st.open (the split being checked), st.healed_split /
-- st.apart ({start, last, steps, why}) say which.
function X4LAN_SPLIT_JUDGE(st, sync, stride)
  if st.kind == 'apart' then
    return comes_back(st, sync, stride)
  end
  if type(sync) ~= 'table' or not tonumber(sync.compared) then
    return st.kind or 'in_sync'
  end
  local n, c = tonumber(sync.mismatches) or 0, sync.compared
  local split = type(sync.split) == 'table' and sync.split or nil
  if n > (st.count or 0) then
    local fresh = (st.count or 0) == 0
    if st.open and split and split.start - st.open.last >= M.HEAL_STEPS then
      -- nobody looked for a while (a load, a long frame): the split before this one healed in between
      st.healed = st.healed or {}
      st.healed[#st.healed + 1] = st.open.start
      st.base, st.open = st.count, nil
    end
    if not st.open then
      local start = split and split.start or (fresh and tonumber(sync.first)) or c
      st.open = {start = start, exact = split ~= nil or (fresh and tonumber(sync.first) ~= nil), ends = M.ends}
    end
    st.count = n
    st.open.last = split and split.last or c
  end
  local o = st.open
  if not o then
    return st.kind or 'in_sync'
  end
  stride = tonumber(stride) or M.CENSUS_STRIDE
  local why
  if o.exact and stride > 0 and o.start % stride == 0 then
    why = 'census'
  elseif (sync.diverged and c or o.last) - o.start >= M.CHECK_STEPS then
    why = backs_lately(st) >= M.BACK_MAX and 'often' or 'stays'
  elseif not sync.diverged and c - o.last >= M.HEAL_STEPS then
    st.healed = st.healed or {}
    st.healed[#st.healed + 1] = o.start
    local recent = 0
    for _, start in ipairs(st.healed) do
      if o.start - start < M.FLAP_STEPS then
        recent = recent + 1
      end
    end
    st.healed_split = {start = o.start, last = o.last, steps = n - (st.base or 0), exact = o.exact}
    st.base, st.open = n, nil
    if recent < M.FLAP_SPLITS then
      st.kind = 'healed'
      return 'healed'
    end
    why = 'often'
  elseif c - o.start >= M.CHECK_MAX_STEPS then
    why = 'flicker'
  else
    st.kind = 'checking'
    return 'checking'
  end
  st.kind, st.apart = 'apart', {start = o.start, last = o.last, steps = n - (st.base or 0), why = why, exact = o.exact, ends = o.ends}
  return 'apart'
end
M.judge = X4LAN_SPLIT_JUDGE

-- 'step 577' / 'steps 8 to 9': the healed split's words.
function M.split_words(s)
  if type(s) ~= 'table' then
    return ''
  end
  local steps = tonumber(s.steps) or 1
  if steps <= 1 then
    return 'One step differed at step ' .. M.grouped(s.start) .. ' and matched again'
  end
  return steps .. ' steps differed from step ' .. M.grouped(s.start) .. ' and matched again'
end

-- The verdict line: (text, colour name).
function M.verdict(view)
  local sync = view.sync
  if not sync then
    return 'SYNC UNKNOWN  (an older relay: no sync view)', 'text_lowlight'
  end
  if sync.age > M.STALE_S then
    return string.format('SYNC: no word from the relay for %d s', math.floor(sync.age)), 'text_warning'
  end
  local st = M.split_state or {}
  if st.kind == 'apart' then
    local a = st.apart or {}
    return string.format('OUT OF SYNC  since step %s  (mismatches %d%s)', M.grouped(a.start or sync.first), sync.mismatches,
      a.why == 'census' and '; the world census differs' or sync.diverged and '' or '; digests equal at this step'), 'text_error'
  end
  if st.kind == 'checking' then
    return 'IN SYNC  (checking a difference at step ' .. M.grouped(st.open and st.open.start or sync.first) .. ')', 'text_normal'
  end
  if st.kind == 'healed' then
    return 'IN SYNC  (' .. M.split_words(st.healed_split) .. ')', 'text_positive'
  end
  return 'IN SYNC  (every compared step equal)', 'text_positive'
end

-- A player's network and PC (11 Dec, the owner: "<player 3>'s ping is ridiculously high": that PC needs 54 ms a step and
-- its 'ping' held that): 'network 40 ms   PC 54 ms a step', and the word when its PC is what slows the game. The network
-- round trip leaves out the time the PC takes to answer (the relay's field 12); a relay without it: the round trip as
-- before, said as such. (text, slows: the words or nil)
function M.player_numbers(view, slot)
  local sync = view.sync
  if not sync or sync.age > M.STALE_S then
    return '', nil
  end
  local parts = {}
  local net = sync.net and sync.net[slot]
  if net then
    parts[#parts + 1] = 'network ' .. net .. ' ms'
  elseif sync.rtt[slot] then
    parts[#parts + 1] = 'round trip ' .. sync.rtt[slot] .. ' ms'
  end
  local step = sync.step_ms and sync.step_ms[slot]
  local slows
  if step then
    parts[#parts + 1] = 'PC ' .. step .. ' ms a step'
    local hz = tonumber(view.target) or 0
    local rate = sync.rate
    local room = hz > 0 and 1000 / hz or nil
    -- its step does not fit the rate's time; or its PC is the one the automatic rate was lowered for
    if room and step > room then
      slows = string.format('slows the game: %d ms per step; %d ms needed for full speed at %d steps a second', step,
        math.floor(room), hz)
    elseif rate and rate.why == 'a' and rate.slot == slot and hz > 0 then
      slows = string.format('sets the speed: %d ms per step, so the game runs at %d steps a second', step, hz)
    end
  end
  return table.concat(parts, '   '), slows
end

local function palette(slot)
  local taken = X4LAN_CHAT and X4LAN_CHAT.color_of and X4LAN_CHAT.color_of(slot)   -- what /color gave the player
  if taken then return taken end
  local core = X4LAN_UI_REPLAY_CORE
  local colours = type(core) == 'table' and core.PLAYER_PALETTE or nil
  local c = type(colours) == 'table' and colours[slot] or nil
  return type(c) == 'table' and c or nil
end

M.color = palette
-- A player's line is slow (the word on the session page; the numbers are on Advanced stats): there and back in SLOW_MS or more.
M.SLOW_MS = 180
function M.slow(slot)
  local view = M.read()
  local sync = type(view) == 'table' and view.sync or nil
  if not sync or sync.age > M.STALE_S then
    return false
  end
  local ms = tonumber(sync.net and sync.net[slot]) or tonumber(sync.rtt and sync.rtt[slot])
  return ms ~= nil and ms >= M.SLOW_MS
end

-- The lines of the view (Advanced stats and the overlay): {label, text, color, slot}.
function M.lines(view)
  local out = {}
  local text, color = M.verdict(view)
  out[#out + 1] = {label = 'Sync', text = text, color = color}
  local mismatch = (type(view.mod_mismatch) == 'string' and view.mod_mismatch ~= '' and view.mod_mismatch)
    or (type(M.mod_mismatch) == 'string' and M.mod_mismatch ~= '' and M.mod_mismatch) or nil
  if mismatch then
    out[#out + 1] = {label = 'Mods', text = mismatch, color = 'text_error'}
  end
  local busy = M.busy_text(view)
  if busy then
    out[#out + 1] = {label = 'Waiting', text = busy, color = 'text_warning'}
  end
  local sync = view.sync
  out[#out + 1] = {label = 'Step', text = M.grouped(view.step) .. (sync and sync.compared and
    ('   compared ' .. M.grouped(sync.compared)) or '') .. '   game ' .. M.clock(view.game, true)}
  if sync and next(sync.digests) then
    local parts = {}
    for slot = 1, 8 do
      if sync.digests[slot] then
        parts[#parts + 1] = slot .. ':' .. sync.digests[slot]
      end
    end
    local own = sync.digests[view.slot]
    out[#out + 1] = {label = 'Digests', text = table.concat(parts, '  '),
      color = sync.diverged and 'text_error' or 'text_normal'}
    out[#out + 1] = {label = 'This PC', text = 'player ' .. tostring(view.slot) .. '  digest ' .. tostring(own or '-')}
  end
  out[#out + 1] = {label = 'Speed', text = string.format('steps/s %4.1f / %d   fps %d', view.sps or 0, view.target or 0,
    math.floor((view.fps or 0) + 0.5))}
  local window = {}
  local k = sync and sync.k or view.k
  local pilot = sync and sync.pilot or view.pilot
  if k then
    window[#window + 1] = 'window k ' .. k
  end
  if pilot then
    window[#window + 1] = 'input delay ' .. pilot .. ' steps'
  end
  window[#window + 1] = view.mode or 'relay'
  out[#out + 1] = {label = 'Network', text = table.concat(window, '   ')}
  for slot = 1, tonumber(view.clients) or 0 do
    local name = type(view.names) == 'table' and view.names[slot] or ('Player ' .. slot)
    local numbers, slows = M.player_numbers(view, slot)
    out[#out + 1] = {label = slot == 1 and 'Players' or '', slot = slot,
      text = (string.format('%d %-16s %s', slot, M.cut(name, 16), numbers):gsub('%s+$', ''))}
    if slows then
      out[#out + 1] = {label = '', text = '  ' .. slows, color = 'text_warning'}
    end
  end
  out[#out + 1] = {label = 'Session', text = 'uptime ' .. M.clock(view.uptime) .. '   ' .. tostring(view.release or '')}
  return out
end

-- ---- the view's numbers (M.read) ----------------------------------------------------------------------------------
local function status()
  local g = M.gate
  if g and type(g.poll) == 'function' then
    local ok, s = pcall(g.poll)
    if ok and type(s) == 'table' then
      return s
    end
  end
  return {}
end

local function game_time()
  if type(GetCurTime) == 'function' then
    local ok, t = pcall(GetCurTime)
    if ok and type(t) == 'number' then
      return t
    end
  end
  return nil
end

-- The PCs' check values of the view's newest compared step as <slot:hex,...>, nil without any; and whether they differ.
function M.digests_text(sync)
  local digests, one, apart = {}, nil, false
  for slot, hex in pairs(sync.digests or {}) do
    digests[#digests + 1] = tostring(slot) .. ':' .. tostring(hex)
    apart = apart or (one ~= nil and one ~= hex)
    one = one or hex
  end
  table.sort(digests)
  return #digests > 0 and table.concat(digests, ',') or nil, apart
end

-- The relay's first differing step, once per value: the row SYNCVIEW_OUT first=<step> compared=<step> mismatches=<n>
-- diverged=<true|false> digests=<slot:hex,...>. The launcher reads it in this client's log (session.monitor_play's
-- client_hook, netplay.Flow.client_line) and makes the automatic desync report on every player's PC within seconds of
-- the split, a joiner's too (docs/NETPLAY.md "Problem reports"). A log row only: nothing else reads it.
function M.note_out(sync)
  if type(sync) ~= 'table' or type(sync.first) ~= 'number' or M.out_first == sync.first then
    return
  end
  M.out_first = sync.first
  local digests = M.digests_text(sync)
  log(string.format('SYNCVIEW_OUT first=%d compared=%s mismatches=%d diverged=%s digests=%s', sync.first,
    tostring(sync.compared or '-'), tonumber(sync.mismatches) or 0, tostring(sync.diverged == true), digests or '-'))
  if type(X4LAN_STATUS_ROWS) == 'function' then   -- the module statuses a hosted game's log left out until now (the probe)
    pcall(X4LAN_STATUS_ROWS, 'desync')
  end
end

-- The verdict of a split, once per change (X4LAN_SPLIT_JUDGE): SYNCVIEW_SPLIT kind=<checking|healed|apart|back> start=<step>
-- last=<step> steps=<n> [why=<stays|flicker|census|often>] [digests=<slot:hex,...>]. The launcher reads it in this client's log (rejoin.py: the host's
-- page; netplay.py: the desync report's second part only for a real desync). A log row only.
function M.note_split(kind)
  local st = M.split_state or {}
  local s = kind == 'apart' and st.apart or kind == 'healed' and st.healed_split or kind == 'checking' and st.open or nil
  if type(s) ~= 'table' then
    return
  end
  local dg = (kind == 'apart' and M.last_digests) and (' digests=' .. M.last_digests) or ''
  log(string.format('SYNCVIEW_SPLIT kind=%s start=%s last=%s steps=%s%s%s', s.back and 'back' or kind, tostring(s.start), tostring(s.last or s.start),
    tostring(s.steps or '-'), s.why and (' why=' .. s.why) or '', dg))
end

function M.hz_now()   -- the step rate now (the dynamic step rate moves it: core/tick_rate.h)
  if M.cfg.native_gate_tick_dynamic and M.gate and type(M.gate.tick_now) == 'function' then
    local ok, hz = pcall(M.gate.tick_now)
    if ok and tonumber(hz) then
      return tonumber(hz)
    end
  end
  return tonumber(M.cfg.native_gate_tick_hz) or 60
end

function M.read()
  local t = M.now()
  local s = status()
  local step = tonumber(s.issued) or tonumber(s.completed) or 0
  local text
  if M.gate and type(M.gate.sync_view) == 'function' then
    local ok, v = pcall(M.gate.sync_view)
    text = ok and v or nil
  end
  local view = M.view or {}
  if M.rate_at and t > M.rate_at then
    view.sps = (step - (M.rate_step or step)) / (t - M.rate_at)
    view.fps = (M.frames - (M.rate_frames or M.frames)) / (t - M.rate_at)
  end
  if not M.rate_at or t - M.rate_at >= 1 then
    M.rate_at, M.rate_step, M.rate_frames = t, step, M.frames
  end
  view.sync = M.parse(text)
  M.note_out(view.sync)
  -- The newest values that differ, for the 'apart' row: the host's launcher reads from them which PC to bring back. (Until
  -- 25 Dec they were the first split's, for the whole game: after a split that healed, the next one named nobody or another PC.)
  if view.sync then
    local digests, apart = M.digests_text(view.sync)
    M.last_digests = apart and digests or M.last_digests
  end
  M.split_state = M.split_state or {}
  local before = M.split_state.kind
  local healed = M.split_state.healed_split
  local kind = X4LAN_SPLIT_JUDGE(M.split_state, view.sync, M.cfg and M.cfg.native_gate_world_hash_stride)
  if kind ~= before or M.split_state.healed_split ~= healed then
    M.note_split(kind)
  end
  view.step, view.game, view.slot, view.clients = step, game_time(), M.slot, M.clients
  view.target = M.hz_now()
  view.uptime = t - (M.started_at or t)
  view.release = M.release
  local names, shown = {}, {}
  local chat = X4LAN_CHAT
  for slot = 1, tonumber(M.clients) or 0 do
    local ok, name = false, nil
    if type(chat) == 'table' and type(chat.section) == 'table' and type(chat.section.name_of) == 'function' then
      ok, name = pcall(chat.section.name_of, slot)
      local oks, drawn = pcall(chat.section.shown or chat.section.name_of, slot)
      shown[slot] = oks and type(drawn) == 'string' and drawn or nil
    end
    names[slot] = ok and type(name) == 'string' and name or ('Player ' .. slot)
  end
  view.names, view.shown = names, shown
  local okn, network = false, nil
  if type(M.network) == 'function' then
    okn, network = pcall(M.network)
  end
  view.mode = M.mode_text(okn and network or nil)
  view.mod_mismatch = M.mod_mismatch
  M.view = view
  return view
end

-- ---- performance (6 Dec; since 1 Jan 2027 the page Advanced stats only) ---------------------------------------------------------------
-- What the game's speed is, whom it waits for and where this PC's step goes, in ms, the biggest part first. Everything
-- here is read from counters the gate and the relay keep anyway, and only while that page is open: closed, it costs
-- the one test of M.on in M.update. Open, one gate.frame_timing and one gate.render_split per step (the last step's
-- values), and once a second the sums; every figure is a second's mean. M.perf.cost_us: what that takes per UI frame
-- (SYNCVIEW_STATUS perf_us=), and it counts as the mod's own time.
--
-- The step, on the main thread (gate.frame_timing, core/gate_timing.h): wait + pace + frame + outside = the wall time
-- per step (what 1000 / steps a second says). Busy = frame + outside, of it:
--   pre      the gate before the step: join (X4's traffic and region passes are waited for), the rest is ours
--   sim      the MoveWorker's step: the pathing join (gate.travel_determinism_status sum_join_*, of its wait the end spent
--            on the radar alone: gate.gravidar_overlap_status sum_wait_us), our Lua (M.probe_us), the render preparation
--            (slot10_us), and all else X4 simulates, which only the stack sampler can split further
--   other    busy - pre - sim: drawing and what runs beside nothing
-- wait holds both the time kept free to run at the fixed rate and the wait for the other players (the in-between pictures
-- are drawn in it: presentation/render/render_frames.h rf_boundary), so it is split by the rate: what a step took beyond the longer
-- of its slot (1000 / rate) and this PC's own work was spent on the others.
-- Other players' own step times are not on the wire; the relay sends how long the game waited for each (NGSYNC held).
M.HISTORY = 40                 -- seconds of the little graph
M.WORST_S = 60                 -- the worst step is the last minute's
M.SLOW_HELD = 8                -- % of the time waited for a player from which the box names it

local function gate_text(name)
  local f = M.gate and M.gate[name]
  if type(f) ~= 'function' then
    return nil
  end
  local ok, text = pcall(f)
  return ok and type(text) == 'string' and text or nil
end

local function field(text, name)   -- ' name=123' (the leading space: 'wait_us' is not 'sum_wait_us')
  return text and tonumber(text:match(' ' .. name .. '=(%-?%d+)')) or nil
end

function M.wall()   -- seconds of real time
  local g = M.gate
  if g and type(g.qpc_us) == 'function' then
    local ok, us = pcall(g.qpc_us)
    if ok and type(us) == 'number' then
      return us / 1e6
    end
  end
  return M.now()
end

function M.perf_reset()
  M.perf = {n = 0, sim = 0, join = 0, slot10 = 0, probe = 0, self_us = 0, updates = 0, worst = 0, history = {}}
  M.probe_us = nil
end

-- Every UI frame while the box is on: the last step's values, once per step.
function M.perf_sample()
  local p = M.perf
  local text = gate_text('frame_timing')
  if not text then
    return
  end
  local frames, wait, frame, outside = text:match('^frames=(%d+) wait_us=(%d+) frame_us=(%d+) outside_us=(%d+)')
  if not frames or frames == p.frames then
    return
  end
  local first = p.frames == nil
  p.frames, p.text = frames, text
  if first then
    return
  end
  p.n = p.n + 1
  p.sim = p.sim + (field(text, 'sim_us') or 0)
  p.join = p.join + (field(text, 'join_us') or 0)
  local split = gate_text('render_split')
  p.slot10 = p.slot10 + (tonumber(split and split:match('slot10_us=(%d+)')) or 0)
  p.probe = p.probe + (tonumber(M.probe_us) or 0)
  local step = tonumber(wait) + tonumber(frame) + tonumber(outside) + (field(text, 'pace_us') or 0)
  if step > p.worst then
    p.worst = step
  end
end

local SUMS = {wait = 'sum_wait_us', frame = 'sum_frame_us', outside = 'sum_outside_us', pre = 'sum_pre_us', pace = 'sum_pace_us'}

local function counters()
  local text = M.perf.text
  if not text then
    return nil
  end
  local c = {steps = tonumber(M.perf.frames)}
  for name, key in pairs(SUMS) do
    c[name] = field(text, key)
    if not c[name] then
      return nil
    end
  end
  local travel = gate_text('travel_determinism_status')
  local a, b, d = field(travel, 'sum_join_pre_us'), field(travel, 'sum_join_wait_us'), field(travel, 'sum_join_post_us')
  c.path = a and b and d and a + b + d or nil
  c.radar = field(gate_text('gravidar_overlap_status'), 'sum_wait_us')
  local rf = gate_text('render_frames_status')
  local drawn, extra = field(rf, 'steps'), field(rf, 'rframes')
  if drawn and extra and drawn > 0 then
    c.pictures = drawn + extra + (field(gate_text('render_midstep_status'), 'draws') or 0)
  end
  return c
end

-- Once a second: the means since the last time (M.perf.now), nil while there are none.
function M.perf_second()
  local p, t = M.perf, M.wall()
  if p.at and t - p.at < 1 and t >= p.at then
    return
  end
  local c = counters()
  local was, dt = p.was, p.at and t - p.at
  p.at, p.was = t, c
  local n, steps = p.n, c and was and c.steps - was.steps or 0
  -- the box was hidden, the game stood (a load, a pause) or the counters began again: start over, show nothing false
  if not c or not was or n < 1 or steps < 1 or dt > 10 then
    p.n, p.sim, p.join, p.slot10, p.probe, p.self_us, p.updates, p.worst = 0, 0, 0, 0, 0, 0, 0, 0
    if was and dt and dt <= 10 and p.now then
      p.now.sps, p.now.fps = 0, nil
    end
    return
  end
  local function per(name)
    local x = c[name] and was[name] and (c[name] - was[name]) / steps / 1000
    return x and x >= 0 and x or nil
  end
  local function mean(name)
    return p[name] / n / 1000
  end
  local hz = M.hz_now()
  local slot = 1000 / hz
  local now = {sps = steps / dt, hz = hz, slot = slot}
  if c.pictures and was.pictures then
    now.fps = (c.pictures - was.pictures) / dt
  end
  local busy = per('frame') + per('outside')
  local idle = per('wait') + per('pace')
  now.busy, now.total = busy, busy + idle
  local others = math.max(0, math.min(idle, now.total - math.max(slot, busy)))
  local joined = math.min(mean('join'), per('pre'))
  local panel = p.updates > 0 and p.self_us / n / 1000 or 0
  local mod = per('pre') - joined + mean('probe') + panel
  local path, radar = per('path'), per('radar')
  if path and radar then
    radar = math.min(radar, path)
    path = path - radar
  end
  local known = (path or 0) + (path and radar or 0) + mean('slot10') + mean('probe') + panel
  local step = math.max(0, math.min(mean('sim'), busy - per('pre')))
  local world = math.max(0, step - known)
  local parts = {}
  local function add(name, ms, quiet)
    if ms then
      parts[#parts + 1] = {name = name, ms = ms, quiet = quiet, at = #parts}
    end
  end
  add('Ships, AI, scripts, physics, menus', world)
  add('Ship pathfinding', path)
  add('Radar', path and radar)
  add('Preparing the picture', mean('slot10'))
  add('Traffic and asteroid fields', joined)
  add('The mod itself', mod)
  add('Waiting for the other players', others, true)
  add('Spare time at this speed', idle - others, true)
  local sum = 0
  for _, part in ipairs(parts) do
    sum = sum + part.ms
  end
  add('Other (drawing, sound)', math.max(0, now.total - sum))
  table.sort(parts, function(a, b)
    if (a.quiet or false) ~= (b.quiet or false) then
      return not a.quiet   -- the work first, then the waiting
    end
    if a.ms ~= b.ms then
      return a.ms > b.ms
    end
    return a.at < b.at
  end)
  now.parts, now.others, now.idle = parts, others, idle
  p.cost_us = p.updates > 0 and p.self_us / p.updates or nil
  local h = p.history
  h[#h + 1] = {t = t, ms = p.worst / 1000}
  while #h > M.WORST_S do
    table.remove(h, 1)
  end
  p.now = now
  p.n, p.sim, p.join, p.slot10, p.probe, p.self_us, p.updates, p.worst = 0, 0, 0, 0, 0, 0, 0, 0
  if not p.mem_at or t - p.mem_at >= 5 then
    p.mem_at = t
    local bytes = tonumber((gate_text('memory_status') or ''):match('^private=(%d+)'))
    p.gb = bytes and bytes > 0 and bytes / 2 ^ 30 or nil
  end
end

-- '.' a second whose worst step was fine, ':' a slow one (over 1.5 steps' time), '#' a stutter (over 3), newest last;
-- and the worst of them all (ms, seconds ago).
function M.perf_history()
  local p = M.perf
  local out, worst, at = {}, 0, nil
  local slot = p.now and p.now.slot or 33
  for i, second in ipairs(p.history) do
    if second.ms >= worst then
      worst, at = second.ms, second.t
    end
    if i > #p.history - M.HISTORY then
      out[#out + 1] = second.ms > 3 * slot and '#' or second.ms > 1.5 * slot and ':' or '.'
    end
  end
  return table.concat(out), worst, at and math.max(0, math.floor((p.at or at) - at)) or 0
end

-- Who sets the pace, in words: (text, colour name).
function M.perf_verdict(view)
  local busy = M.busy_text(view)
  if busy then
    return busy, 'text_warning'
  end
  local now = M.perf.now
  if now.sps < 0.5 then
    return 'the game stands still', 'text_warning'
  end
  if now.sps >= 0.97 * now.hz then
    return 'full speed', 'text_positive'
  end
  local held = view.sync and view.sync.age <= M.STALE_S and view.sync.held or nil
  local slot, most
  for s, share in pairs(held or {}) do
    if not most or share > most or (share == most and s < slot) then
      slot, most = s, share
    end
  end
  if most and most >= M.SLOW_HELD then
    if slot == view.slot then
      return 'this PC is the slowest: the others wait for it', 'text_warning'
    end
    return 'waiting for ' .. M.name_in(view, slot), 'text_warning'
  end
  if now.busy > now.slot then
    return string.format('this PC needs %.0f ms a step, full speed allows %.0f', now.busy, now.slot), 'text_warning'
  end
  if now.others > 0.1 * now.total then
    return 'waiting for the other players or the connection', 'text_warning'
  end
  return 'a little under full speed', 'text_normal'
end

-- The box's lines: the verdict, the performance, then the session's lines; M.lines alone until there are figures.
-- Every line of the page Advanced stats. Asking for them keeps the performance measured (M.update) for two seconds more.
function M.stats_lines()
  M.watch_until = M.now() + 2
  return M.box_lines(M.read())
end
function M.box_lines(view)
  local lines = M.lines(view)
  local now = M.perf and M.perf.now
  if not now then
    return lines
  end
  local out = {lines[1]}
  local function row(label, text, colour, slot)
    out[#out + 1] = {label = label, text = text, color = colour, slot = slot}
  end
  row('Speed', string.format('%.1f of %d steps/s   %.2fx real time%s', now.sps, now.hz, now.sps / now.hz,
    now.fps and string.format('   %d fps', math.floor(now.fps + 0.5)) or ''))
  local rate = M.rate_text(view)
  if rate then
    row('Rate', rate)
  end
  local text, colour = M.perf_verdict(view)
  row('', text, colour)
  local graph, worst, ago = M.perf_history()
  row('Last min', string.format('%s  worst step %.0f ms, %d s ago', graph, worst, ago))
  local sync = view.sync
  local fresh = sync and sync.age <= M.STALE_S
  for slot = 1, tonumber(view.clients) or 0 do
    local held = fresh and sync.held and sync.held[slot]
    local numbers, slows = M.player_numbers(view, slot)
    local name = type(view.names) == 'table' and view.names[slot] or ('Player ' .. slot)
    row(slot == 1 and 'Players' or '', (string.format('%d %-12s %s%s', slot, M.cut(name, 12), numbers,
      held and string.format('   waited for it %d%%', math.floor(held + 0.5)) or ''):gsub('%s+$', '')), nil, slot)
    if slows then
      row('', '  ' .. slows, 'text_warning')
    end
  end
  local pilot = sync and sync.pilot or view.pilot
  if pilot then
    row('Input', string.format('%d ms from key to ship (%d steps)', math.floor(pilot * now.total + 0.5), pilot))   -- at today's step time
  end
  row('This PC', string.format('%.1f ms a step%s', now.total, M.perf.gb and string.format('   X4 uses %.1f GB', M.perf.gb) or ''))
  for _, part in ipairs(now.parts) do
    local bars = math.min(20, math.floor(20 * part.ms / math.max(now.total, 0.001) + 0.5))
    row('', string.format('%-34s %5.1f %s', part.name, part.ms, string.rep('|', bars)), part.quiet and 'text_lowlight' or nil)
  end
  for i = 2, #lines do
    local line = lines[i]
    if not line.slot and line.label ~= 'Speed' then
      out[#out + 1] = line.label == 'This PC' and {label = 'Mine', text = line.text, color = line.color} or line
    end
  end
  return out
end

-- The connection in words, NEVER an address (0.25.1 showed the relay's IP here, so a stream of the box or the page showed
-- the host's address): relay / direct / LAN from the lobby's state (M.network, the probe's), and the relay site's region
-- when it is a plain name. Without a lobby's state (a test rig): 'relay'. The address is on the session page only, behind
-- its own "Show" that is off by default (native_gate_lobby.lua UI.sync_rows, M.address), never in M.lines.
M.MODES = {direct = 'direct', relay = 'relay', lan = 'LAN'}
function M.mode_text(network)
  if type(network) ~= 'table' then
    return 'relay'
  end
  local text = M.MODES[network.mode] or 'relay'
  if network.mode == 'direct' and network.path == 'vlan' then
    text = 'virtual LAN'   -- the host's relay over a virtual LAN (docs/NETPLAY.md "The connection path")
  end
  local region = type(network.region) == 'string' and network.region or nil
  -- a region is a short name ('eu', 'us-east'); anything with a digit run, a dot or a colon could be an address
  if region and #region <= 24 and region:match('^%a[%w _%-]*$') and not region:find('%d%d') then
    text = text .. ' (' .. region .. ')'
  end
  return text
end

-- The relay's address as this PC sends to it (HOST:PORT), for the session page's "Show" only (support); nil without one.
function M.address()
  local cfg = M.cfg or {}
  local host = cfg.native_gate_relay_host or cfg.host
  if host == nil then
    return nil
  end
  return tostring(host) .. ':' .. tostring(cfg.port or '?')
end

-- ---- corner network-health icon -----------------------------------------------------------------------------------
-- Subtle Battlefield/Overwatch-style corner status indicator: completely hidden (zero widget frames) while healthy,
-- appearing in the top-right corner only after sustained elevated ping, packet loss/resends, or a network wait stall.
function M.net_enabled()
  return not (M.cfg and M.cfg.native_gate_net_icon == false)
end

function M.net_reset()
  M.net = {state = 'ok', cause = nil, label = '', tip = '', samples = {},
    ping = nil, loss = 0, d_resends = 0, wait_ms = 0, pending = nil, pending_since = nil}
end

function M.net_resends()
  local text = gate_text('lookahead_status')
  return text and tonumber((' ' .. text):match(' resends=(%d+)')) or nil
end

-- Rolling-window resend rate: returns (loss_pct, d_resends) over the last M.NET_LOSS_WINDOW_S seconds.
function M.net_loss_sample(t, resends, step)
  if type(resends) ~= 'number' then
    return 0, 0
  end
  if not M.net then
    M.net_reset()
  end
  local samples = M.net.samples
  if #samples > 0 and (resends < samples[#samples].resends or t < samples[#samples].t) then
    samples = {}
    M.net.samples = samples
  end
  samples[#samples + 1] = {t = t, resends = resends, step = tonumber(step) or 0}
  local cutoff = t - M.NET_LOSS_WINDOW_S
  while #samples > 2 and samples[1].t < cutoff do
    table.remove(samples, 1)
  end
  local oldest = samples[1]
  local d_resends = resends - oldest.resends
  if d_resends <= 0 then
    return 0, 0
  end
  local d_steps = math.max(1, (tonumber(step) or 0) - oldest.step)
  return 100 * d_resends / math.max(d_steps, d_resends), d_resends
end

-- Pure 3-state classifier: returns (severity, cause, compact_label, tooltip).
-- Suppresses false Loss alerts when a peer is CPU-busy or when low-volume resends happen on localhost/LAN (RTT <= 20 ms).
function M.net_classify(ping_ms, loss_pct, d_resends, wait_ms, stale_s, peer_busy)
  if stale_s and stale_s > M.STALE_S then
    return 'bad', 'wait', 'Wait',
      string.format('No relay update for %ds  (Ctrl+Shift+S for details)', math.floor(stale_s))
  end
  if wait_ms and wait_ms >= M.NET_WAIT_BAD_MS then
    return 'bad', 'wait', 'Wait',
      string.format('Waiting on network (%.1fs)  (Ctrl+Shift+S for details)', wait_ms / 1000)
  end
  local local_jitter = ping_ms ~= nil and ping_ms <= M.NET_LOCAL_RTT_MS and (d_resends or 0) < M.NET_LOCAL_RESENDS_MIN
  local check_loss = not peer_busy and not local_jitter
  if check_loss and loss_pct and loss_pct >= M.NET_LOSS_BAD and d_resends and d_resends >= M.NET_RESENDS_BAD then
    return 'bad', 'loss', 'Loss',
      string.format('High packet loss (%.0f%%, %d resends)  (Ctrl+Shift+S for details)', loss_pct, d_resends)
  end
  if ping_ms and ping_ms >= M.NET_PING_BAD then
    local ms = math.floor(ping_ms + 0.5)
    return 'bad', 'ping', string.format('%dms', ms),
      string.format('Very high ping (%d ms)  (Ctrl+Shift+S for details)', ms)
  end
  if check_loss and loss_pct and loss_pct >= M.NET_LOSS_WARN and d_resends and d_resends >= M.NET_RESENDS_WARN then
    return 'warn', 'loss', 'Loss',
      string.format('Packet loss (%.0f%%, %d resends)  (Ctrl+Shift+S for details)', loss_pct, d_resends)
  end
  if ping_ms and ping_ms >= M.NET_PING_WARN then
    local ms = math.floor(ping_ms + 0.5)
    return 'warn', 'ping', string.format('%dms', ms),
      string.format('High ping (%d ms)  (Ctrl+Shift+S for details)', ms)
  end
  return 'ok', nil, '', ''
end

-- Hysteresis state machine: avoids flicker on single-tick spikes or boundary oscillation.
function M.net_step(t, ping_ms, loss_pct, d_resends, wait_ms, stale_s, peer_busy)
  if not M.net then
    M.net_reset()
  end
  local net = M.net
  local raw, cause, label, tip = M.net_classify(ping_ms, loss_pct, d_resends, wait_ms, stale_s, peer_busy)
  net.ping, net.loss, net.d_resends, net.wait_ms = ping_ms, loss_pct or 0, d_resends or 0, wait_ms or 0
  if raw == net.state then
    net.pending, net.pending_since = nil, nil
    if net.state ~= 'ok' then
      net.cause, net.label, net.tip = cause, label, tip
    end
    return net.state
  end
  local target = net.state == 'ok' and 'unhealthy' or raw
  if net.pending ~= target or not net.pending_since or t < net.pending_since then
    net.pending, net.pending_since = target, t
  end
  local hold = net.state == 'ok' and M.NET_SHOW_S
    or raw == 'ok' and M.NET_HIDE_S
    or raw == 'bad' and M.NET_ESCALATE_S
    or M.NET_DEESCALATE_S
  if t - net.pending_since >= hold then
    local prev = net.state
    net.state = raw
    net.pending, net.pending_since = nil, nil
    if raw == 'ok' then
      net.cause, net.label, net.tip = nil, '', ''
    else
      net.cause, net.label, net.tip = cause, label, tip
    end
    if prev ~= raw then
      log(string.format('NET_ICON state=%s cause=%s label=%s', raw, tostring(net.cause or '-'), tostring(net.label or '-')))
    end
  elseif net.state ~= 'ok' and raw ~= 'ok' then
    net.cause, net.label, net.tip = cause, label, tip
  end
  return net.state
end

function M.net_poll(t, view, wait_ms)
  if not M.net then
    M.net_reset()
  end
  local sync = view and view.sync or nil
  local ping_ms, stale_s
  if sync then
    if sync.age and sync.age > M.STALE_S then
      stale_s = sync.age
    else
      local slot = view.slot
      ping_ms = (sync.net and sync.net[slot]) or (sync.rtt and sync.rtt[slot])
    end
  end
  local resends = M.net_resends()
  local loss_pct, d_resends = M.net_loss_sample(t, resends, view and view.step)
  local peer_busy = view ~= nil and M.busy_other(view) ~= nil
  return M.net_step(t, ping_ms, loss_pct, d_resends, tonumber(wait_ms) or 0, stale_s, peer_busy)
end

function M.want_net_icon()
  return not M.on and not M.stall and M.net_enabled() and M.net ~= nil and M.net.state ~= 'ok'
end

-- ---- Live Sector & Activity Context + Steam Rich Presence (presentation-only, throttled) --------------------------
-- Read-only UI Lua queries only (zero simulation writes, zero per-frame ffi.cdef). Pushes a privacy-safe status line
-- + anonymous session group to X4's already-loaded steam_api64.dll via gate.steam_rich_presence and emits throttled
-- PRESENCE_STATE log rows for the launcher's Discord Rich Presence bridge. Fails silent on GOG / offline / disabled.
function M.steam_enabled()
  return not (M.cfg and M.cfg.native_gate_steam_presence == false)
end

function M.steam_reset()
  M.steam = {at = nil, key = nil, group_id = nil}
  M.presence = {at = nil, log_at = nil, log_key = nil, activity = nil, sector = nil}
end

local function clean_presence_text(text, limit)
  if type(text) ~= 'string' then
    return nil
  end
  local s = text:gsub('[%c=|]+', ' ')
  s = s:gsub('%d+%.%d+%.%d+%.%d+[:%d]*', '')
  s = s:gsub('%s+', ' '):gsub('^%s+', ''):gsub('%s+$', '')
  if s == '' then
    return nil
  end
  limit = limit or 48
  if #s > limit then
    s = s:sub(1, limit):gsub('%s+$', '')
  end
  return s ~= '' and s or nil
end

local TRADING_MENUS = {
  TradeMenu = true,
  MapMenu = true,
  StationConfigurationMenu = true,
  StationOverviewMenu = true,
  ShipConfigurationMenu = true,
  TraderInventoryMenu = true,
  TransactionLogMenu = true,
  PropertyMenu = true,
}

local function is_trading_menu_name(name)
  if type(name) ~= 'string' or name == '' then
    return false
  end
  if TRADING_MENUS[name] then
    return true
  end
  local lo = name:lower()
  if lo == 'toplevelmenu' or lo == 'dockedmenu' or lo == 'optionsmenu' or lo == 'startmenu' or lo == 'helptextmenu' then
    return false
  end
  return lo:find('trade', 1, true) ~= nil or lo:find('stationconfig', 1, true) ~= nil
    or lo:find('shipconfig', 1, true) ~= nil or lo:find('property', 1, true) ~= nil
end

-- Pure priority-ordered activity classifier:
-- In Combat > Spacesuit EVA > Trading > Scanning > Riding Highway > Travel Drive > On Station > Cruising > Idling.
function M.classify_activity(info)
  info = type(info) == 'table' and info or {}
  if info.in_combat or info.weapons_firing
    or (type(info.shield_pct) == 'number' and info.shield_pct < 95 and info.has_shield ~= false) then
    return 'In Combat'
  end
  if info.spacesuit or (type(info.macro) == 'string' and info.macro:lower():find('spacesuit', 1, true) ~= nil) then
    return 'Spacesuit EVA'
  end
  if info.trading_menu then
    return 'Trading'
  end
  if type(info.mode) == 'string' and info.mode:lower():find('scan', 1, true) ~= nil then
    return 'Scanning'
  end
  if info.in_highway then
    return 'Riding Highway'
  end
  if type(info.mode) == 'string' and info.mode:lower():find('travel', 1, true) ~= nil then
    return 'Travel Drive'
  end
  if info.docked or info.on_foot then
    return 'On Station'
  end
  if type(info.speed) == 'number' and info.speed >= 5 then
    return 'Cruising'
  end
  return 'Idling'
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

local function to_lua_id(raw)
  if not is_nonzero_id(raw) then
    return nil
  end
  if type(ConvertStringToLuaID) == 'function' then
    local text = tostring(raw):gsub('ULL$', ''):gsub('LL$', '')
    local ok, lid = pcall(ConvertStringToLuaID, text)
    if ok and is_nonzero_id(lid) then
      return lid
    end
  end
  return raw
end

local function comp_prop(lua_id, prop)
  if not lua_id or type(GetComponentData) ~= 'function' then
    return nil
  end
  local ok, val = pcall(GetComponentData, lua_id, prop)
  return ok and val or nil
end

local function read_player_id(global_fn, ffi_name, keep_zero)
  if type(global_fn) == 'function' then
    local ok, val = pcall(global_fn)
    if ok and (is_nonzero_id(val) or (keep_zero and tonumber(val) == 0)) then
      return val
    end
  end
  local f = M.ffi
  if f and type(f) == 'table' and f.C then
    local ok, val = pcall(function() return f.C[ffi_name]() end)
    if ok and (is_nonzero_id(val) or (keep_zero and tonumber(val) == 0)) then
      return val
    end
  end
  return nil
end

-- The third return is the local HUD speed in m/s. GetComponentData has no 'speed' key.
local function player_speed()
  if type(GetPlayerSpeed) ~= 'function' then return nil end
  local ok, _, _, speed = pcall(GetPlayerSpeed)
  speed = ok and tonumber(speed)
  if speed and math.abs(speed) < math.huge then return speed end
end

-- Read-only, pcall-guarded live context snapshot: returns (activity_label, sector_name) or (nil, nil) when unavailable.
function M.live_context()
  local info = {}
  local observed = false

  local ship_raw = read_player_id(GetPlayerOccupiedShipID, 'GetPlayerOccupiedShipID')
  local container_raw = read_player_id(GetPlayerContainerID, 'GetPlayerContainerID')
  local ship_lua = to_lua_id(ship_raw)
  local container_lua = to_lua_id(container_raw)
  if ship_lua or container_lua then
    observed = true
  end

  if type(GetPlayerActivity) == 'function' then
    local ok, mode = pcall(GetPlayerActivity)
    if ok and type(mode) == 'string' and mode ~= '' then
      info.mode = mode
      observed = true
    end
  end

  -- Check open menus for Trading / Station / Map views or DockedMenu.
  if type(Helper) == 'table' and type(Helper.currentMenu) == 'table' and Helper.currentMenu.name then
    local mname = Helper.currentMenu.name
    if is_trading_menu_name(mname) then
      info.trading_menu = true
      observed = true
    elseif mname == 'DockedMenu' then
      info.docked = true
      observed = true
    end
  end
  if type(Menus) == 'table' then
    for _, m in ipairs(Menus) do
      if type(m) == 'table' and m.shown then
        if is_trading_menu_name(m.name) then
          info.trading_menu = true
          observed = true
        elseif m.name == 'DockedMenu' then
          info.docked = true
          observed = true
        end
      end
    end
  end

  local target_lua = ship_lua or container_lua
  local target_raw = ship_raw or container_raw
  local sector
  if target_lua then
    local sname = comp_prop(target_lua, 'sector')
    if type(sname) == 'string' and sname ~= '' then
      sector = sname
    else
      local sid = comp_prop(target_lua, 'sectorid')
      if is_nonzero_id(sid) then
        sector = comp_prop(sid, 'name')
      end
    end
    if not sector and target_raw and M.ffi and type(M.ffi) == 'table' and M.ffi.C then
      local ok, sraw = pcall(function() return M.ffi.C.GetContextByClass(target_raw, 'sector', true) end)
      if ok and is_nonzero_id(sraw) then
        sector = comp_prop(to_lua_id(sraw), 'name')
      end
    end
  end

  if ship_lua then
    info.macro = comp_prop(ship_lua, 'macro')
    if comp_prop(ship_lua, 'isdocked') == true then
      info.docked = true
    end
    -- GetComponentData knows no word for being attacked, firing, speed or a highway: X4 writes an error row for each
    -- word it does not know (24 Dec: five at every poll), so only words X4's own menus use are asked here.
    local spct = tonumber(comp_prop(ship_lua, 'shieldpercent'))
    local smax = tonumber(comp_prop(ship_lua, 'shieldmax'))
    if spct ~= nil then
      info.shield_pct = spct
      info.has_shield = smax == nil or smax > 0
    end
    if ship_raw and M.ffi and type(M.ffi) == 'table' and M.ffi.C then
      -- Prefer the occupied ship's details when the HUD has declared GetComponentDetails.
      local oks, spd = pcall(function() return tonumber(M.ffi.C.GetComponentDetails(ship_raw, '').speed) end)
      if oks and spd and math.abs(spd) < math.huge then
        info.speed = spd
      end
      local ok, hw = pcall(function() return M.ffi.C.GetContextByClass(ship_raw, 'highway', false) end)
      if ok and is_nonzero_id(hw) then
        info.in_highway = true
      end
      local okc, is_suit = pcall(function() return M.ffi.C.IsComponentClass(ship_raw, 'spacesuit') end)
      if okc and is_suit == true then
        info.spacesuit = true
      end
    end
    if info.speed == nil then info.speed = player_speed() end
    if not info.in_highway and type(GetContextByClass) == 'function' then
      local ok, hw = pcall(GetContextByClass, ship_lua, 'highway', false)
      if ok and is_nonzero_id(hw) then info.in_highway = true end
    end
  elseif container_lua then
    info.on_foot = true
  end

  if not observed then
    return nil, nil
  end
  return M.classify_activity(info), clean_presence_text(sector, 48)
end

-- Poll live context (throttled to M.PRESENCE_POLL_S) and log PRESENCE_STATE on change for the Discord launcher bridge.
function M.presence_poll(t, game)
  if not M.presence then
    M.steam_reset()
  end
  local p = M.presence
  if not game then
    p.activity, p.sector = nil, nil
    return nil, nil
  end
  if p.at and t >= p.at and (t - p.at) < M.PRESENCE_POLL_S then
    return p.activity, p.sector
  end
  p.at = t
  local ok, act, sec = pcall(M.live_context)
  if not ok then
    return p.activity, p.sector
  end
  p.activity, p.sector = act, sec
  if act and act ~= '' then
    local key = act .. '|' .. tostring(sec or '')
    if key ~= p.log_key and (not p.log_at or t < p.log_at or (t - p.log_at) >= M.PRESENCE_LOG_S) then
      p.log_key, p.log_at = key, t
      log('PRESENCE_STATE activity=' .. act .. ' sector=' .. (sec and sec ~= '' and sec or '-'))
    end
  end
  return p.activity, p.sector
end

local function anon_group_hash(raw)
  local s = tostring(raw or '')
  if s == '' then
    return ''
  end
  if M.gate and type(M.gate.sha256) == 'function' then
    local ok, hex = pcall(M.gate.sha256, 'x4online:steam:' .. s)
    if ok and type(hex) == 'string' and #hex >= 16 then
      return 'x4_' .. hex:sub(1, 20)
    end
  end
  -- Deterministic pure-Lua fallback hash (never sends the raw token or join code).
  local h1, h2 = 2166136261, 3735928559
  for i = 1, #s do
    local b = s:byte(i)
    h1 = ((h1 + b) * 16777619) % 4294967296
    h2 = ((h2 + b * 31 + i) * 2654435761) % 4294967296
  end
  return string.format('x4_%08x%08x', h1, h2)
end

function M.steam_group_id()
  if not M.steam then
    M.steam_reset()
  end
  if M.steam.group_id ~= nil then
    return M.steam.group_id
  end
  local cfg = M.cfg or {}
  local raw = cfg.token or cfg.native_gate_token or ''
  M.steam.group_id = anon_group_hash(raw)
  return M.steam.group_id
end

local function active_player_count(view, max_players)
  local sync = view and view.sync or nil
  if sync and (not sync.age or sync.age <= M.STALE_S) and type(sync.digests) == 'table' then
    local n = 0
    for _ in pairs(sync.digests) do
      n = n + 1
    end
    if n > 0 then
      return max_players > 0 and math.min(n, max_players) or n
    end
  end
  return max_players
end

function M.steam_status(view, game, ctx)
  local max_p = tonumber(view and view.clients or M.clients) or 0
  local active = active_player_count(view, max_p)
  local count_tag = max_p >= 2 and string.format(' (%d/%d)', math.max(1, active), max_p) or ''
  local p = ctx or M.presence or {}
  local act = clean_presence_text(p.activity, 48)
  local sec = clean_presence_text(p.sector, 48)
  local status
  if not game then
    status = M.MOD_NAME .. ' · Loading Shared Universe'
  elseif M.split_state and M.split_state.kind == 'apart' then
    status = M.MOD_NAME .. ' · Resyncing' .. count_tag
  elseif act and sec then
    status = act .. ' · ' .. sec .. count_tag
  elseif act then
    status = act .. count_tag
  elseif sec then
    status = M.MOD_NAME .. ' · ' .. sec .. count_tag
  else
    local mode = (M.cfg and M.cfg.company == 'own') and 'Own Companies' or 'Co-op'
    status = M.MOD_NAME .. ' · ' .. mode .. ' · In Sync' .. count_tag
  end
  local group_id = max_p >= 2 and M.steam_group_id() or ''
  return status, group_id, max_p >= 2 and max_p or 0
end

function M.steam_update(t, view, game)
  if not M.steam_enabled() then
    return false
  end
  if not (M.gate and type(M.gate.steam_rich_presence) == 'function') then
    return false
  end
  if not M.steam then
    M.steam_reset()
  end
  local status, group_id, group_size = M.steam_status(view, game)
  local key = status .. '|' .. group_id .. '|' .. tostring(group_size)
  if key == M.steam.key and M.steam.at and t >= M.steam.at and (t - M.steam.at) < M.STEAM_REFRESH_S then
    return false
  end
  local ok, res = pcall(M.gate.steam_rich_presence, status, group_id, group_size)
  M.steam.at = t
  M.steam.key = key
  return ok and res ~= 0 and res ~= false
end

function M.steam_clear()
  if M.steam then
    M.steam.at, M.steam.key = nil, nil
  end
  if M.gate and type(M.gate.steam_rich_presence_clear) == 'function' then
    local ok, res = pcall(M.gate.steam_rich_presence_clear)
    return ok and res ~= 0 and res ~= false
  end
  return false
end

-- ---- the overlay --------------------------------------------------------------------------------------------------
local function menu()
  if M.menu then
    return M.menu
  end
  local m = {name = M.MENU_NAME, frames = {}}
  if type(Helper) == 'table' and type(Helper.registerMenu) == 'function' then
    Helper.registerMenu(m)
  end
  m.frames = m.frames or {}
  function m.viewCreated(layer, ...) end
  function m.onCloseElement(why, layer)
    if layer ~= nil and layer ~= M.LAYER then
      return
    end
    M.shown, M.frame, M.shown_mode, M.net_icon_kind = nil, nil, nil, nil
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

-- 'ours', 'other:<menu>' or 'none', and the view's frames (X4 holds View.maxFrames, 5): the SYNCVIEW_STATUS row's.
local function layer_text()
  if type(View) ~= 'table' or type(View.menus) ~= 'table' then
    return 'unknown'
  end
  local frames = (View.currentFrames and View.maxFrames) and (' view=' .. View.currentFrames .. '/' .. View.maxFrames) or ''
  for _, v in ipairs(View.menus) do
    if v.id == 'Helper' .. M.LAYER then
      return (v.name == M.MENU_NAME and 'ours' or ('other:' .. tostring(v.name))) .. frames
    end
  end
  return 'none' .. frames
end

-- X4's view holds at most View.maxFrames (5) frames: the box takes one only while there is room, and a menu that needs
-- them all (a 4-frame menu beside the top bar) is not refused because of it: its registration hides the box first (it
-- comes back once there is room), as the chat does (native_gate_chat.lua watch_view).
-- X4's own menus are at rest: a frame of ours may come or go (native_gate_chat.lua X4LAN_VIEW_REST).
local function may()
  return type(X4LAN_VIEW_REST) ~= 'table' or X4LAN_VIEW_REST.free('sync')
end
local function room()
  if type(View) ~= 'table' or not View.currentFrames or not View.maxFrames then
    return true
  end
  return layer_owner() == 'ours' or View.currentFrames + 1 <= View.maxFrames
end

function M.watch_view()
  if M.view_watched or type(View) ~= 'table' or type(View.registerMenu) ~= 'function' then
    return
  end
  M.view_watched = true
  local stock = View.registerMenu
  View.registerMenu = function(id, kind, callback, clear, descriptors, name, properties)
    if id ~= 'Helper' .. M.LAYER and M.shown and View.currentFrames and View.maxFrames and layer_owner() == 'ours' then
      local n, replaced = 0, 0
      for _ in pairs(descriptors or {}) do
        n = n + 1
      end
      for _, v in ipairs(View.menus or {}) do
        if v.id == id then
          replaced = v.numframes or 0
        end
      end
      if n + View.currentFrames - replaced > View.maxFrames then
        log('SYNCVIEW_YIELD view=' .. tostring(id) .. ' frames=' .. n)
        M.hide(true)
      end
    end
    return stock(id, kind, callback, clear, descriptors, name, properties)
  end
end

local function color(name)
  return type(Color) == 'table' and rawget(Color, name or 'text_normal') or nil
end

-- Only a report missing during this permit wait identifies a player. A relay
-- without the optional suffix, or one gone quiet, gets a neutral notice.
function M.waiting_slot(text, elapsed, step)
  if type(text) ~= 'string' then return end
  local age = tonumber(text:match('^age_ms=(%d+) '))
  local report, slots = text:match('|b,(%d+),([1-8,]+)$')
  report = tonumber(report)
  if not age or age > math.min(elapsed, 2500) or not report or report < 1
    or report > step or step - report > 16 then return end   -- gate's largest forwarding window
  local first, previous = nil, 0
  for value in (slots .. ','):gmatch('([^,]*),') do
    local s = tonumber(value)
    if not s or s <= previous or s > M.clients or s == M.slot then return end
    previous, first = s, first or s
  end
  return first
end

-- The text of overlay row i (a function cell: X4 reads it every frame).
function M.row_text(i)
  local row = M.rows and M.rows[i]
  if not row then
    return ''
  end
  if M.stall then return row.text end
  local text = string.format('%-8s %s', row.label or '', row.text or '')
  return M.cols and #text > M.cols and text:sub(1, M.cols) or text   -- the box's width in characters (build)
end

-- What the box shows now (every row's text and colour name): a change updates the frame.
function M.signature()
  if M.shown_mode == 'net_icon' then
    local net = M.net or {}
    return 'net|' .. tostring(net.state) .. '|' .. tostring(net.cause) .. '|' .. tostring(net.label)
  end
  if not M.stall and M.box then
    local parts = {M.box.head, M.box.right, M.box.sub}
    for _, player in ipairs(M.box.players) do
      parts[#parts + 1] = player.name .. '|' .. player.word .. '|' .. player.ping
    end
    return table.concat(parts, '\n')
  end
  local parts = {}
  for i = 1, M.ROWS do
    local row = M.rows and M.rows[i]
    parts[i] = M.row_text(i) .. '|' .. tostring(row and (row.slot or row.color) or '')
  end
  return table.concat(parts, '\n')
end

function M.net_text_color()
  local bad = M.net and M.net.state == 'bad'
  return color(bad and 'text_error' or 'text_warning')
    or (bad and {r = 255, g = 70, b = 70, a = 100} or {r = 255, g = 185, b = 40, a = 100})
end

function M.row_color(i)
  local row = M.rows and M.rows[i]
  if row and row.slot then
    local c = palette(row.slot)
    if c then
      return {r = c.r, g = c.g, b = c.b, a = 100}
    end
  end
  return color(row and row.color or 'text_normal') or color('text_normal') or {r = 255, g = 255, b = 255, a = 100}
end

M.MIN_ROWS = 14
M.ROWS = M.MIN_ROWS   -- rows of the box: as many as its lines (M.fit_rows), at least these

local function scaled(value)
  return (type(Helper) == 'table' and type(Helper.scaleX) == 'function') and Helper.scaleX(value) or value
end

local function build_net_icon(m)
  local net = M.net or {}
  local bad = net.state == 'bad'
  local width = math.floor(scaled(M.NET_WIDTH))
  local x = math.floor((Helper.viewWidth or 1920) - width - scaled(M.MARGIN))
  local y = math.floor(scaled(M.MARGIN))
  if m.frames and m.frames[M.LAYER] then
    Helper.clearDataForRefresh(m, M.LAYER)
  end
  local tall = math.max(40, math.floor((Helper.viewHeight or 1080) - y))
  local frame = Helper.createFrameHandle(m, {layer = M.LAYER, x = x, y = y, width = width, height = tall, standardButtons = {},
    startAnimation = false, blurBackground = false, playerControls = true, useMiniWidgetSystem = false, keepHUDVisible = true,
    keepCrosshairVisible = true, enableDefaultInteractions = false, closeOnUnhandledClick = false, viewHelperType = M.VIEW_TYPE})
  frame:setBackground('solid', {color = color('optionsmenu_cell_background') or nil})
  local pad = math.floor(scaled(6))
  local icon_sz = (type(Helper) == 'table' and type(Helper.scaleY) == 'function') and Helper.scaleY(M.NET_ICON_SIZE) or M.NET_ICON_SIZE
  local icon_col = math.floor(scaled(M.NET_ICON_SIZE + 4))
  local tbl = frame:addTable(2, {tabOrder = 0, x = pad, y = 2, width = math.max(20, width - 2 * pad), highlightMode = 'off',
    reserveScrollBar = false, borderEnabled = false})
  tbl:setColWidth(1, icon_col, false)
  local row = tbl:addRow(false, {})
  local icon_name = net.cause == 'wait' and 'order_wait' or 'workshop_error'
  local icon_color = color(bad and 'icon_error' or 'icon_warning')
  local tip = type(net.tip) == 'string' and net.tip ~= '' and net.tip or nil
  local iprops = {width = icon_sz, height = icon_sz, scaling = false, color = icon_color}
  if tip then
    iprops.mouseOverText = tip
  end
  row[1]:createIcon(icon_name, iprops)
  local tprops = {font = M.FONT, fontsize = M.FONTSIZE, minRowHeight = M.NET_ROW_HEIGHT, halign = 'right',
    color = function() return M.net_text_color() end}
  if tip then
    tprops.mouseOverText = tip
  end
  row[2]:createText(function() return M.net and M.net.label or '' end, tprops)
  M.geometry = string.format('net_icon x=%d y=%d w=%d state=%s cause=%s', x, y, width, tostring(net.state), tostring(net.cause or '-'))
  frame.properties.height = tbl:getVisibleHeight() + 4
  local minimized = Helper.minimizedMenu
  Helper.minimizedMenu = nil
  local ok, why = pcall(frame.display, frame)
  Helper.minimizedMenu = minimized
  if not ok then
    error(why, 0)
  end
  M.frame = frame
  M.shown_mode = 'net_icon'
  M.net_icon_kind = tostring(net.state) .. ':' .. tostring(net.cause or '')
end

-- ---- the box --------------------------------------------------------------------------------------------------------
-- What it says, once a second: {state = 'good' | 'apart' | 'silent', head, right, sub, waited, players = {{slot, name, word, ping}}}.
function M.box_read(view, t)
  local sync = view.sync
  local fresh = sync ~= nil and sync.age <= M.STALE_S
  local box = {state = 'good', head = 'In sync', right = '', sub = '', players = {}}
  if (M.split_state or {}).kind == 'apart' then
    box.state, box.head = 'apart', 'Out of sync'
    local ok, s = pcall(M.resync_state or tostring)
    local okl, left = pcall(M.resync_left or tostring)
    if ok and type(s) == 'table' and s.running then
      box.right = 'the resync runs'
    elseif okl and type(left) == 'number' then
      left = math.max(0, math.ceil(left))
      box.right = left > 0 and string.format('resyncs in %d:%02d', math.floor(left / 60), left % 60) or 'resyncs now'
    end
  elseif not fresh then
    box.state, box.head = 'silent', 'No word from the others'
  end
  local was = M.box_rate
  M.box_rate = {at = t, step = tonumber(view.step) or 0, frames = M.frames or 0}
  if M.size == 'line' then
    return box
  end
  if was and t > was.at then
    local span = t - was.at
    box.sub = string.format('%d steps a second   |   %d pictures', math.floor((M.box_rate.step - was.step) / span + 0.5),
      math.floor((M.box_rate.frames - was.frames) / span + 0.5))
  end
  -- whom everybody waits for: a game inside a long step, else who held the game back the most in the last seconds (the relay's
  -- <held>, never the ms of a step: a slow PC nobody waits for slows nobody)
  if fresh then
    local most = M.SLOW_HELD
    for slot, held in pairs(sync.held or {}) do
      if held >= most then
        box.waited, most = slot, held
      end
    end
    box.waited = M.busy_other(view) or box.waited
  end
  for slot = 1, tonumber(view.clients) or 0 do
    local ms = fresh and (tonumber(sync.net and sync.net[slot]) or tonumber(sync.rtt and sync.rtt[slot])) or nil
    local word = ''
    if slot == view.slot and fresh and sync.own_line then
      word = 'connection lost'
    elseif box.waited == slot then
      word = 'everybody waits'
    elseif slot ~= view.slot and ms and ms >= M.SLOW_MS then
      word = 'slow connection'
    elseif fresh and sync.rate and sync.rate.why == 'a' and sync.rate.slot == slot and sync.rate.hz < M.FULL_HZ then
      word = 'slow PC'
    end
    box.players[slot] = {slot = slot, name = M.name_in(view, slot), word = word,
      ping = slot ~= view.slot and ms and string.format('%d ms', ms) or ''}
  end
  return box
end
M.FULL_HZ = 30   -- steps a second from which on nobody's PC is called slow

-- The parts the frame is built by: another shape is another frame.
function M.box_shape(box)
  return table.concat({M.size or 'full', box.state, tostring(box.waited), #box.players}, ' ')
end

local function build_box(m)
  local width = math.floor(scaled(M.BOX_WIDTH))
  local x = math.floor((Helper.viewWidth or 1920) - width - scaled(M.MARGIN))
  local y = math.floor(scaled(M.MARGIN))
  if m.frames and m.frames[M.LAYER] then
    Helper.clearDataForRefresh(m, M.LAYER)
  end
  local tall = math.max(100, math.floor((Helper.viewHeight or 1080) - y))   -- (as tall as the view first: see build)
  local frame = Helper.createFrameHandle(m, {layer = M.LAYER, x = x, y = y, width = width, height = tall, standardButtons = {},
    startAnimation = false, blurBackground = false, playerControls = true, useMiniWidgetSystem = false, keepHUDVisible = true,
    keepCrosshairVisible = true, enableDefaultInteractions = false, closeOnUnhandledClick = false, viewHelperType = M.VIEW_TYPE})
  frame:setBackground('solid', {color = color('optionsmenu_cell_background') or nil})
  local tbl = frame:addTable(4, {tabOrder = 0, x = 0, y = 0, width = width, highlightMode = 'off', reserveScrollBar = false, borderEnabled = false})
  for index, wide in ipairs(M.BOX_COLUMNS) do
    tbl:setColWidth(index, math.floor(scaled(wide)), false)
  end
  local function text(row, col, span, read, size, colour, extra)
    local cell = row[col]
    if span > 1 then
      cell = cell:setColSpan(span) or cell
    end
    local p = {font = 'Zekton outlined', fontsize = size, x = 6, y = 2, color = color(colour)}
    for key, value in pairs(extra or {}) do
      p[key] = value
    end
    cell:createText(function() local ok, said = pcall(read) return ok and tostring(said or '') or '' end, p)
  end
  local good = M.box.state == 'good'
  local row = tbl:addRow(false, {bgColor = good and M.BOX_GOOD or M.BOX_BAD})
  text(row, 1, 2, function() return M.box.head end, 11, good and 'text_positive' or 'text_warning',
    {font = 'Zekton bold outlined', minRowHeight = M.BOX_HEAD, x = 8, y = 4})
  text(row, 3, 2, function() return M.box.right end, 10, 'text_normal', {halign = 'right', y = 5})
  if M.size ~= 'line' then
    row = tbl:addRow(false, {})
    text(row, 1, 4, function() return M.box.sub end, 9, 'text_lowlight', {minRowHeight = M.BOX_ROW, x = 8, y = 4})
    local icon = math.floor(scaled(10))
    for index, player in ipairs(M.box.players) do
      row = tbl:addRow(false, {bgColor = M.box.waited == player.slot and M.BOX_BAD or nil})
      local c = palette(player.slot) or {r = 255, g = 255, b = 255}
      row[1]:createIcon('solid', {width = icon, height = icon, x = math.floor(scaled(8)), y = math.floor(scaled(5)), scaling = false,
        color = {r = c.r, g = c.g, b = c.b, a = 100}})
      text(row, 2, 1, function() return M.box.players[index].name end, 10, 'text_normal', {minRowHeight = M.BOX_ROW})
      text(row, 3, 1, function() return M.box.players[index].word end, 9, 'text_warning', {y = 3})
      text(row, 4, 1, function() return M.box.players[index].ping end, 9, 'text_lowlight', {halign = 'right', y = 3})
    end
  end
  M.geometry = string.format('x=%d y=%d w=%d view=%sx%s ui=%s size=%s players=%d', x, y, width, tostring(Helper.viewWidth),
    tostring(Helper.viewHeight), tostring(Helper.uiScale), tostring(M.size or 'full'), #M.box.players)
  frame.properties.height = tbl:getVisibleHeight()
  local minimized = Helper.minimizedMenu   -- frame:display() closes a minimized menu: the overlay must not do that
  Helper.minimizedMenu = nil
  local ok, why = pcall(frame.display, frame)
  Helper.minimizedMenu = minimized
  if not ok then
    error(why, 0)
  end
  M.frame, M.shown_mode, M.net_icon_kind = frame, 'box', nil
end

local function build()
  local m = menu()
  if not M.stall then
    if not M.on and M.want_net_icon() then
      return build_net_icon(m)
    end
    return build_box(m)
  end
  local width = math.floor(scaled(M.WIDTH))
  local x = math.floor((Helper.viewWidth or 1920) - width - scaled(M.MARGIN))
  local y = math.floor(scaled(M.MARGIN))
  local size, height = M.FONTSIZE, M.ROW_HEIGHT
  if M.stall then
    local w, h, pad = Helper.viewWidth or 1920, Helper.viewHeight or 1080, scaled(18)
    size, height = 12, 24
    width = math.floor(math.min(w, scaled(M.stall.wait and 480 or 184)))
    x, y = math.floor((w - width) / 2), math.floor(h * 0.12)
    if M.stall.x >= 0 then
      -- Flash beside the press, never underneath it. Keep the original target free.
      local px, py = M.stall.x * w, M.stall.y * h
      local tall = scaled(height * M.ROWS + 12)
      x = math.floor(math.max(0, math.min(w - width, px - width / 2)))
      y = math.floor(math.max(0, py + pad + tall <= h and py + pad or py - pad - tall))
    end
  end
  if m.frames and m.frames[M.LAYER] then
    Helper.clearDataForRefresh(m, M.LAYER)
  end
  -- As tall as the view first: X4's table:getVisibleHeight() is capped by the frame's available height, so 0.24.1's
  -- frame of height 10 measured its table at ~6 px and drew a dark strip without lines (live 2 Dec). Then as tall as
  -- its table (below), as the chat does.
  local tall = math.max(100, math.floor((Helper.viewHeight or 1080) - y))
  local frame = Helper.createFrameHandle(m, {layer = M.LAYER, x = x, y = y, width = width, height = tall, standardButtons = {},
    startAnimation = false, blurBackground = false, playerControls = true, useMiniWidgetSystem = false, keepHUDVisible = true,
    keepCrosshairVisible = true, enableDefaultInteractions = false, closeOnUnhandledClick = false, viewHelperType = M.VIEW_TYPE})
  frame:setBackground('solid', {color = color('optionsmenu_cell_background') or nil})
  -- The font size as the chat gives it: unscaled (X4's text cell scales it with the UI); measured scaled. A row is cut
  -- at the box's width (M.cols characters of the fixed-width font), so a long verdict never runs past the box.
  local drawn = (type(Helper) == 'table' and type(Helper.scaleFont) == 'function') and Helper.scaleFont(M.FONT, M.FONTSIZE)
    or M.FONTSIZE
  local f = M.ffi_lib()
  local okw, ten = false, nil
  if f then
    okw, ten = pcall(function() return f.C.GetTextWidth('0000000000', M.FONT, drawn) end)
  end
  local char = okw and type(ten) == 'number' and ten > 0 and ten / 10 or 0.6 * drawn
  M.cols = math.max(20, math.floor((width - 16 - 2 * ((type(Helper) == 'table' and Helper.standardTextOffsetx) or 5)) / char))
  local lines = frame:addTable(1, {tabOrder = 0, x = 8, y = 2, width = width - 16, highlightMode = 'off', reserveScrollBar = false,
    borderEnabled = false})
  for i = 1, M.ROWS do
    local row = lines:addRow(false, {})
    row[1]:createText(function()
      if M.stall then M.stall.read = i end
      return M.row_text(i)
    end, {font = M.FONT, fontsize = size, minRowHeight = height, halign = M.stall and 'center' or 'left',
      color = function() return M.row_color(i) end})
  end
  M.geometry = string.format('x=%d y=%d w=%d view=%sx%s ui=%s cols=%d', x, y, width, tostring(Helper.viewWidth),
    tostring(Helper.viewHeight), tostring(Helper.uiScale), M.cols)
  frame.properties.height = lines:getVisibleHeight() + 4
  local minimized = Helper.minimizedMenu   -- frame:display() closes a minimized menu: the overlay must not do that
  Helper.minimizedMenu = nil
  local ok, why = pcall(frame.display, frame)
  Helper.minimizedMenu = minimized
  if not ok then
    error(why, 0)
  end
  M.frame = frame
  M.shown_mode = 'stall'
  M.net_icon_kind = nil
end

function M.display()
  M.watch_view()
  if layer_owner() == 'other' or not room() then   -- another menu's frame on our layer, or a full view
    return false
  end
  if layer_owner() == 'none' and not may() then
    return false
  end
  if (M.failures or 0) >= 3 and (M.frames or 0) < (M.retry_at or 0) then
    return false
  end
  local ok, why = pcall(build)
  if ok and layer_owner() == 'none' then   -- X4's view helper refused the frame: not shown, so not built again every frame
    ok, why = false, 'the view helper did not take the frame'
  end
  if not ok then
    M.failures = (M.failures or 0) + 1
    if M.failures >= 3 then
      M.retry_at = (M.frames or 0) + 600
    end
    log('SYNCVIEW_FRAME_ERROR ' .. tostring(why))
    M.shown, M.frame, M.shown_mode, M.net_icon_kind = nil, nil, nil, nil
    return false
  end
  M.failures = 0
  M.shown = true
  M.sig = M.signature()
  M.shows = (M.shows or 0) + 1
  if M.shows <= 5 or M.shows % 100 == 0 then
    log('SYNCVIEW_SHOWN count=' .. M.shows .. ' ' .. tostring(M.geometry))
  end
  return true
end

-- False: not in this picture (may), the next one asks again. at_once: X4 needs the place.
function M.hide(at_once)
  if not at_once and M.shown and layer_owner() == 'ours' and not may() then
    return false
  end
  if M.shown and M.menu and layer_owner() == 'ours' and type(Helper) == 'table' then
    pcall(Helper.clearFrame, M.menu, M.LAYER)
  end
  M.shown, M.frame, M.shown_mode, M.net_icon_kind = nil, nil, nil, nil
  return true
end

-- Off, the box, its first line alone, off.
function M.toggle(by)
  M.size = not M.on and 'full' or M.size ~= 'line' and 'line' or nil
  M.on = M.size ~= nil
  M.box, M.box_at, M.box_built, M.box_rate, M.read_at = nil, nil, nil, nil, nil   -- there at the press, not a moment later
  log('SYNCVIEW_TOGGLE on=' .. tostring(M.on) .. ' size=' .. tostring(M.size or '-') .. ' by=' .. tostring(by or 'key'))
  if M.shown then
    M.hide()
  end
end

-- Ctrl+Shift+S (the gate's gate.ui_key: X4's UI Lua reaches no user32): a press goes on to the box's next size once.
local function down(vk)
  if M.keys then
    return M.keys(vk)
  end
  local g = M.gate
  if g and type(g.ui_key) == 'function' then
    local ok, s = pcall(g.ui_key, vk)   -- GetAsyncKeyState's word: the top bit while the key is down
    return ok and type(s) == 'number' and (s < 0 or (s % 65536) >= 32768) or false
  end
  return false
end

function M.poll_key()
  local pressed = down(M.VK_CONTROL) and down(M.VK_SHIFT) and down(M.VK_S)
  if pressed and not M.held then
    M.toggle('key')
  end
  M.held = pressed
end

-- LuaJIT's FFI: require('ffi') and its declaration ONCE, never in a frame. Until 2 Dec in_game did both in every frame
-- while the box was on, and X4 9.00 does not survive that (live, 2 Dec, start menu at 120 frames a second):
--   * require('ffi') again and again: X4 exits with a stack overflow (0xC00000FD) after about 8,000 of them (one a
--     frame: 7,100..8,300; 100 a frame: 8,000..8,500), a minute over the start menu, a few minutes in a session
--     (showcase take dz_svtest4 and the diagnostic variants: per-frame require alone crashes; per-frame cdef alone not);
--   * ffi.cdef of a function takes a new entry of LuaJIT's ctype table every time, even for a declaration made before
--     (1 for 'bool IsStartmenu(void);'), and that table has 65,536 for the whole UI state, X4's own menus included:
--     full after ~54,000 frames ("table overflow" for every new FFI type from then on, X4's own menus' too).
-- M.ffi: tests put a stand-in here; M.declared: the declaration is made.
function M.ffi_lib()
  if M.ffi == nil then
    local ok, f = pcall(require, 'ffi')
    M.ffi = ok and type(f) == 'table' and f or false
  end
  if M.ffi and not M.declared then
    M.declared = true
    pcall(M.ffi.cdef, 'bool IsStartmenu(void);')   -- already declared by the probe or X4's own menus: that one stays
    pcall(M.ffi.cdef, 'float GetTextWidth(const char*const text, const char*const fontname, const float fontsize);')
  end
  return M.ffi or nil
end

local function in_game()
  if type(M.in_game) == 'function' then
    return M.in_game()
  end
  local f = M.ffi_lib()   -- not over X4's start menu (before the load, after the end)
  if not f then
    return true
  end
  local ok, menu_up = pcall(function() return f.C.IsStartmenu() end)
  return not ok or menu_up == false
end

-- The fill of LuaJIT's ctype table (see M.ffi_lib): an anonymous struct's ctype names its own entry, the newest, so
-- 'ctype<struct 812>' says 812 entries are taken (it takes 2 more). nil without the FFI. For the SYNCVIEW_STATUS row:
-- a number that climbs from one row to the next is a declaration made again and again somewhere.
function M.ctypes()
  local f = M.ffi_lib()
  if not f or type(f.typeof) ~= 'function' then
    return nil
  end
  local ok, t = pcall(f.typeof, 'struct { int x4lan_probe; }')
  return ok and tonumber(tostring(t):match('struct (%d+)')) or nil
end

local presses = {'Left click', 'Right click', 'Middle click', 'Esc', 'Enter', 'Menu'}

-- Borrow the sync box's layer, its free-frame checks and its menu-yield rule.
-- No prediction of the action's success. The real press still belongs to X4.
local function stall_draw(elapsed, kind, serial, x, y, age, step)
  -- NO BANNERS (owner 19 Dec 2026 12:10): the wait line and the press echo are HUD notices of ours: off unless a test
  -- sets the key true (the STALL_UI rows of the gate stay).
  local wait = elapsed and elapsed > 0 and M.cfg.native_gate_stall_notice == true
  local press = kind and presses[kind] and M.cfg.native_gate_stall_echo == true and presses[kind]
  if not (wait or press) or not in_game() then
    if M.stall then
      M.hide()
      M.stall, M.read_at, M.rows, M.ROWS = nil, nil, nil, M.MIN_ROWS
      log('STALL_UI_CLEAR')
    end
    return false
  end
  local target = wait and M.gate.sync_view and M.waiting_slot(M.gate.sync_view(), elapsed, step) or nil
  local mark = press and serial or 0
  local s = M.stall
  if not s or s.target ~= target or s.wait ~= wait or s.mark ~= mark then
    if not M.hide() then return true end
    s = {target = target, wait = wait, mark = mark, x = press and x or -1, y = y}
    M.stall, M.rows = s, {}
    if wait then
      local line = 'Waiting for the session'
      if target then
        local chat = X4LAN_CHAT and X4LAN_CHAT.section
        local name = chat and chat.name_of and (chat.shown or chat.name_of)(target)
        if type(name) ~= 'string' or name == '' then name = 'Player ' .. target end
        line = 'Waiting for ' .. name .. ' (busy)'
      end
      M.rows[1] = {text = line, color = 'text_warning'}
    end
    if press then M.rows[#M.rows + 1] = {text = '[ ' .. press .. ' ]', color = 'text_positive'} end
    M.ROWS = #M.rows
  end
  if M.shown and layer_owner() ~= 'ours' then M.shown, M.frame = nil, nil end
  if not M.shown then M.display() end
  if M.shown and not s.logged and s.read == M.ROWS and layer_owner() == 'ours' then
    s.logged = true
    log(string.format('STALL_UI_SHOWN step=%d wait_ms=%d target=%d press=%d serial=%d age_ms=%d rows=%d',
      step, elapsed, target or 0, press and kind or 0, mark, age, M.ROWS))
  end
  return true
end

function M.update()
  if not M.started then
    return
  end
  M.frames = (M.frames or 0) + 1
  M.wait_ms = 0
  -- A frame comes or goes only while X4's own menus are at rest, see native_gate_chat.lua.
  if type(X4LAN_VIEW_REST) == 'table' then X4LAN_VIEW_REST.picture('sync') end
  if M.gate and M.gate.stall_view then
    local elapsed, kind, serial, sx, sy, age, sstep = M.gate.stall_view()
    M.wait_ms = tonumber(elapsed) or 0
    if stall_draw(elapsed, kind, serial, sx, sy, age, sstep) then return end
  end
  if M.cfg.native_gate_sync_view == false then return end
  M.poll_key()
  local watched = M.watch_until ~= nil and M.now() < M.watch_until   -- the page Advanced stats is open
  if not watched then
    M.perf = nil   -- closed: nothing is measured
  end
  if not M.on and not watched then
    return M.draw()
  end
  local g = M.gate
  local clock = g and type(g.qpc_us) == 'function' and g.qpc_us or nil
  local start = clock and clock()
  if watched then
    if not M.perf then
      M.perf_reset()
    end
    pcall(M.perf_sample)
    pcall(M.perf_second)
  end
  M.draw()
  if start then
    local took = clock() - start
    M.cost_us, M.cost_n = (M.cost_us or 0) + took, (M.cost_n or 0) + 1
    if M.perf then
      M.perf.self_us = M.perf.self_us + took
      M.perf.updates = M.perf.updates + 1
    end
  end
end

-- The lines (every REFRESH_S) and the box (or corner network-health icon), every frame.
function M.draw()
  local t = M.now()
  local refreshed = false
  if not M.read_at or t - M.read_at >= M.REFRESH_S then
    M.read_at = t
    refreshed = true
    pcall(M.read)
    if M.view then
      if M.net_enabled() then
        pcall(M.net_poll, t, M.view, M.wait_ms)
      end
      if M.on and (not M.box or not M.box_at or t - M.box_at >= M.BOX_S or t < M.box_at) then
        M.box_at = t
        local ok, box = pcall(M.box_read, M.view, t)
        if ok then
          M.box = box
        elseif not M.box_failed then
          M.box_failed = true
          log('SYNCVIEW_FRAME_ERROR box ' .. tostring(box))
        end
        local shape = M.box and M.box_shape(M.box)
        if shape ~= M.box_built then
          M.box_built = shape
          if M.shown and M.shown_mode == 'box' then M.hide() end   -- built again below
        end
      end
    end
  end
  local game = in_game()
  if refreshed and M.view then
    pcall(M.presence_poll, t, game)
    pcall(M.webmap_poll, t, M.view, game)
    if M.steam_enabled() then
      pcall(M.steam_update, t, M.view, game)
    end
  end
  local want_mode = game and (M.on and M.box and 'box' or M.want_net_icon() and 'net_icon' or nil) or nil
  local icon_kind = want_mode == 'net_icon' and (tostring(M.net.state) .. ':' .. tostring(M.net.cause or '')) or nil
  local owner = layer_owner()
  if M.shown and (owner == 'none' or owner == 'other') then
    M.shown, M.frame, M.shown_mode, M.net_icon_kind = nil, nil, nil, nil   -- cleared by X4 or taken by a context menu
  end
  if M.shown and (M.refit or M.shown_mode ~= want_mode or (want_mode == 'net_icon' and M.net_icon_kind ~= icon_kind)) then
    M.refit = not M.hide() or nil
    if M.refit then return end
  end
  if refreshed and M.shown and M.frame then
    -- X4 reads a function cell when its frame is updated, not by itself: update whenever lines or icon label changed.
    local sig = M.signature()
    if sig ~= M.sig then
      M.sig = sig
      local ok, why = pcall(M.frame.update, M.frame)
      if not ok then
        log('SYNCVIEW_FRAME_ERROR update ' .. tostring(why))
        M.hide()
      end
    end
  end
  if want_mode and not M.shown then
    M.display()
  elseif not want_mode and M.shown then
    M.hide()
  end
  if not M.status_at or (tonumber(t) or 0) - M.status_at >= M.STATUS_S then
    M.status()
  end
end

-- SYNCVIEW_STATUS once a minute (and at the start): the frames this file has seen, their rate since the last row, the
-- fill of LuaJIT's ctype table (M.ctypes: steady from one row to the next) and the box's state.
function M.status()
  local t = tonumber(M.now()) or 0
  local fps = M.status_at and t > M.status_at and (M.frames - (M.status_frames or 0)) / (t - M.status_at) or nil
  M.status_at, M.status_frames = t, M.frames
  log(string.format('SYNCVIEW_STATUS frames=%d fps=%s ctypes=%s on=%s shown=%s shows=%d layer=%d:%s%s', M.frames,
    fps and string.format('%.0f', fps) or '-', tostring(M.ctypes() or '-'), tostring(M.on == true),
    tostring(M.shown == true), M.shows or 0, M.LAYER, layer_text(),
    (M.cost_n or 0) > 0 and string.format(' perf_us=%.1f', M.cost_us / M.cost_n) or ''))
  M.cost_us, M.cost_n = nil, nil
end

-- o: {cfg, gate, slot, clients, release, network = function() -> the lobby state's network}
function M.start(o)
  M.cfg, M.gate, M.slot, M.clients = o.cfg or {}, o.gate, o.slot, o.clients
  local spec = type(M.cfg.native_gate_sync_view) == 'table' and M.cfg.native_gate_sync_view or {}
  M.on = spec.overlay == true or spec.overlay == 'line'
  M.size = M.on and (spec.overlay == 'line' and 'line' or 'full') or nil
  M.box, M.box_at, M.box_built, M.box_rate = nil, nil, nil, nil
  M.network = o.network
  M.release = o.release
  M.frames, M.started_at, M.started = 0, M.now(), true
  M.wait_ms, M.shown_mode, M.net_icon_kind = 0, nil, nil
  M.net_reset()
  M.steam_reset()
  log('SYNCVIEW_START overlay=' .. tostring(M.on) .. ' key=Ctrl+Shift+S sync_view=' ..
    tostring(o.gate ~= nil and type(o.gate.sync_view) == 'function'))
  return M
end

-- ---- who works out what (the page 'Who works out what'; UI.map_view) --------------------------------------------------
-- The split as this PC has it: gate.path_parallel_status('map'[, FIRST]), 200 sectors a call: 'known=152 first=0
-- 98fcb/2/0/1200/340/3/2 ...' = the sector's runtime ID on this PC in hex / the player whose PC works it out (0: every PC) /
-- 1 while it is being handed over / the step it has been so since / objects it had at the split / players near it / players
-- in it (sums of bits). It reads what every PC has; nothing of the simulation reads or waits for it. Asked only while the
-- page is open, at most once a second. Returns nil, 'off' in a game that shares no sectors, nil, 'wait' while nobody has one.
M.MAP_S = 1
function M.map_rows()
  local f = M.gate and M.gate.path_parallel_status
  if type(f) ~= 'function' then
    return nil
  end
  local rows, first, known = {}, 0, nil
  repeat
    local ok, text = pcall(f, 'map', first)
    local n = ok and type(text) == 'string' and tonumber(text:match('known=(%d+)')) or nil
    if not n or n == 0 then
      return nil
    end
    known = n
    for id, slot, opening, since, weight, near, here in text:gmatch('(%x+)/(%d+)/(%d+)/(%d+)/(%d+)/(%d+)/(%d+)') do
      if tonumber(id, 16) > 0 then   -- 0: not known here yet
        rows[#rows + 1] = {id = id, slot = tonumber(slot), opening = opening == '1', since = tonumber(since), weight = tonumber(weight),
          near = tonumber(near), here = tonumber(here)}
      end
    end
    first = first + 200
  until first >= known or first > 2000
  return rows
end

-- Each sector's place on X4's map, once: its cluster's in the galaxy, sectors of one cluster close together round it.
function M.map_places(rows)
  local f = M.ffi_lib()
  if not f then
    return nil
  end
  if not M.map_cdef then
    M.map_cdef = true
    for _, line in ipairs({'typedef struct { const float x; const float y; const float z; const float yaw; const float pitch; const float roll; } UIPosRot;',
      'typedef uint64_t UniverseID;', 'UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);',
      'UIPosRot GetPositionalOffset(UniverseID positionalid, UniverseID spaceid);', 'bool IsKnownToPlayer(UniverseID componentid);'}) do
      pcall(f.cdef, line)   -- declared by X4's own menus or the probe already: that one stays
    end
  end
  M.map_at = M.map_at or {}
  local clusters = {}
  for _, row in ipairs(rows) do
    local place = M.map_at[row.id]
    if not place then
      local id = tonumber(row.id, 16)
      local ok, cluster, c, s = pcall(function()
        local cluster = f.C.GetContextByClass(id, 'cluster', false)
        return tostring(cluster), f.C.GetPositionalOffset(cluster, f.C.GetContextByClass(id, 'galaxy', false)), f.C.GetPositionalOffset(id, cluster)
      end)
      if ok then
        place = {cluster = cluster, cx = tonumber(c.x), cy = tonumber(c.z), dx = tonumber(s.x), dy = tonumber(s.z)}
        M.map_at[row.id] = place
      end
    end
    if place then
      clusters[place.cluster] = clusters[place.cluster] or {}
      table.insert(clusters[place.cluster], row)
      row.place = place
    end
  end
  local list = {}
  for name, held in pairs(clusters) do
    list[#list + 1] = {held = held, x = held[1].place.cx, y = held[1].place.cy}
  end
  local spacing   -- the nearest two clusters: one step of X4's map
  for i = 1, #list do
    for j = i + 1, #list do
      local d = (list[i].x - list[j].x) ^ 2 + (list[i].y - list[j].y) ^ 2
      if d > 0 and (not spacing or d < spacing) then spacing = d end
    end
  end
  spacing = spacing and math.sqrt(spacing) or 1
  for _, one in ipairs(list) do
    local many, mx, my = #one.held, 0, 0
    for _, row in ipairs(one.held) do mx, my = mx + row.place.dx / many, my + row.place.dy / many end
    for _, row in ipairs(one.held) do
      local dx, dy = row.place.dx - mx, row.place.dy - my
      local length = math.sqrt(dx * dx + dy * dy)
      local out = many > 1 and length > 0 and 0.27 * spacing / length or 0
      row.x, row.y = one.x + dx * out, one.y + dy * out
    end
  end
  return spacing
end

function M.map_read()
  local t = M.now()
  if M.map_seen and t - M.map_seen.at < M.MAP_S and t >= M.map_seen.at then
    return M.map_seen.map, M.map_seen.why
  end
  local rows = M.map_rows()
  local map, why = nil, 'off'
  if rows then
    why = 'wait'
    local near = 0
    for _, row in ipairs(rows) do near = math.max(near, row.near, row.slot) end
    local spacing = near > 0 and M.map_places(rows)
    if spacing then
      local f, placed = M.ffi_lib(), {}
      for _, row in ipairs(rows) do
        if row.x then
          local ok, known = pcall(function() return f.C.IsKnownToPlayer(tonumber(row.id, 16)) end)
          row.name = ok and known and comp_prop(to_lua_id(string.format('%.0f', tonumber(row.id, 16))), 'name') or nil
          placed[#placed + 1] = row
        end
      end
      map = #placed > 0 and {sectors = placed, spacing = spacing, step = M.view and M.view.step, hz = M.hz_now()} or nil
    end
  end
  M.map_seen = {at = t, map = map, why = why}
  return map, why
end
-- What the page is drawn by: another split, another bubble, another sector of a player.
function M.map_key()
  local map, why = M.map_read()
  if not map then
    return why
  end
  local parts = {}
  for _, row in ipairs(map.sectors) do
    parts[#parts + 1] = row.slot .. '/' .. row.near .. '/' .. row.here .. (row.opening and '!' or '') .. (row.name and 'n' or '')
  end
  return table.concat(parts, ' ')
end
function M.step_ms(slot)
  local sync = M.view and M.view.sync
  return sync and sync.age <= M.STALE_S and sync.step_ms and sync.step_ms[slot] or nil
end

-- Opt-in presentation-only live map telemetry exporter (strictly inert unless X4MP_WEBMAP_FILE is set).
-- Never mutates simulation state, RNG, wire data, or screen UI.
function M._json_str(s)
  s = tostring(s or '')
  s = s:gsub('\\', '\\\\'):gsub('"', '\\"'):gsub('\n', '\\n'):gsub('\r', '\\r'):gsub('\t', '\\t')
  return '"' .. s .. '"'
end

function M._webmap_resolve_path()
  if M.webmap_path ~= nil then
    return M.webmap_path
  end
  local env_path = type(_G.os) == 'table' and type(_G.os.getenv) == 'function' and _G.os.getenv('X4MP_WEBMAP_FILE') or ''
  if type(env_path) == 'string' and env_path ~= '' then
    M.webmap_path = env_path
  else
    M.webmap_path = false
  end
  return M.webmap_path
end

-- As in the headless probe: a missing speed or a failed ID query is not evidence of walking.
local webmap_context_declared = false
local function webmap_location(slot, ship, f)
  local ok_walk, walk = pcall(M.gate and M.gate.pilot_foot_walking, slot)
  local walking = ok_walk and (walk == 1 or walk == true)
  if not walking then
    if is_nonzero_id(ship) then return 'occupied' end
    if ship == nil then return 'unknown' end
    if ok_walk and (walk == 0 or walk == false) then return 'unseated' end
  end
  local container = read_player_id(GetPlayerContainerID, 'GetPlayerContainerID')
  if not container then return walking and 'on_foot' or 'unseated' end
  if f and not webmap_context_declared then
    webmap_context_declared = true
    pcall(f.cdef, 'UniverseID GetContextByClass(UniverseID,const char*,bool);')
  end
  local ok, place = pcall(function()
    local context = f.C.GetContextByClass
    if is_nonzero_id(context(container, 'ship', true)) then return 'ship_interior' end
    if is_nonzero_id(context(container, 'station', true)) then return 'station' end
  end)
  return ok and place or (walking and 'on_foot' or 'unseated')
end

function M.webmap_poll(t, view, game, force)
  -- The probe is the sole publisher when the launcher consumes the game log.
  if M.cfg and M.cfg.native_gate_webmap_log == true then return false end
  local path = M._webmap_resolve_path()
  if not path then
    return false
  end
  if not game or type(_G.io) ~= 'table' or type(_G.io.open) ~= 'function' then
    return false
  end
  local window = M.cfg and M.cfg.native_gate_pilot_window
  if type(window) == 'table' then
    local step, stop = tonumber(view and view.step) or 0, tonumber(window[2]) or 0
    if step < (tonumber(window[1]) or 0) or (stop > 0 and step > stop) then return false end
  end
  if not force and M.webmap_at and t >= M.webmap_at and (t - M.webmap_at) < M.WEBMAP_POLL_S then
    return false
  end
  M.webmap_at = t

  local cfg = M.cfg or {}
  local plan = type(cfg.native_gate_player_identity_plan) == 'table' and cfg.native_gate_player_identity_plan or nil
  local mode = (plan and plan.mode) or 'coop'
  local tick = view and view.step or 0
  local hz = view and (view.steps_s or view.sps or view.target) or nil
  local sync_state = 'in_sync'
  if view and view.sync and view.sync.mismatches and view.sync.mismatches > 0 then
    sync_state = 'out_of_sync'
  end

  local names = {}
  if type(X4LAN_CHAT) == 'table' and type(X4LAN_CHAT.names) == 'table' then
    for k, v in pairs(X4LAN_CHAT.names) do
      names[tonumber(k) or k] = tostring(v)
    end
  end
  local chat_name_of = type(X4LAN_CHAT) == 'table' and type(X4LAN_CHAT.section) == 'table'
    and type(X4LAN_CHAT.section.name_of) == 'function' and X4LAN_CHAT.section.name_of or nil
  local ffi_ref = M.ffi or (type(M.ffi_lib) == 'function' and M.ffi_lib()) or nil

  local players_json = {}
  local function emit_slot(slot_num, ship_raw, faction_id, location)
    if not is_nonzero_id(ship_raw) then return end
    local ship_lua = to_lua_id(ship_raw)
    local sec_name, sec_macro = '', ''
    if ship_lua then
      local sn = comp_prop(ship_lua, 'sector')
      if type(sn) == 'string' then sec_name = sn end
      local sid = comp_prop(ship_lua, 'sectorid')
      if is_nonzero_id(sid) then
        if sec_name == '' then sec_name = tostring(comp_prop(sid, 'name') or '') end
        sec_macro = tostring(comp_prop(sid, 'macro') or '')
      end
    end
    local px, pz, pyaw = 0, 0, 0
    if ship_raw and ffi_ref and type(ffi_ref) == 'table' and ffi_ref.C and ffi_ref.C.GetObjectPositionInSector then
      local okp, pos = pcall(function() return ffi_ref.C.GetObjectPositionInSector(ship_raw) end)
      if okp and pos then
        px, pz, pyaw = tonumber(pos.x) or 0, tonumber(pos.z) or 0, tonumber(pos.yaw) or 0
      end
    end
    local sname = ship_lua and tostring(comp_prop(ship_lua, 'name') or '') or ''
    local scode = ship_lua and tostring(comp_prop(ship_lua, 'idcode') or '') or ''
    local smacro = ship_lua and tostring(comp_prop(ship_lua, 'macro') or '') or ''
    local docked = ship_lua and (comp_prop(ship_lua, 'isdocked') == true) or false
    local pname = names[slot_num]
    if not pname and chat_name_of then
      local okn, nm = pcall(chat_name_of, slot_num)
      if okn and type(nm) == 'string' and nm ~= '' then pname = nm end
    end
    pname = pname or ('Player ' .. tostring(slot_num))
    local speed = location == 'occupied' and player_speed()
    local foot = location == 'ship_interior' or location == 'station' or location == 'on_foot'
    local rgb = palette(slot_num)
    players_json[#players_json + 1] = string.format(
      '{"slot":%d,"name":%s,"faction":%s,"online":true,"sector":%s,"sector_macro":%s,"ship_name":%s,"ship_code":%s,"ship_macro":%s,"x":%.1f,"z":%.1f,"yaw":%.1f,"speed":%s,"docked":%s,"on_foot":%s%s%s}',
      slot_num, M._json_str(pname), M._json_str(faction_id or 'player'),
      M._json_str(sec_name), M._json_str(sec_macro), M._json_str(sname), M._json_str(scode), M._json_str(smacro),
      px, pz, pyaw, speed and string.format('%.1f', speed) or 'null', docked and 'true' or 'false',
      foot and 'true' or 'false', location and ',"pilot_location":' .. M._json_str(location) or '',
      rgb and string.format(',"color":"#%02x%02x%02x"', rgb.r, rgb.g, rgb.b) or ''
    )
  end

  local local_slot = tonumber(M.slot) or 1
  local local_ship = read_player_id(GetPlayerOccupiedShipID, 'GetPlayerOccupiedShipID', true)
  local location = webmap_location(local_slot, local_ship, ffi_ref)
  if location ~= 'occupied' and M.gate and type(M.gate.pilot_ship) == 'function' then
    local ok, runtime = pcall(M.gate.pilot_ship, local_slot)
    local_ship = ok and runtime or nil
  end
  local emitted = {}
  if plan and type(plan.slots) == 'table' then
    for idx, srow in ipairs(plan.slots) do
      if type(srow) == 'table' then
        local fac = srow.faction or (idx == 1 and 'player' or ('x4lan_player' .. tostring(idx)))
        if idx == local_slot then
          emit_slot(idx, local_ship, fac, location)
          emitted[idx] = true
        elseif M.gate and type(M.gate.pilot_ship) == 'function' then
          local ok_id, runtime = pcall(M.gate.pilot_ship, idx)
          if ok_id and is_nonzero_id(runtime) then
            emit_slot(idx, runtime, fac)
            emitted[idx] = true
          end
        end
      end
    end
  end
  if not emitted[local_slot] and is_nonzero_id(local_ship) then
    emit_slot(local_slot, local_ship, local_slot == 1 and 'player' or ('x4lan_player' .. tostring(local_slot)), location)
  end

  local payload = string.format(
    '{"source_slot":%d,"mode":%s,"tick":%d,"hz":%s,"sync_state":%s,"players":[%s]}',
    local_slot, M._json_str(mode), tonumber(tick) or 0,
    hz and string.format('%.1f', tonumber(hz) or 0) or 'null',
    M._json_str(sync_state),
    table.concat(players_json, ',')
  )
  local tmp = path .. '.tmp'
  local fh = _G.io.open(tmp, 'wb')
  if not fh then
    return false
  end
  fh:write(payload)
  fh:close()
  if type(_G.os) == 'table' and type(_G.os.rename) == 'function' then
    _G.os.remove(path)
    _G.os.rename(tmp, path)
  end
  return true
end

return M
