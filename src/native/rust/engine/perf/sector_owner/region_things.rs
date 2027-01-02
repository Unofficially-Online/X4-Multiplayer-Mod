//! A WRECK OR A ROCK THAT X4 MADE OUT OF A REGION, in a sector with an owner.
//! X4 makes one when a script asks for some at a place where there is none, and beside whoever looks on. In an owned sector
//! both happen on its owner's PC alone. A turn changes what is there, and makes nothing. So a tug that claimed such a wreck,
//! flew there and took it on its rope had something only its owner's PC knew of, and nobody could be told what the tug has
//! (MEASURED: hl90-loop 12,112 times on one PC and 907 on the other, hl89-loop-b 543, hl89-off 511, hl91-ways 342; nine other
//! games none). When the sector was handed over with it one PC had a thing more than the others: hl90-loop opened so.
//! What a ship has to do with is told whole, once (`records::REGION`): its name, where it lies, the region and which of its
//! fields it is out of, the resource area it is counted to, how much is in it, its colour. A field makes one kind of thing
//! only, so no dice are thrown for that; what broke off a rock is of another one, which its record says (`broken_off`). In the
//! record's step every other PC has X4 make the same with these, under the owner's name for it, and nobody's scripts hear of
//! it. What becomes of it later the sector's turns say, as of all things.
//! WHO ASKS FOR THAT: a script of the owner that claims, tows, cuts up or holds one (`takers`, `doings`), and a hand-over that
//! finds one on the owner's PC alone (`equal`). What X4 makes there for whoever looks on is not told: it goes again as soon as
//! nobody does, and nobody has to do with it.
//! WHAT A SCRIPT LEAVES BEHIND. A tug without work asks in one sector of its list after the other, some seconds apart, for all
//! there is at a place, and X4 makes all of it. The tug takes a wreck, and nothing else: a container out of the same field,
//! with a crate in it for whoever opens it, or a wreck it has no use for, is left there. X4 takes away what nobody holds only
//! where somebody looks on, so far from every player it stayed for good, on the owner's PC alone. MEASURED: near33-save (0533)
//! made one container each in the steps 9,556 and 9,608, in two sectors, and 10,000 steps later both stood in the save of the
//! owner's PC and in no other, with a crate each; near32-save and near34-wheelred-c had one, near35-save none. That a tug's
//! search made them is READING: those searches are the only way X4 makes such a thing where nobody looks on.
//! So what X4 makes for a script of this PC's own sector, or when the owner looks for a ship that asks from outside
//! (`offered`), is noted (`looked_for`) and told with the step's message, whether somebody takes it or not. `sown_rg_left`,
//! this PC's own, counts those nobody had taken by then: above 0 this was needed and stands. `sown_rg_left_full` must stay 0:
//! there was no room to note one. Rocks are not noted: a miner's rock is told before its end (see there).
//! IN A SECTOR ANOTHER PC WORKS OUT a tug asks as well, from its own one (`safe`, `sown_sf_wrecks`), and what X4 made there stayed on
//! the tug's PC alone. MEASURED (s3-0553h-20-starts, 0553h): three pieces made so in 1,517, 1,779 and 2,523 stood in the save of
//! player 1's PC at the end, 11,000 steps later, and in no other, in a sector player 2's PC works out; two games around the ring
//! had two each, on the PC whose `sown_sf_wrecks` was above 0. When such a sector opens its owner has to ask for each. Now they are
//! told as if the owner had asked, their zone first. `sown_rg_left_there`, this PC's own, counts them: above 0 it stands.
//! ITS ZONE MAY BE GONE AT THE OWNER, who says so with his next turn only. MEASURED (s4-0557b-19-mods, 0557b): the owner's X4 let
//! an empty zone go by 1,220, a tug's search on player 1's PC found it there still in 1,272 and X4 put a piece into it. The owner
//! had no place for it (`sown_rg_short` 1), and piece and zone stood in player 1's save alone. So this PC remembers what it told
//! there (`told_there`), and when a turn has said that the zone is gone it tells that the thing is no more, as an owner does of a
//! rock: whoever has it lets it go in that step, this PC too (`goes_there`). Nobody but the tug could know of it, and that one
//! looks anew. `sown_rg_off_there` counts these records, the same on every PC: above 0 it stands. `sown_rg_there_full` must stay 0:
//! there was no room to remember one.
//! THE OWNER SAYS SO AT ONCE, not with his next turn, which can lie 1,900 steps behind it. MEASURED (loop3-0568-launch, 0568): two
//! tugs of a sector of player 3's had a piece made in 1,285 in one of player 1's, in a zone player 1's X4 had let go. Players 2 and
//! 3 had the piece, player 1 did not (`sown_rg_short` 1 there), and his next turn came in 2,418. The tugs' own sector was handed
//! over in 1,454 and opened in 1,847: their orders named the piece on two PCs and nothing on the third, no look could mend that,
//! and in 1,850 their scripts parted. So the record says that its teller does not work the place out (`Thing::is_theirs`), and a PC
//! that could not make the thing tells in the next step that it is no more (`refuses`): every PC lets it go then. `sown_rg_refused`
//! counts what this PC told so, its own: above 0 the case came. `sown_rg_off_there` counts these records, too, alike on every PC.
//! The zone it lies in may have been made for it. The others would get that with the sector's next turn, and those lie further
//! apart than a thing waits here (MEASURED: 1,721 steps in the middle in hl12-loop, 1,923 in near12-long, and no thing waits
//! longer than 1,200). So a wreck of hl12-loop, made in 1,630 between the turns of 1,506 and 3,246, stayed its owner's alone. The
//! owner tells such a zone by a record of its own (`open_zones`), and the thing some steps later (`sown_rg_zones`). What names it
//! waits as well: `leave::key_told` has a name for it only when it is told (`has_told`).
//! X4 forgets the region of what gets an owner, and a drone gives the rock it sets out for to its own faction in the step it is
//! made (READING; MEASURED: ten rocks in five of thirteen games of 0512 stayed one PC's alone, first without a name and from
//! the next step on without a region).
//! So what the region said is kept while a thing waits (`Origin`, `sown_rg_kept`), and whose it is goes behind it
//! (`sown_rg_owners`), or the others would have heard that of a thing they lack.
//! X4 takes away in the next step what nobody holds and nobody sees. So every PC holds it from the record's step on, as
//! `salvage` does with those it has made, and it is told how many hold it by then.
//! One that came with a save has nothing that says which field and area it is out of: X4 saves only the region and how many hold
//! the thing. Every PC has it from that save. It is told as well, without its field (`NO_FIELD`), so that whatever names it later
//! goes the same way and every PC holds it; only a PC that lacks it could not make it (`sown_rg_short`). (MEASURED: in
//! far94h-rate one PC tried three things in vain, over and over, and nobody heard who had claimed them. That they came with the
//! save is READING.)
//! The area it is counted to may be gone, or lie in the sector a tug has brought the thing from. Then it is told as counted to
//! none, and every PC forgets the area in the record's step. X4 books nothing on it when the thing ends, but an area that comes
//! to life gives wares to what has none, by the dice (0xedd610, READING): so all PCs must agree on who has none.
//! It used to stay its owner's PC's alone (MEASURED in buyers-0497-own: 36 times in vain, on one PC). X4 forgets the
//! region when the thing gets another owner (READING), so nothing told it later either: that PC's ships had to do with something
//! without a name 758 times in the same game (`sown_tk_strangers`; that it is the same thing is INFERENCE).
//! A ship that asks from outside gets one, too (`offered`): its record names the ship, and is told though all have the wreck.
//! WHAT ONLY ANOTHER PC HAS. At a hand-over the players come near one another, and each PC makes the rocks around all of them. One
//! that was mined or left behind on the owner's PC, or that the other PC's view reached alone, stood there on one PC only, and
//! nobody told it: the sector opened as unlike, whatever else was equal. A rock's name says that it is one (`strewn`). So the
//! owner asks for it by that name, once (`asks`): a record with no zone in it. Whoever has the rock tells it as an owner would,
//! and the owner makes it. Nothing a player sees goes away for it.
//! A WRECK CAN BE ANOTHER PC'S ALONE, TOO: a script there looked for some in this sector from outside, and X4 made one on that PC
//! (`safe`). Its owner says with every turn that there is none, and a turn takes away ships and zones only. MEASURED (hl14-loop,
//! kit 0514): one made in step 1,332 was refused so three times, and the sector opened with it at 8,123, out of step. So the owner
//! asks for what was made in this session under any name he never had (`may_ask`), as for a rock. What he had is gone for a
//! reason, and is not asked back. Is it nothing out of a region, nobody answers, and the sector had one look more for it.
//! `sown_rg_wrecks` counts these questions, the same on every PC.
//! IT MAY LIE IN A ZONE OF THAT PC'S ALONE: where there is no zone X4 makes one for the wreck. MEASURED: so did that of starts43-st
//! and both of starts43-long-st (made in 2,492 and 3,080); that of hl14-loop lay in one all PCs had. The answer named a zone the
//! owner lacks, so he could make nothing, and as he had heard of the thing by then he did not ask again (READING). The zone does
//! not end either, for something is in it (`lone`): the sector would open with both on one PC. So whoever is asked tells the zone
//! first, as for a ship that is put there (`whereto`), and the thing when all have it. `sown_rg_zones_first` counts such
//! answers, each PC's own: above 0 it stands.
//! THE END OF A ROCK. When a miner has used one up, X4's scripts hear of it on every PC, and ask what was in it. A PC that had put
//! it back into its field heard nothing, and each of the others had another number of its ware (`mined`). So the owner tells it
//! once more just before its end (`ends`): who lacks it makes it, and all have the same in it. That goes for every rock that is
//! told: another PC puts into it what the owner said (`sown_rg_filled`). `sown_rg_ends` counts those told at their end, and
//! `sown_rg_ends_untold` those that could not be: nobody hears of these.
//! IT GOES FOR A ROCK EVERY PC MADE, TOO, before its sector had an owner. All know its name, and so it was taken for one all still
//! have. MEASURED (row 37, row194-0567-pieces, both logs): ffffff55e3dfed91 was made on both PCs in 523, the sector had an owner from
//! 1,058 on, and in 2,161 the rock was mined away. PC 2 had it in X4's store by then, 73 km from where it was told to lie
//! (`sown_mr_far`): X4 ends nothing there, so the scripts of PC 1 alone heard of it. Now it is told once more like any other, and
//! who has it in the store lets go of its name and makes it where it lies. One that can not be told ends as before.
//! `sown_rg_ends_known` counts such rocks of this PC's own, and `sown_rg_stored` the told things of others that lay in the store
//! here: above 0 the case has come and this stands. `sown_rg_ends_bare`: such that could not be told, goal 0.
//! A ROCK'S NAME COMES AGAIN. It is made of its place, so X4's next rock there has the same one. The owner's next turn can lie
//! 1,800 steps behind the end of the first. MEASURED (find47f-long, 0547f): a drone carried fffffff90f297b23 off in 3,196, X4 made
//! the next one in 4,712, and the turn of 4,766 named it as one that is there. So the other PC kept the old piece and took it for
//! the new one, which nobody told it of, for its name was known. When that was mined in 4,879 the script heard of it on the owner's
//! PC alone, for X4 says so only of a rock that is still out of a region. So the owner watches each rock it has told
//! (`watched`), and says at once that one is no more, however it went: a record with no zone, and `ENDED` in the place of the
//! region. Every PC forgets the name then, and the others' piece ends as with a turn (`carried_off`). `sown_rg_gone_told` counts
//! these records, the same on every PC: above 0 it stands. `sown_rg_unwatched`, each PC's own: there was no room to watch one, so
//! it goes with the turn as before.
//! Not covered: which factions know of it, but for those that hear of it later. A rock one player has mined can come back so when
//! another one comes near, as X4 itself brings it back to who leaves and returns.
//! A ROCK A DRONE HAS CARRIED OFF. A mining drone takes a piece of a rock into itself and flies home. There it is put away, and
//! the piece ends with it, on the owner's PC alone: on the others the drone dies by its record in the same step, but the piece
//! never was in it there, for no turn says that it went in. It lay in its zone still. The next turn said that it is gone, and all
//! a turn took away were ships and zones. X4 ends such a loose piece by itself 300 s after somebody had to do with it last.
//! MEASURED (find42f-long, 0542f): eight pieces ended so on player 2's PC, each in the step of such a drone, 3,196 to 9,831, and
//! stood in player 1's save; the first was gone there in 11,531, 300 s and 8,335 steps later. So a rock its owner has no longer
//! ends here with the turn, too (`carried_off`), as X4 takes away what nobody is to hear of: nothing falls out of it.
//! `sown_rg_off` counts those that ended so, each PC's own. Not covered: until that turn a script every PC runs finds the piece on
//! the other PCs, and not at the owner.
//! ONE THAT X4 STILL HAS AS A REGION'S GOES BACK INTO ITS FIELD, in the step in which its owner says that it is gone. Up to kit
//! 0595r it was left to X4, which puts back what nobody holds and nobody sees: but only while somebody looks on, and in a sector
//! that stands nobody does. MEASURED (row 476, count94-busy-w, kit 0594, both logs): player 1's PC worked 9e573 out from 26,170 on
//! and had put the crystal rock ffffffb5801daebc back by 27,761. Its turn of 51,273 said so, player 2's PC left the rock where
//! it was, eight rounds of looks found it on that PC alone, with the crystal on it, and the sector opened loud in 51,592, with 108
//! things of regions on one PC and 109 on the other (`sown_il_many`). Four steps later player 2's X4 put it back, too. So
//! now every PC has X4 do it at the owner's word (`puts_back`), whoever holds the rock here: its owner has none. The record of how it
//! lies goes back into its cell where that is there (`has_cell`); where nobody looks on there is none, and X4 makes the cell
//! anew, as when a region is seen by nobody any longer (0xedc490). `sown_rg_off_back`, each PC's own: rocks put back so, above 0
//! this was needed and stands; `sown_rg_off_cells`, those of them with a cell. `sown_rg_off_stays`, goal 0: those X4 did not take.
//! That it is so on all PCs is in `sown_il_sum`.
//! ONLY WHAT STANDS IN ITS FIELD'S LIST GOES BACK (`in_fields::home`). A piece of a broken rock knows its region, too, but X4 never
//! puts one into the field's store: it stands in the region's own list, and there X4 ends in the next step what nobody holds and
//! nobody sees (0x767410, READING). In the store by then, it would be taken out of there dead for the next one of its kind
//! (share-audit's find). So a piece ends here, as it did at its owner's, and so does what X4 knows no field of.
//! `X4MP_ROCKS_BACK=0` leaves them to X4 as before, for the red game. By itself the case is rare: of the newest 90 logs of one test
//! machine two had it, both of games of 90 minutes (MEASURED). `X4MP_TEST_ROCKS_GO=n`, tests only, has it come: n rocks this PC has
//! told out of its own sectors go back into their field here, and nothing says so but its next turn (`goes_by_test`).
//! TOLD IN THE STEP THAT FOUND IT is told, too. A look at a sector that is handed over finds a thing on its owner's PC alone, and
//! most of these are told at once. `wants` says no then, for nothing waits any longer, and the look took that for 'nothing
//! helps': the sector had no turn more, and could open before the others had made the thing. MEASURED (row 147, s4-0557b-13-walk,
//! 18653, step 7,040): a rock was told so, and the sector went on only because six ships were otherwise as well. So `takes` says
//! yes in that step (`comes`). `sown_rg_at_once` counts these, the owner's own: above 0 this was needed and stands.
//! ONE THAT WENT BACK ON THE PC THAT ANSWERED, before the record's step, it makes as all the others do (`answered_rocks`).
//! WHAT HANGS ON A ROCK that goes by its place no record tells: each PC hangs it by the rock's name, and one that has just made the
//! rock does so when it has a body (`strewn`). A look that finds a crystal on its owner's PC alone was taken for one nothing helps,
//! and the sector opened. So it has one turn and one look more, once in `ASKS_AGAIN` steps (`is_on_rock`). `sown_rg_on_rocks`
//! counts those, the owner's own.
//! WHEN NOTHING OF THIS HELPS and a sector would open with a rock on one PC alone, its owner has a last word: see `last_word`.
//! WHAT ONE PC HAD HEARD OF IT COULD NOT ANSWER for (READING, row 476): a rock the owner asked for was told only if this PC had never told
//! it or heard of it, for it was taken for one that a turn had told meanwhile. But its owner asks because he has it no more, and a
//! rock's name comes again. So for a rock that is asked for it does not count that it was told (`is_told_already`).
//! NOT EVERYTHING OUT OF A REGION HAS WARES. A rock, a wreck and a lockbox keep theirs at `WARES`. But some wrecks that carry a
//! container are of X4's plain class of objects, which ends where that list would begin (READING: 0x410 bytes, 0x8e041a). MEASURED
//! (row 62, starts43-long-st, kit 0543, step 4,710): of a thing made in the step before, a piece of an old log row was taken for
//! its list, and X4 ended. That it was such a one is INFERENCE. Nobody looks for wares in them any more (`much_in`); that there is
//! none is told. `sown_rg_bare` counts these looks, each PC's own.
use core::ffi::CStr;
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::call::{IsClassByte, vtable_entry};
use x4::data::component::slot::IS_REAL_CLASS;
use x4::data::{component, field as x4_field, object, region, region_spawn_source, ship};
use x4::{Address, Cell, Row, gate, image, lockstep, mem, registry};

