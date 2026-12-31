-- Plan ops 'crystal' and 'crystal_shoot' (a fixture of the sharing games; the op registry of
-- tools/dev/native_gate_mission_bot.lua): a player mines the crystals on the rocks by hand, with the ship's guns.
-- Why: in a sector with an owner a crystal that is gone is gone on that player's PC. Another one makes the same rocks later,
-- each with its crystal, and strewn.rs (engine/perf/sector_owner) says itself that a mined one is not covered. No game so far
-- shot at one.
--
--   {tick,'crystal','mark',SLOT[,METRES[,AWAY]]}
--       the crystal within METRES (30000) of slot SLOT's ship that is easiest to hit from the south of its rock: the ship is put
--       AWAY metres (400) south of it, at rest, facing north, at it. The place is kept for 'bring'. Use it before the sectors
--       have owners (their first round): until then all PCs have the same rocks and choose the same one.
--   {tick,'crystal','face',SLOT[,METRES[,AWAY]]}
--       the same with 6000 and 300 metres, and the place of 'mark' stays: a ship that stands before a crystal hits it, one that
--       has to turn round to it first may never (row132-0557y-red: six tries, no shot). A PC that has no crystal there does
--       nothing; in a sector with an owner it hears from the owner's PC where the ship is.
--   {tick,'crystal','bring',SLOT[,X,Y,Z]}
--       slot SLOT's ship is put beside that place, X, Y, Z metres off (300, 0, -400), at rest, facing north. It asks nothing of the
--       rocks, so every PC puts it to the same place, whichever crystals it still has.
--   {tick,'crystal','look',SLOT[,METRES]}
--       nothing is changed: how many rocks and crystals this PC has within METRES (5000) of slot SLOT's ship, and the nearest
--       crystal, which 'crystal_shoot' takes from then on ('mark' and 'face' name theirs, too).
--   {tick,'crystal_shoot'}
--       one look at the crystal last named for this client's own slot, one move of the stick towards it (the core's hand_at), the
--       throttle until it is NEAR, and the guns at it (gate.pilot_aim_script). As a step of a chain, every tick until it is gone:
--           {'c1','try','^there',1,900,'crystal_shoot'}
--       It answers 'on ...' while the crystal is there, 'there gone shots=N' once, and lets the trigger go.
--
-- CANONICAL: 'crystal' is in every client's plan at the same tick, as the probe's own call. It decides only from its arguments
-- and changes the world only through MD (the cues of tools/dev/native_gate_bot_op_crystal.xml). 'crystal_shoot' is this client's
-- player's own, as a hand on the stick is, and runs where a person's click runs (scoped).
-- Rows: the ops' results in UI_REPLAY_SCRIPT, the cues' MT_CRYSTAL.
local M = X4LAN_MISSION_BOT
local ffi = require('ffi')

local Crystal = {}
X4LAN_BOT_CRYSTAL = Crystal

Crystal.SCREEN = 'X4LAN_BotCrystal'
Crystal.SLOTS = 8
Crystal.CONE = 0.35 -- radians off the nose within which the guns are held at it
Crystal.NEAR = 600 -- metres to it at which the ship stands
Crystal.REACH = 2500 -- metres to it from which on the guns fire
Crystal.FASTEST = 150 -- metres a second on the way there
Crystal.FASTER, Crystal.SLOWER = 13, 14 -- the input states of the throttle (accelerate, decelerate)

pcall(ffi.cdef, 'typedef uint64_t UniverseID;')
pcall(ffi.cdef, 'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;')
pcall(ffi.cdef, 'UIPosRot GetPositionalOffset(UniverseID positionalid, UniverseID spaceid);')
pcall(ffi.cdef, 'UniverseID GetPlayerOccupiedShipID(void);')
pcall(ffi.cdef, 'bool IsComponentOperational(UniverseID componentid);')

-- The numbers of an entry from its fourth argument on, each with what counts without it; nil and why when one is no number.
local function numbers(entry, names, others)
 local out = {}
 for n, name in ipairs(names) do
  local value = entry[4 + n]
  if value == nil then
   value = others[n]
  end
  if type(value) ~= 'number' or value ~= value or math.abs(value) > 1000000 then
   return nil, name .. '_invalid'
  end
  out[name] = value
 end
 return out
end

local KINDS = {
 mark = {'Mark', {'m', 'away'}, {30000, 400}, 1},
 face = {'Mark', {'m', 'away'}, {6000, 300}, 0},
 bring = {'Bring', {'x', 'y', 'z'}, {300, 0, -400}},
 look = {'Look', {'m'}, {5000}},
}

