# Guidance local: history

What was found, and why the code is the way it is. Newest last.
Module: `src/native/engine/determinism/creation/guidance_local.h` (before the move `lockstep_guidance_local.h`).

## 2026-11-01: one client's guidance moved the shared IDs

In a two-client run with both slots in their own cockpits, client 2 opened the map (tick 5634) and set guidance on
slot 1's ship ("Fly to" that ship, tick 6049). SetGuidance `0x1b8570` -> `0x72cb00` signals `player.entity` 'set
guidance' through PostEvent `0x99a3f0`, dispatched at once (`0x99c5b0` -> U::ObjectSignalledEvent::Dispatch
`0x9cb930`): inside the presentation scope, md.Guidance.NewTarget's instance and GuidanceMission's create_mission took
ui IDs. From then on md.Guidance.GuidanceMission and its sub-cues existed on client 2 alone. Its NearComponent
(checkinterval 1 s, MDScheduler_Update `0x1121f80`) measures from `player.entity`, which the simulation keeps in slot
1's ship: 0.8 m, true at once. After its 3 s delay (tick 6141) its signal_cue_instantly instantiated EndGuidance
(Cue_RaiseCueEvent `0x111e370`), and EndGuidance's signal_objects `player.computer` 'guidance_ended'
(SignalObjectsAction `0xbc39c0`) instantiated md.Notifications.BettyNotifications (every `player.computer` signal
does): two shared IDs on client 2 only, and the step digests parted from tick 6143 for good.

Client 1's own guidance (to slot 2's ship, tick 8050) ended the same way at 9400. While it lasted, the mission manager
refreshed the guidance route in the simulation every 150 ticks: `0x11461c0` -> `0xa32f80` -> the galaxy route search
`0x5c97e0` -> U::Junction `0x5bfff0`, 8 shared IDs each time (8200, 8350, 8500). Refused autopilot presses (6088 on)
ran nothing: the dispatcher refuses before any handler; the guidance came from the map.

## 2026-11-01: why local, and the two rules

Guidance is the client's own: SetGuidance stays local in the UI replay; the mission manager's active mission is one
per world, and the HUD's "Fly to" and the map's route are this client's. Replayed, slot k's guidance would replace
every other client's. So what it runs in the simulation stays local, by two rules that the router reads only for a
stack its site table calls shared:
- md: an MD frame of the Guidance script is open on the frame thread: a script RNG scope (a cue's actions through
  ExecState_Run, its event conditions, the MD timed checks, Cue_EnterWaiting and the Cue_RaiseCueEvent listeners)
  whose static cue is `Guidance.*`. This covers every instance of NewTarget, UpdateTarget, EndGuidance and
  EndGuidanceToTarget, whoever signals them (conversations, diplomacy and the barter mission do), and whatever their
  actions make, as BettyNotifications above. Where the Guidance script runs the same on every client (a mission's
  guidance), every client takes local IDs and the shared list moves nowhere.
- route: the stack holds `0xa32fe3`, the return of `0xa32f80`'s call of the galaxy route search. `0xa32f80` is called
  only by the map (`0xde46ef`, three calls) and the mission manager's objective route (`0x11461c0`, two calls): every
  E8/E9 in .text was checked and there is no data reference. The autopilot (`0x72bf20`) and the AI search routes on
  their own.

What stays as it was: the MD state itself (GuidanceMission active on one client: its cues, the mission), and arrival
is measured from slot 1's player in the simulation, so slot k's guidance to slot 1's ship ends on its own after 3 s.
A Guidance-only frame chain without a name (the cue tree unreadable) is counted (unnamed=), never guessed: the barrier
still shows anything left. A frame of the same cue as its owner carries no name of its own; any other MD frame should.

It needs the runtime IDs' local lists, the script RNG with its MD bit (the frames and their names) and the MD timed RNG
(the listener frames). Every gate boundary checks that the script RNG's cue slot and the MD timed sites are still the
gate's (stage guidance_frames). A failure stops with the runtime IDs' reason 130.

## 2026-12-02: one gate for both X4 builds

The route function's pin and the call checks go through the build table; the call target is compared as a 9.00 RVA.

## 2026-12-26: a course takes no place among the checks all PCs put off

While the PCs share the sectors out, a condition that looks into a sector with an owner is put off on every PC, gets a
number, and the owner tells by that number how it stands (perf/sector_owner/looks.rs, truths.rs). GuidanceMission's
NearComponent did, too. For a course from the save that was the same on every PC (near05-rate, 141 looks put off on
each). For one a player sets it was one check more on their PC alone, so later numbers of that step were others there
(sr06-ride, parted at 808; and at 886 the course took another script's yes and ended 192 km before its goal). Now its
looks are answered at once, from what the PC has (sown_lk_courses).