use super::ahead::now;
use super::events::count;
use super::in_fields::{self, Home};
use super::lacks::Did;
use super::records::{self, Numbers};
use super::{
    Decides, answered_rocks, bays, broken_off, broken_since, cells_anew, crystals, decides, known, last_word,
    launched, leave, local, numbers, offered, open_zones, reach, reserved, rock_ore, salvage, share, strewn,
    takers, trade, turns, whereto, zones,
};
use crate::determinism::attention::view_points;
use crate::determinism::creation::world_created;

/// X4 puts a live thing back into its field: the field, the thing, 1: the record of how it lies goes back into its cell.
type BackFn = extern "C" fn(Address, Address, u8);
/// X4 makes a thing out of a field: the field, where the answer goes, what is known of it (`Block`), the zone, whom it may
/// lie in the way of, 0: nobody. The second one; NULL in it: there is no room for it.
type MakeFn = extern "C" fn(Address, Address, Address, Address, u64) -> Address;
/// See `MakeFn`, with the SHA-256 of its first 16 bytes, the same on 9.00 and 634655. All kinds of fields have this one.
const MAKES: (u32, &CStr) = (0xed_ee30, c"ad8271c9679f975dd818aabb897e36600fca5f2ff4bd004a22f3ccd0ff8763ce");
/// The wares in a wreck, and in a rock.
pub(super) const WARES: usize = 0x410;
/// The colour of a rock.
const COLOUR: usize = 0x440;
/// In a field: its region.
const OF_REGION: usize = 0x10;
/// In what says out of which region a thing is: the field.
pub(super) const FIELD_OF: usize = region_spawn_source::REGION + size_of::<Address>();
/// X4's number of the class of rocks,
const ROCK: i32 = 4;
/// of that of wrecks
const WRECK: i32 = 0x51;
/// and of that of lockboxes.
const LOCKBOX: i32 = 0x3f;

/// Things that wait to be told, at most.
const ROOM: usize = 64;
/// Things this PC asked for last: one look names many (`singled`).
const ASKS: usize = 256;
/// Rocks this PC has told and watches, at most.
const WATCHES: usize = 128;
/// Things told that no turn may have told yet.
const KNOWN: usize = 512;
/// Records that must have room left for others.
const SPARE: usize = 256;
/// A thing that can not be told for so many steps stays this PC's alone: its zone was told long before.
const PATIENCE: u64 = 1_200;
/// The same for one the owner has asked for: a later look asks once more.
const PATIENCE_ASKED: u64 = 100;
/// Behind so many steps this PC asks for the same one again.
const ASKS_AGAIN: u64 = 1_200;
/// Bits of the place of a field, and of an area.
const INDEX: u32 = 14;
/// The field of a thing that came with a save: X4 does not know it any more.
pub(super) const NO_FIELD: u32 = (1 << INDEX) - 1;
/// Who holds it, at most, as a record says it.
const HOLDERS: u32 = 15;
/// In the word with the step, beside it: see `Thing::is_theirs`.
const THEIRS: u32 = 1 << 31;
/// In the place of a region: the rock is no more. No key is this.
const ENDED: u64 = u64::MAX;
/// The same: whoever has the thing lets it go (`last_word`). No key is this either.
pub(super) const TO_GO_NOW: u64 = u64::MAX - 1;
/// The random word's domain, "X4LROCKS".
const DOMAIN: u64 = 0x5834_4c52_4f43_4b53;

/// What a record says of a thing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Thing {
    /// Its key,
    pub(super) key: u64,
    /// that of its zone,
    pub(super) zone: u64,
    /// and that of the region it is out of.
    pub(super) region: u64,
    /// Where it lies in the zone.
    pub(super) place: [f32; 3],
    /// How much of its ware is in it.
    pub(super) much: u32,
    /// Which of the region's fields it is out of, or `NO_FIELD`.
    pub(super) field: u32,
    /// Which of the resource areas of its sector it counts to, from 1 on; 0: none.
    pub(super) area: u32,
    /// How many hold it, but for the ship that has it on its rope.
    pub(super) holders: u32,
    /// A rock's colour.
    pub(super) colour: u32,
    /// The key of the ship from outside it is for, 0: for none (`offered`).
    pub(super) ship: u64,
    /// What it is of when not of its field's kind (`broken_off`), 0: of that.
    pub(super) kind: u32,
    /// Another PC than the one that tells it works out where it lies.
    pub(super) is_theirs: bool,
}

