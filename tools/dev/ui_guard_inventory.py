"""UI guard inventory (native_gate_ui_guard, default off; reports/LOCKSTEP-UI-GUARD-20261101.txt).

Our own classification of the stock UI entry points that change the world, taken from the inventory of
reports/LOCKSTEP-UI-REPLAY-20261030.txt (P0 left-overs, P1, P2, P3, the Lua C globals) by reading which functions the
base game's menus call. Names only: the API identifiers X4 exports or registers. tools/dev/gen_ui_guard_table.py turns
this list into src/native/engine/presentation/ui/replay/ui_guard_table.h against the pinned X4.exe.

Each entry: name -> (kind, group, covered). kind 'ffi' is a PE export, 'lua' a Lua C function the engine registers as
a global. covered: the UI replay families whose native capture sits at or below this entry; while one of them is armed
the guard leaves the entry to the replay. Anything else is refused in the local phases while the guard is armed.
What is NOT listed stays local on purpose: widgets, map display, filters, options (the settings fingerprint covers the
game options), cameras, read flags, logbook, player alerts, construction-map editing before its confirm, custom game
starts, guidance (native_gate_guidance_local), online services."""

TRAVEL, TARGET, ORDERS, AUTOPILOT, DOCK, WEAPONS, MISSILES, QUEUE = 1, 2, 4, 8, 16, 32, 64, 128
FLIGHT = 512   # the flight family: flight assist (0x710d50 below the export), the HUD's turret and drone toggles
TRADE = 1024   # the trade family (presentation/ui/menus/ui_trade.h): the trade menus' Lua globals (wrapped) and station trade settings (hooked)

# Groups, in the order the generated table lists them (also the log's group names).
GROUPS = ('flight', 'orders', 'fleet', 'trade', 'faction', 'assets', 'build', 'conflict', 'missions', 'events',
          'conversation', 'session', 'cheat', 'editor', 'mods', 'reads')


def _ffi(group, names, covered=0):
    return {n: ('ffi', group, covered) for n in names.split()}


# The group 'mods': deeds of X4's that no road of ours shares between the players, and that no page of X4's calls: the older
# forms of a function whose newest form is an order here, and a few nobody uses (READING: X4's 81 pages, the compiled ones
# too, name none of them but one, and that one only declares it; the DLCs bring no page). A mod's page that calls one would
# do it on its player's PC alone. The guard refuses whoever calls, one row a function and game with the page's name. X4
# declares none of them, so there is no prototype to read: all answer a number, a flag or nothing (READING of each).
MODS_FFI = '''AddBuildTask AddBuildTask2 AddBuildTask3 AddBuildTask4 AddBuildTask5 AddCrewExchangeOrder TransferPerson CreateBlacklist
    UpdateBlacklist InstallClothingMod RemoveClothingMod RemovePaintMod ReassignFleetUnitToFleetUnit RemoveBuildPlot SetCommander
    SetAssignment SetGroupAndAssignment SetContainerBuildAllowedFactions SetContainerFactionBuildRescricted
    SetDefaultResponseToSignalForFaction SetWeaponLaunchedMacro ClearPersonRole'''
MODS_LUA = 'OnlineStartVenture OnlineUnlockVentureAssetAccess'
# The group 'reads': X4's readers of a rule by its number. They change nothing and are never refused; the faction family claims
# them, because a rule made in the session has a number of ours until X4's is known (players/factions/ui_faction reads).
READS_FFI = '''GetBlacklistInfo2 GetBlacklistInfoCounts GetFightRuleInfo GetFightRuleInfoCounts GetTradeRuleInfo
    GetTradeRuleInfoCounts'''

