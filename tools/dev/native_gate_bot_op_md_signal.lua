-- Plan op md_signal (the mission sweep's fixtures; tools/dev/mission_sweep.py, tools/dev/mission_chains.py write the plans):
--     {tick, 'md_signal', NAME, SLOT, ARG1, ARG2, ARG3}
-- signals one WHITELISTED stock MD cue for the player of slot SLOT, so that a plot, a guild thread, an emergent mission
-- or a tutorial whose only way in the playbooks show is a cue can be begun as the game begins it. The whitelist and the
-- reason for each entry live in the op's MD (tools/dev/native_gate_bot_op_md_signal.xml, cue MdSignal); NAMES below is
-- the same list, so that a plan with a name the MD does not know is refused here, in the script row, before any signal.
--
-- CANONICAL: the op is in every client's plan at the same tick and is the probe's own call there. It decides only from
-- its plan arguments and the slot's ship (simulation state, equal on every client) and changes the world only through
-- MD: tools.session.slot_signal raises 'x4lan_md_signal' on the galaxy inside slot SLOT's scope with the generation
-- open (slot 1: X4's own player, no scope), as gm_force raises GmForce. Nothing here reads a client's own UI state.
--
-- OWNERSHIP (src/native/engine/players/missions/mission_owners.h): the MdSignal instance is a root instance made while the
-- generation is open, so it and its children (the coverage and distress library refs) are slot SLOT's in every frame.
-- What the instance signals is slot SLOT's only as far as the claims reach:
--   instance  an INSTANTIATING stock cue (subscribe, showcase16, leaks): signal_cue_instantly makes its instance in this
--             frame, with the generation open, so that instance is claimed for slot SLOT and all its later frames and
--             children run as slot SLOT's.
--   static    a STATIC stock cue (tutorial, embassy, sod_gate): only its own first actions run in slot SLOT's scope (they
--             run inside this frame). Its later frames (a <delay> before a second actions block), its child cues and the
--             static cues it signals belong to no slot and run as slot 1's, unless their tree is claimed (an accept of its
--             offer, gate.mpp_story). Hence: tutorial is refused for any slot but 1 (its objectives, aborts and mission
--             would follow player 1; the plan has to claim the tutorial's offer for slot k first, which no replayed call
--             does yet), embassy is refused for a slot k > 1 whose ship is not `player`'s (factions mode: the HQ, its
--             agents and the embassy room would be split between two factions; coop has one HQ), and sod_gate's effect is
--             global (one gate).
--
-- Entries (ARG1..ARG3 by entry; see the MD for why each is a way in and not a jump forward):
--   subscribe GROUP              instance  <GROUP>_Debug_Subscribe of the guild group (e.g. ANTIGONE_GUILD, ARG_VS_XENON)
--   tutorial NAME                static    md.Tutorial_<NAME>.Tutorial, the cue the tutorial's own offer accept signals;
--                                          slot 1 only
--   showcase16                   instance  md.Showcases.SC16_InteriorMission
--   embassy                      static    md.Diplomacy.Debug_UnlockEmbassy; slot 1, or coop
--   embassy_wares                static    md.Diplomacy.Debug_CheatAllDiplomacyResources (influence, money, gifts); slot 1 only
--   sod_gate                     static    md.Story_Boron.SoDGate (opens the Kingdom End gate, as the custom starts do)
--   leaks                        instance  md.Signal_Leaks.TriggerPopulation
--   coverage [FACTION SIZE KM]   library   md.GM_AchieveCoverage.Start offered at the station nearest the slot's ship
--                                          (of FACTION when there is one); the stock offers are switched off and removed
--                                          first, as gm_force does
--   distress [DIFFICULTY]        library   md.WE_Distress_Call.Start
--   xenon_carrier                visit     no cue: slot 1's ship 4 km beside the crisis script's Xenon carrier, which then
--                                          flees into a sector of its own; slot 1 only
-- Rows: the script row's result 'signalled md_signal NAME:ARG1 slot=K' (or why not), then the MD's MT_SIGNAL row.
local BOT = X4LAN_MISSION_BOT

