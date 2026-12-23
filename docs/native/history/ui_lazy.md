# UI lazy: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/replay/ui_lazy.h`. Newest last.

## Lazy station state (early Nov)

The 3600 transporter class started with one keyed due event at tick 1078: one station's SupplyWaresAddedEvent
listener (0x42b900, wanted supply orders 0x429ad0, one Random::U64 draw) and the supply changes of two other stations
that a script's trade offer query brought up at 1077 (DoIf -> PropertyLookup -> 0x40a3f0 ->
Container::UpdateTradeOffers 0x4079e0 -> supply-added post 0x428970). These happened on both clients, on neither or on
one, depending on the run: the stations' cargo, unit and trade offer state already differed before 1077, with the same
scripts.

That state is evaluated lazily, at whatever game time something asks: cargo and production by 0x41a910 (container,
time, force), units in flight by Defensible slot 1105 0x4d8110 (applies arrived units and posts their supply
changes), trade offers by 0x4079e0. Besides the simulation, the Lua UI asks through GetComponentData property lookups
and the Lua storage functions (GetStorageData, GetUnitStorageData from the target monitor, the map, the station
overview) on what each client shows, with refreshes paced by real time. The older native_gate_ui_cargo covered only
ten explicit exports and saw none of them.

## The detours

The functions get an entry detour (E9 to a stub on a private page; the overwritten whole instructions, 7, 7 and 5
bytes, run in a trampoline that jumps back). In an admitted frame on the MoveWorker, a call with the Lua runtime
(lua51_64.dll) on the stack is a UI query. 'observe' counts it per function, keeps one UI_LAZY_ROW (tick, function,
container portable key, six image return addresses) and runs it natively. 'block' also returns without the update
(units: the container's cached unit total +0x680), so the UI shows the state the simulation last brought it to.
Every other call runs natively.

With a row window (native_gate_ui_lazy_rows = {from, to}, at most 600 ticks) every call of an admitted frame in it is
a row, simulation calls too (lua=0), with the arguments and the state that decide the work:
- cargo: a1 = game time bits, a2 = force, state = +0xa18 (the time it was last brought to);
- trade: a1 = force, a2 = third argument, state = +0x928 (next update time);
- units: a1 = the filter's class vtable RVA (0 none, ffffffff not in the image), a2 = flag, state = +0x680 cached
  total | +0x684 << 32.
Calls of any other thread run natively: counted per function (other= in the status) and, in the window, a row with
other=1. The gate's frames do not bound these rows: main-thread calls between two admitted frames are rows too, with
the last issued tick.

## 'key': keyed cargo, trade and units

A simulation call of 0x41a910 in an admitted frame on the MoveWorker draws its production-cycle RNG from the calling
thread's TLS word (slot0+0x318), so whichever actor first asks decides the station's stream, and the draws move that
actor's own stream. With 'key' the word is set to lockstep_seed(UL_KEY_DOMAIN, game time bits, container portable key)
for the call and restored after it: bringing a station to a time gives the same result whoever triggers it. Trade
offers (0x4079e0, the next update's due time) and units draw the same way and have no time argument: their seed is
(tick, portable key, target, the state above). Status keyed=cargo/trade/units, unkeyed= (no portable key or no TLS
word: native).

Pins: each function's first bytes. Written by compare-and-swap at the arming (before the snapshot load), re-checked
every gate tick (stop reason 170), restored at the stop.

## Replayed research and builds (16 Nov)

A replayed call (ui_replay: every client runs it at the same tick, in the same order) that forces the update is the
simulation's own step, not a query of one client's UI: X4's StartResearch ends with 0x41a910(station, now, 1), which
starts the queued item. Blocked, a research module that nothing else brings up never starts: the headquarters of
slot 2's faction kept its queue for good, while X4's own player's started only because a story script asked that
station for something. Such a call runs keyed like a simulation call. A replayed call that reaches a container's
builds (a plan commit, a cancelled construction, a ship order) is such a step too, forced or not.

## Fourth target: builds (17 Nov)

A container's builds are brought up to a game time the same lazy way, by 0x4280e0(container, time, force). Without
force it returns when +0xa58 (the time it was last brought to) is not older; else it stores the time and works through
the container's build tasks (a station's construction, a shipyard's ships): what can start starts, building material
is taken from the storage. The simulation asks at its own moments; the station menu asks every frame through
GetCurrentBuildProgress (0x1e4580 -> BuildProcessor 0x38c100(update) -> 0x38dd40 -> here). In a two-client test with
each player building a station by real clicks, the client whose menu showed the station took every 60 s portion of
material one portion earlier and finished the module 1,800 ticks earlier; the first digest part to differ was the
runtime IDs, 4,600 ticks after the builder's order. A UI query is blocked as the other three are; a replayed call
runs. Not keyed: simulation calls run as they are. A container of a player's own faction (factions mode) is built as
that player's (faction_present's fpres_sim_enter).

## Fifth target: the map's ship refresh (17 Nov)

The open map refreshes the ships it shows. U::UniverseMapBehavior (vfunc144 0xdc3a00 and 0xdc8dd0, six call sites)
calls 0xdcaa00(behavior, ship) for every shown object whose attention is below 7 (not next to a player). It removes the
ship's pending U::UpdateEngineParametersEvent (type 0x20f) and posts one due now. The NavigationController's handler
0xea1d70 then copies the ship's and its engine's parameters (speed, boost, travel mode) into the written flight slot at
once and re-posts its own periodic event with a draw from the thread's random word. Without a map that refresh comes
every 1 to 2 s (nav_cadence). In a two-client test where player 2 only opened the map, four moving ships of the
watched zone were refreshed every tick on that client from the map's first frame (1,138 times against 18), one took
its travel mode flag at tick 3660 where the other client's copy waited for the periodic refresh, and 540 ticks later
two ships were at other places. The same happened in every earlier run where a second player opened the map while a
ship flew near a station under construction. The routine has no caller but the map, so in a session it does nothing:
the map shows the parameters the simulation last refreshed. Status map=<blocked>/<passed>.

## X4's own display code asks too (18 Nov)

The open map draws the storage of the stations it shows and asks 0x3f9760 for it (call at 0xdd081a in the map's draw
routine 0xdcc0d0; the routine's only other caller is a Lua function), which brings the station's cargo and production
up to now (0x3f9799: 0x41a910(container, game time, 0)). In a two-client test with player 1's map open on its two solar
power plants and player 2 in the cockpit: 6,242 such calls on client 1 in 11,520 ticks and none on client 2. Client
1's station held a production cycle more than client 2's for hundreds of ticks (1050 against 700 energy cells), the
clients' counts of trade offer and unit updates had parted, and no digest part holds a station's cargo. A call with one
of these return addresses in its chain is a UI query: 'block' and 'key' skip it, 'observe' counts it
(display=<skipped>/<run>). The same draw routine asks 0x4254a0 for the station at 0xdd131d (-> 0x424390 -> 0x41a910
at 0x424424); with only the first site skipped, the map's client still had 8,419 cargo updates of this chain alone, so
both return addresses are listed.

## Callers table

Simulation calls are counted by caller (target, the image return address of the call, the one above it) while armed,
so that a run whose clients part on a lazy update names the call site without a row window (the timing-dependent cases
do not reproduce at the same tick). UI_LAZY_CALLERS prints them.

## Replayed forced trade updates and nested lazy calls (22-23 Dec)

`Container::SetBuildMethod` (`SetContainerBuildMethod`), `SetContainerTradeRule`, `AddTradeToShipQueue`, and similar
replayed `ui_trade`/`ui_build` mutations finish by calling `Container::UpdateTradeOffers(this, 1, 0)` (`UL_TRADE` with
`force=1` in `a1`). Previously `ul_ui_query` only exempted replayed forced `UL_CARGO` (`a2 & 0xff`) and `UL_BUILD`, so
every replayed forced trade offer update was blocked (`lua=1 blocked=1 a1=1`), leaving a station's or build storage's
trade offers stale after a build method or trade rule change until the periodic timer expired. Replayed forced
`UL_TRADE` (`a1 & 0xff != 0` with `uirep_replaying != 0`) now runs keyed like replayed forced `UL_CARGO`, while
unforced trade queries remain blocked.

Inside `Container::UpdateTradeOffers(this, 1, 0)`, X4 immediately calls unforced `Container::UpdateProduction(this,
now, 0)` (`UL_CARGO`, `a2=0`) and `Defensible::GetTotalUnitCapacity` (`UL_UNITS`), which were still blocked on
`v0.28.18.1` (`R-LDPE`/`R-8UCE` ticks 690, 1811, 15349). Tracking the replayed-step nesting depth (`ul_replayed_depth`)
around admitted replayed steps lets those nested cargo/trade/units/build updates run keyed as part of the same
replayed simulation step while standalone unforced queries under `uirep_replaying != 0` stay blocked.
