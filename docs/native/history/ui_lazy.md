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
`v0.28.18.1` (ticks 690, 1811, 15349). Tracking the replayed-step nesting depth (`ul_replayed_depth`)
around admitted replayed steps lets those nested cargo/trade/units/build updates run keyed as part of the same
replayed simulation step while standalone unforced queries under `uirep_replaying != 0` stay blocked.

## The note a waiting build keeps of its missing wares (25 Dec)

READING: a build that waits in a yard keeps, per ware, the second since when it lacks it (`+0x340`; written by 0x3ad660),
and the price the yard offers for that ware rises with that time. X4 writes the note whenever anybody asks: the
simulation (trade offers, scripts) and also a player's own screen, through the price function 0x43ffb0 or the list of a
build's missing wares 0x43ad80. A screen that asks first notes an earlier second on that client alone; the offer made
from it is then higher there, for as long as the build waits. MEASURED in sector sharing games, where the owner of the
sector asks at its own times: 40351 against 40349 for one ware of one yard. No ordinary session was seen to part by it.

0x3ad660 is the sixth target (`note`): a menu's or the map's question leaves the note alone and shows the price the
simulation's note gives; the simulation's own calls write it, and so does a price asked inside a replayed trade update.
Status: `note=<menus>/<simulation>/<other threads>/<map>`; in a row `a2` is the build's id, `state` the wares noted.

`notes=<first step>/<changed>/<sum>` compares the notes themselves: of the last 1,800 steps that are over, how many times
the simulation changed a build's note (a ware added, or taken out), and their sum. Two clients' rows with the same first step
are equal; one who joined or loaded within these steps is not until the next ones. It sees what X4's writer does; a note
that goes away with its build is not in it. While sectors have owners only the owner of a yard's sector writes there, so it
says nothing then.

## The table of the wares a container needs (25 Dec)

MEASURED: with the note held, a game in which one player's PC alone asked 22 yards every half second for the wares they
lack still ended with other `<shortage>` lists at 6 stations (notes and prices equal at all 897). The asking PC kept
the second the loaded save held, the other one had a newer.

READING: a container keeps its shortages at `+0xaa8`, each with the second since when. Its update 0x41a910 settles them
(0x43ed20) by the table of its needs at `+0x940`: a ware that is short stays while the table holds it and is dropped
otherwise, to begin anew later. The settling runs before the same update makes the table (0x420aa0), and a save holds no
table. GetNumContainerCriticalWares calls 0x420aa0 itself, whatever the byte "up to date" (`+0x931`) says. So a menu
that asks before the first settling saves the old second on its own client alone. X4's price function 0x43ffb0 reads
the shortages; no price was seen to part by it.

