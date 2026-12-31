-- Plan op 'guard' (a fixture of the sharing games; the op registry of tools/dev/native_gate_mission_bot.lua):
--     {tick, 'guard', IDCODE, IDCODE, ...}
-- Each of these carriers (by the code X4 shows beside its name, 12 at most, of whatever faction) gets the game's own patrol
-- order in its own sector with 'organize subordinates' on: its script sends its groups to the gates there and one sector
-- further. Why: in a sector with an owner that script runs on the owner's PC alone, which tells the sector, the place and
-- the task of each group (engine/perf/sector_owner/doings.rs, GUARD_SECTOR and GUARD_PLACE), and no script of X4 ticks that
-- by itself: a player does. The op is for a step in which the sectors have owners; before that every PC runs the script.
--
-- CANONICAL: the op is in every client's plan at the same tick, as the probe's own call. It decides only from its
-- arguments and changes the world only through MD: a signal on the galaxy, which the cue Guard of
-- tools/dev/native_gate_bot_op_guard.xml answers on every client alike.
-- Rows: the op's result in UI_REPLAY_SCRIPT, the cue's MT_GUARD (sent= of the codes= named) and MT_GUARD_END.
local M = X4LAN_MISSION_BOT

M.GUARD_SIGNAL = 'x4lan_guard'
M.GUARD_MOST = 12

function M.guard_call(entry, tools)
 local codes = {}
 for i = 3, #entry do
  local code = entry[i]
  if type(code) ~= 'string' or not code:match('^%u%u%u%-%d%d%d$') then
   return 'refused code_invalid'
  end
  codes[#codes + 1] = code
 end
 if #codes == 0 or #codes > M.GUARD_MOST then
  return 'refused codes=' .. #codes
 end
 if not (tools.session and tools.session.slot_signal) then
  return 'refused no_session'
 end
 return tools.session.slot_signal(1, M.GUARD_SIGNAL, 1, {#codes, unpack(codes)}) .. ' codes=' .. #codes
end

M.op{name = 'guard', canonical = true, call = M.guard_call}