# WHAT NOBODY SENDS (tests/test_ui_refused_list.py). An entry that no family covers, no family claims and none of our menus'
# Lua takes is refused for every player: the person presses, and nothing happens. Each one stands here with its reason, or
# its whole group does; a new one, or one that is shared by now and still listed, is red.
# Taken by our Lua on the page's call, before X4's function (native_gate_ui_{replay,build,inventory}_core.lua).
TAKEN_BY_LUA = '''AddUITriggeredEvent SignalObject SetComponentName AddKnownItem AddLicence SetNPCBlackboard AddInventory RemoveInventory
    AddCargo RemoveCargo AddAmmo RemoveAmmo TransferInventoryToPlayer TransferPlayerInventoryTo StartDiplomacyActionOperation
    CreateNPCFromPerson SetEntityToPost SignalObjectWithNPCSeed'''
REFUSED_GROUPS = {
    'mods': 'no page of X4 calls it: a mod\'s page would do it on its player\'s PC alone',
    'editor': 'the map editor, no page of a game',
    'session': 'starts, joins or loads a game: no part of a session',
    'cheat': 'the cheat page, in no released X4, and the chat window\'s debug commands',
}
NO_PAGE = 'no page calls it'
REFUSED = {
    'SignalObjectWithNPCSeedAndMissionID': 'open: a hired or own person handed over for a mission',
    'UpdateProduction': 'quiet: X4 asks by itself on the station\'s pages, to bring the shown times up to date',
    'ClearTradeQueue': NO_PAGE,
    'MakeRepairPriority': NO_PAGE,
    'ToggleFactionTradeRestriction': NO_PAGE,
    'SetNPCSkill': NO_PAGE,
    'AddUnits': NO_PAGE,
}