impl Thing {
    /// Its record, told in step `tick`. None: there are more fields, areas or steps than anything has.
    pub(super) fn numbers(&self, tick: u64) -> Option<Numbers> {
        let step = u32::try_from(tick).ok().filter(|&step| step < THEIRS)?;
        let step = if self.is_theirs { step | THEIRS } else { step };
        if self.field >> INDEX != 0 || self.area >> INDEX != 0 {
            return None;
        }
        let pair = |low: u32, high: u32| u64::from(low) | u64::from(high) << 32;
        let [x, y, z] = self.place.map(f32::to_bits);
        let places = self.field | self.area << INDEX | self.holders.min(HOLDERS) << (2 * INDEX);
        Some([
            self.key,
            self.zone,
            self.region,
            pair(x, y),
            pair(z, self.much),
            pair(places, self.colour),
            self.ship,
            pair(step, self.kind),
        ])
    }

    /// What a record says.
    pub(super) fn of(&[key, zone, region, xy, more, places, ship, last]: &Numbers) -> Self {
        let (low, high) = (|both: u64| both as u32, |both: u64| (both >> 32) as u32);
        let index = |nth: u32| low(places) >> (nth * INDEX) & ((1 << INDEX) - 1);
        Self {
            key,
            zone,
            region,
            place: [low(xy), high(xy), low(more)].map(f32::from_bits),
            much: high(more),
            field: index(0),
            area: index(1),
            holders: low(places) >> (2 * INDEX),
            colour: high(places),
            ship,
            kind: high(last),
            is_theirs: low(last) & THEIRS != 0,
        }
    }
}

/// What X4 makes a thing by, in words: where it lies in its zone and three axes that are the zone's (16), how it drifts and
/// turns (8), since which game time (2), how much is in it, nothing, the runtime ID of its resource area (2), a rock's
/// colour, its size, which X4 does not read, and a mark that is off.
#[repr(C, align(16))]
pub(super) struct Block(pub(super) [u32; 36]);

impl Block {
    /// The block for `own`, which counts to the area with the runtime ID `area`, 0: to none, and drifts since `since`: not
    /// at all.
    pub(super) fn new(own: &Thing, area: u64, since: f64) -> Self {
        let mut all = [0; 36];
        let one = 1.0_f32.to_bits();
        let [x, y, z] = own.place.map(f32::to_bits);
        let [since, area] = [since.to_bits(), area].map(|long| [long as u32, (long >> 32) as u32]);
        let words = [
            (0, x),
            (1, y),
            (2, z),
            (4, one),
            (9, one),
            (14, one),
            (24, since[0]),
            (25, since[1]),
            (26, own.much),
            (28, area[0]),
            (29, area[1]),
            (30, own.colour),
            (31, one),
        ];
        words.into_iter().for_each(|(at, word)| all[at] = word);
        Self(all)
    }

    /// Where it stands.
    fn at(&self) -> Address {
        Address::new(self.0.as_ptr().expose_provenance())
    }
}

/// What a thing is out of, as X4 keeps it until the thing gets an owner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Origin {
    /// The key of its region,
    pub(super) region: u64,
    /// which of its fields,
    pub(super) field: u32,
    /// the runtime ID of the resource area it is counted to, 0: none,
    pub(super) area: u64,
    /// and how many hold it.
    pub(super) held: u32,
}

/// A thing that waits.
#[derive(Clone, Copy)]
struct Waits {
    /// Its runtime ID,
    runtime: u64,
    /// since which step,
    since: u64,
    /// the ship it is for (`Thing::ship`),
    ship: u64,
    /// the owner of its sector has asked for it (`asks`),
    is_asked: bool,
    /// why it could not be told at first (`Lacks`); 0: nobody has tried,
    first: u64,
    /// all it has lacked since, a bit for each,
    all: u64,
    /// what it was out of when that was last known,
    from: Option<Origin>,
    /// and the record of whose it is by now, which goes behind it.
    owner: Option<Numbers>,
}

impl Waits {
    /// No thing.
    const NONE: Self =
        Self { runtime: 0, since: 0, ship: 0, is_asked: false, first: 0, all: 0, from: None, owner: None };

    /// The live `thing` from now on.
    fn new(thing: Address) -> Self {
        Self { runtime: runtime_of(thing), since: gate::tick(), from: origin_of(thing).ok(), ..Self::NONE }
    }
}

/// Those that wait: the first `COUNT`.
static WAITS: [Cell<Waits>; ROOM] = [const { Cell::new(Waits::NONE) }; ROOM];
/// See `WAITS`.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// The names of those this PC has told or heard of last.
static HAVE: Did<KNOWN> = Did::new();
/// The names this PC has asked for last, and when.
static ASKED: [Cell<(u64, u64)>; ASKS] = [const { Cell::new((0, 0)) }; ASKS];
/// How many that were.
static ASKED_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Rocks this PC has told and watches (`watched`): the runtime ID, the key, and the key of the sector. The first `WATCHED_COUNT`.
static WATCHED: [Cell<[u64; 3]>; WATCHES] = [const { Cell::new([0; 3]) }; WATCHES];
/// See `WATCHED`.
static WATCHED_COUNT: AtomicUsize = AtomicUsize::new(0);
/// Things this PC told in a sector another PC works out: the runtime ID and the key. The first `THERE_COUNT`.
static THERE: [Cell<[u64; 2]>; ROOM] = [const { Cell::new([0; 2]) }; ROOM];
/// See `THERE`.
static THERE_COUNT: AtomicUsize = AtomicUsize::new(0);
/// Those there was no room for. MUST STAY 0.
static THERE_FULL: AtomicU64 = AtomicU64::new(0);
/// Records that such a thing is no more: the same on every PC.
static OFF_THERE: AtomicU64 = AtomicU64::new(0);
/// The keys of what this PC had no place for and has not told so yet (`is_refused`),
static REFUSED: [Cell<u64>; ROOM] = [const { Cell::new(0) }; ROOM];
/// how many,
static REFUSED_COUNT: AtomicUsize = AtomicUsize::new(0);
/// and how many it has told.
static REFUSALS: AtomicU64 = AtomicU64::new(0);
/// TESTS ONLY, unset nothing: so many things that others told in this PC's own sectors are not made here, as if X4 had let their
/// zone go (`is_kept_out`). By itself that came in none of nineteen games of the kits 0570 to 0583 (MEASURED: `sown_rg_refused` 0).
const KEEPS_OUT: &CStr = c"X4MP_SECTOR_KEEPS_OUT";
/// How many are left of them.
static TO_KEEP_OUT: AtomicU64 = AtomicU64::new(0);
/// How many were not made so.
static KEPT_OUT: AtomicU64 = AtomicU64::new(0);
/// Records that a rock is no more: the same on every PC.
static GONE_TOLD: AtomicU64 = AtomicU64::new(0);
/// Rocks there was no room to watch.
static UNWATCHED: AtomicU64 = AtomicU64::new(0);

/// Things this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and the most steps one of them has waited for that.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC,
static DONE: AtomicU64 = AtomicU64::new(0);
/// and made of all of them: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Things that got their code from their key: the same on every PC.
static CODED: AtomicU64 = AtomicU64::new(0);
/// Things made here.
static MADE: AtomicU64 = AtomicU64::new(0);
/// Records behind which the thing is not here: its zone or its region is not, or there was no room. MUST STAY 0, but for what
/// `OFF_THERE` takes from the others.
static SHORT: AtomicU64 = AtomicU64::new(0);
/// Things the owner itself had no more when its record came: its next turn takes them from the others. And on the others those that
/// `broken_since` holds.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Things made here that did not get the owner's name. MUST STAY 0.
static UNNAMED: AtomicU64 = AtomicU64::new(0);
/// Things made here that lie in another zone than the owner's, until the next turn.
static ASTRAY: AtomicU64 = AtomicU64::new(0);
/// Things of this PC that were gone before they were told, or their sector was no longer its own.
static OVER: AtomicU64 = AtomicU64::new(0);
/// Things that stay this PC's alone: there was no room, or something of them has no name. MUST STAY 0.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Why the last of them could not be told (`Lacks`).
static WHY: AtomicU64 = AtomicU64::new(0);
/// All it has lacked in the time it waited, a bit for each (`Lacks`).
static ALL_WHY: AtomicU64 = AtomicU64::new(0);
/// Why it could not be told at first, and the sector it lies in: what took its region away came behind that.
static FIRST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Which one that was: its key (0: it has none), its class (`known::class_of`), and the key of the ship it was for (0: no ship).
static LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Things this PC told without the area they count to: it is gone, or in another sector, where a tug has brought the thing from.
static UNCOUNTED: AtomicU64 = AtomicU64::new(0);
/// Things this PC told that came with a save.
static SAVED: AtomicU64 = AtomicU64::new(0);
/// Times this PC had no name for one, because the others do not have it (`is_lone`).
static LONE: AtomicU64 = AtomicU64::new(0);
/// Records that asked for a thing: the same on every PC.
static QUESTIONS: AtomicU64 = AtomicU64::new(0);
/// Those of them that asked for a wreck, or for what may be one.
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// Things this PC told because it was asked,
static ANSWERS: AtomicU64 = AtomicU64::new(0);
/// and those it was asked for and could not tell.
static NO_ANSWERS: AtomicU64 = AtomicU64::new(0);
/// Rocks told just before their end,
static ENDS: AtomicU64 = AtomicU64::new(0);
/// and those that could not be.
static ENDS_UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Of the first: rocks every PC had made,
static ENDS_KNOWN: AtomicU64 = AtomicU64::new(0);
/// and such that could not be told: they end as if all had them.
static ENDS_BARE: AtomicU64 = AtomicU64::new(0);
/// Things another PC told that this one had in X4's store.
static STORED: AtomicU64 = AtomicU64::new(0);
/// Rocks here that had another number of their ware in them than was told.
static FILLED: AtomicU64 = AtomicU64::new(0);
/// Things whose zone was told for them,
static ZONES: AtomicU64 = AtomicU64::new(0);
/// things told by what was kept of their region,
static KEPT: AtomicU64 = AtomicU64::new(0);
/// and those whose owner was told behind them.
static OWNERS: AtomicU64 = AtomicU64::new(0);

/// The runtime IDs of what X4 has made for the scripts of this PC's own sectors since its last message (`looked_for`),
static LOOKED_FOR: [Cell<u64>; ROOM] = [const { Cell::new(0) }; ROOM];
/// and how many these are.
static LOOKED_FOR_COUNT: AtomicUsize = AtomicUsize::new(0);
/// Those of them that nobody had taken when they were told,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for. MUST STAY 0.
static LEFT_FULL: AtomicU64 = AtomicU64::new(0);
/// Those in a sector another PC works out.
static LEFT_THERE: AtomicU64 = AtomicU64::new(0);