local SIGNAL_NAME = 'x4lan_md_signal'
-- How many plan arguments after NAME and SLOT reach the MD (event.param3.{3..5}).
local MAX_ARGS = 3
-- The plan entry's fields: {tick, op, NAME, SLOT, ARG1, ...}.
local NAME_FIELD = 3
local SLOT_FIELD = 4
local FIRST_ARG_FIELD = 5

local GUILD_GROUPS = {
  ANTIGONE_GUILD = true,
  TELADI_GUILD = true,
  SCALEPLATE_PIRATES = true,
  ARG_VS_XENON = true,
  ARG_VS_HOL = true,
  PAR_VS_HOL = true,
  HOL_VS_ARG = true,
  HOL_VS_PAR = true,
  SPLIT_VS_ARG = true,
  TER_VS_XENON = true,
  PIONEERS_GUILD = true,
}

local TUTORIALS = {
  boarding = true,
  captureship = true,
  crew = true,
  deploy = true,
  flight = true,
  inputdev = true,
  map = true,
  map_advanced = true,
  map_missions = true,
  map_trading = true,
  mining = true,
  modes = true,
  platform = true,
  resupply = true,
  spacesuit = true,
  stations_building = true,
  stations_shipyard = true,
}

-- Each entry: the set its first argument must be in (nil: any or none); what the signalled cue is (kind, see OWNERSHIP
-- above); slot1_only: refused for any other slot here, before the signal (the MD refuses it too).
local NAMES = {
  subscribe = {first = GUILD_GROUPS, kind = 'instance'},
  tutorial = {first = TUTORIALS, kind = 'static', slot1_only = true},
  showcase16 = {kind = 'instance'},
  embassy = {kind = 'static'},
  embassy_wares = {kind = 'static', slot1_only = true},
  sod_gate = {kind = 'static'},
  leaks = {kind = 'instance'},
  coverage = {kind = 'library'},
  distress = {kind = 'library'},
  xenon_carrier = {kind = 'visit', slot1_only = true},
}

BOT.MD_SIGNAL = {signal = SIGNAL_NAME, names = NAMES, guild_groups = GUILD_GROUPS, tutorials = TUTORIALS}

-- The plan's arguments after NAME and SLOT, as the MD list takes them: strings and numbers, no holes.
local function plan_args(entry)
  local args = {}
  for i = 0, MAX_ARGS - 1 do
    local value = entry[FIRST_ARG_FIELD + i]
    if value == nil then
      break
    end
    if type(value) ~= 'string' and type(value) ~= 'number' then
      return nil, 'refused arg' .. (i + 1) .. '=' .. type(value)
    end
    args[#args + 1] = value
  end
  return args
end

local function md_signal(entry, tools)
  local name = tostring(entry[NAME_FIELD] or '')
  local slot = tonumber(entry[SLOT_FIELD]) or 1
  local spec = NAMES[name]
  if not spec then
    return 'refused unknown=' .. name
  end
  local args, why = plan_args(entry)
  if not args then
    return why
  end
  if spec.first and not spec.first[args[1] or ''] then
    return 'refused ' .. name .. '=' .. tostring(args[1])
  end
  if spec.slot1_only and slot ~= 1 then
    -- a static cue: its later frames and children would run as slot 1's (OWNERSHIP above)
    return 'refused ' .. name .. ' slot=' .. slot .. ': claim the offer first'
  end
  if not (tools.session and tools.session.slot_signal) then
    return 'no_session'
  end
  -- The slot's ship goes second; 0 when the slot has none (the probe's slot_lua raises then), and the MD's
  -- @$Ship.exists is false: only coverage needs the ship.
  local ship = 0
  if tools.slot_lua then
    local ok, lua_id = pcall(tools.slot_lua, slot)
    if ok and lua_id ~= nil then
      ship = lua_id
    end
  end
  local extra = {name, ship}
  for _, value in ipairs(args) do
    extra[#extra + 1] = value
  end
  local result = tools.session.slot_signal(slot, SIGNAL_NAME, slot, extra)
  local label = name
  if args[1] ~= nil then
    label = label .. ':' .. tostring(args[1])
  end
  return tostring(result) .. ' md_signal ' .. label .. ' slot=' .. slot
end

BOT.op{name = 'md_signal', canonical = true, call = md_signal}