# WHAT X4'S PAGES CALL BESIDE THE TABLE. A function of X4 that a page calls, that only reads by its name and stands in no
# line above, has to be one PC's own by one of these patterns; a new one is red until somebody has looked at it.
READS = r'(Get|Is|Has|Have|Can|Are|Will|Convert|Read|Find|Does|Was|Should|Check|Compare|Filter|Generate|Format|Round|Truncate|Trace)\w*'
LOCAL_CALLS = (
    ('a widget, a frame or the HUD\'s own drawing',
     r'(Set|Create|Update|Remove|Clear)(Button|CheckBox|DropDown|EditBox|FlowChart|Flowchart|FontString|Icon|SliderCell'
     r'|ShieldHullBar|StatusBar|Table|BoxText|InputBar|Text|Graph|Frame|Fill|Outline|View|Widget|CellContent|RenderTarget'
     r'|Rendertarget|MouseOver|Diffuse|FullScreen|ActiveFrame|SelectedRows|Width|Crosshair|PriorityMissionTarget)\w*'
     r'|(Open|Close|Display|Hide|Minimize|Restore|Release|Draw|Prepare|Lock|Show|Track|Select|Switch|Activate|Deactivate|Enable'
     r'|Disable|Unset|Confirm|Clip|Adjust|ForceAnark|Destroy|Create|Remove|Force)(Frame|View|DropDownOptions|View|AllShapes'
     r'|Presentation|Descriptor|ViewDescriptor|Circle|Rect|Triangle|Icon|Mesh|RenderTarget|Texture|HighlightOverlay|Menu|Column'
     r'|Row|GraphDataPoint|InteractiveObject|EditBox|SliderCellInput|DirectInput|DirectKeyInput|MouseEmulation|AutoMouseEmulation'
     r'|EncryptedDirectInputMode|PointerOverride|EditBoxInput|Line|MultilineString|Update|PresentationCluster'
     r'|ObjectInPresentationCluster|InteractionDescriptor2?|CameraEffectSync|MouseCursorVisible|GamepadTextInput|InfoLine'
     r'|InteractMenu|Sink|Source|TrackedMenu|CutsceneDescriptor|Notification)'
     r'|Set(TrackedMenuFullscreen|UICoverOverride|Mouse\w+|Monitor\w+|Radar\w+|PointerOverride|PresentationPosition'
     r'|SceneCameraActive|StationOverviewGraphWare|AllUIInputIgnored|FPSOverlayInMaster)|UnsetRadarRenderTarget'
     r'|InvalidateRadarCursorPosition|CompassMenuButton\w+|DialogMenu(Hidden|Shown)|TargetMonitorInteraction\w+|Notify\w+'
     r'|MarkIndicatorShown|ClearTrackedMenus|QuickMenuAccess|EnterInteractMenu|AbortCurrentNotification|SkipNextStartAnimation'
     r'|CloseMenusUponMouseClick|ReplaceGlyphsWithAToZ|FireUpdateUseFactionColorTargetSystemEvent|ScheduleReloadUI'
     r'|(Request|Remove)SofttargetLock(Request)?'),
    ('an option of this PC, a file of this person, X4\'s program',
     r'(Set|Save|Restore|Reset|Request|Import|Export|Load|Remove|Add|Toggle)\w*(Options?2?|OptionStrength|Settings?|Color(Map|Profile)\w*'
     r'|InputProfile|InputFeedback\w*|Adapative|Steering\w*|HeadTracker\w*|LUTMode|FrameRate\w*|GfxModes3|HUDRadar\w*|GPU\w*'
     r'|Factor|Intensity|Bidirectional|ModifierButton\w*|GlobalLightScale|ControllerMode|LanguageChange|SoundDeviceSwitch)'
     r'|(Set|Save|Reset)FollowCameraBasePos\w*|SetEnemyWarning\w+|SetMenuWidthScale|SetAutoRoll|(Map|Unmap)ModifierButton'
     r'|(Save|Remove)Loadout2?|(Save|Import|Export|Remove|Shuffle)\w*ConstructionPlan2?|SaveUIUserData|SetUserData'
     r'|(Install|Uninstall)SteamDLC|Open(WebBrowser|Workshop|SteamOverlayStorePage|MovieMenu)|Quit(Game|Module)|CopyToClipboard'
     r'|DeleteSavegame|ReloadSaveList|QueryGameServers|ResetTimelinesProgress|ResetEncryptedDirectInputData|SetNewsItemHidden'
     r'|AllowPersonalizedData|(Show|Hide)Promo|SetLuaDebugOutput|DebugError|\w*ErrorLog|(Enable|Disable)\w*Asserts|DumpAll\w+|TestCallback'),
    ('the map\'s picture, a station plan before its confirm',
     r'(Set|Clear|Show|Zoom|Start|Stop|Add|Remove|Update|Release|Toggle|Reset|Select|Change|Redo|Undo|Store|Setup|Export)\w*(Map|HoloMap)\w*'
     r'|(Add|Remove)FloatingSequence\w+|SetupConstructionSequenceModulesCache|PrepareBuildSequenceResources2|DeselectMacroForConstructionMap'),
    ('sound, video, this person\'s camera',
     r'(Play|Stop|Start)(Sound|PlayingSound|Cutscene|DetailmonitorCutscene|VoiceSequence2?|StartMenuBGMusic|IntroAnimation)|FadeScreen2'
     r'|TriggerInputFeedback|SetPlayerCamera\w+'),
    ('the start page, a scenario, X4\'s online service', r'(Set|Reset|Remove|Export|Import)CustomGameStart\w*|Online\w+|ContinueGameStart'
     r'|ClearStartmenuParam|(Enable|Disable)ScenarioLoading|LeaveScenarioConsole|SaveOnlineGame'),
    ('a listener of a page', r'(Register|Unregister|ListenFor)\w*'),
    ('this person\'s notes: read marks, logbook, own alarms', r'Set(Known|Message|Archived\w+)Read|(Add|Remove)LogbookEntry|ClearLogbook'
     r'|(Add|Update|Remove|Mute|Unmute)PlayerAlert2?'),
    ('a course is each person\'s own (determinism/creation/guidance_local.h)', r'(Set|End)Guidance'),
    ('a session\'s own: the probe takes these globals', r'Pause|Unpause|SaveGame'),
    ('the cheat page, in no released X4', r'EnableAllCheats|Reveal(Map|Stations|Encyclopedia)|Cheat\w+|MakePlayerOwnerOf|MovePlayerToSectorPos'),
)
# Known holes: a page calls it on this PC alone, and it is not harmless.
LOCAL_OPEN = {
    'TriggerAutosave': 'Help, a tutorial, Yes: X4 saves on this PC alone before the tutorial that the guard then refuses',
}