/// Looks for wares in what has none.
static BARE: AtomicU64 = AtomicU64::new(0);
/// Rocks that ended here because their owner has them no longer,
static OFF: AtomicU64 = AtomicU64::new(0);
/// those of a region that went back into their field,
static OFF_BACK: AtomicU64 = AtomicU64::new(0);
/// those of them whose cell was there,
static OFF_CELLS: AtomicU64 = AtomicU64::new(0);
/// and those that stay.
static OFF_STAYS: AtomicU64 = AtomicU64::new(0);
/// 0: a region's rock its owner has no longer is left to X4.
const ROCKS_BACK: &CStr = c"X4MP_ROCKS_BACK";
/// See `ROCKS_BACK`.
static ARE_LEFT: AtomicBool = AtomicBool::new(false);
/// TESTS ONLY, unset nothing: so many rocks this PC watches go back into their field, as if nobody held or saw them.
const TEST_GO: &CStr = c"X4MP_TEST_ROCKS_GO";
/// They go in every so manieth step,
const TEST_EVERY: u64 = 600;
/// how many are left of them,
static TO_GO: AtomicU64 = AtomicU64::new(0);
/// and how many went.
static WENT: AtomicU64 = AtomicU64::new(0);

/// What a thing lacks to be told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Lacks {
    /// It is out of no region,
    Source = 1,
    /// the region is gone,
    Region,
    /// the others do not have its zone yet,
    Zone,
    /// what it lies in is no zone,
    IsNoZone,
    /// it has no name,
    Name = 6,
    /// its region has none,
    RegionsName,
    /// it lies nowhere,
    Place,
    /// the region does not have the field,
    Field,
    /// a record has no room for it,
    Numbers,
    /// or there is no room for a record.
    Room,
}

/// Answers whose zone had to be told first.
static ZONES_FIRST: AtomicU64 = AtomicU64::new(0);
/// The owner's: things a look found on this PC alone that were told in that very step.
static AT_ONCE: AtomicU64 = AtomicU64::new(0);
/// The owner's: things on a rock that were alone and had one look more.
static ON_ROCKS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    COUNT.store(0, Relaxed);
    HAVE.clear();
    HEARD_OF.iter().for_each(|own| own.set(0));
    HEARD_COUNT.store(0, Relaxed);
    ASKED_COUNT.store(0, Relaxed);
    ASKED.iter().for_each(|own| own.set((0, 0)));
    LOOKED_FOR_COUNT.store(0, Relaxed);
    WATCHED_COUNT.store(0, Relaxed);
    THERE_COUNT.store(0, Relaxed);
    REFUSED_COUNT.store(0, Relaxed);
    TO_KEEP_OUT.store(turns::number(KEEPS_OUT).unwrap_or(0), Relaxed);
    ARE_LEFT.store(turns::number(ROCKS_BACK) == Some(0), Relaxed);
    TO_GO.store(turns::number(TEST_GO).unwrap_or(0), Relaxed);
    [&OFF_BACK, &OFF_CELLS, &WENT].iter().for_each(|own| own.store(0, Relaxed));
    KEPT_OUT.store(0, Relaxed);
    [&GONE_TOLD, &UNWATCHED, &THERE_FULL, &OFF_THERE, &REFUSALS].iter().for_each(|own| own.store(0, Relaxed));
    let newest = [&LEFT, &LEFT_FULL, &LEFT_THERE, &OFF, &OFF_STAYS, &ZONES_FIRST, &AT_ONCE, &ON_ROCKS];
    newest.iter().for_each(|own| own.store(0, Relaxed));
    [&SUM, &QUESTIONS, &WRECKS, &ANSWERS, &NO_ANSWERS, &ENDS, &ENDS_UNTOLD, &FILLED, &ZONES, &KEPT, &OWNERS]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    [&ENDS_KNOWN, &ENDS_BARE, &STORED].iter().for_each(|own| own.store(0, Relaxed));
}

