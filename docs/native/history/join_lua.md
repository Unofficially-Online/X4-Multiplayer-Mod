# Join Lua API: history

What the Lua face of the hot join holds and why some calls are the way they are. The module:
`src/native/engine/session/join/join_lua.h`. Oldest first.

## The first join calls (1 Nov 2026)

The hot join started with the saver's and the joiner's calls: `join_arm`, `join_result`, `join_load`,
`join_handover`, `join_base`, `join_lua`, `join_lua_state`, `join_status`. The probe's join core
(tools/dev/native_gate_join_core.lua) drives a join through them, and tests/test_native_gate_join_lua.py checks that
core against the Python reference (tools/dev/native_gate_join.py) with a fake gate.

Every package section that was added later (more than ninety commits to 6 Dec) brought a one-line setter here, so the
probe can turn it on before the joiner's load. A switch's setter takes effect only before `gate.join_load`: the
joiner reads the switches when it arms its load.

## The saver's result while the package is written

The saver writes and hashes the package on a worker thread, off the frame (the JOIN_WRITING state in join.h). So
`join_result` answers "writing" while that runs, and the probe asks again in the next step.

## Traffic around a join

A zone's traffic members are in no save, and a joiner's traffic objects switch on later by themselves. So the saver's
probe passes the traffic state (`traffic_active_state`, which objects of every traffic network are on, by zone) as the
'traffic' provider, and the joiner restores it for its restart at T+2. Every client of the session keeps mass traffic
off around the join save (`traffic_quiet_at`), and the same call holds area jobs off the simulation thread for the
save (`areaj_save_at`), so the save holds no area job in flight.

## The status line's buffer

`join_status` writes into 8192 bytes. It was 3584 until the line passed 3200 bytes with the IKV refusal fields.

## Capture threads (4 Dec 2026)

`join_capture_threads(n)` sets how many worker threads capture the saver's world side table: 0 runs everything on the
main thread, unset is half the processors, at most eight. It is refused once the pool exists, so it has to come before
the first join save.

## The join save's deflate level (5 Dec 2026)

`join_save_level(L)` makes X4 compress the join save at deflate level L. Measured on a large save: X4 writing it raw
and the saver's writer thread gzipping it took 2.07 s against 2.81 s at level 1, for a file a third smaller. So the
default stayed raw (0), and the level is a tuning value. The joiner reads either form.

## The missions table at the admission (6 Dec 2026)

`join_mpp_admit(0)` is an A/B switch: the admission restores the missions-per-player table by default, and false
leaves it to the probe's restore after T+1, as before 6 Dec.

## Stale "default off" comments

Many setters' comments still say "default off" (ECOS, TRDN, JOBG, CODE, ENGR, RESV, ZREF, PCSV, CONN, WARP, SRCS,
FOBJ, LSTN, GRAVP settled, PORD, UNDK, ARES, ATTN set, VIEWL, GRAVN extra, SHGR, BNDS, OMGS). They are off in the gate
and in native_gate_defaults.lua, but the join overlays turn every one of them on in a session with joinable slots
(JOIN_DEFAULT_ON). The setters' Switches block in the header says which are join defaults.

## Sectors with an owner (25 Dec 2026)

While somebody joins no sector has an owner, and at first none had one afterwards until every PC loaded again: owners name
orders and trades by X4's number, and the PC that loaded the save had others. Now the save holds behind the step in which
every PC put its free numbers in order (`own_snap` op 22, `at:<step>`), the loaded things get their numbers out of the file
(perf/sector_owner/filed.rs), and the 'sector_words' provider carries what else has to be alike: op 23 `words:<from>` gives
them in parts, op 22 `words:` takes them. When nobody joins any more every PC tells one number for each list; the same
everywhere, and sectors get owners again (perf/sector_owner/joiners.rs).