# X4'S KEYS (its options page) in neither list of players/input/pilot_stock/c_kept_verdict.h: X4 runs them on the pressing
# person's PC. Menus, the camera and the mouse stay there; walking and the target keys are taken further down (pilot_foot,
# the target family), the answer to a notification too (RaisePlayerInteractionEvent). A key X4 adds is red until somebody has
# looked at it.
LOCAL_KEYS = {
    'actions': '''7 16 17 18 19 20 21 22 97 98 99 100 101 102 103 104 113 120 121 124 128 132 137 162 163 164 166 167 168 169 170
        178 180 181 182 183 184 198 199 200 201 202 203 209 210 213 214 216 217 218 219 220 222 223 224 231 232 260 262
        264 265 275 289 294 299 300 301 302 306 308 309 310 312 314 315 316 317 318 320 324 325 326 332 336 337 353 363
        366 367 368 369 370 371 372 373 375 376 378 379 380''',
    'states': '''1 10 11 12 20 22 23 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 70 71 72 73 74 75 76 77 78 79
        81 87 92 93 94 95 96 97 98 99 100 101 102 103 104 105 106 121 122 123 126 127 128 129 130 131''',
    'ranges': '''11 12 13 14 15 16 21 22 23 24 25 26 27 28 30 32 33 36 37 38 39''',
}


def _lua(group, names, covered=0):
    return {n: ('lua', group, covered) for n in names.split()}


# AddUITriggeredEvent calls that are UI-only, one per client, by (screen, control): the guard and the events family let
# them run on the client that made them (reports/LOCKSTEP-UI-GUARD-20261101.txt section 7). Each one: no MD cue of the
# base game or a DLC listens for that screen (only scenario_tutorials' unfiltered debug cue, tutorial start only). Mirrors:
# presentation/ui/replay/ui_guard.h uiguard_ui_only, native_gate_ui_replay_core.lua K.UI_ONLY.
#   TopLevelMenu ''  Helper's menu show of the HUD's top level menu: menu_toplevel.lua opens it at the first game plan
#                    change after a load (every client at tick 1), after an undock, and Helper's closeMenu reopens it
#                    whenever a menu closes in flight.
UI_ONLY_EVENTS = (('TopLevelMenu', ''),)