/// X4's function is the one we know.
pub(super) fn prepared() -> bool {
    image::mapped(MAKES.0) && mem::hash_ok_at(image::address(MAKES.0).as_c().cast_const(), 16, MAKES.1)
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// Where X4 keeps out of what it made the live `thing`; None: not out of a region.
pub(super) fn source_of(thing: Address) -> Option<Address> {
    let source = thing.offset(object::SPAWN_SOURCE).read::<Address>().filter(|source| !source.is_null())?;
    let is_regions =
        source.read::<Address>() == Some(image::address(region_spawn_source::global::VTABLE.rva));
    is_regions.then_some(source)
}

/// X4 knows out of which region it made the live `thing`: only then do scripts hear of the end of a mined rock (`reserved`).
pub(super) fn has_source(thing: Address) -> bool {
    source_of(thing).is_some()
}

/// The fields of the live `region`, in X4's order.
pub(super) fn fields_of(region: Address) -> impl Iterator<Item = Address> {
    let [first, end] = region.offset(region::FIELDS).read::<[usize; 2]>().unwrap_or([0; 2]);
    (first..end)
        .step_by(size_of::<usize>())
        .take(NO_FIELD as usize)
        .map(|at| Address::new(at).read::<Address>().unwrap_or_default())
}

/// Which of `fields` is the one at `field`, 0: X4 does not know. None: none of them.
pub(super) fn field_in(mut fields: impl Iterator<Item = usize>, field: usize) -> Option<u32> {
    if field == 0 {
        return Some(NO_FIELD);
    }
    fields.position(|own| own == field).and_then(|nth| u32::try_from(nth).ok())
}

/// The region of the live `field`, by its key, and which of its fields it is. None: the region has no key.
pub(super) fn which(field: Address) -> Option<(u64, u32)> {
    let region = field.offset(OF_REGION).load_plain::<Address>();
    let region = Some(region).filter(|region| !region.is_null())?;
    let nth = fields_of(region).position(|own| own == field).and_then(|nth| u32::try_from(nth).ok())?;
    Some((leave::key_by_all(runtime_of(region))?, nth))
}

/// The live `thing` is a rock.
pub(super) fn is_rock(thing: Address) -> bool {
    thing.component().and_then(|own| own.is_class(ROCK)) == Some(true)
}

/// How much of its ware is in the live `thing`; 0 as well for one that keeps none.
pub(super) fn much_in(thing: Address) -> u32 {
    // Also when it is broken: X4 calls it something else then, and its list is still there.
    let was = thing.component().and_then(|own| vtable_entry::<IsClassByte>(own, IS_REAL_CLASS));
    if has_wares(|class| was.is_some_and(|was| was(thing.as_c().cast(), class) != 0)) {
        takers::most_of(thing.offset(WARES)).1
    } else {
        count(&BARE);
        0
    }
}

/// What is of the classes `is_of` says keeps a list of wares at `WARES`.
pub(super) fn has_wares(is_of: impl FnMut(i32) -> bool) -> bool {
    [ROCK, WRECK, LOCKBOX].into_iter().any(is_of)
}

/// Somebody has to do with the live `thing`: it is told, when X4 made it out of a region and it lies in a sector of this
/// PC's own. At once, when that can be: whatever is told of it next comes behind that then. True: it waits for that.
///
/// Asked in front of `leave::key_told`, for that has a name for all a turn has written down. The others may lack it all the
/// same, and say so with the turn's check at the earliest, or never when there are no checks (`X4MP_SECTOR_CHECK_EACH=0`).
/// One that all have costs a record then, once.
pub(super) fn wants(thing: Address) -> bool {
    let is_own = || decides(local::sector_key(thing.value())) == Decides::Here;
    let runtime = runtime_of(thing);
    // Also when it is out of no region any longer.
    let is_it = |own: Waits| own.runtime == runtime && (!own.is_asked || is_own());
    if WAITS[..COUNT.load(Relaxed)].iter().any(|own| is_it(own.get())) {
        return true;
    }
    if source_of(thing).is_none() || !is_own() {
        return false;
    }
    if leave::key_by_all(runtime).is_some_and(has_told) {
        return false;
    }
    let mut own = Waits::new(thing);
    let now = own.since;
    if gate::on_frame_thread() && is_settled(&mut own, now) {
        return !leave::key_by_all(runtime).is_some_and(has_told); // it is about to go: nobody hears of it any more
    }
    waits(own)
}

/// `leave::key_told` for what the orders of a ship name that goes into another sector. A turn may have given such a thing of this
/// PC's own sector a name while the others do not have it, for a turn makes none: so it is told first. None while it waits for
/// that: the order is about nothing on every PC then, and the pilot looks anew where it has come to.
pub(super) fn key_told(runtime: u64) -> Option<u64> {
    let waits = registry::find(runtime).map(Address::of).is_some_and(wants);
    if waits { None } else { leave::key_told(runtime) }
}

/// The live `thing` is for the ship with the key `ship`: every PC hears so, and gets it where it lacks it. False: there is no
/// room for that.
pub(super) fn is_for(thing: Address, ship: u64) -> bool {
    waits(Waits { ship, ..Waits::new(thing) })
}

/// The thing with the runtime ID `runtime` gets an owner, which the record `numbers` says. True: it waits to be told, and that
/// goes behind it.
pub(super) fn brings(runtime: u64, numbers: &Numbers) -> bool {
    let mut waiting = WAITS[..COUNT.load(Relaxed)].iter();
    let own = waiting.find(|own| own.get().runtime == runtime && !own.get().is_asked);
    if let Some(own) = own {
        own.set(Waits { owner: Some(*numbers), ..own.get() });
    }
    own.is_some()
}

/// Every PC hears that there is no wreck for the ship with the key `ship` in the sector with the key `sector`, which is this
/// PC's own: a record with no thing, and the sector in the place of its zone. False: it can not be told now.
pub(super) fn tells_none(ship: u64, sector: u64) -> bool {
    let none = Thing { zone: sector, ship, ..Thing::default() };
    let is_told = |numbers| records::tell(records::REGION, &numbers);
    gate::on_frame_thread() && records::free() > SPARE && none.numbers(gate::tick()).is_some_and(is_told)
}

/// `own` waits from now on. False: there is no room.
fn waits(own: Waits) -> bool {
    let waiting = COUNT.load(Relaxed);
    let free = WAITS.get(waiting);
    if let Some(free) = free {
        free.set(own);
        COUNT.store(waiting + 1, Relaxed);
    } else {
        count(&ALONE);
    }
    free.is_some()
}

/// The same, by its key, for a hand-over that found it on one PC alone. True: another turn and another look may help. What this
/// PC, the owner, lacks is asked for.
pub(super) fn takes(key: u64) -> bool {
    let Some(thing) = present(key) else { return asks(key) };
    let was_told = has_told(key);
    let waits = wants(thing);
    let is_told = has_told(key);
    let is_to_come = comes(waits, was_told, is_told);
    AT_ONCE.fetch_add((!waits && is_to_come).into(), Relaxed);
    let is_late = !is_to_come && is_on_rock(thing, key) && is_first(key, gate::tick());
    ON_ROCKS.fetch_add(is_late.into(), Relaxed);
    // He told it before, and a PC that had put it back into its field since has made none.
    let is_again = || {
        let now = gate::tick();
        let was_asked = is_asked(key, now);
        let is_told =
            was_told && is_first(answered_rocks::note_of(key), now) && last_word::tells_again(thing);
        answered_rocks::told_again(is_told && was_asked);
        is_told
    };
    is_to_come || is_late || is_again()
}

/// The live `thing` with the key `key` hangs on a rock that goes by its place: who has the rock hangs it, too, some steps later.
fn is_on_rock(thing: Address, key: u64) -> bool {
    world_created::is_by_place(key) && hangs_on_a_rock(thing)
}

/// The live `thing` hangs on a rock, as a crystal and a place to mine do.
pub(super) fn hangs_on_a_rock(thing: Address) -> bool {
    let over = thing.offset(component::PARENT.offset).load_plain::<Address>();
    !over.is_null() && is_rock(over)
}

/// The live `thing` is a rock, or hangs on one, whatever their names: a rock that came with the save has a number of the save's, and
/// its crystal one of the step it was made in.
pub(super) fn is_of_a_rock(thing: Address) -> bool {
    is_rock(thing) || hangs_on_a_rock(thing)
}

/// This PC, the owner, has not asked for the thing with the key `key`, or waited for it, in the last steps before `now`. Now it has.
pub(super) fn is_first(key: u64, now: u64) -> bool {
    let is_known = is_asked(key, now);
    if !is_known {
        notes_asked(key, now);
    }
    !is_known
}

/// See `is_first`.
fn is_asked(key: u64, now: u64) -> bool {
    ASKED.iter().any(|own| own.get().0 == key && now < own.get().1 + ASKS_AGAIN)
}

/// See `is_first`.
fn notes_asked(key: u64, now: u64) {
    ASKED[ASKED_COUNT.fetch_add(1, Relaxed) % ASKS].set((key, now));
}

/// What one PC alone has comes to the others: it `waits` to be told, or `is_told` in this step, which it was not before
/// (`was_told`). One that was told before and is alone still can not be made there.
pub(super) const fn comes(waits: bool, was_told: bool, is_told: bool) -> bool {
    waits || is_told && !was_told
}

/// The live thing with the key `key`. Not one X4 only keeps for later.
pub(super) fn present(key: u64) -> Option<Address> {
    let is_away = world_created::is_by_place(key) && !strewn::is_there(key) || strewn::kept(key).is_some();
    if is_away { None } else { leave::here(key) }
}

/// What has the key `key`, and is another PC's alone, may be out of a region: a rock, by its name, or something that was made in
/// this session and that this PC never had (`is_known`: it told it or heard of it, so here it has ended).
pub(super) const fn may_ask(key: u64, is_known: bool) -> bool {
    world_created::is_by_place(key) || key & world_created::CREATED_BIT != 0 && !is_known
}

/// This PC, the owner, lacks the rock or the wreck with the key `key` that another one has: it asks for it. False: what has this
/// key is not out of a region, as all is that lies in this PC's store, or it was asked for a short while ago, or there is no room
/// for that.
fn asks(key: u64) -> bool {
    if !may_ask(key, has_told(key)) && strewn::kept(key).is_none() {
        return false;
    }
    let now = gate::tick();
    if is_asked(key, now) || records::free() <= SPARE {
        return false;
    }
    let is_told = |numbers| records::tell(records::REGION, &numbers);
    let is_out = question(key).numbers(now).is_some_and(is_told);
    if is_out {
        notes_asked(key, now);
    }
    is_out
}

/// This PC, the owner, tells the live `thing` once more, whatever was told of it, for some PC lacks it (`last_word`). False: it can not
/// be told now.
pub(super) fn tells_again(thing: Address) -> bool {
    let told = tells(thing, &Waits::NONE, gate::tick());
    if let Ok(told) = told {
        HAVE.add(told.key, 0);
        watches(thing, told.key);
    }
    told.is_ok()
}

/// The record by which whoever has the thing with the key `key` lets it go.
pub(super) fn to_go(key: u64) -> Thing {
    Thing { key, region: TO_GO_NOW, ..Thing::default() }
}

/// This PC, the owner, tells it. False: there is no room.
pub(super) fn tells_to_go(key: u64) -> bool {
    let is_told = |numbers| records::tell(records::REGION, &numbers);
    records::free() > SPARE && to_go(key).numbers(gate::tick()).is_some_and(is_told)
}

/// Every PC in the same step: the name `key` is as if nobody had told it. Nor does this PC watch the rock any longer: what it said
/// of its end a step later would take the one X4 makes anew on the others.
pub(super) fn forgets(key: u64) {
    HAVE.lets_go(key, 0);
    let left = unwatched(&WATCHED[..WATCHED_COUNT.load(Relaxed)], key);
    WATCHED_COUNT.store(left, Relaxed);
}

/// Of those `watched` all but the rocks with the key `key` stay, in front: how many.
pub(super) fn unwatched(watched: &[Cell<[u64; 3]>], key: u64) -> usize {
    let mut left = 0;
    for own in watched.iter().map(Cell::get).filter(|own| own[1] != key) {
        watched[left].set(own);
        left += 1;
    }
    left
}

/// The live `rock` goes, as at a turn's word (`carried_off`), whoever works its place out. False: it lies there still.
pub(super) fn rock_goes(rock: Address) -> bool {
    if in_fields::home(rock) == Some(Home::Field) {
        return puts_back(rock);
    }
    local::by_some(|| leave::ends(rock, component::proposed::KILL_METHOD_REMOVED));
    true
}

/// The record that asks for the thing with the key `key`: it has no zone.
pub(super) fn question(key: u64) -> Thing {
    Thing { key, ..Thing::default() }
}

/// This PC has told the thing with the key `key`, or heard of it: what it tells now comes behind that.
pub(super) fn has_told(key: u64) -> bool {
    HAVE.has(key, 0)
}

/// The live `object` with the key `key`, which was made under an owner and lies in a sector that is not this PC's own, is this
/// PC's alone: X4 made it out of a region, and no record said so.
///
/// A script of an owned sector that looks for wrecks in another one gets X4's own answer, and where there is none X4 makes one,
/// on its PC alone (`safe`, `sown_sf_wrecks`: 0 | 12 times in hl06-loop). It was taken for one all PCs have (READING). MEASURED
/// there: a tug crossed at 3,211, its orders were made anew otherwise on each PC, its pilot asked about a thing without a name
/// on that one PC alone, and at 3,213 the worlds parted. That this was such a wreck is INFERENCE. Without a name the order is
/// about nothing on every PC, and the pilot looks anew where it has come to.
pub(super) fn is_lone(object: Address, key: u64) -> bool {
    let is_common =
        || world_created::is_by_place(key) && decides(local::sector_key(object.value())) == Decides::Everyone;
    let is_lone = source_of(object).is_some() && !has_told(key) && !is_common();
    LONE.fetch_add(is_lone.into(), Relaxed);
    is_lone
}

/// X4 has made the live `thing` in this PC's own sector for a script of it, or for a ship that asks from outside, and it may be
/// left where it is: it is told with this step's message.
pub(super) fn looked_for(thing: Address) {
    if !is_rock(thing) {
        notes(runtime_of(thing));
    }
}

/// The same, by its runtime ID.
pub(super) fn notes(runtime: u64) {
    let nth = LOOKED_FOR_COUNT.load(Relaxed);
    match LOOKED_FOR.get(nth) {
        Some(free) => {
            free.set(runtime);
            LOOKED_FOR_COUNT.store(nth + 1, Relaxed);
        }
        None => count(&LEFT_FULL),
    }
}

/// All that is noted so, each once.
pub(super) fn noted() -> impl Iterator<Item = u64> {
    LOOKED_FOR[..LOOKED_FOR_COUNT.swap(0, Relaxed)].iter().map(Cell::get)
}

/// What becomes of a rock this PC watches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Watch {
    /// It is there.
    GoesOn,
    /// It is no more: the others hear so.
    Tells,
    /// Its sector is no longer this PC's own.
    Over,
}

/// See `Watch`: the rock `is_there`, and `who` works its sector out.
pub(super) const fn watched(is_there: bool, who: Decides) -> Watch {
    match (who, is_there) {
        (Decides::Here, true) => Watch::GoesOn,
        (Decides::Here, false) => Watch::Tells,
        _ => Watch::Over,
    }
}

/// This PC has told the live `thing` with the key `key`: when it is a rock that has its name from its place it is watched.
fn watches(thing: Address, key: u64) {
    if !world_created::is_by_place(key) {
        return;
    }
    let runtime = runtime_of(thing);
    let many = WATCHED_COUNT.load(Relaxed);
    if WATCHED[..many].iter().any(|own| own.get()[0] == runtime) {
        return;
    }
    match WATCHED.get(many) {
        Some(free) => {
            free.set([runtime, key, local::sector_key(thing.value())]);
            WATCHED_COUNT.store(many + 1, Relaxed);
        }
        None => count(&UNWATCHED),
    }
}

/// The record that the rock with the key `key` is no more.
pub(super) fn ended(key: u64) -> Thing {
    Thing { key, region: ENDED, ..Thing::default() }
}

/// The rock with the runtime ID `runtime` still has the name `key` and lies in the world. One X4 puts back into its store loses the
/// name, and the next rock there gets it.
fn has_its_name(runtime: u64, key: u64) -> bool {
    world_created::runtime_of(key) == runtime && strewn::is_there(key)
}

/// See `TEST_GO`: the rock `runtime`, which this PC watches, goes back into its field in step `tick`, and nobody watches it any more.
fn goes_by_test(runtime: u64, tick: u64) -> bool {
    if TO_GO.load(Relaxed) == 0 || !tick.is_multiple_of(TEST_EVERY) {
        return false;
    }
    let rock = registry::find(runtime)
        .map(Address::of)
        .filter(|&own| is_rock(own) && in_fields::home(own) == Some(Home::Field));
    let goes = rock.is_some_and(puts_back);
    if goes {
        TO_GO.fetch_sub(1, Relaxed);
        count(&WENT);
    }
    goes
}

/// The others hear in step `tick` of the rocks this PC watched and that are no more.
fn tell_ended(tick: u64) {
    let is_told = |numbers| records::free() > SPARE && records::tell(records::REGION, &numbers);
    let mut left = 0;
    for own in &WATCHED[..WATCHED_COUNT.load(Relaxed)] {
        let own = own.get();
        let [runtime, key, sector] = own;
        let stays = match watched(has_its_name(runtime, key), decides(sector)) {
            Watch::GoesOn => !goes_by_test(runtime, tick),
            Watch::Tells => {
                let is_told = ended(key).numbers(tick).is_some_and(is_told);
                if is_told {
                    // At once, not with the record: X4 may make the next one with this name before that is back.
                    HAVE.lets_go(key, 0);
                }
                !is_told // once more in the next step
            }
            Watch::Over => false,
        };
        if stays {
            WATCHED[left].set(own);
            left += 1;
        }
    }
    WATCHED_COUNT.store(left, Relaxed);
}

