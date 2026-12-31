# Temporary zones local: history

The module: `determinism/navigation/tempzone_local.h` (before the move `lockstep_tempzone_local.h`). Newest last.

## 2026-12-02: a plotted course made a zone on one client
In a four-client session at 150 ms, each player plotted a course to a point a few km off a station (SetGuidance with
an offset) and started X4's autopilot by its key; the clients parted at tick 491, one client having made objects the
others had not. Players do this all the time: a right-click on empty space of the map or the HUD, "Plot course",
Shift+A.

What X4 does (9.00, read from the code). A temporary zone (`U::Zone`, macro tempzone) is made by
`U::Sector::CreateTempZone` (sector, &zone, pose): a new zone from the universe's factory (a runtime ID), an
AddTempZoneEvent posted on the sector (it joins the sector), and the zone's use stamped in the zone reference table
(per zone ID a count and a time; join_world.h's ZREF). A temporary zone's kill check keeps an empty zone while that
table holds a count for it or a time less than a hold ago. Besides the simulation (ships entering empty space, MD's
create actions, the autopilot's and the AI's route searches), the UI asks for zones itself:
- `GetZoneAt`, the export the map's and the interact menu's plotCourse call for a place in a sector
  (`menu.plotCourse`: object = GetZoneAt(sector, offset), then SetGuidance(object, offset)): FindZoneAt, and
  CreateTempZone when no zone holds the place;
- the galaxy route search, for a path element whose place no zone holds; it is called by the map's route display and
  the mission manager's objective route (a client's own course: guidance_local 'route'), as well as by the simulation
  (GetGlobalPathAction, the autopilot's start, the AI's move);
- the map's display of a ship's order queue (per order the zone at the order's place, then its route): a fleet ship's
  Fly to a place drawn on an open map made the zone at that place on that client;
- the map's build plot placement;
- find-or-create a zone at a place: the mission manager's objective route calls it for the active mission's target
  place (create=1, no "made" flag) and uses the zone without a test (a course on a sector crashed there once);
- `U::Sector::FindZoneAt` stamps a found temporary zone's use.
A call made for this client's own display (the UI, a presentation scope, a client's own course route) made a zone in
the world of one client only, and a lookup there moved one zone's use time on one client only. The next simulation
lookup at that place found the zone on one client and made one (with shared runtime IDs) on the others, and a kill
check kept a zone on one client and removed it on the others.

## The fix
CreateTempZone's and the stamp's entries are ours (each first instruction moved to a trampoline on this module's
near page, as undock_screen does). A call whose stack is this client's own, by the same rules as the runtime IDs' UI
list (the presentation scope, a presentation ID this client dispatched, a call this client makes alone for its view,
the site table's UI frames such as `UI::CUIController::Move` and the render, the probe's own frame excepted; and the
guidance route of guidance_local), is local:
- create, from GetZoneAt: no zone is made. GetZoneAt is handed the sector itself, so it answers the sector with the
  offset as given (in the sector's frame: a sector's transform to itself). The menus then plot the course on the sector
  with that offset, which X4's guidance takes as a place in space (`md/guidance.xml` FlyToPosition), and the
  autopilot takes the sector and the offset from the course (`move.autopilot`'s sector branch: get_safe_pos in the
  sector). The course is display only; whatever zone the flight needs, the simulation makes when the autopilot
  (replayed on every client) and the ship's own pathing ask, at the same tick on every client.
- create, the objective route: the sector itself, as for GetZoneAt, in ANY context. `MissionObjective::ConvertToHint`
  turns a target that is a sector with an offset into the zone at that place, at the objective's creation and again
  every few seconds in the simulation's frame, for the active mission: this client's own course too. So the hint runs
  on the sector and the place in its frame on every client alike; FindZoneAt's stamp under it is skipped the same way.
