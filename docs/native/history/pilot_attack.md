# Pilot attack: history

What was found, and why the code is the way it is. The module: `src/native/engine/players/slots/pilot_attack.h`, armed
with the fire lease (`pilot_fire.h`). Newest last.

## 24 Nov: player 2's shots at a friendly ship changed nothing

In a live game player 2's shots at a friendly ship did no damage, and the ship never turned hostile as it does for
player 1. The damage half was the hit claims' outgoing rule (fixed in hit_native). This module is the other half:
what X4 does when the player's shot lands.

## X4's rule for "the player's shot" (X4 9.00)

The shooter is the class `0x49` ancestor of the weapon (bullet `+0x2a0`, or a missile's launcher). It is the player's
shot when the shooter is the player's controlled ship: the first non-null entry of the universe player's
controlled-object vector (`+0x308..+0x310`), when that entry is the player's first class `0x70` ancestor (`+0x70`
chain; the player's vfunc `+0x1c50` with 0 answers yes, `0x70e580`). The rule is inline in three places:
- Bullet::UpdateFlight `0xd4f640`: the ray's collision group 15, else 14. The two group filters of the physics system
  (`+0x2760 + 24*index`) have the same masks (`0xc6fa0`), so no hit differs.
- Bullet::ApplyHit `0xd528f0`: the player's statistics and ACH_OVERKILL (presentation, slot 1 only).
- The attacked-event poster `0x51ff10`, the one with a simulation consequence. At `0x520172`, when the player exists
  and the shooter is its controlled ship, an AttackedComponentEvent (`0x9b7cd0`: kind, attacked object, hit component,
  weapon) is posted on the PLAYER (`0x99a3f0`). MD hears it as event_player_attacked_object, and the shared
  notifications.xml IllegalActivity.PlayerAttacks takes it: change_relation_on_attack attacker=player.controlled, the
  warning, the reports to the police (AttackResponse). The attacked object's own "attacked by" handler (vfunc
  `+0x1d48`: Controllable `0x44ce30` -> Destructible `0x5203f0`, the generic relation handling and the group's alarm)
  is not called for the player. Otherwise that handler runs, as for any NPC: slot k's ship, owned by faction.player,
  counted as a player-owned NPC ship, and Object::vfunc126 `0x6d0b80` posted PlayerOwnedObjectAttackedObjectEvent.

Damage itself is never filtered by the shooter or a relation: `0x51f7f0` asks the source (BulletDamageSource slot 17:
yes) and the victim's modifier `0x51fcd0`; the attacked-event throttle `0x51fd80` is per attacker and kind.

## The decision for every player

The decision at `0x520172` jumps to a stub on a near page that calls `patk_attacker` (shooter, X4's controlled ship
of the singleton, the singleton). A player back goes into rbp and on to X4's player path `0x52017c`; NULL goes to the
attacked-by path `0x5201c1`. The answer is X4's own when the singleton's ship shot (inside a slot's scope the
singleton is that slot's player); else the slot player P_k whose controlled ship by X4's rule is the shooter; else
none. Bullets, missiles, turrets of the ship and rams alike: every caller of `0x51ff10`.

## 24 Nov: the post was dropped

X4 posts at once (`0x99a3f0` with immediate 1 and the hit's time). An event whose source has no listener of its type is
dropped there, and P_k has none of its own. In the first live run three attacks were posted on P_2, none heard, and
the relation was unchanged. So the post at `0x5201ba` is answered here too (`patk_post`): the event first goes to the
scripts nobody owns inside slot k's scope (pilot_death's `pvehk_forward`: player.entity/ship/controlled are slot k's
there), then X4's post runs on P_k for slot k's own cues, as the per-slot notices do. The same for the second post an
attack by a player-owned object makes (Object::vfunc126 `0x6d0b80`): PlayerOwnedObjectAttackedObjectEvent on the
universe player, where X4 decides whether a crewed target bails out (`patk_owner_post`).

The bail-out (notifications.xml PlayerOwnedShipAttacks): hull below 75 %, shield below 20 %, a chance quartered unless
the attacker is player.occupiedship, every 30 s; the pilot bails when the rest of the crew has. Outside every scope
that player is player 1, so slot k's ship got a quarter of the chance and player 1's lines.

Not ported: the player's combat check `0x70d280` that vfunc126 runs on the universe player (P_1) for every
player-owned attacker, and Object::vfunc125's post for a player-owned victim (its call crosses two 16-byte blocks; 30 Dec: faction_notices).

## 1 Dec: no provoke (relation boost at a hundredth)

In a manual test player 2 shot a Terran ship: no "is now hostile", no fire back, no bail. The relation's answer is
change_relation_on_attack in IllegalActivity.PlayerAttacks: its Execute (Scripts::ChangeRelationOnAttackAction
`0xbda3a0`) calls the victim's attacked-by handler `+0x1d48` (Destructible `0x5203f0`) with (method, attacker =
player.controlled, weapon, victim, now). For an attacker the player faction owns, `0x5203f0` adds the relation boost
at full weight (1.0, `0x2cbe5d4`) only when the shot is the player's own: X4's player controls the attacker by X4's rule
AND the weapon (class `0x6b`) has a controller whose vfunc `+0x80` says "the player's" (PlayerShootController
`0x9c980`: yes; Mindless, Basic, the bomb launcher's `0xb38c0`: no). Else, unless the attacker already fights the
victim (`0x4f1a10`), it is a stray shot of a player-owned ship: 0.01 (`0x2cbe1a4`).

The fire lease puts a MindlessShootController on every slot's guns, player 1's included, so every player's aimed fire
counted as stray shots: a hundredth of the boost, and the victim never turned hostile or defended itself. The question
at `0x520628` (the 7 bytes of `mov rcx,[rsi+0x318]`) now jumps to a stub that asks `patk_manual(weapon, attacker)` and
goes on at X4's full weight `0x52066e` or its stray path `0x520641`. The answer is X4's own, and yes for a gun the fire
lease holds for the slot whose ship is the attacker. The lease is the same on every client at every tick, so is the
answer. Missiles stay X4's: launchers answer no for player 1 too.

## 1 Dec: own companies (factions mode)

Slot k's ship and fleet are its own faction's (x4lan_player<k>), and Object::vfunc126 posts the player-owned attack
(the bail roll's event) only for an attacker the player faction owns: none was ever posted for player 2..N (owner=0 all
session). Its owner call (`0x6d0b99`, `call [rax+0x1620]`) now calls the page's stub for `patk_owner_answer`: an
attacker of a slot's own company is answered with X4's player faction of the moment and its slot remembered on the
thread; the post then goes to P_k (slot k's ship as before, another ship of its company as player 1's fleet's goes to
player 1). The PlayerAttacks frame of slot k already runs with slot k's faction as the player faction (mission_owners
notice frames), so the boost's own "player faction" test holds there. In a live check the roll ran with own=1 at a 15 %
hull target and never bailed: md.Notifications.PlayerOwnedShipAttacks asks `$attacker.isplayerowned` (the true owner
against g_PlayerFaction), and its frame is no notice frame, hence the faction scope around the forward.

## 1 Dec: reputation went to player 1's company

md.Notifications.IllegalActivityRetaliate does add_faction_relation faction="faction.player"
otherfaction="$lawnpc.owner". MD folds faction.player into player 1's faction when the script is loaded, so a slot k
frame that runs with slot k's faction as the player faction still charged player 1's company. Both calls of
Scripts::FactionRelationAction::Execute (`0xbdacc0`: add at `0xbdad9d` -> `0x9da850`, set at `0xbdadbd` -> `0x9da580`)
now call the page's stubs: inside slot k's faction scope player 1's faction on either side is slot k's. Outside, and in
coop (no scope opens), X4's own call. Both calls cross a 16-byte block, so they are written whole before the first tick
and after the last.

## 2 Dec: a claimed ship went to player 1's company

A ship claimed with the suit's repair laser (md.SignalLeaks.PlayerScannedClaimLeak: claim_ship target="$ship"
pilot="player.entity" faction="faction.player") went to player 1's company in a factions game, for the same reason:
faction.player is folded at load. ClaimShipAction::Execute (`0xbbdf30`) calls the target's Claim (vfunc `+0x1f40`) at
`0xbbe38d` (crosses a 16-byte block: written whole), and its pilot= path loads that vfunc into r9 at `0xbbe301` and
calls r9 later: both now reach `patk_claim`. A claim for X4's player faction by slot k's player entity (k >= 2) is for
slot k's own company, made inside slot k's faction scope, so Claim's own player test (its post on the universe's
player, slot k's there: the claimed-ship notice) holds as for player 1.