0x420aa0 is the seventh target (`need`). The simulation fills the tables, and so do a replayed buy or sell limit (X4
cuts the limit to the table) and a replayed trade update. A menu that asks for tables that are not up to date, or not
made yet (for a while after a load), gets a copy of its own (`needcopies`, their time `needcopyus`), as 0x424240 makes
one for another horizon: the simulation's tables and byte are kept aside, X4 fills new ones, and they lie at the
container, where X4's menus read them, until X4's UI move ends or the probe's frame begins inside it. Then they are
freed and the simulation's lie there again. The copies belong to the thread the move runs on (the HUD helper with
X4MP_PIPE_HUD). Outside X4's UI move a question answers what the simulation left, or an empty list where there is
nothing (`neednone`). Left alone: 0x424240, and calls of ours (the join makes a joiner's tables with it).
Besides the tables and the byte the fill uses the storage plan at `+0x710` and `+0x5f0` and puts it back itself
(0x4002b0, 0x400440); the notes and the units it asks for are held targets.
Status: `need=<menus>/<simulation>/<other threads>/<map>`; in a row `a1` is the horizon, `a2` 1 for an order's limit,
`state` the wares in the table with the byte in bit 32, all bits for none.

## The money a station's production needs (25 Dec)

READING: X4 keeps per container the money its production needs, at `+0x938`: two hours of its needs, by its modules and
their efficiency, at the prices its player set or else average ones, and at a building site less what lies in store.
0x425260 works it out for the first who asks while the number is below 0. It is forgotten when modules or the workforce
change, a ware is added to the trade, a stock limit changes, and at a renewal of the offers every 5 to 10 minutes, which
works it out again at once. Setting or clearing a price does not forget it (no write of `+0x938` in 0x288f40 and
0x2892d0), and renews the offers in the same moment. Four ask (counted in the program): the menus
(0x279dae: station overview, accounts page, research menu, the map's money page), the renewal of the offers (0x4082bd,
at least every minute or so), the scripts' property (0xd0753d) and the map's drawing (0xdd0def).

So a player with one of these menus open is the first who asks, on their client alone. When a price is set before the
others have asked, that client keeps the number of the old prices until X4 forgets it again. MEASURED in three games of
0.29.3 without a new price (a menu open on one client, eleven payouts): the number never moved, and nothing parted.
What goes by it: whether an offer gets the money it wants, and X4's
script that pays a player what a station has above it, so the player's account parts.

0x425260 is the eighth target (`money`). A kept number is the answer for everybody, as in X4. While it is forgotten, a
menu or the map gets X4's answer and nothing stays at the container; the simulation's question keeps it, and so does a
replayed trade update. X4's menus ask at every redraw: within X4's UI move one answer serves 30 steps.
Status: `money=<menus>/<simulation>/<other threads>/<map>`, of the questions while it was forgotten;
`moneylooks` how often it was worked out for a look, `moneyus` their time; in a row `state` is the kept number.

## A ship's orders whose trade is gone (25 Dec)

READING: X4 goes through a ship's order queue (`+0x4b0`) from the back; where an order's trade (`+0x60`) is no longer
there, or its buyer or seller is gone, it takes the order BEHIND that one away (0x1080770: asked is place i-1, 0x10807a3,
taken place i, 0x10807f6). The dead trade itself stays, so every look takes one more order, until it stands last. The
queue's place moves with it, the next order may begin, X4 tells its scripts. Nobody does this by the clock: only who
looks. The simulation looks when it makes a trade order and when it works out a ship's cargo after its orders. The menus look too: the money line on top of nearly every
menu ("due from trades", 0x18b830) at most every 5 seconds over ALL ships of the player, the map's trade pages, the
station pages' reservations. So the client whose player had a menu open took such orders away alone. The queue is saved,
and the ship's script goes by it.

0x1080770 is the ninth target (`orders`). A menu or the map leaves the queue as it is; each of its callers looks the
trade up again and passes over a missing one, as X4 does for a trade that goes a moment later. The simulation prunes
as X4 does, and so does a replayed click, on every client. A queue without a trade order goes to X4 at once: nothing to do there.
Status: `orders=<menus>/<simulation>/<other threads>/<map>`, of the looks at a queue with a trade order; in a row
`state` is the number of orders, the current one's place in bit 32.
A menu that counts orders (the number of trips) counts the dead trade, as in X4, and those behind it until the simulation
looks.

## The reservations at a station (26 Dec)

READING: X4 keeps the wares reserved at a container in a list at `+0x980`, 48 bytes each: who, the deal, the ware, the
amount, until when. One is over when its deal is gone, its time has passed or who reserved is gone (0x4133e0). Nobody
clears the list by the clock: the first who looks takes such a one off, and its amount goes back to an offer that is
still there (0x413480; an offer of a mission, or the one behind the deal). Three looks do it that menus reach: one ware
(0x412490: a station's reservations, what can be bought, whether two can trade), all wares (0x4126d0: the volume
reserved, prices of repairs, builds and research), and the cargo after all orders (0x3ff3a0: a ship's cargo pages).
Every reader leaves out what is over, so the sums are the same whether it was taken off or not.

What is not the same: whoever of the simulation takes one off when a reservation is removed (0x413060) has X4 renew all
offers of that station at once, by force. X4's trade script asks for a removal at every delivery and every purchase, and
an ordinary deal finds nothing of its own there. A building site's event (0x3862e0) does the same. So where a freighter
or a miner with a reservation dies and one player has a page open that asks for that station, the next ship that trades
there renews its offers on every client but that one: other offers, and another time for the next renewal. A forced
test game has shown the renewals (rsv-0294g-force: eight on one client, none on the one whose menu had asked), and unlike
counts of trade news behind them, but no desync in the 1,700 steps that followed; in the players' reports looked at so
far the two sides' renewals were alike.

0x412490, 0x4126d0 and 0x3ff3a0 are the targets ten to twelve (`reserved`, `reservedall`, `cargoafter`). While a menu
or the map looks at a container where one is over, a list without those that are over lies there: X4 counts the same and
finds none to take off; then its own list lies there again. The simulation's look takes them off as in X4, and so does a
replayed trade update. Without one that is over X4 looks by itself.
Status: `reserved=<menus>/<simulation>/<other threads>/<map>` of all three, of the looks at a container where one was
over: the simulation's number is the same on every client. `reservedlooks` lists lent, `reservedleft` reservations left
out of them; in a row `a1` is how many were over, `state` how many lay in the list. In UI_LAZY_CALLERS they are `r`, `s`
and `a`; `t:4132d5/b90840` counts the renewals behind a removal.

## 31 December: the menus beside the load

The looks were held from step 1 on. While a world loads X4's main thread runs the menus and their Lua beside the load
(`ui_guard.md`, "The wait before the first step"), and a page that was open there brought containers up to date on one PC alone.
Now a look on the main thread before the first step is held as well, in 'block' and 'key', when X4's Lua or one of its display
sites is above it. It leaves no row, since the identities are being read, and is counted: `early=`. The load's own calls come on the
MoveWorker and pass. Not covered: the one round in which the MoveWorker runs the Lua behind the load; telling it from the load's
own work would take a stack walk for each of the load's calls.