/// This PC has told the live `thing` with the key `key`, which lies where another PC works things out. That one makes a rock anew
/// by itself.
fn told_there(thing: Address, key: u64) {
    if world_created::is_by_place(key) {
        return;
    }
    let many = THERE_COUNT.load(Relaxed);
    match THERE.get(many) {
        Some(free) => {
            free.set([runtime_of(thing), key]);
            THERE_COUNT.store(many + 1, Relaxed);
        }
        None => count(&THERE_FULL),
    }
}

/// What becomes of a thing this PC told there: `who` works its place out, and its zone is gone there (`is_zone_gone`), so the
/// owner has never had it.
pub(super) const fn goes_there(who: Decides, is_zone_gone: bool) -> Watch {
    match (who, is_zone_gone) {
        (Decides::Elsewhere, true) => Watch::Tells,
        (Decides::Elsewhere, false) => Watch::GoesOn,
        _ => Watch::Over,
    }
}

/// This PC could not make what a record told, and must say so: `is_there` says that it has the thing, `is_own` that it told it
/// itself, `is_theirs` see `Thing`. What an owner told in a sector of his own stays; a rock comes by its place (`is_rocks`).
pub(super) const fn is_refused(is_there: bool, is_own: bool, is_theirs: bool, is_rocks: bool) -> bool {
    !is_there && !is_own && is_theirs && !is_rocks
}

/// See `is_refused`: the thing with the key `key`. It is told with the next step's message.
fn refuses(key: u64) {
    let many = REFUSED_COUNT.load(Relaxed);
    match REFUSED.get(many) {
        Some(free) => {
            free.set(key);
            REFUSED_COUNT.store(many + 1, Relaxed);
        }
        None => count(&THERE_FULL),
    }
}

/// The others hear in step `tick` of what this PC had no place for.
fn tell_refused(tick: u64) {
    let is_told = |numbers| records::free() > SPARE && records::tell(records::REGION, &numbers);
    let mut left = 0;
    for own in &REFUSED[..REFUSED_COUNT.load(Relaxed)] {
        let key = own.get();
        if ended(key).numbers(tick).is_some_and(is_told) {
            count(&REFUSALS);
        } else {
            REFUSED[left].set(key); // once more in the next step
            left += 1;
        }
    }
    REFUSED_COUNT.store(left, Relaxed);
}

/// The others hear in step `tick` of what this PC told in their sectors and they had no place for.
fn tell_there(tick: u64) {
    let is_told = |numbers| records::free() > SPARE && records::tell(records::REGION, &numbers);
    let mut left = 0;
    for own in &THERE[..THERE_COUNT.load(Relaxed)] {
        let own = own.get();
        let [runtime, key] = own;
        let Some(thing) = registry::find(runtime).map(Address::of) else { continue };
        let zone = thing.offset(component::PARENT.offset).load_plain::<Address>();
        let is_gone = !zone.is_null() && zones::is_told_gone(zone);
        let stays = match goes_there(decides(local::sector_key(thing.value())), is_gone) {
            Watch::GoesOn => true,
            Watch::Tells => !ended(key).numbers(tick).is_some_and(is_told), // else once more in the next step
            Watch::Over => false,
        };
        if stays {
            THERE[left].set(own);
            left += 1;
        }
    }
    THERE_COUNT.store(left, Relaxed);
}

/// Every PC: what was told in another PC's sector under the name `key` is no more (`goes_there`). That name comes never again.
fn is_off_there(key: u64) {
    count(&OFF_THERE);
    HAVE.lets_go(key, 0);
    let is_live = |thing: &Address| thing.offset(component::LIFECYCLE).load_plain::<u8>() == 0;
    if let Some(thing) = present(key).filter(is_live) {
        local::by_some(|| leave::ends(thing, component::proposed::KILL_METHOD_REMOVED));
    }
}

/// Every PC: the rock with the key `key` is no more on its owner's PC, which told so (`is_own`) and forgot its name then: by now it
/// may have told the next one with it. The others hear of that one behind this.
fn is_ended(key: u64, is_own: bool) {
    if !world_created::is_by_place(key) {
        return is_off_there(key);
    }
    count(&GONE_TOLD);
    if is_own {
        return;
    }
    HAVE.lets_go(key, 0);
    if let Some(rock) = present(key) {
        carried_off(runtime_of(rock));
    }
}

/// What X4 made for a script of this PC's own lies where `who` works things out: it is told as if that one had asked, unless all
/// have it (`is_told`) or it waits for that already.
pub(super) const fn is_left_there(who: Decides, is_told: bool, is_waiting: bool) -> bool {
    matches!(who, Decides::Elsewhere) && !is_told && !is_waiting
}

/// See `is_left_there`: the live `thing`.
fn leaves_there(thing: Address) {
    let runtime = runtime_of(thing);
    let is_told = leave::key_by_all(runtime).is_some_and(has_told);
    let is_waiting = WAITS[..COUNT.load(Relaxed)].iter().any(|own| own.get().runtime == runtime);
    if is_left_there(decides(local::sector_key(thing.value())), is_told, is_waiting)
        && waits(Waits { is_asked: true, ..Waits::new(thing) })
    {
        count(&LEFT_THERE);
    }
}

/// Tests only (`last_word::rocks_to_go`): the rocks of other PCs' sectors this one has made by their word: their runtime IDs.
static HEARD_OF: [Cell<u64>; ROOM] = [const { Cell::new(0) }; ROOM];
/// How many that were.
static HEARD_COUNT: AtomicUsize = AtomicUsize::new(0);

/// See `HEARD_OF`: the live `rock` is one of them.
fn hears_by_test(rock: Address) {
    if last_word::rocks_to_go() != 0 {
        HEARD_OF[HEARD_COUNT.fetch_add(1, Relaxed) % ROOM].set(runtime_of(rock));
    }
}

/// See `HEARD_OF`: where this PC's player is in another PC's sector they go back into their field here alone.
fn goes_away_by_test(tick: u64) {
    if last_word::rocks_to_go() == 0 || !tick.is_multiple_of(TEST_EVERY / 30) {
        return;
    }
    let mut seats = [(0, 0); view_points::PLAYERS_MAX];
    let own = view_points::local_slot_now();
    let seats = view_points::player_sectors(&mut seats);
    let Some(sector) = seats.iter().find(|&&(slot, _)| slot == own).map(|&(_, sector)| sector) else {
        return;
    };
    for heard in &HEARD_OF {
        let rock = registry::find(heard.get()).map(Address::of);
        let rock = rock.filter(|&rock| strewn::lies(rock) && in_fields::home(rock) == Some(Home::Field));
        let Some(rock) = rock.filter(|rock| local::sector_key(rock.value()) == sector) else { continue };
        if last_word::rocks_to_go() != 0 && decides(sector) == Decides::Elsewhere && puts_back(rock) {
            heard.set(0);
            last_word::went(false);
        }
    }
}

/// This PC tells those that wait, as soon as their zones are told. In front of all that may name one of them.
pub(super) fn tell(tick: u64) {
    goes_away_by_test(tick);
    tell_ended(tick);
    tell_refused(tick);
    tell_there(tick);
    for thing in noted().filter_map(registry::find).map(Address::of) {
        let is_own = decides(local::sector_key(thing.value())) == Decides::Here;
        LEFT.fetch_add((is_own && !takers::is_taken(thing)).into(), Relaxed);
        _ = wants(thing);
        leaves_there(thing);
    }
    let mut left = 0;
    for own in &WAITS[..COUNT.load(Relaxed)] {
        let mut own = own.get();
        if !is_settled(&mut own, tick) {
            WAITS[left].set(own);
            left += 1;
        }
    }
    COUNT.store(left, Relaxed);
}

/// A thing that waits to be told is told already (`was_told`), and not for a ship. `is_rock`: it goes by its place, and that it
/// `is_asked` for says that its owner has it no more, whatever he told of it before.
pub(super) const fn is_told_already(
    was_told: bool,
    is_for_a_ship: bool,
    [is_asked, is_rock]: [bool; 2],
) -> bool {
    was_told && !is_for_a_ship && !(is_asked && is_rock)
}

/// The thing `own` is told, or nobody has to hear of it. False: once more in the next step.
fn is_settled(own: &mut Waits, tick: u64) -> bool {
    let Waits { runtime, since, ship, is_asked, .. } = *own;
    let thing = registry::find(runtime).map(Address::of);
    let is_own = |thing: &Address| match decides(local::sector_key(thing.value())) {
        Decides::Here => true,
        Decides::Elsewhere => is_asked,
        Decides::Everyone => false,
    };
    let Some(thing) = thing.filter(is_own) else {
        count(if is_asked { &NO_ANSWERS } else { &OVER });
        if ship != 0 {
            offered::is_void(runtime);
        }
        return true;
    };
    if is_asked && last_word::is_mute() {
        count(&NO_ANSWERS);
        return true;
    }
    // That a turn has told it is no reason: the others may not have said yet that they lack it.
    let is_told =
        |key| is_told_already(has_told(key), ship != 0, [is_asked, world_created::is_by_place(key)]);
    if leave::key_by_all(runtime).is_some_and(|key| is_told(key) || leave::is_dying(key)) {
        return true;
    }
    let origin = origin_of(thing);
    let is_kept = origin == Err(Lacks::Source);
    own.from = origin.ok().or(own.from);
    let told = if is_asked && !has_zone(thing) { Err(Lacks::Zone) } else { tells(thing, own, tick) };
    if is_asked && told == Err(Lacks::Zone) && own.all & 1 << Lacks::Zone as u64 == 0 {
        count(&ZONES_FIRST);
    }
    let why = match told {
        Ok(told) => {
            HAVE.add(told.key, 0);
            if is_asked {
                told_there(thing, told.key);
                let is_one = is_rock(thing) && in_fields::home(thing) == Some(Home::Field);
                answered_rocks::by_test(|| is_one && puts_back(thing));
            } else {
                watches(thing, told.key);
            }
            count(if is_asked { &ANSWERS } else { &TOLD });
            SAVED.fetch_add(u64::from(told.field == NO_FIELD), Relaxed);
            LONGEST.fetch_max(tick.saturating_sub(since), Relaxed);
            KEPT.fetch_add(is_kept.into(), Relaxed);
            if let Some(numbers) = own.owner {
                count(&OWNERS);
                reserved::tells(told.key, numbers, 0); // the others have it as nobody's
            }
            return true;
        }
        Err(why) => why,
    };
    if own.first == 0 {
        own.first = why as u64;
    }
    if why == Lacks::Zone && !is_asked {
        let zone = thing.offset(component::PARENT.offset).load_plain::<Address>();
        let is_new = own.all & 1 << why as u64 == 0;
        let is_told = !zone.is_null() && open_zones::wants(runtime_of(zone));
        ZONES.fetch_add((is_new && is_told).into(), Relaxed);
    }
    own.all |= 1 << why as u64;
    if is_asked {
        let is_over = why == Lacks::Source || tick >= since + PATIENCE_ASKED;
        NO_ANSWERS.fetch_add(is_over.into(), Relaxed);
        return is_over;
    }
    let is_late = tick >= since + PATIENCE;
    if is_late {
        let first = [own.first, local::sector_key(thing.value())];
        ALL_WHY.store(own.all, Relaxed);
        FIRST.iter().zip(first).for_each(|(last, own)| last.store(own, Relaxed));
        count(&ALONE);
        WHY.store(why as u64, Relaxed);
        let which = [leave::key_by_all(runtime).unwrap_or(0), known::class_of(thing), ship];
        LAST.iter().zip(which).for_each(|(last, own)| last.store(own, Relaxed));
    }
    is_late
}