-- The cues name a slot's crystal to the Lua of every client, by the runtime ID it has there.
function Crystal.listen(tools)
 if Crystal.found then
  return
 end
 Crystal.found = {}
 for k = 1, Crystal.SLOTS do
  tools.env.RegisterEvent(Crystal.SCREEN .. '.Found' .. k, function(_, object)
   Crystal.found[k] = (tostring(tools.env.ConvertIDTo64Bit(object)):gsub('ULL$', ''))
   Crystal.shots = 0
  end)
 end
end

function Crystal.call(entry, tools)
 local kind = KINDS[entry[3]]
 if not kind then
  return 'refused unknown_kind_' .. tostring(entry[3])
 end
 local slot = entry[4]
 if type(slot) ~= 'number' or slot ~= math.floor(slot) or slot < 1 or slot > Crystal.SLOTS then
  return 'refused slot_invalid'
 end
 local param, why = numbers(entry, kind[2], kind[3])
 if not param then
  return 'refused ' .. why
 end
 local found, ship = pcall(tools.slot_lua, slot)
 if not found or ship == nil then
  return 'refused no_ship'
 end
 Crystal.listen(tools)
 param.ship, param.slot, param.keep = ship, slot, kind[4]
 tools.env.AddUITriggeredEvent(Crystal.SCREEN, kind[1], param)
 return 'lua ' .. entry[3] .. ' slot=' .. slot
end

-- The key of the throttle that is held from now on; nil: none.
local function throttle(tools, own, key)
 if own.key ~= key then
  if own.key then
   tools.gate.pilot_stock_inject('state', own.key, 0)
  end
  if key then
   tools.gate.pilot_stock_inject('state', key, 1)
  end
  own.key = key
 end
end

-- The key a person would hold who is `far` metres away, `off` radians beside it, at `speed`; nil: none.
function Crystal.key(far, off, speed)
 local ahead = off <= 2 * Crystal.CONE and (far - Crystal.NEAR) / 4 or 0
 local wanted = math.max(0, math.min(Crystal.FASTEST, ahead))
 if speed < wanted - 15 then
  return Crystal.FASTER
 end
 return speed > wanted + 15 and Crystal.SLOWER or nil
end

-- The trigger, the throttle and the stick go back to rest.
local function lets_go(tools)
 if Crystal.hands then
  throttle(tools, Crystal.hands, nil)
 end
 tools.gate.pilot_aim_script(0, 0, 0, 1000, 0)
 tools.gate.pilot_stock_inject('range', 1, 0)
 tools.gate.pilot_stock_inject('range', 2, 0)
 Crystal.hands = nil
end

-- This client's tools, for which the thing `hand_at` flies at is the crystal `id`.
local function hands_at(tools, id)
 local own = Crystal.hands
 if not own or own.id ~= id then
  if own then
   throttle(tools, own, nil)
  end
  own = setmetatable({
   id = id,
   hand = false, -- hand_at's own memory, not that of the tools: another thing is another flight
   saved_id = function() return tools.env.ConvertStringTo64Bit(id) end,
   saved_lua = function() return tools.env.ConvertStringToLuaID(id) end,
  }, {__index = tools})
  Crystal.hands = own
 end
 return own
end

function Crystal.shoot(_, tools)
 local slot = tonumber(tools.own_slot)
 local id = Crystal.found and Crystal.found[slot]
 if not id then
  return 'on none'
 end
 local own = hands_at(tools, id)
 if not tools.C.IsComponentOperational(own.saved_id()) then
  lets_go(tools)
  Crystal.found[slot] = nil
  return string.format('there gone shots=%d crystal=%s', Crystal.shots or 0, id)
 end
 local ship = tools.C.GetPlayerOccupiedShipID()
 if tonumber(ship) == 0 then
  lets_go(tools)
  return 'on no_ship'
 end
 local flown = X4LAN_UI_REPLAY_CORE.hand_at(own, 'crystal', {})
 local at = tools.C.GetPositionalOffset(own.saved_id(), ship)
 local off = math.atan2(math.sqrt(at.x * at.x + at.y * at.y), at.z)
 local far = math.sqrt(at.x * at.x + at.y * at.y + at.z * at.z)
 throttle(tools, own, Crystal.key(far, off, own.hand and own.hand.speed or 0))
 local fires = off <= Crystal.CONE and far <= Crystal.REACH
 if fires then
  Crystal.shots = (Crystal.shots or 0) + 1
  tools.gate.pilot_aim_script(1, at.x, at.y, at.z, 1)
 else
  tools.gate.pilot_aim_script(0, 0, 0, 1000, 0)
 end
 -- 'there' is this op's own word for a crystal that is gone, not hand_at's for a ship that has arrived
 return string.format('on fires=%d off=%.2f crystal=%s %s', fires and 1 or 0, off, id, (flown:gsub('^there', 'at')))
end

M.op{name = 'crystal', canonical = true, call = Crystal.call}
M.op{name = 'crystal_shoot', scoped = true, call = Crystal.shoot}