- create, the order display and the route search: no zone (zone pointer 0); both test for it and go on without one.
- create, the build placement and any other caller: X4's (counted `plot=` / `findmake=` / `other=`): the preview
  stands in the zone it gets, and a caller this module does not know may not test for none (open: those zones are
  this client's alone).
- stamp, from FindZoneAt: not stamped. A lookup for this client's display leaves the table as the simulation has it.

## 2026-12-03: a found zone is answered as none too
In a two-player session at 150 ms with the players in different clusters, player 2 plotted a course to a place 90 km
ahead where a temporary zone of the simulation's already stood; GetZoneAt found that zone and the course was set on
it. X4's guidance holds every temporary zone on its route by the zone's hold and release slots (the reference table's
add and drop: a count and a time) from its route copies and their ends, on the client whose course it is, in the UI
and in the simulation's frame alike. The kill check kept the zone on player 2's client and removed it on player 1's;
at tick 9375 a new temporary zone in the same sector was in range of it on player 2's client only, the activation walk
linked the two (two connection objects, two runtime IDs) and every later runtime ID parted. A course on the sector
holds no zone: the sector's hold slot adds nothing (it is not temporary).

So GetZoneAt (this client's own) and the objective route's find-or-create (any context) find no temporary zone
either: FindZoneAt's slot is emptied at its stamp (the only temporary zones it answers are the stamped ones), so the
caller goes on to its CreateTempZone call, which hands it the sector as above. GetZoneAt's call is taken as this
client's own by hand-over from the find (the same call on the same thread). Counted `found=`.

The simulation's calls are X4's own, on every client. Players keep the stock menus: the menus' only reader of the
course's object (GetActiveGuidanceMissionComponent in "Plot course" / "Remove course") is answered by the probe as for
X4's own temporary zone: a course this client plotted to a place is never the clicked sector itself (the UI replay
core's tzl wrap, which reads `gate.tempzone_local_course`).

Pins: CreateTempZone's first 0x70 bytes (before the solver init's allocation site), GetZoneAt (its call site),
FindZoneAt (its stamp call site; tempzone_order's live pin reads the same bytes, unpatched here) and the stamp, the
find-or-create and the objective route's call. Restored on stop.

## 2026-12-30: what this client's guidance holds
The open point of 3 December (another holder of one client alone, "none seen in these runs") came in a game of players on
0.29.6: X4 asked an empty temporary zone on both clients in the same step whether it may go; the client of the player with
an active mission and an open map kept it, the other one took it away. Nothing in the reports says who had held it.
READING, two that can: the zones a mission's own script names (a place of its own, a ship's zone) reach the guidance as
targets, so GetZoneAt and FindZoneAt, which this module answers, are not asked. X4's guidance copies the script's record of the way (0x1143850, each named zone held by its virtual
function 617), looks for a way (0x11461c0), exchanges the result with the record at +0x420 of the mission's entry, and lets
the old one go (618). Each hold and each letting go also writes the time, and a zone let go less than a second ago stays.
The map does the same with the offers it draws (0xdc3a00).

`holds/` (X4MP_ZONE_HOLDS=1, the host's value; 2 only counts) takes the two functions that write to X4's list, 0x843810 (a
hold) and 0x843930 (a letting go). A call that comes from the guidance's update, from the map's picture, from one of eight
named places that handle the record at +0x420, or from the menus and pictures between two steps is counted here and does
not reach X4's list; every other one goes on as it was. At the stop X4's list gets what is left.
The objects themselves stay held by X4's count of references, and a zone that goes is taken out of the way by X4
(0x113f8b0), as a ship is that was shot. The virtual function 15 (an event for the zone) is taken as well, only to look:
`ZONE_KEPT` in the note file says of each empty zone that stays how many hold it, since when, and which calls held it last,
let it go or found it last (capitals: on this client alone).

Counters at the end of the row: `zh_held`, `zh_let_go`, `zh_sum`, `zh_way`, `zh_way_sum`, `zh_empty`, `zh_kept`,
`zh_kept_sum` have to be alike on every client; `zh_own` above 0 on the client with an active mission alone says that this stands.

The same day the fault came in a game of ours (row245-walk-0297e11): an empty zone of the save went on player 1's client
in step 2,780 and stayed on player 2's, who had no course and no open map. READING: the mission that is active in a save
is the active one on every client while it loads, so each holds its way in X4's list from then on, and later each lets go
or keeps by its own active mission. So the guidance's holds are counted here from the load on; the menus' and pictures'
only once the game runs. `zh_own_strays` (goal 0) counts a letting go whose hold X4's list had; `zh_own_went`, with a row
`ZONE_WENT`, a zone that went while this client's way or map still named it.

The first game with it on the trial line of 0.29.7 (zoneempty-0297e15t3) showed a hole: player 1 set a course to the zone
his ship was in, and one step later the Guidance script ended the course by itself, in the simulation, on his client
alone. Its two holds, made between two steps, were kept here; its two lettings go were taken for the simulation's,
because other ships held the zone as well, and went to X4's list, which so lost two that it never had. What the Guidance
script does is this client's own now whenever it runs (`whose::is_course`, by the frame of the script's cue, the rule by
which its objects take this client's own IDs). A course that was in the save is held in every client's list since the
load: when it ends on one client, X4's list keeps that hold, as the other clients' lists do; `zh_own_strays` counts it.
OPEN: when the list of missions moves in memory in a step, the course's record moves with it, and X4's list hears of a
hold and a letting go on this client alone (`zh_held` and `zh_let_go` one more each): the count is right again at once,
the time of the last touch is not. Not seen yet.

2026-12-30, with shared sectors (kit 0569, rope-0569-26walk, parted at 3,460): the two doors on X4's list stood in the way
of the zones another client tells of. `own_snap_make` asks for the untouched sum of X4's `reference_add` before it makes
one, found the door, and refused each ('unmade=..:pins', 119 times, `sown_zb_made` 0). A ship whose way named such a zone
came over without its way and flew otherwise 25 steps later. The question knows the door now (`own_snap_zref_add_ok`: the
jump leads to our code, and with X4's first instruction put back the sum is X4's). What our own code writes to the list
goes to X4's list always (`is_ours_calling`): it says there what the other client's list says.

## 2026-12-02: both X4 builds
The module's sites are on the per-build map; the build table has rows for its pins.
