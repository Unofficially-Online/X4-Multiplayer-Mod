# Content X4 makes only around player 1

Audit of 4 December 2026 (branch `contrib/ferrite-p1only`, from `contrib/ferrite-p2-all` 37af33c0d). Question: what of
X4 9.00 is built, shown, played or kept alive only around X4's own player (player 1, the main camera), so that players
2..N miss it or see it wrong when they are elsewhere? Trigger: the 3 Dec playtest, where a player away from player 1 saw
no asteroids in the belts, especially in Getsu Fune, and Getsu Fune's effects looked wrong.

Tags: **[F]** read in the X4.exe 9.00 image (static, the hotfix 634655 has the same code at relocated addresses, see
`X4-BUILDS.md`) or in the shipped scripts and libraries; **[S]** our own source; **[I]** inference; **[M]** measured live.

## 1. How X4 decides "near the player", and what the gate already does with it

X4 has one player. Its code asks for that player in three ways:

| What | Where | On client k today |
|---|---|---|
| the player object | `g_Universe` (0x3d198f8) `+0x230`, a `U::Player` (the person) | slot 1's player on every client in the simulation. Inside the presentation scope it takes slot k's identity (below) |
| the player camera | `g_Universe+0x3d0`, `+0x770` its anchor, `+0x868` its mode (0 cockpit) | client k's own camera (at slot k's ship); on the simulation thread the region camera groups answer stand-ins at the latched view points |
| the cutscene camera | `[0x3d19900]+0xb0` | client k's own; the region camera groups answer stand-ins |