INVENTORY = {}
for part in (
    # P0, flying the own ship: what the replay families take, and what nothing takes yet.
    _ffi('flight', 'StartPlayerActivity StopPlayerActivity', TRAVEL),
    _ffi('flight', 'SetSofttarget HandleTargetMouseClickOnRadar HandleTargetMouseDownOnRadar', TARGET),
    _lua('flight', 'SetSofttarget RemoveSofttarget', TARGET),
    _ffi('flight', 'ToggleAutoPilot', AUTOPILOT),
    _lua('flight', 'StartAutoPilot StopAutoPilot', AUTOPILOT),
    _ffi('flight', 'QuickDock RequestDockAt RequestDockAtReason UndockPlayerShip', DOCK),
    _ffi('flight', 'SetDefensibleActiveWeaponGroup SetWeaponGroup SetWeaponMode', WEAPONS),
    # The own ship's toggles the flight family replays in slot k's scope: each acts on the singleton's ship.
    _ffi('flight', 'ToggleFlightAssist CycleTurretMode CycleTurretMissile ToggleDrones CycleNextDroneMode', FLIGHT),
    # Deployables from the ship interact menu and the map's deploy tables (ship, macro name): the flight family replays
    # them at their entries (presentation/ui/replay/ui_replay.h). The deploy keys ride the record (pstk_item_key).
    _ffi('flight', 'LaunchMine LaunchNavBeacon LaunchResourceProbe LaunchSatellite LaunchLaserTower', FLIGHT),
    # A named ship's weapon, turret and drone settings (docked menu, map), a deployable switched or destroyed (interact
    # menu), cargo dropped (map): the flight family replays them at their entries.
    _ffi('flight', '''SetWeaponArmed SetAmmoOfWeapon SetTurretGroupMode2 SetTurretGroupArmed SetAllTurretModes SetAllTurretsArmed
        SetAllMissileTurretModes SetAllMissileTurretsArmed SetAllNonMissileTurretModes SetAllNonMissileTurretsArmed SetDroneMode
        SetDroneTypeArmed SetAllDronesArmed ActivateObject SelfDestructComponent DropCargo''', FLIGHT),
    _ffi('flight', '''SetAllowedWeaponSystems
        DropInventory TeleportPlayerTo TransportPlayerToTarget
        PerformCompSlotPlayerAction StartControlPanelHack SetDockingBayReservation
        RemoveDockingBayReservation'''),
    # A trader's console on foot lights up with its page (menu_trader_inventory.lua): the flight family replays it.
    _ffi('flight', 'TriggerCompSlotAnimation', FLIGHT),
    # The docked menu's cover button or dropdown and the player's last chosen cover: the flight family replays them in the
    # slot's scope (players/slots/cover_slots.h), as it replays the ship's stance (SetShipStance, group fleet below).
    _ffi('flight', 'SetObjectCoverFaction SetPlayerLastCoverFaction', FLIGHT),
    # The docked menu's Get Up (menu_docked.lua buttonGetUp): X4 posts a GetUpEvent to the player. Refused like the rest;
    # native_gate_pilot_foot claims it for slot 1 (presentation/ui/replay/pilot_foot_guard.h: the GET_UP key in the stock record).
    _ffi('flight', 'GetUp'),
    # Not here any more: RequestSofttargetLock and RemoveSofttargetLockRequest (targetsystem.lua: the target system keeps its
    # soft target while the player steers hard at a small ship). Both only write the UI controller's own lock manager
    # (*0x6cf2788 + 0x78: the requesters' names and the locked flag of its current soft target entry); every reader of that
    # object is UI code. The soft target itself changes through SetSofttarget, which the target family replays. Refused,
    # the lock never engaged and the HUD asked again every frame (a playtest of 9 Nov: 102 refusals and their info lines).
    _lua('flight', 'PerformAction RaisePlayerInteractionEvent'),
    # P1, commanding ships.
    _ffi('orders', '''CreateOrder CreateOrder3 EnableOrder AdjustOrder RemoveOrder RemoveOrder2 ResetOrder
        EnablePlannedDefaultOrder RemovePlannedDefaultOrder CreateDeployToStationOrder''', ORDERS | QUEUE),
    _ffi('orders', 'SetOrderLoop SetCurrentLoopOrder ResetOrderLoop', QUEUE),
    _ffi('orders', 'RemoveAllOrders RemoveAllOrders2', ORDERS),
    _lua('orders', 'CreateOrder', ORDERS),
    _lua('orders', 'SetOrderParam RemoveOrderListParam', ORDERS | QUEUE),
    # The order queue's failure rows (the map's X of a failed order and of a failed behaviour): the queue family's since
    # 19 Dec. Refused before, so no player could clear a failure (a player's report of 19 Dec, measured live).
    _ffi('orders', 'RemoveOrderFailure RemoveDefaultOrderFailure', ORDERS | QUEUE),
    _ffi('orders', '''SetOrderSyncPointID RemoveOrderSyncPointID
        ReleaseOrderSyncPoint ReleaseOrderSyncPointFromOrder SetSyncPointAutoRelease SetSyncPointAutoReleaseFromOrder''',
         ORDERS | QUEUE),   # coordination points: the queue family's since 30 Dec (row 317)
    # The behaviour page's copy of a running behaviour takes its parameters (menu_map.lua copyDefaultOrderForPlanning): the
    # queue family's since 7 Dec, behind the copy's create (native_gate_ui_replay_core.lua K.order_page, K.OP_QUEUE_LIST).
    _lua('orders', 'CopyDefaultOrderParamsForPlanning', QUEUE),
    _ffi('fleet', '''RemoveCommander2 SetSubordinateGroupAssignment SetSubordinateGroupAttackOnSight SetSubordinateGroupDockAtCommander
        SetSubordinateGroupProtectedLocation SetSubordinateGroupReinforceFleet SetSubordinateGroupRespondToDistressCalls
        SetSubordinateGroupResupplyAtFleet SetFormationShape SetFleetUnitCommander SetFleetUnitSubordinateGroupAssignment
        SetFleetUnitLoadout AddFleetUnitSubordinate RemoveFleetUnit ReassignControllableToFleetUnit ReleaseDetachedSubordinateGroup
        SetFleetManagement SetFleetName SetFleetLogo SetControllableFightRule SetControllableBlacklist
        SetDefaultResponseToSignalForControllable ResetResponseToSignalForControllable SetDefensibleLoadoutLevel SetEntityToPost'''),
    _ffi('fleet', 'SetShipStance', FLIGHT),   # the docked menu's stance (an Envoy's cloak): the flight family's
    # P2, economy and assets.
    # The trade family replays these (reports/LOCKSTEP-UI-TRADE-20261101.txt): the Lua globals wrapped in the Lua core, the FFI
    # setters hooked natively at their entries (presentation/ui/menus/ui_trade.h takes their prefixes and pins from this table).
    _lua('trade', '''AddTradeToShipQueue TransferPlayerMoneyTo TransferMoneyToPlayer SetContainerWarePriceOverride ClearContainerWarePriceOverride
        SetContainerStockLimitOverride ClearContainerStockLimitOverride SetMinBudget SetMaxBudget SetVirtualCargoMode''', TRADE),
    _ffi('trade', '''AddTradeWare RemoveTradeWare ClearContainerBuyLimitOverride ClearContainerSellLimitOverride SetContainerBuildMethod
        SetContainerBuildPriceFactor SetContainerBuyLimitOverride SetContainerGlobalPriceFactor SetContainerSellLimitOverride
        SetContainerTradeRule SetContainerWareIsBuyable SetContainerWareIsSellable SetContainerWorkforceFillCapacity SetSupplyManual
        SetShipTradeLoopCargoReservationOverride RemoveShipTradeLoopCargoReservationOverride UpdateProductionTradeOffers''', TRADE),
    # Not replayed (the report's section 'stays refused'): the player inventory (the entity's), trade rules
    # (a new rule's ID is read back at once), supply overrides (a struct array), modules, player-wide settings, build tasks,
    # the cheat money, and globals no base menu calls.
    _lua('trade', '''ClearTradeQueue TransferPlayerInventoryTo TransferInventoryToPlayer ToggleFactionTradeRestriction MakeRepairPriority'''),
    _ffi('trade', '''CreateTradeRule UpdateTradeRule RemoveTradeRule SetPlayerTradeRuleDefault UpdateSupplyOverrides PauseProcessingModule
        PauseProductionModule SetPlayerTradeLoopCargoReservationSetting SetBuildTaskTransferredMoney AddPlayerMoney'''),
    _ffi('faction', '''CreateBlacklist2 UpdateBlacklist2 RemoveBlacklist CreateFightRule UpdateFightRule RemoveFightRule
        SetPlayerBlacklistDefault SetPlayerFightRuleDefault SetPlayerIllegalWare SetPlayerShipsWaitForPlayer
        SetPlayerTaxiWaitsForPlayer SetPlayerGlobalLoadoutLevel SetFactionBuildMethod SetFactionDefaultWeaponMode
        SetDefaultResponseToSignalForFaction2 ResetDefaultResponseToSignalForFaction SetPlayerFactionName SetPlayerLogo
        SetPlayerPaintTheme SetPlayerClothingTheme SetNotificationTypeEnabled'''),
    _ffi('assets', '''AssignHiredActor ClaimShip CreateNPCFromPerson PerformCrewExchange2 PutShipIntoStorage ReassignPeople
        ReleasePersonFromCrewTransfer RemovePerson RequestShipFromInternalStorage2 SellPlayerShip TakeShipFromInternalStorage
        InstallEngineMod InstallGroupedWeaponMod InstallPaintMod InstallShieldMod InstallShipMod InstallWeaponMod
        DismantleEngineMod DismantleGroupedWeaponMod DismantleShieldMod DismantleShipMod DismantleWeaponMod
        SetPaintModLocked'''),
    _lua('assets', '''SetComponentName AddAmmo AddCargo AddInventory AddUnits RemoveAmmo RemoveCargo RemoveInventory AddLicence
        AddKnownItem SetNPCBlackboard SetNPCSkill'''),
    _ffi('build', '''AddBuildTask6 SetConstructionSequenceFromConstructionMap ReserveBuildPlot ExtendBuildPlot PayBuildPlotSize
        RemoveBuildPlot2 RemoveBuildStorage SetStationModuleLoadoutLevel UpdateProduction ClearProductionItems'''),
    # Station construction (reports/LOCKSTEP-UI-CONSTRUCT-20261101.txt): cancelling a construction (interact menu, user
    # question; the build family claims it) and cancelling a delivery to a build storage or station (station configuration,
    # helper: a trade deal ID whose numbering is not shown to be the same on every client; refused).
    _ffi('build', 'CancelConstruction CancelPlayerInvolvedTradeDeal'),
    _ffi('conflict', '''CreateBoardingOperation StartBoardingOperation AbortBoardingOperation AddAttackerToBoardingOperation
        RemoveAttackerFromBoardingOperation UpdateAttackerOfBoardingOperation UpdateBoardingOperation StartResearch LearnBlueprint
        StartTerraformingProject AbortActiveTerraformingProject AbortActiveDiplomacyActionOperation SetAgentDiplomacyShip
        SetDiplomacyEventOperationAgent SetDiplomacyEventOperationOption SetRelationBoostToFaction'''),
    _lua('conflict', 'StartDiplomacyActionOperation'),
    # P3, bridges into scripts.
    # StartBriefing / StopBriefing raise MD cue events at once (event_briefing_started 0x63e, submission 0x641/0x642, cancelled):
    # the gm_* briefing cues create a presentation cluster and objects (shared IDs) on the client that opened the briefing.
    _ffi('missions', '''AbortMission SetActiveMission SignalObjectWithNPCSeed SignalObjectWithNPCSeedAndMissionID MissionBriefingInteractButtonClicked
        StartBriefing StopBriefing'''),
    _lua('events', 'AddUITriggeredEvent SignalObject'),
    _lua('conversation', '''StartConversationFromMenu StartSubConversationFromMenu ProceedFromMenu ReturnFromMenu CancelConversation
        UnsuspendConversation SelectDialogOption SelectBackOption'''),
    # A client that loads or starts another game leaves the session's world.
    # TriggerAutosave: only the question before a tutorial asks for it (the Help page, the options page). X4 would save on the
    # presser's PC alone, which ends the session there, and start the tutorial behind it.
    _ffi('session', 'NewGame NewMultiplayerGame ConnectToMultiplayerGame TriggerAutosave'),
    _lua('session', 'LoadGame NewGame'),
    _ffi('cheat', 'AddResearch ForceBuildCompletion SetFactionRelationToPlayerFaction SpawnObjectAtPos'),
    _lua('cheat', 'AddMoney RepairDestructibles ExecuteDebugCommand'),
    _ffi('editor', '''AddCluster AddSector AddGateConnection RemoveGateConnection RemoveComponent SpawnObjectAtPos2 SpawnStationAtPos
        SpawnRegionAtPos SpawnLocalHighwayAtPos SetComponentOwner SetObjectSectorPos SetKnownTo SetComponentDescription
        SetObjectForcedRadarVisible ReplaceHighwaySpline SetRegionDefinition SetClusterBackground SetPositionalOffset
        SetCheckpointSequence'''),
    _ffi('mods', MODS_FFI),
    _lua('mods', MODS_LUA),
    _ffi('reads', READS_FFI),
):
    for name, value in part.items():
        key = (value[0], name)
        assert key not in INVENTORY, key
        INVENTORY[key] = value