/// All PCs have the zone the live `thing` lies in, in a sector of another PC's. One they lack is told.
fn has_zone(thing: Address) -> bool {
    let zone = thing.offset(component::PARENT.offset).load_plain::<Address>();
    !zone.is_null() && matches!(whereto::where_to(runtime_of(zone)), whereto::Goes::Into(_))
}

/// This PC, the owner, is about to tell the end of the live `rock`, of which scripts hear, or what a hit breaks off its crystal
/// (`chipped`): the rock goes first, so that every PC has it then, and the same in it. False: it can not be told. None: nobody
/// could make it again by what is told, for it came with a save, or X4 made it out of no region, or it can not be told and every
/// PC had made it.
pub(super) fn ends(rock: Address) -> Option<bool> {
    source_of(rock)?;
    let is_known = leave::key_of(runtime_of(rock)).is_some();
    let told = tells(rock, &Waits::NONE, gate::tick());
    count(match (told.is_ok(), is_known) {
        (true, _) => &ENDS,
        (false, true) => &ENDS_BARE,
        (false, false) => &ENDS_UNTOLD,
    });
    ENDS_KNOWN.fetch_add((told.is_ok() && is_known).into(), Relaxed);
    if let Ok(told) = told {
        watches(rock, told.key); // its name is free when it is gone
    }
    all_have(told.is_ok(), is_known)
}

/// See `ends`: the rock `is_told`, or every PC had made it (`is_known`).
pub(super) const fn all_have(is_told: bool, is_known: bool) -> Option<bool> {
    if is_told || !is_known { Some(is_told) } else { None }
}

/// Tell the live `thing`, which `waits`, in step `tick`: what was told of it.
fn tells(thing: Address, waits: &Waits, tick: u64) -> Result<Thing, Lacks> {
    if records::free() <= SPARE {
        return Err(Lacks::Room);
    }
    // As it is now: the sector may have become this PC's own while the thing waited.
    let is_theirs = decides(local::sector_key(thing.value())) == Decides::Elsewhere;
    let own = Thing { ship: waits.ship, is_theirs, ..read(thing, waits.from)? };
    let numbers = own.numbers(tick).ok_or(Lacks::Numbers)?;
    if records::tell(records::REGION, &numbers) { Ok(own) } else { Err(Lacks::Room) }
}

/// What the live `thing` is out of.
fn origin_of(thing: Address) -> Result<Origin, Lacks> {
    let source = source_of(thing).ok_or(Lacks::Source)?;
    let [region, field, area] = source.offset(region_spawn_source::REGION).load_plain::<[usize; 3]>();
    let region = Some(Address::new(region)).filter(|region| !region.is_null()).ok_or(Lacks::Region)?;
    Ok(Origin {
        region: leave::key_by_all(runtime_of(region)).ok_or(Lacks::RegionsName)?,
        field: field_in(fields_of(region).map(Address::value), field).ok_or(Lacks::Field)?,
        area: area as u64,
        held: source.offset(HELD).load_plain::<u32>(),
    })
}

/// What a thing is out of that says `now`: what was `kept`, when it is out of nothing any longer.
pub(super) fn out_of(now: Result<Origin, Lacks>, kept: Option<Origin>) -> Result<Origin, Lacks> {
    if now == Err(Lacks::Source) { kept.ok_or(Lacks::Source) } else { now }
}

/// How many hold the live `thing`, without the ropes and the offers each PC counts by itself (`Thing::holders`); 0: out of no region.
pub(super) fn held(thing: Address) -> u32 {
    let held = source_of(thing).map_or(0, |source| source.offset(HELD).load_plain::<u32>());
    without_own(thing, held)
}

/// Of the `held` of `thing` those this PC does not count by itself.
fn without_own(thing: Address, held: u32) -> u32 {
    held.saturating_sub(takers::ropes(thing) + offered::holds(runtime_of(thing)))
}

/// What the others need to make the live `thing`, which was out of `kept` when that was last known.
fn read(thing: Address, kept: Option<Origin>) -> Result<Thing, Lacks> {
    let Origin { region, field, area: counts, held } = out_of(origin_of(thing), kept)?;
    let zone = thing.offset(component::PARENT.offset).load_plain::<Address>();
    let zone_key =
        Some(zone).filter(|zone| !zone.is_null()).and_then(|zone| leave::key_told(runtime_of(zone)));
    let area = match counts {
        0 => 0,
        area => index_of(area, local::sector_key(thing.value())).map_or(0, |nth| nth + 1),
    };
    if area == 0 && counts != 0 {
        count(&UNCOUNTED);
    }
    let key = leave::key_by_all(runtime_of(thing)).ok_or(Lacks::Name)?;
    let its_field = leave::here(region).and_then(|region| fields_of(region).nth(field as usize));
    // A word about its ore that is on its way is done before this one.
    let much = rock_ore::told(key).unwrap_or_else(|| much_in(thing));
    Ok(Thing {
        key,
        zone: Some(zone_key.ok_or(Lacks::Zone)?)
            .filter(|&zone| bays::is_zone(zone))
            .ok_or(Lacks::IsNoZone)?,
        region,
        place: share::place_in(thing, zone).ok_or(Lacks::Place)?,
        much,
        field,
        area,
        holders: without_own(thing, held),
        colour: if is_rock(thing) { thing.offset(COLOUR).load_plain::<u32>() } else { 0 },
        ship: 0,
        is_theirs: false,
        kind: its_field.filter(|own| !own.is_null()).map_or(0, |own| broken_off::told_as(thing, own)),
    })
}

/// Which of the resource areas of the sector with the key `sector` the one with the runtime ID `area` is. None: none of them.
fn index_of(area: u64, sector: u64) -> Option<u32> {
    let [own, index] = trade::place(registry::find(area).map(Address::of)?)?;
    u32::try_from(index).ok().filter(|_| own == sector)
}

/// In `source_of`: the runtime ID of the resource area the thing is counted to,
const AREA: usize = 0x18;
/// and how many hold the thing (`holders`).
pub(super) const HELD: usize = 0x20;

/// The random word a thing is made with, on every PC the same one.
/// See `KEEPS_OUT`: what another PC told (`is_theirs`) where `who` works things out, a rock or not, with `left` still to come.
pub(super) const fn is_kept_out(who: Decides, is_theirs: bool, is_rocks: bool, left: u64) -> bool {
    left != 0 && matches!(who, Decides::Here) && is_theirs && !is_rocks
}

/// See `is_kept_out`: the thing `own`, which is not here yet.
fn keeps_out(own: &Thing) -> bool {
    let left = TO_KEEP_OUT.load(Relaxed);
    if left == 0 {
        return false;
    }
    let who =
        leave::here(own.zone).map_or(Decides::Elsewhere, |zone| decides(local::sector_key(zone.value())));
    let is_out = is_kept_out(who, own.is_theirs, world_created::is_by_place(own.key), left);
    if is_out {
        TO_KEEP_OUT.store(left - 1, Relaxed);
        count(&KEPT_OUT);
    }
    is_out
}

fn word_of(own: &Thing, tick: u64) -> u64 {
    lockstep::seed(DOMAIN, tick, own.key, own.region, own.field.into(), own.area.into())
}

/// Every PC: do the record of a thing that slot `slot` told.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let own = Thing::of(numbers);
    count(&DONE);
    let [_, _, _, xy, more, places, ship, last] = *numbers;
    let tick = last & u64::from(THEIRS - 1);
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), own.key, own.zone, own.region, xy);
    SUM.store(lockstep::seed(sum, tick, more, places, ship, own.kind.into()), Relaxed);
    let is_own = slot == view_points::local_slot_now();
    if own.key == 0 {
        return offered::is_told(ship, 0, own.zone, is_own); // see `tells_none`
    }
    if own.region == ENDED {
        return is_ended(own.key, is_own);
    }
    if own.region == TO_GO_NOW {
        return last_word::goes(own.key);
    }
    let was_known = leave::here(own.key).is_some(); // `present` lets go of the name of what lies in the store
    let there = present(own.key);
    if own.zone == 0 {
        count(&QUESTIONS); // see `asks`
        WRECKS.fetch_add((!world_created::is_by_place(own.key)).into(), Relaxed);
        if let Some(thing) = there.filter(|_| !is_own) {
            _ = waits(Waits { is_asked: true, ..Waits::new(thing) });
        }
        return;
    }
    STORED.fetch_add((!is_own && was_known && there.is_none()).into(), Relaxed);
    broken_off::notes(own.key, own.kind, tick);
    let may_make = answered_rocks::is_to_make(is_own, own.is_theirs, world_created::is_by_place(own.key));
    // It broke here as on the PC that told it, and that one makes none either.
    let is_over = may_make && there.is_none() && broken_since::holds(own.key, tick);
    let has_none = !may_make || is_over;
    let thing = if has_none {
        there
    } else {
        there.or_else(|| if keeps_out(&own) { None } else { make(&own, tick) })
    };
    if thing.is_none() {
        count(if has_none { &GONE } else { &SHORT });
    } else if is_own && there.is_none() {
        answered_rocks::made(own.key);
    }
    if is_refused(thing.is_some(), has_none, own.is_theirs, world_created::is_by_place(own.key)) {
        refuses(own.key);
    }
    if !has_told(own.key) {
        HAVE.add(own.key, 0);
    }
    crystals::is_brought(own.key);
    if let Some(rock) = thing.filter(|&thing| !is_own && is_rock(thing)) {
        hears_by_test(rock);
    }
    // Its owner's miners may still cut at it: there it stays as it is, but for one that ends now, and for one that the PC that told
    // it has just made (`answered_rocks`): that gets what the record says, as everywhere.
    let is_told = !is_own || there.is_none() || leave::is_dying(own.key);
    if let Some(rock) = thing.filter(|&thing| is_told && is_rock(thing)) {
        FILLED.fetch_add(takers::set_most(rock.offset(WARES), own.much).into(), Relaxed);
    }
    if own.area == 0
        && let Some(source) = thing.and_then(source_of)
    {
        source.offset(AREA).store_plain(0_u64); // on every PC, as it was told
    }
    // Its owner's PC and the others gave it a code of their own each. No record has room for one, so all make it of its key.
    if let Some(thing) = thing.filter(|&thing| launched::has_code(thing)) {
        thing
            .offset(ship::proposed::OBJECT_CODE)
            .store_plain::<[u8; numbers::SPELLED]>(numbers::by_key(own.key));
        count(&CODED);
    }
    salvage::keeps(thing.map_or(0, runtime_of));
    if ship != 0 {
        let sector = leave::here(own.zone).map_or(0, |zone| local::sector_key(zone.value()));
        offered::is_told(ship, own.key, sector, is_own);
    }
}

