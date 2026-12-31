-- Plan op 'lockbox' (a fixture of the sharing games; the op registry of tools/dev/native_gate_mission_bot.lua):
--     {tick, 'lockbox', IDCODE, IDCODE, ...}
-- Each of these ships of player 1's company (by the code X4 shows beside its name, 12 at most) gets a lock box some
-- kilometres off and the game's own order to open it and to bring home what is in it. What falls out is a list of the game
-- that has crates of money, wares for the pockets and wares for a hold ('exploration_drops'). Why: in a sector with an
-- owner the ship's script runs on the owner's PC alone, which tells that a box is opened (engine/perf/sector_owner/
-- doings.rs, LOCK_BOX) and what goes into pockets and accounts (loot.rs), and no game so far had a ship that did either
-- (sown_do_rested, sown_lo_paid 0).
-- Three in ten of these ships break their box instead, as X4 has it: name several. A ship without a gun gives up.
--
-- CANONICAL: the op is in every client's plan at the same tick, as the probe's own call. It decides only from its
-- arguments and changes the world only through MD: a signal on the galaxy, which the cue Lockbox of
-- tools/dev/native_gate_bot_op_lockbox.xml answers on every client alike. Whose company it is, slot 1's ship says.
-- Before the sectors have owners (their first round) all PCs put the boxes at the same place: use it there.
-- Rows: the op's result in UI_REPLAY_SCRIPT, the cue's MT_LOCKBOX (sent= of the codes= named) and MT_LOCKBOX_END.
local M = X4LAN_MISSION_BOT

M.LOCKBOX_SIGNAL = 'x4lan_lockbox'
M.LOCKBOX_MOST = 12

function M.lockbox_call(entry, tools)
 local codes = {}
 for i = 3, #entry do
  local code = entry[i]
  if type(code) ~= 'string' or not code:match('^%u%u%u%-%d%d%d$') then
   return 'refused code_invalid'
  end
  codes[#codes + 1] = code
 end
 if #codes == 0 or #codes > M.LOCKBOX_MOST then
  return 'refused codes=' .. #codes
 end
 if not (tools.session and tools.session.slot_signal and tools.slot_lua) then
  return 'refused no_session'
 end
 local found, ship = pcall(tools.slot_lua, 1)
 if not found or ship == nil then
  return 'refused no_ship'
 end
 return tools.session.slot_signal(1, M.LOCKBOX_SIGNAL, 1, {ship, #codes, unpack(codes)}) .. ' codes=' .. #codes
end

M.op{name = 'lockbox', canonical = true, call = M.lockbox_call}