Helpers that read them [F]: `GetCachedDistanceSqToCamera` 0x3e40a0 and 0x3e3a60 (camera distance from the published
view caches), 0x9fcb90 (camera GetOffset), 0x9fc950 / 0x9fca10 / 0x9fcad0 (the active camera's zone, sector and cluster),
0x9f9eb0 (the active camera), 0x9fcc10 (the camera's bank transform), 0x9fbf50 (floating view), `IsExternalViewActive`
0x9fc0e0, 0x9fc7b0 (the player's sector through the caches), `GetPlayerOccupiedShip` 0x9f7a40, `GetPlayerControlledShip`
0x9f9250, 0x9f9590, 0x9f9da0 (the camera anchor's controllable), 0x9f9ee0 (the sound listener's camera).

A scan of the whole image [F] (capstone over the 82,571 `.pdata` functions: every load of `g_Universe` followed by a read
of `+0x230` or `+0x3d0`, every load of the cutscene manager followed by `+0xb0`, and the callers of the helpers above)
finds 467 functions: 350 read the player object, 142 the player camera, 46 the cutscene camera. 185 of them hold an
address the gate already names. Most of the player-object readers are about who the player *is* (inventory, blueprints,
missions, trade subscriptions, Lua getters, kill events): the actions packages and the UI replay own those. The audit
below is about the readers that decide *where* content exists, shows or sounds.

The rule that sorts them [S]: `players/slots/pilot_present.h` (`native_gate_pilot_present`, a session default) gives X4's
canonical player slot k's identity on client k for the length of these entry points: VBI 6 (`UI::CUIController::Move`,
the UI and its FFI), VBI 10 (`GameRender::Move`: HUD, animation, every camera), VBI 4 (presentation ids), VBI 9
(`XSfx::Base::Move`, the sound update, with `native_gate_pilot_present_sound`), the camera bank refill 0x9fe573 and the
picks 0x717ed0 / 0x718d50. A player test that runs inside them already follows player k. What stays player-1-only is a
test that runs on the simulation thread (Region::Move, Zone::Move, attention, NPC::Move, events, MD/AI) or on the region
thread, whose result then exists, shows or sounds for player 1 alone. Such a result is simulation state when it makes
components, draws random numbers or changes attention (then every client must compute it alike: for every latched view
point, in lockstep); it is presentation when it only feeds a local voice, effect or draw (then it can follow the local
client's own view).

## 2. Already handled (verified in the sources)

Checked in `contrib/ferrite-p2-all` 37af33c0d unless another branch is named. "Default" means a session default in
`tools/dev/native_gate_defaults.lua`.

| Item | X4's player-1 test | How players 2..N get it | Where |
|---|---|---|---|
| Physics near every player | physics scene A = the player object's sector, B = the cutscene camera's (Zone slot 943 0x83fe70, Highway 0x5f9680) | a scene per latched view point's sector, the same on every client | `determinism/attention/view_scenes.h`, `determinism/attention/region_camera.h` scenes (default) |
| Attention near every player | camera/player-centred attention | every player's ship is a view point; attention is the highest over view points; a seated player's room is `inroom` | `determinism/attention/view_points/view_points.h`, `players/slots/pilot_room_attention.h` (default) |
| Mass traffic | the active camera's zone tests 0x83ef20, lane camera 0x8ab1e0, temp-component removal 0x8be450, render-pass queue 0x8aba40 | stand-in per sector (up to 8: `native_gate_viewpoint_standins` 8) and the render pass's traffic update per view point on the simulation thread | `determinism/attention/region_camera.h` traffic + policy, `determinism/attention/traffic_rows.h` traffic_pass (`traffic_views='view'`, default) |
| Short effects and their sounds (shots, impacts) | EffectObject cull at 0xd723e8 against the camera | culled against the nearest latched view point of the owner's sector; a seated player's own ship never culled | `rc_effect_camera` / `rc_effect_nearest` (default); live 24 Nov and 2 Dec |
| Effect distance setting | per-player `effectdistance` fed the cull | the simulation reads one value (0.5) | `determinism/attention/region_camera.h` effect_distance (3 Dec) |
| Player 2's own shots, cockpit sounds, sound placement | sim-started voices placed from view point 1; ship sounds of slot 1's ship | sound update in slot k's presentation scope, play scope, ship sound context and open hull | `native_gate_pilot_present_sound`, `sound_play_scope`, `ship_sound_context`, `ship_sound_open` (default) |
| Call video and mission media | X4 shows them to its one player | started in the simulation, shown and heard on the owner's client only (by design) | `presentation/ui/menus/md_media.h`, `presentation/ui/menus/md_fullscreen.h` (default) |
| Spoken comm lines | scripts speak about slot 1's surroundings | a client away from slot 1's sector starts no voice; an owned cue's line plays on its owner's client | `presentation/ui/speech_local.h` (default); gap below (item A7) |
| Long-range scan, scan mode | activity, charge and send for X4's player | per slot, replayed | `presentation/ui/scan_long.h`, `presentation/ui/scan_mode.h` (default) |
| Radar / gravidar | one gravidar pass for the player | serialized, keyed; the HUD's targets from each player's own zone | `lockstep_gravidar*.h`, `players/camera/pilot_hud_zone.h` (default) |
| HUD station boxes | ChangedHighwaySection/ChangedZone events rescanned players 2..N's HUD zone scanners | rescans outside the scope deferred | `contrib/ferrite-hudevents` 8e1ef0519, merged (296fce443) |
| Gate / accelerator cockpit flash | cockpit effect `cpfx_gate_01` only for X4's player's ship (0x5cefd4) | noted in the simulation, X4's own steps replayed in slot k's presentation scope with local IDs | `players/slots/pilot_transit.h` (default) |
| A docked ship kept on its pad | the player aboard, on the pad, or the ship it flew last | every player | `determinism/flight/dock_store.h` (default) |
| Superhighway tube, speed, lanes | the highway's player | every player in a superhighway is that highway's player | `determinism/navigation/highway_players.h` (default) |
| Local highway frame | UniverseFrameUpdate's highway parameter from the camera anchor's controllable (0x9fe2e0/0x9fe337) | by turns in p2-all; every stand-in's highway its own frame each tick on `contrib/ferrite-highwayui` (86db7f3c0) | **not merged** into p2-all 37af33c0d |
| XS ship bodies near the camera | `ShipExtraSmall` slot 876 0x7e5310: 2 km from the player, or external view and 2 km from the camera | nearest latched view point, for both | `determinism/attention/region_camera.h` xs_detail (default) |
| AI mining near the camera, crystal respawn out of sight | 0x7884a0 (50 km of the camera), 0x73f3e0 (3 km) | nearest latched view point | mining group (default) |
| Compound shape refresh | interval by distance to the player (0xc2810) | nearest latched view point | shape_refresh (default) |
| Region content (asteroids, debris, fog, lockboxes) and field objects | RegionManager window around the one camera (0xeea8a0), render-pass fill (0xeeb650), Field::vfunc10 removal (0xedc540) | view point 1 only in p2-all (`region_camera='view'`, `field_fill='view'`); per view point on `contrib/ferrite-regionview` 84155da29: `region_camera='sim'`, `field_fill='views'`, `field_stores=true` (live proof 4 Dec, then made defaults there) | **not merged**; item F1 below |

## 3. The list

Columns: the player-1 test [F], whether its result is simulation state (**sim**: must be computed alike on every client,
for every view point, in lockstep) or presentation (**pres**: a local voice, effect or draw, can follow the client's own
view), what players 2..N get today, and the status on this branch. "Owed" items have a design in section 5.

### Regions and fields (F)

| # | Item | Player-1 test | Kind | Players 2..N today | Status |
|---|---|---|---|---|---|
| F1 | Region content: asteroids, debris, lockboxes, field objects, volumetric fog and nebula volumes (all of Getsu Fune's region) | RegionManager makes the cells in ONE store whose holder is the region camera's cluster (0xeea8a0); `region_camera='view'` puts it at view point 1. Field::vfunc10 0xedc540 removes field objects far from it. The fog nodes are drawn by the per-view render pass 0xeeb650 from whichever store holds the cell (no player test there) | sim (the store), render (the draw) | no rocks, no debris, no fog volumes, no lockboxes away from player 1 (the 3 Dec report) | **fixed on `contrib/ferrite-regionview`** (`region_camera='sim'`, `field_fill='views'`, `field_stores=true`): live 4 Dec 11:20, player 2 in Getsu Fune with player 1 in Mars drew the rocks and the bluish fog, rock for rock as player 1 later saw them, 5,634 ticks in sync at 150 ms; made defaults there. Not merged into p2-all 37af33c0d |
| F2 | EffectField (`<effect>` regions: the Boron `region_lightning_effect` regions, maxdistance 1,500 km) | EffectField::vfunc10 0xee07c0: the player's sector (load 0xee086a), the distance call 0xee096d (0x3e0e70, the player's cached squared distance to a sampled point), then the spawn in the player's sector (rbx stays live: FindZoneAt, CreateTempZone, three FloatState draws, SpawnEffect) | sim (temp zone, RNG, effect) | no lightning unless player 1 is within the distance; with player 1 near, the flash is made in player 1's sector | **done, a default** on `contrib/ferrite-effectviews` (on the regionview branch): `native_gate_effect_views` (section 4), in the defaults since its census on 4 Dec (2 clients, hotfix, 150 ms, players apart then together, in sync; section 5); pictures and a 3-client run owed |
| F3 | VolumetricCloudField flashes | 0xee2740: the player's sector (load 0xee28e5), the point used untransformed in it, FindZoneAt / CreateTempZone / SpawnEffect | sim | none: every stock `<volumetriccloud>` with a flash count has `flashcount="0"` [F, libraries]; a mod's flashes would spawn in player 1's sector | owed, low (section 5) |
| F4 | Damage field cockpit effects (`dmgfx_cockpit_electrostatic`, the Tide's `dmgfx_wave`, Terran torus radiation, clusters 27/32/722/730, Boron c601/c605) | DamageField::vfunc8 0xee16a0 -> FixedDamageSource 0xee1a50 for every object in the region; the hull/shield damage reaches every object; the cockpit effect (block 0xee1fa7..0xee2357) only when the object is X4's player's ship (class 0x75 ancestor of the player and 0x9f7a40), into its cockpit (0x9f9130), on one per-field timer +0x1120 | pres (an EffectObject in the cockpit; its decision is simulation code) | take the damage, never see or hear the cockpit wave or radiation | **fixed** 30 Dec (`players/slots/pilot_transit/c_kept_field.h`) |
| F5 | Force field push (the Tide of Avarice, `<force strength="-1000">`) | ForceField::vfunc58 0xee4750 at the region's activation: only when the player's cluster is the field's (0xee4800), the force goes into the scene of the player's zone (zone slot 943, 0xbb490) and is taken out of that one scene at deactivation (0xbb550) | sim (physics) | pushed only inside player 1's zone's scene, and only if player 1 was in the cluster when the region became active | owed (section 5) |
| F6 | Effect-proximity warnings | SpawnEffect 0xd73e00 loop 0xd74cbb: an effect element of type 1 within [rdi+0xc] of the player posts a U::PlayerWarningEvent to X4's player (0x99a3f0 at 0xd74d8d) | sim (an event) | no warning | owed |
| F7 | Bullet impacts inside the cockpit | Bullet::SpawnImpactEffect 0xd519e0: the hit ship is X4's player's cockpit's (0xd51fa1, camera present 0xd51fe6, cockpit slot 0x1c40) -> the bullet macro's cockpit impacts (+0x5b0/+0x5b8) instead of the outside ones (+0x5a0/+0x5a8) | sim choice of a presentation effect | the outside impact (visible, culled per view point), never the cockpit one | owed, low |
| F8 | Ship effect set, outside vs cockpit (engine and travel effects) | 0x6da210: macro +0xb58 (outside) or +0xb60 (cockpit), the cockpit set only for slot 1's ship and only by the local camera's mode (Object::vfunc701, StartTravelMode 0x6d9db0, the camera switch 0x6d9ce0 from Player::vfunc624) | pres, but chosen on the simulation thread from a local camera mode | always the outside set; noted in `players/input/pilot_stock_view.h` ("keep the local camera") | owed (check the census rows for a desync risk first) |
| F9 | Mining nodes on asteroids | Asteroid::vfunc674 0x36d5e0: 0x735cf0(player) (X4's player pilots its controllable) and attention > 8, then 0x36e990 builds "testminingnode" nodes with FloatState draws | sim | nodes only while player 1 pilots; player 1 on foot: nobody gets nodes | owed (answer "some seated slot pilots", the slot table is identical on every client) |
| F10 | Asteroid fade by camera distance | AsteroidMovementController::vfunc46 0xd4d950: 0x3e2ca0 offset to `g_Universe+0x3d0` against radius +0xcc, a colour/alpha factor | pres [I: the output is a 4-float factor] | the local camera (client k's own) | follows the local view; which thread calls it is not read (owed: a check, not a fix) |
| -- | Not player-tied [F] | GravidarField 0xee4480, InfluenceField::vfunc8 0xee4bf0 (every object in the region), PositionalField, Nebula::vfunc58 0xee0240 (a FogVolume per region activation, attention follows the view points); lens flares (Scene::vfunc915 0x779a00), stardust (0x77b780 -> 0x77cef0), sun, planets and sky draw from the rendering view | -- | as player 1 | -- |

### Sound and music (A)

| # | Item | Player-1 test | Kind | Players 2..N today | Status |
|---|---|---|---|---|---|
| A1 | Region ambience (`ambientsound` fields: Getsu Fune's, nebulae, the Tide) | Player::Move 0x7113e0 -> 0x3bd520: the strongest AmbientSoundField at the player's position, its id to the MUSIC system 0x14f2cd0 (modes 0/1 at 0x711f1b / 0x711ff8) | pres (the music state is per PC) | every client's music system took the commands of every player X4 moves (P_1 outside scopes, P_k in slot k's scope): the last one won, so a client heard another player's ambience | **fixed** (`native_gate_local_audio`, `presentation/ui/local_audio.h`) |
| A2 | Cluster and sector music | Player::vfunc113 0x703da0 (an event on the player itself): the first class 0x57 parent with music, mode 2 (0x703e3e); fight-music edges in modes 4/5 (0x70d070 mode 8, 0x70d210 mode 6) | pres | player 1's cluster music on every client (P_k never gets the event) | **fixed** for the cluster music (X4's walk from P_k on client k); the fight-music edges for P_k owed |
| A3 | Combat and interior music modes | Player::Move edges of +0x6988 (modes 3/4 at 0x713182 / 0x7131be), the combat check 0x70d280 (0x70d9fe, 0x70db20, 0x70d1b2), Player::vfunc587 (mode 4 at 0x702c2c) | pres | every player's combat state reached every client's music | **fixed** (same filter: each call is its player's client's) |
| A4 | `set_ambient_sound_state` from an owned cue | SetAmbientSoundStateAction 0xc1e530 sets 0x38f9d6f, read only by the ambient-class voice gate 0x14f0460 | pres | an owned story cue (gs_boron1, gs_terran2, gs_workshop, timelines) muted ambient voices on every client | **fixed** (`presentation/ui/menus/md_presentation.h`, 13th action) |
| A5 | Pick-up sound | Collectable::vfunc539 0x3cbba0: "collect_drop" only when the collector is X4's player's controlled ship (0x9f9250) | pres | client k heard player 1's pick-ups, never its own | **fixed** (`presentation/ui/local_audio.h`) |
| A6 | Incoming missile beep | 0x4e7090 (from Container/Defensible Move): the player's first class 0x75 ancestor is this ship; throttle Player+0x73b0; "incoming_missile_beep" at the nearest incoming missile (0x4e73b0) | pres (the throttle is a Player field written on the simulation thread) | no beep for missiles at their own ships | owed (section 5) |
| A7 | Lines X4 never starts for players 2..N | crew and bridge chatter (`npc_usecases.xml`: `player.room`), station NPC state machines (`npc_state_machines.xml`), conversations, Betty notifications (`notifications.xml`: `player.computer`), the hazard line (`determinism/scripts/hazard_check.h`: P_k's signal reaches no cue), the police watchdog's lines about the player's ship | sim (MD, runtime IDs) | silent; in slot 1's sector client k hears slot 1's chatter | owed (per-player MD instances, as the stories) |
| A8 | Docking request answers and input feedback (user report 4 Dec: docking requests showed on both players' screens) | X4's input feedback 0x1257a20 (manager [0x6cf1890], feedback id, ...) is this PC's ticker, voice and sound for an input; a replayed key of another slot that reaches it shows on every client (the container magnet's case, fixed on `contrib/ferrite-videocheck` 4b70c1c85, `pmag_key_walk`). Its direct callers in 9.00: the magnet 0x71c7d1; 0x71cd77 (ids 0x18/0x19, a toggle); 0xd8779d and 0xd87a56 (ids 0x10 and 0x11, PlayerController); 0xd9cd2a (id 0x5b, from 0x366d31 and 0xd87add); TriggerInputFeedback 0x1bd050 (the UI's Lua: travel mode, SETA, chat, platform undock). The dock keys (0xaf, 0xd3) and RequestDockAt/QuickDock ride the UI replay's dock family into X4's handlers in the slot's scope on every client. The MD answers (md/notifications.xml: queued, too far, denied, not possible, granted's bridge use case, docked, undocked) are per player since 21 Nov (`notices_per_player`); QuickDock's own UI sounds (0x731538, 0xd9ca52, 0xd9cbdd) have no place on another client (`sound_source`) | pres | reported: the request's answer seen and heard by the other player | owed: which of these shows on the other client is not yet seen live; the fix is `pmag_key_walk`'s for the case found (the input feedback only for the key's own client), proven with 2 players far apart and a pair at one station |
| A9 | Attack warning sound | An attack event reaches the two ships and their pilots | Presentation | The first player's warning plays on every client and guests can miss their own | The local audio gate filters by slot and checks whether the seated guest already received the event. |
| -- | Covered or not player-tied | attention sounds (station hum, bay machinery, PlayRandomNoiseEvent: 0x754770 -> 0x759c10 / 0x759f80, by attention), engine sounds (Engine::vfunc1025 0x4bbc50), ship sound sets (`ship_sound_context`), the listener and its room (sound update in scope), 0x3e7120 (local camera), Lua PlayAmbientSound 0xb13660, the hazard click (`pres_source_rule`), anomaly sound curves (0x36a690 / 0x36a740 in the sound update's scope) | -- | -- | -- |

### Life near the player (L)

| # | Item | Player-1 test | Kind | Players 2..N today | Status |
|---|---|---|---|---|---|
| L1 | NPCs on ships and stations (crew and walkers in their slots, ship and item traders, the shady guy) | `md/npc_instantiation.xml`: `$PlayerSpace` = `player.sector`, renewed only on `event_object_changed_sector object="player.entity"`; InstantiateNPCs for the objects in that one sector | sim (MD) | none in a sector without player 1; kept so on purpose (`players/missions/mission_owners.h` `mpp_place_denied`: a slot k place event would take player 1's sector's NPCs away) | **fixed** 5 Dec (`tools/dev/native_gate_npc_spaces.xml`, a session default with the player groups): the player space holds every present player's sector (slot order, each once, a headless server's own player left out), renewed at every naming of the players (5 s) and at player 1's sector change; 'the player' checks that keep or place things ask about every player. Live: `rooms` with players apart, player 2 alone at CZF-533 gets the Manager's and the Security Office and travels there (pinned 9.00, 150 ms, in sync 18,044 ticks); `rooms` together unchanged |
| L2 | Signal leaks | `md/signal_leaks.xml`: the same `$PlayerSpace`; GenerateSignalLeaks only there, attention >= visible | sim (MD) | no leaks in sectors only players 2..N occupy | **fixed** 5 Dec (`tools/dev/native_gate_leak_spaces.xml`, as L1). Live (`apart --swap --no-ram --return-after 3600`, pinned 9.00, 150 ms, in sync 18,044 ticks): player 2 alone in cluster_08 added 15 stations and 10 leaks; after it went back, its old sector's stations left the space at the next naming and the stock cleanup removed leaks 2 to 2.5 min later (27 -> 21), the same rows on both clients. 9 Dec: the players are also named the tick before each slot's generic offers (`native_gate_ui_replay_core.lua` S.player_groups): slot 2's offers came 60 ticks after a naming, so a player 2 that had just entered a sector got a signal leak repair offer for a station the manager did not track yet, the manager's own draw then gave it no data leak, and the stock mission ended as all repaired 8 s after the accept (`tests/test_native_gate_offer_leak_order.py`, mocked) |
| L3 | Signal leak ping in scan mode | SignalLeak::vfunc674 0x651310: the player's activity +0x6ab4 == 3, the leak inside a distance/angle window of the player, raycast 0x840130, SpawnEffect | sim (draws, an effect) | none for anybody: no leak of X4 9.00 or of its packs names the effect, and the distances stand at -1 (`0x6525c0`), so the test before the ping never passes | nothing to do (30 Dec, read in X4's data) |
| L4 | Encounters (lone plunderer, scouts, miners, Xenon S) | `md/encounters.xml` PlayerChangedZone_v2: `player.sector`, `$playership == player.container`; spawn around `player.ship` | sim (MD) | never around players 2..N (their zone change fails `player.container`) | **fixed** 6 Dec (`tools/dev/native_gate_encounter_players.xml`, a session default: the zone change is the named player's whose container the ship is, that player's ship and sector replace player.ship / player.sector in the check, the warp and the attacks, each player its own cooldown). Live en-a (2 clients, player 2 alone in cluster_08, player 1 in cluster_14, 150 ms, pinned 9.00): player 2's zone changes beyond the core gave encounter positions ahead of its ship at 203 s and 393 s, with encounter ships within 40 km of them 20 s later (2, 1); player 1 passed at 221 s on its own cooldown right after player 2's; in sync 19,844 ticks. The fallback for a player without its own cooldown yet (none; player 1 the stock one) came after the run (d742d7db3, offline tests) |
| L5 | Data collectables | CollectableData::vfunc1069 0x3d0800: only X4's player's controlled ship collects | sim | cannot be picked up (also its take's can-collect test, CollectableData::vfunc1070 0x3d0780, asks for a control entity of the toucher: nobody for slot k's ship outside its scope) | **not reachable in stock 9.00** (6 Dec): no stock drop list holds `<data>` (libraries/drops.xml of the base game and every DLC), the audio log library is empty, and no MD makes a data collectable, so no player meets one. The fix is the ware container's (L6): CollectableData's slot 539 entry (0x2a94390, Collectable::vfunc539) through `players/slots/pilot_collect.h`'s scope; not shipped without a way to prove it live |
| L5b | Crates of blueprints | CollectableBlueprints::vfunc1069 0x3cf6c0, vfunc1070 0x3cf640: a ship of X4's player's company only, into the universe's player's list | sim | with a company each a ship of players 2..N cannot take one; with one company the list is right and the notice is player 1's | cured 30 Dec in `players/slots/pilot_collect` (with L5's data), not played yet: X4 9.00 has five, in the vaults of the Erlking story (pirate pack); no drop list makes one |
| L6 | Ware collectables: the player's events | CollectableWares::vfunc1069 0x3ce170: the wares go to any collector; CollectedWareEvent and PlayerOwnedObjectCollectedResourceEvent only for player 1's ship | sim (events) | wares arrive, the mission/notice events are missing (and the owned-object event went to player 1; inventory items were lost: the toucher's control entity, 0x44d680, is nobody for slot k's ship outside its scope) | **fixed** 6 Dec (`players/slots/pilot_collect.h`, CollectableWares' slot 539 entry: Collectable::vfunc539 in slot k's scope, so the events, the "cannot take it" notice and the items are P_k's). Live pk-b (below): player 2 alone flew into its dropped container, 20 energy cells back, `event_player_collected_ware` and `event_player_owned_collected_resource` for player 2 on both clients <br>**Ticker for player 1's own collections** (a playtest report of 9 Dec, 0.26.4: player 1's pick-ups showed in player 2's ticker too): md/notifications.xml DropCollected / CollectDropFailed_NoCargoStorage answer X4's collect events (CollectedWare, CollectedAmmo, CollectWareFailed, PlayerCraftedAmmo), which name no object; player 1's are delivered outside every scope, so the frame was nobody's and its show_notification (and the rare item's sound) ran on every client, while player 2's (delivered in its scope) showed on client 2 only. **Fixed** on `contrib/ferrite-collect-p2` (`players/missions/mission_owners.h` mpp_deed1_now, part of native_gate_notices_per_player): such a frame during the event order's delivery of one of those four events from player 1's object is slot 1's notice, shown on client 1 only. The items were never shared (each went to its collector). C tests written, not yet compiled (builds paused); live check `action_tests.py collectpair` owed |
| L7 | Deployables picked up again (nav beacons, resource probes, satellites) | NavBeacon / ResourceProbe / Satellite ::vfunc539 (0x6b6600 / 0x76b3e0 / 0x778580): the collector must be X4's player's occupied ship | sim | cannot collect their own deployables | **fixed** 6 Dec (`players/slots/pilot_collect.h`: slot 539 of the three deployables' vtables and of U::Ship's six (the laser tower branch, macro kind 6) run X4's handler in slot k's scope; the collect sound on the scope's slot's client). X4 takes back only a deployable **switched off** (+0x1560 reads +0x410, ActivateObject's flag), for player 1 too. Live pk-b (2 clients, player 2 alone in cluster_08, 150 ms, pinned 9.00): each player switched off and flew into a satellite, a nav beacon, a resource probe and a laser tower: all four back in the hold, `event_player_collected_ammo` for player 2 on both clients |
| L8 | NPCs look at the player | BodyClass 0x37f4a0 (simulation thread): a look-at target equal to the player object takes the local camera's offset | sim reading the local camera [I: a determinism hazard] | NPCs look only at player 1 (and at client k's camera there) | owed: census check first |
| L9 | A gate's destination made ready ahead | Gate::vfunc703 0x5cd4f0: the player in the gate's zone and its ship within 2 km / 20 km, every 15 s: attention and activation (slot 619) of the destination gate and zone, the player's gate camera (+0x6da0) | sim (attention) | the destination is made ready only for player 1's approach; for players 2..N it comes with the jump (view-point attention) | owed, low (no report of a hitch) |
| L10 | Rooms "visited" | Room::vfunc701 0x76e6a0: attention 9 -> the room into player 1's memory (0x73b8e0) | sim (identity) | every player's visits land in player 1's memory | owed, low |
| L11 | Physics layers of the player's container | Positional::vfunc878 0x747760: an owner at attention <= 8 that holds the player gets another collision layer | sim | only player 1's container | owed, low |
| L12 | Physics bodies after a continue (reported 4 Dec: players 2 and 3's suit repair laser hits nothing on the Terran cadet satellites while player 1 is far away) | X4 makes a body in the scene its zone's slot 943 answers when the object's attention rises; natively only the player's sector (A) and the cutscene camera's (B) have one. `determinism/attention/view_scenes.h` gives every view point's sector a scene and, since 17 Nov, brings the table up to a latch before its attention refresh (`vsc_before_refresh`), but not before the scenes exist (`!vsc_created`: the first frame's creation). After a load the first latch's refresh raises the levels around players 2..N while slot 943 still answers natively (no scene for their sectors), so those objects get no body and nothing asks again while their level stays (the 17 Nov arrival failure, at the first frame) | sim (physics bodies, hits) | objects near players 2..N without a body after a continue, for as long as their level stays | **confirmed** 4 Dec (a 3-client run on a second test PC, hotfix, 150 ms, in sync 14,441 ticks: the suit save with players 2 and 3 at the cadet's satellites and player 1 in Argon space; each suit's one weapon the repair laser, fired from 12 m; both satellites' hull stayed 20 from tick 340 to 14,290, also after player 1 was brought 300 m from them at 6,000). The cause is the order of frame 1: the first latch's attention refresh runs on the UI thread inside frame 1, before the gate's join point installs the view scenes group (slot 943's swap, install tick 1), so every ask of that refresh reaches X4's own slot 943 whether the table exists or not (the run's scenes status: `pre:0` up to about tick 3,000). **Fixed** on the story branch (405a88ebf, a held refresh: `view_refresh_hold` in `determinism/attention/view_points/view_points.h`, on while the scenes group is armed and not yet installed, never for a hot joiner; a latch that would refresh owes it and the first latch after the install pays it, the first latch's own part included; status `pre:N/holds`). Proven live 4 Dec (3 clients, the same continue, hotfix, 150 ms, in sync 14,441 ticks, 0 errors): `pre:4/1`, both bodies of the target satellite in the view scene, player 2's satellite 20 -> 100 by about tick 1,100 and player 3's 20 -> 74 -> 100, both chapters done. Open: a hot joiner still makes no bodies for static objects whose level the session raised before its join |
| -- | Covered | mass traffic (stand-ins and traffic passes per view point; the traffic header's "two stand-ins" text is stale, the default is 8), police/watchdog/seek-enemies AI (`tools/dev/native_gate_player_*.xml`), station crowds (character near/activation by attention), the docking guidance hologram (DockingBay::vfunc693 0x535630 in render scope), the pilot body in its own ship (0x7d4ab0 / 0x3c9410), room interiors (Room::vfunc904 0x773980), Kha'ak miners (follow region asteroids: F1) | -- | -- | -- |

## 4. Fixes on this branch

Both are presentation only: what they change goes to the sound system of the client they run on and nowhere else.

- **`native_gate_local_audio`** (`src/native/engine/presentation/ui/local_audio.h`, a session default, stop reason 256; items
  A1, A2, A3, A5). The music call 0x14f2cd0's entry goes through a filter on every client: a call from one of the
  eleven Player sites (Player::Move's ambience and combat edges, vfunc113's cluster music and fight edges, the combat
  check and its music step, vfunc587's reset) belongs to the slot whose scope is open (`pstk_scope_slot`), to this
  client's own slot inside its presentation scope, else to slot 1, and reaches the music system only on that slot's
  client. Calls from the UI, MD (already per owner) and XSfx pass. On a client of slot k >= 2, every gate frame, X4's
  own cluster walk of vfunc113 from P_k (class 0x57 with music, its macro data +0x328) and, when it changed, X4's mode 2
  call. The collect sound: X4's branch (collector = X4's player's ship) plays on the collector slot's client only, and
  on slot k's client the same sound, with X4's arguments, before the take when slot k's seated ship collects. A sound
  one client then starts alone draws nothing from the simulation: the music call reaches the sound start
  (0x14e9590 > 0x14e8ec0 > 0x14eed60), whose two draws are on the sound words of `native_gate_sound_rng` 'split', and
  the combat check's music step draws from `native_gate_present_rng`'s private word; the option needs both. Synthetic
  tests: `presentation/ui/tests/test_local_audio.h` (the rule per client and scope, the walk, the once-per-change call, the fault
  path, the collect rule and arguments); image checks on both builds (the pins, every Player site's call and its load
  of the music state, vfunc113's walk instructions, Collectable::vfunc539's test, arguments and take).
- **Attack alerts** follow the affected player. With `native_gate_local_audio`, a warning plays only on its
  player's client. The session default `native_gate_attack_alert` also handles seated guests whose ship did
  not report them as its pilot. It uses a local cooldown for the guest and restores the shared value after the call.
  `test_local_audio_alert` covers slots 1, 3 and 8 with synthetic state. `test_local_audio_native_image`
  checks the supported images. The two-client scenario is named `attackalert`.
- **`set_ambient_sound_state` owner-only** (`presentation/ui/menus/md_presentation.h`, item A4): the 13th MD presentation action;
  on a client whose slot does not own the cue it is not run (the global it sets is read only by the ambient voice
  gate).

On `contrib/ferrite-effectviews` (the regionview branch 40afc83cd, where region 'sim' and the field stores are, plus
this branch merged), a simulation change, a default since its census (section 5):

- **`native_gate_effect_views`** (`determinism/attention/region_camera.h`, the region camera's group `effect_views`, stop reason
  165; item F2 B). The stub of EffectField::vfunc10's distance call (0xee096d, regionview's call 67) now jumps to
  `rc_ev_entry`, an assembly frame with an unwind entry that hands `rc_ev_distance` the call's six arguments and the
  address of rbx's copy and reloads rbx after it. View point 1's answer stays the region 'sim' one (`rc_rsim_distance`);
  with the option on, every latched view point 2..N whose cluster is the region's adds the squared distance of its
  simulation transform (`rc_gtr` at the thread's game time, into the region's space) to the drawn point; the smallest
  wins (ties: the lowest index) and its sector goes into rbx, which X4's near branch then uses for the cluster walk,
  FindZoneAt, CreateTempZone and the transform of the point (pinned: 0xee0a40..0xee0d60, where rbx is reloaded).
  Only latched view points, the live parent chain and simulation transforms are read: the same on every client.
  Synthetic tests in `determinism/attention/tests/test_region_camera.h` (the nearer view point 2 and its sector, view point 1 kept on a
  tie and when nearer, another cluster, a view point gone, off, nothing latched, 'view'; the assembly entry driven as
  X4's site drives it, rbx in and out). The `lightning` action test (`tools/dev/action_tests.py`) is its live check:
  player 2 in Boron cluster 605 (ten lightning regions) with player 1 in Mars, then both there.
- **A (the sector test when view point 1 has none)** is not written: it matters only while view point 1 has no
  class-0x58 ancestor (then X4 skips the field's step on every client alike); low.

What is not proven: no live run of these was made by the end of this audit (section 5, "Live checks owed"); the
synthetic tests and the image checks prove the rules and the addresses, not what a player hears or sees.

## 5. Owed: designs for what is not fixed here

Simulation items first need state every client computes alike: latched view points (`rc_view_point`, `view_count`,
`view_latched`), the slot table (`pslots[k]`: seated, player, ship; the same on every client after the tick's inputs),
transforms at the thread's game time (`rc_gtr`, `rc_thread_time`), never the local camera, the presentation scope or a
client's own slot. Each needs a census proof with 2+ clients at 150 ms, players in the same and in different clusters,
before it goes into the defaults.

- **F2 EffectField (lockstep; agreed with the regionview owner).** B is written (section 4); A is not.
  A. The sector test (load 0xee086a): view point 1's sector if it has one, else the lowest latched view point that
  has one, else none (stock skip). The boundary draws then no longer depend on player 1 being in a highway, the same
  on every client. B. The distance call 0xee096d: over latched view points whose sector lies in the region's cluster,
  the squared distance of each (`rc_gtr` into the region's space) to the sampled point; return the smallest (ties: the
  lowest index; none: FLT_MAX = not near) and set rbx to that view point's sector, so the flash is made where that
  player is (a C callee cannot set rbx: a stub sub rsp,0x48 / copies the two stack arguments / passes &rbx's copy as a
  7th argument / reloads rbx, with an unwind entry). Stop reason 165 (region camera) on a lost site.
- **F3 VolumetricCloudField:** the same rbx swap over 0xee28e5..0xee293c (the lowest latched view point whose sector
  is in the region's cluster). Stock data spawns nothing (flashcount 0).
- **F4 Damage field cockpit effects (presentation, the transit technique of `players/slots/pilot_transit.h`).** On client k
  (k >= 2): wrap the call of FixedDamageSource in DamageField::vfunc8 (field, ship, &region, scale) to mark "slot k's
  seated ship" in a thread-local, and the damage application's call at 0xee1f51 (0x51f7f0: ship, damage, amount,
  time, &hull_hit, &shield_hit) to note, after X4's own call, (the field's effect +0x1100 for a hull hit or +0x1108
  for a shield hit) with a per-field local cadence (the field's min/max +0x1110/+0x1118). In the next UI frame, in
  slot k's presentation scope (where 0x9f7a40 and 0x9f9130 answer slot k's ship and cockpit), build X4's spawn
  context exactly as 0xee2026..0xee20c7 does (0x160 bytes: an empty name hash 0x811c9dc5, its string, 1.0/1.0, the
  target twice with their reference counts, the default -1.0 and 1.0 words, the inline list of capacity 6; the target
  is the cockpit when its +0x58 interface's slot 5 answers 1, else the ship), call SpawnEffect 0xd73e00 with the
  definition twice and the stock transform 0x3d72ae0 at the UI's game time, with local runtime IDs and the simulation
  RNG word held (`pres_rng_hold`), then release the context as 0x3ca1b0 does. A fault ends the module on that client.
  Read on 4 Dec (9.00): the branch's test is rdi (the hit ship) == X4's player's first class 0x75 ancestor
  (0xee1fa7..0xee1ff6), == 0x9f7a40's ship (0xee2005), and 0x9f9130's cockpit not null; the cadence is the field's
  next time +0x1120 against the thread's time (TLS +0x300); SpawnEffect gets rcx = the manager [0x6cf1990], rdx = r8 =
  the definition, r9 = the context, then 0x3d72ae0, the time, a zero byte and a zero word (0xee219b..0xee21c8); after
  it the branch writes +0x1120 = now + min + (max - min) * f, f from the hit's strength (xmm9 - xmm11, no draw; the
  function's one draw, FloatState at 0xee197e, comes before the test and is every ship's). So +0x1120 is simulation
  state written for X4's player alike on every client and must stay so: client k keeps its own next time per field
  for slot k and never writes the field's.
- **F5 ForceField push (lockstep, physics).** At activation (ForceField::vfunc58 0xee4750 with dl=1) add the field's
  force to the physics scene of every latched view point's sector in the field's cluster (`determinism/attention/view_scenes.h`
  knows them), each scene with its own force object (one force object holds one scene at +8: a copy of the stock force
  per further scene, kept in a gate table keyed by the field), and remove them all at deactivation. Track view points
  that enter or leave the cluster while the region stays active (stock never re-checks): add/remove at the tick a
  latched view point's scene changes, on every client alike.
- **F6 Effect-proximity warnings:** at 0xd74cc4/0xd74d1c answer the nearest seated slot's player within the element's
  radius (sim transforms) and post the warning to that slot's player through the per-slot event routing
  (`players/slots/pilot_death.h` forwards).
- **F7 Cockpit impacts:** at 0xd51fa1..0xd51fe3 the hit ship's seated slot's cockpit in place of X4's player's
  (identical on every client; the cockpit effect then exists in the simulation for every player, as stock makes it
  for player 1).
- **F8 Ship effect set:** first a census check whether the local camera mode at 0x6da210 ever differs between clients
  for slot 1's ship (it decides which EffectObjects exist); then the cockpit set for slot k's ship by slot k's own
  camera mode, carried in the inputs.
- **F9 Mining nodes:** at the 0x735cf0 call in 0x36d5e0, "some seated slot pilots" (the slot table).
- **A2 fight music for P_k:** on client k after the space music, the HasFightMusic walk (0x31b4b00) of vfunc113 in
  modes 4/5 for P_k, with mode 8 / 6 (0x70d070 / 0x70d210 write P_k's +0x8a4f8, a real-time hold, presentation).
- **A6 Incoming missile beep:** run 0x4e7090 inside slot k's scope when its ship is a seated slot k's ship, on every
  client alike (the throttle lands on P_k+0x73b0; the beep is a 3D sound at the missile, heard where the listener is);
  or a local duplicate on client k that keeps its own throttle and starts the same sound.
- **A7, L1, L2, L4 (MD).** One player space per player: `$PlayerSpace` becomes the union of every seated player's
  sector (an MD diff patch; a sector leaves the group when its last player leaves), PlayerChangesSpace listens on
  every player entity (`$X4LAN_Pilots`), and `mpp_place_denied` lets NPC_Instantiation and Signal_Leaks hear slot k's
  place events once the union is in. Encounters: the cue takes the player whose container is `event.object` and uses
  that player's sector and ship. Chatter/Betty/conversations: per-player instances as the stories
  (`players/missions/mission_owners.h`), lines through `presentation/ui/speech_local.h`.
- **L3 Signal leak ping:** in 0x651310, the nearest seated slot in scan mode in the leak's sector, from simulation
  transforms (the gate's scan-mode state per slot, `presentation/ui/scan_mode.h`), in place of X4's player at both loads.
- **L5, L6, L7 Collectables and deployables:** extend the `pvehk_did` sites (`players/slots/pilot_death.h`): at 0x3d0800,
  0x3ce170 and the three ::vfunc539 the controlled/occupied ship of the seated slot that collected, its events and
  memory on P_k in its scope.
- **L8 Look-at, L9 gate preload, L10 room memory, L11 shape layers:** census checks first (L8 reads the local camera
  on the simulation thread); L9 per view point like attention; L10/L11 low.

### Live checks owed

- `native_gate_local_audio`: a 2-client run with the players apart (player 2 in Getsu Fune's region, player 1 in
  Mars: `action_tests.py run getsu` on `contrib/ferrite-effectviews`): LOCAL_AUDIO rows on client 2 with dropped > 0
  (player 1's ambience and cluster music not played there) and spaces >= 1 (Getsu Fune's own music sent once), and
  what each window plays (by ear: player 2 hears Getsu Fune, player 1 Mars).
- `native_gate_effect_views`: **census done 4 Dec**, now a default. Run: `action_tests.py lightning` on a second test
  PC (2 clients, the 2-player hotfix cadet session, 150 ms round trip, 504 s session, about 10 minutes wall time).
  Player 2 flew into Boron cluster 605's sector while player 1 was in Mars. Player 1 came later, and both ended in
  cluster 605 (player 2's six steps done at tick 2,006, player 1's at tick 4,406).
  - The two clients stayed in sync through all 7,244 ticks: world, records and inputs, with 4 whole-world captures,
    0 errors and 0 drops.
  - `effect_views` was on/calls/moved 1/484/391 on both clients. Of the field's 484 distance calls, 391 were answered
    for view point 2.
  - 180 ticks had an effect row on both clients, and 0 of them had different counts.
  - The 46 ship-look readings were the same on both.
  - The report's one FAIL, `running`, is the relay's stop at the end of the window (reason 1, completed=7,244). The
    relay's done line is at tick 7,240, and `window_end_stops` only accepts done+1. At 150 ms the clients run 4 ticks
    past it, so this is a report tolerance, not a fault.
  Still owed:
  - pictures of player 2's window with the lightning (the second test PC's `play` takes none);
  - a 3-client run with players 2 and 3 in cluster 605's sector and player 1 elsewhere.
  Recipe on a second test PC (about 15 minutes there): on `contrib/ferrite-effectviews`, with `X4LS_DLC_OFF` unset,
  `action_tests.py run lightning --session S/session.json --snapshot S/session-save.xml.gz --gate-dll DLL
  --overlay-only DIR` (S: a two-player hotfix session whose save has cluster 605's gates as the scenario names them),
  then `laptop_run.py push --machine M --slot X --name N --commit HEAD --dll DLL --save DIR`, `laptop_run.py play
  --machine M --slot X --name N --clients 2 --overlay <root>\N\save\overlay --snapshot
  <root>\N\save\session-save.xml.gz --game <the hotfix copy there>`, and `action_tests.py report lightning
  CLIENT1_LOG CLIENT2_LOG --run RUN_DIR` on the fetched run.