/// X4 makes the thing `own`, told in step `tick`, which gets its owner's name. None: its zone, its region, its area or its kind
/// is not here, or X4 has no room for it.
fn make(own: &Thing, tick: u64) -> Option<Address> {
    let zone = leave::here(own.zone).filter(|_| bays::is_zone(own.zone))?;
    let region = leave::here(own.region)?;
    let field = fields_of(region).nth(own.field as usize).filter(|field| !field.is_null())?;
    let area = match own.area {
        0 => 0,
        nth => runtime_of(trade::field([local::sector_key(zone.value()), u64::from(nth - 1)])?),
    };
    let kind = broken_off::kind_of(own.kind)?;
    let block = Block::new(own, area, now()?);
    let mut thing = Address::NULL;
    let to = Address::new(ptr::from_mut(&mut thing).expose_provenance());
    let x4s = image::address(MAKES.0).as_c_fn::<MakeFn>().expect("region_things: X4's own function");
    // A region is no player's.
    let word =
        if world_created::is_by_place(own.key) { strewn::word_of(own.key) } else { word_of(own, tick) };
    let name = if world_created::is_by_place(own.key) { own.key } else { 0 };
    let kept = strewn::kept(own.key);
    launched::quietly(Address::NULL, || {
        let x4s = || broken_off::made_as(kind, || _ = x4s(field, to, block.at(), zone, 0));
        let run = || strewn::brings_out(kept, x4s);
        strewn::as_rock(name, || launched::drawn(word, run));
    });
    let thing = Some(to.load_plain::<Address>()).filter(|thing| !thing.is_null())?;
    // The answer holds what it names, and so does the field's list.
    thing.offset(component::REFERENCE_COUNT).decrement_i32();
    count(&MADE);
    if !kind.is_null() {
        broken_off::into_region(thing, field, region);
    }
    let gives = if world_created::is_by_place(own.key) { world_created::name } else { world_created::adopt };
    let has_its_own = kept.is_some_and(|kept| strewn::is_out(kept, thing));
    if !has_its_own && !gives(runtime_of(thing), own.key) {
        count(&UNNAMED);
    }
    if name != 0 {
        crystals::made(thing, name);
    }
    if thing.offset(component::PARENT.offset).load_plain::<Address>().value() != zone.value() {
        count(&ASTRAY);
    }
    (0..own.holders).for_each(|_| salvage::hold(thing, true));
    if name != 0 {
        strewn::hurries(gate::tick());
    }
    Some(thing)
}

/// What becomes of a rock its owner has no longer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Off {
    /// Nothing: this PC works its place out, or every PC does.
    NotTold,
    /// It goes back into its field here, too.
    GoesBack,
    /// It ends here, too.
    Ends,
}

/// See `Off`: `who` works its place out, and X4 has it in the list of `home`; None: it is out of no region any more.
pub(super) const fn becomes(who: Decides, home: Option<Home>) -> Off {
    match (who, home) {
        (Decides::Elsewhere, Some(Home::Field)) => Off::GoesBack,
        (Decides::Elsewhere, _) => Off::Ends,
        _ => Off::NotTold,
    }
}

/// X4 puts the live `rock` back into its field, with what hangs on it, as where somebody looks on. False: it lies there still.
fn puts_back(rock: Address) -> bool {
    let field = |source: Address| source.offset(FIELD_OF).load_plain::<Address>();
    let field = source_of(rock).map(field).filter(|field| !field.is_null());
    let sector = leave::here(local::sector_key(rock.value()));
    let Some((field, sector)) = field.zip(sector) else {
        return false;
    };
    let is_there = cells_anew::has_cell(field, rock, reach::cluster_of(sector));
    let back = x4_field::proposed::function::REMOVE_OBJECT_EDC9A0.as_c_fn::<BackFn>();
    local::by_some(|| back(field, rock, is_there.into()));
    OFF_CELLS.fetch_add(is_there.into(), Relaxed);
    !strewn::lies(rock)
}

/// The owner of a sector has what is called `runtime` here no longer. True: it is a rock, and it ends here in this step.
fn carried_off(runtime: u64) -> bool {
    if !super::requested() {
        return false;
    }
    let Some(rock) = registry::find(runtime).map(Address::of).filter(|&own| is_rock(own)) else {
        return false;
    };
    let (who, home) = (decides(local::sector_key(rock.value())), in_fields::home(rock));
    if who == Decides::Elsewhere && home.is_some() && ARE_LEFT.load(Relaxed) {
        count(&OFF_STAYS);
        return false;
    }
    match becomes(who, home) {
        Off::NotTold => return false,
        Off::GoesBack => {
            let goes = puts_back(rock);
            count(if goes { &OFF_BACK } else { &OFF_STAYS });
            return goes;
        }
        Off::Ends => {}
    }
    // One that is dying already ends by that.
    if rock.offset(component::LIFECYCLE).load_plain::<u8>() == 0 {
        count(&OFF);
        leave::ends(rock, component::proposed::KILL_METHOD_REMOVED);
    }
    true
}

/// The same for `runtime` in a turn's list of what is gone, of which all were here when it was looked up: what is not by now, or
/// hangs on a rock that lies nowhere, hung on a rock of that list, and went with it.
fn goes(runtime: u64) -> bool {
    let went_along = || {
        let over = |own: Address| own.offset(component::PARENT.offset).load_plain::<Address>();
        let own = registry::find(runtime).map(Address::of);
        own.is_none_or(|own| hangs_on_a_rock(own) && !strewn::lies(over(own)))
    };
    carried_off(runtime) || super::requested() && went_along()
}

/// What C asks of a turn it takes in (session/own_snap/own_snap.h).
mod to_c {
    x4::c_api_function! { [] x4sown rock_gone(runtime: u64) -> i32 = i32::from(super::goes(runtime)) }
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_rg_done", &DONE),
        ("sown_rg_told", &TOLD),
        ("sown_rg_made", &MADE),
        ("sown_rg_short", &SHORT),
        ("sown_rg_gone", &GONE),
        ("sown_rg_unnamed", &UNNAMED),
        ("sown_rg_astray", &ASTRAY),
        ("sown_rg_over", &OVER),
        ("sown_rg_alone", &ALONE),
        ("sown_rg_waited", &LONGEST),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_rg_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_NEAR` row: the first is the same on every PC, the others are each PC's own.
pub(super) fn near_fields(row: &mut Row<'_>) {
    row.u64("sown_rg_questions", QUESTIONS.load(Relaxed));
    row.u64("sown_rg_answers", ANSWERS.load(Relaxed));
    row.u64("sown_rg_no_answers", NO_ANSWERS.load(Relaxed));
    row.u64("sown_rg_ends", ENDS.load(Relaxed));
    row.u64("sown_rg_ends_untold", ENDS_UNTOLD.load(Relaxed));
    row.u64("sown_rg_filled", FILLED.load(Relaxed));
}

/// The part of the `PERF_HANDS` row, each PC's own but for the last: above 0 what lets a thing be told that waits stands.
pub(super) fn player_fields(row: &mut Row<'_>) {
    row.u64("sown_rg_zones", ZONES.load(Relaxed));
    row.u64("sown_rg_kept", KEPT.load(Relaxed));
    row.u64("sown_rg_owners", OWNERS.load(Relaxed));
    row.u64("sown_rg_wrecks", WRECKS.load(Relaxed));
}

/// The part of the `PERF_NEWEST` row, each PC's own but for `sown_rg_gone_told`.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_rg_left", LEFT.load(Relaxed)).u64("sown_rg_left_there", LEFT_THERE.load(Relaxed));
    row.u64("sown_rg_left_full", LEFT_FULL.load(Relaxed));
    row.u64("sown_rg_bare", BARE.load(Relaxed));
    row.u64("sown_rg_off", OFF.load(Relaxed));
    row.u64("sown_rg_off_stays", OFF_STAYS.load(Relaxed));
    row.u64("sown_rg_off_back", OFF_BACK.load(Relaxed)).u64("sown_rg_off_cells", OFF_CELLS.load(Relaxed));
    row.u64("sown_rg_test_went", WENT.load(Relaxed));
    row.u64("sown_rg_zones_first", ZONES_FIRST.load(Relaxed));
    row.u64("sown_rg_gone_told", GONE_TOLD.load(Relaxed)).u64("sown_rg_unwatched", UNWATCHED.load(Relaxed));
}

/// The part of the `PERF_YOUNG` row: this PC's own, but for `sown_rg_off_there`.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_rg_at_once", AT_ONCE.load(Relaxed)).u64("sown_rg_on_rocks", ON_ROCKS.load(Relaxed));
    row.u64("sown_rg_off_there", OFF_THERE.load(Relaxed)).u64("sown_rg_there_full", THERE_FULL.load(Relaxed));
    row.u64("sown_rg_refused", REFUSALS.load(Relaxed)).u64("sown_rg_kept_out", KEPT_OUT.load(Relaxed));
    row.u64("sown_rg_ends_known", ENDS_KNOWN.load(Relaxed)).u64("sown_rg_ends_bare", ENDS_BARE.load(Relaxed));
    row.u64("sown_rg_stored", STORED.load(Relaxed));
}

/// The part of the `PERF_NEWER` row: each PC's own, but for `sown_rg_coded`. How many of those told came with a save, and
/// why the last one that stays this PC's alone could not be told, which one it is and for which ship.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_rg_saved", SAVED.load(Relaxed));
    row.u64("sown_rg_coded", CODED.load(Relaxed));
    row.u64("sown_rg_uncounted", UNCOUNTED.load(Relaxed));
    row.u64("sown_rg_lone", LONE.load(Relaxed));
    row.u64("sown_rg_why", WHY.load(Relaxed));
    let [first, sector] = FIRST.each_ref().map(|own| own.load(Relaxed));
    row.hex_u64("sown_rg_why_all", ALL_WHY.load(Relaxed));
    row.u64("sown_rg_why_first", first).hex_u64("sown_rg_last_in", sector);
    let [key, class, ship] = LAST.each_ref().map(|own| own.load(Relaxed));
    row.hex_u64("sown_rg_last", key).hex_u64("sown_rg_last_class", class).hex_u64("sown_rg_last_for", ship);
}
