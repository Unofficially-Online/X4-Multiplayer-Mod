//! Where the trade door stands in X4: at the entries of the functions every deal goes through, at the two places
//! where a transfer asks whether the ship is docked, and at the one where a script gives a slot a build (`built`),
//! ties it or ends it, where X4 looks for the dock of a new ship (`berths`), and where a script wants a ship of a
//! job made (`wanted`), has one begin (`job_ships`), orders one at a yard (`queued`), has a fleet put in order
//! (`fleets`), notes something about it (`job_notes`), puts somebody at a post (`crews`) or a crew aboard
//! (`people`); where a player's people learn something (`known`, `player_news`), and where factions (`relations`)
//! or people (`standing`) make friends or enemies; where a script's search goes through a zone (`searched`), and where
//! it writes a note at somebody (`wing_notes`) or into a table or list of the whole game (`shared_tables`), and where
//! the end of a pilot's scripts calls off the order they were at (`orders`) or lets go of what the ship tows (`tows`). Then
//! where X4's job engine puts a new ship (`job_places`), and where the drones of a deal set out, land or are lost (`air`),
//! where the body of a record goes (`given_back`), and where a dock lets go of the ship that flew out of it (`dock_lets_go`).
//! One page of ours near them: for each place a jump to our function, for each entry also X4's first instructions
//! with the way back. Put in once, when a sector first has an owner; the first 16 bytes of every entry are the same
//! on 9.00 and 634655.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use x4::data::logbook::proposed::function::ADD_ENTRY;
use x4::data::order_registry;
use x4::data::script_ask::proposed::function::COMPONENT;
use x4::facts::CFn;
use x4::hook::Code;
use x4::patch::{self, CodePage};
use x4::{Address, Cell, Row, image, mem};

use super::{air, deal, freights, lowered, refits, searches, stowed};
use crate::perf::sector_owner::orders::RemoveAllFn;
use crate::perf::sector_owner::share::TransformFn;
use crate::perf::sector_owner::{
    afoot, ahead, aimed, arrivals, attention, berths, built, called_off, choices, claims, closest, copied,
    crates_whole, crews, dock_lets_go, doings, drops, dug, exchange, explored, failed, fitted, fleets, found,
    given_back, gives, hulls, hurt, idles, indoors, jams, job_notes, job_places, job_ships, just_put,
    key_aboard, known, laid_out, landed, launched, loot, melts, missing, moves, near_words, newer, orders,
    ores, people, persons, pictures, player_news, player_spaces, pressed, props, purse, put_down, questions,
    queued, radars, relations, released, rooms, rooms_go, rounds, safe, scans, script_chairs, searched,
    seats, shared_tables, sights, skills, slot_places, spots, standing, stock, supplied, taken_in, takers,
    talk_lines, talks, tallies, tows, vacant, wanted, ways, welds, wing_notes, wings, workers, worn, wounds,
    yards,
};

/// The entries.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::perf::sector_owner) enum Site {
    /// A script makes a trade and the ship's order for it.
    Order,
    /// The station books it.
    Book,
    /// The ship's order about a trade is over: X4 ends what is left of the trade.
    End,
    /// A transfer starts.
    Start,
    /// The event that ends a trade arrives.
    Purge,
    /// A script books by hand,
    Reserve,
    /// or takes such a booking back.
    Unreserve,
    /// A script takes from a field: the whole action,
    Deplete,
    /// and in it the field.
    Yield,
    /// A miner tells a field that it comes,
    Claim,
    /// or that it no longer does.
    Unclaim,
    /// An order lets a ship join a leader's formation,
    Join,
    /// or gives a leader a wingman, and a formation if it has none (both: `wings`).
    Make,
    /// A script claims a ship,
    Commandeer,
    /// or lets it go,
    LetGo,
    /// and the question whether one may claim it (all three: `claims`).
    Free,
    /// A station asks which wares a build task needs (`yards`).
    Needs,
    /// A faction is to know an object,
    KnownObject,
    /// a space
    KnownSpace,
    /// or a person (all three: `known`).
    KnownPerson,
    /// What a faction thinks of another changes (`relations`).
    Relation,
    /// Somebody thinks otherwise of a faction for a while,
    Standing,
    /// or no longer (both: `standing`).
    StandingOver,
    /// A script says what a station sells, or no longer (from here on X4's whole actions: `doings`);
    TradeWare,
    /// opens or shuts a ship's shop;
    Offers,
    /// gives a part of a fleet a role;
    GroupRole,
    /// takes one that guards a place from it;
    GroupOver,
    /// has a ship follow its leader again;
    Reinstate,
    /// ties a ship that builds to a building site,
    Builder,
    /// or lets it go;
    NoBuilder,
    /// has a ship lay something out, which stays there (`laid_out`);
    LayOut,
    /// orders a new ship at a yard (`choices`).
    OrderShip,
    /// A script holds up a station's modules,
    Hack,
    /// or gives somebody another owner (both: `doings`).
    Owner,
    /// A module has melted a wreck down (`melts`).
    Melted,
    /// A script's search goes through a zone for ships,
    Ships,
    /// for ships by their real class
    RealShips,
    /// or for any object (all three: `searched`).
    Objects,
    /// A station makes its drones and missiles (`supplied`).
    Supplies,
    /// A script puts something into somebody's pockets or takes it out,
    Pockets,
    /// or money from one account to another (both: `doings`).
    Money,
    /// A ship picks something up (`loot`).
    Taken,
    /// X4's job engine or a script asks for the zone a ship of a job counts for,
    JobZone,
    /// or for its sector (both: `job_places`).
    JobSector,
    /// A script gives somebody an experience (`skills`).
    Learn,
    /// A script puts a ship under a false flag, or takes it off (`doings`).
    Cover,
    /// A script makes a wreck whole again (`doings`).
    Restore,
    /// A station takes drones or missiles apart (`supplied`).
    Apart,
    /// A ship's script opens a lock box (`doings`).
    LockBox,
    /// A script's search looks how near a player is to an object (`attention`).
    Fits,
    /// A player knows an object better from now on (`scans`).
    Found,
    /// A ship calls for help with a drone,
    Distress,
    /// or sends out a pod with a crew (both: `doings`).
    Pod,
    /// X4 makes a drone in the bay of a ship (`launched`).
    Launch,
    /// A leader says which place a part of its fleet is to guard,
    GuardPlace,
    /// and in which sector (both: `doings`).
    GuardSector,
    /// A script has what X4 made out of a region stay there, or no longer (`doings`).
    Stays,
    /// An animation of somebody starts (`persons`).
    Animate,
    /// X4 looks whether there is a way for somebody,
    Way,
    /// or how a lift stands (both: `ways`).
    Lift,
    /// A script's search asks whether an object is docked (`searched`),
    Docked,
    /// how much of its hull it has left,
    Hull,
    /// or of its shield (both: `hurt`).
    Shield,
    /// A script puts somebody into the crew of a ship or a station (`taken_in`).
    TakenIn,
    /// A script's search asks whether a ship may be claimed (`found`).
    Capturable,
    /// A search asks whether somebody can stand in a place of a station's module,
    Stands,
    /// or walk by it (both: `spots`).
    Walks,
    /// The orders of a ship are called off, all of them or those of a kind,
    AllOff,
    /// and it gets another true owner, which takes them away as well (both: `called_off`).
    NewOwner,
    /// A script raises the alarm on a ship or a station, or ends it (`doings`).
    Alarm,
    /// X4 looks whether a job is to have another ship (`job_places`).
    JobTry,
    /// A script looks for a place on the hull of something,
    Surface,
    /// or its search asks whether the collision shapes are there (both: `hulls`).
    Shapes,
    /// X4 puts who stands up on the floor there,
    Stand,
    /// or works out a word such as `player` for a script (both: `afoot`).
    Word,
    /// X4 chooses the drones for a deal,
    Drones,
    /// one of them brings a load, or an event brings all of it,
    Arrived,
    /// or a load is lost (all three: `air`).
    Lost,
    /// A script's search asks whether an object hangs in something, however deep,
    Within,
    /// or right on it (both: `searched`).
    Upon,
    /// A script puts wares into something's holds, or takes some out (`doings`).
    Cargo,
    /// A script destroys something (`doings`).
    Ends,
    /// X4 lets the body of a record go (`given_back`).
    BodyGoes,
    /// A ship picks up a crate of ammunition,
    TakenAmmo,
    /// what fills its shield,
    TakenShield,
    /// data,
    TakenData,
    /// or blueprints (all four: `crates_whole`).
    TakenBlueprints,
    /// Somebody has come to a coordination point: is it full,
    PointFull,
    /// a point is to release its ships by itself, or not,
    PointSwitch,
    /// an order is tied to one,
    PointJoins,
    /// or taken off (all four: `released`).
    PointLeaves,
    /// A script asks for the nearest cell of a sector that nobody has discovered (`explored`).
    NextCell,
    /// A script calls another one (`rounds`).
    Calls,
    /// Whether a gun of somebody aims at who was hit (`aimed`).
    Aims,
}

impl Site {
    /// Number of entries.
    const COUNT: usize = 94;

    /// Our function there; behind the entries those of `CALLS` and `TABLE_CALLS`.
    fn hook(index: usize) -> Code {
        [
            Code::of::<OrderFn>(super::on_order),
            Code::of::<BookFn>(super::on_book),
            Code::of::<EndFn>(super::on_end),
            Code::of::<StartFn>(super::on_start),
            Code::of::<PurgeFn>(super::on_purge),
            Code::of::<ReserveFn>(super::on_reserve),
            Code::of::<UnreserveFn>(super::on_unreserve),
            Code::of::<DepleteFn>(super::on_deplete),
            Code::of::<YieldFn>(super::on_yield),
            Code::of::<ClaimFn>(super::on_claim),
            Code::of::<ClaimFn>(super::on_unclaim),
            Code::of::<wings::OrderFn>(wings::on_join),
            Code::of::<wings::OrderFn>(wings::on_make),
            Code::of::<claims::ActFn>(claims::on_commandeer),
            Code::of::<claims::ActFn>(claims::on_let_go),
            Code::of::<claims::FreeFn>(claims::on_free),
            Code::of::<yards::NeedsFn>(yards::on_needs),
            Code::of::<known::LearnFn>(known::on_object),
            Code::of::<known::LearnFn>(known::on_space),
            Code::of::<known::LearnFn>(known::on_person),
            Code::of::<relations::AddFn>(relations::on_add),
            Code::of::<standing::SetFn>(standing::on_set),
            Code::of::<standing::OverFn>(standing::on_over),
            Code::of::<doings::ActFn>(doings::on_act::<0>),
            Code::of::<doings::ActFn>(doings::on_act::<1>),
            Code::of::<doings::ActFn>(doings::on_act::<2>),
            Code::of::<doings::ActFn>(doings::on_act::<3>),
            Code::of::<doings::ActFn>(doings::on_act::<4>),
            Code::of::<doings::ActFn>(doings::on_act::<5>),
            Code::of::<doings::ActFn>(doings::on_act::<6>),
            Code::of::<doings::ActFn>(doings::on_act::<7>),
            Code::of::<doings::ActFn>(choices::on_order),
            Code::of::<doings::ActFn>(doings::on_act::<8>),
            Code::of::<doings::ActFn>(doings::on_act::<9>),
            Code::of::<melts::MeltFn>(melts::on_melted),
            Code::of::<searched::WalkFn>(searched::on_walk::<0>),
            Code::of::<searched::WalkFn>(searched::on_walk::<1>),
            Code::of::<searched::WalkFn>(searched::on_walk::<2>),
            Code::of::<supplied::MakeFn>(supplied::on_make),
            Code::of::<doings::ActFn>(doings::on_act::<10>),
            Code::of::<doings::ActFn>(doings::on_act::<11>),
            Code::of::<loot::TakeFn>(loot::on_take),
            Code::of::<job_places::ZoneFn>(job_places::on_zone),
            Code::of::<job_places::ZoneFn>(job_places::on_sector),
            Code::of::<doings::ActFn>(skills::on_learn),
            Code::of::<doings::ActFn>(doings::on_act::<12>),
            Code::of::<doings::ActFn>(doings::on_act::<13>),
            Code::of::<supplied::ApartFn>(supplied::on_apart),
            Code::of::<doings::ActFn>(doings::on_act::<14>),
            Code::of::<attention::FitsFn>(attention::on_fits),
            Code::of::<scans::FoundFn>(scans::on_found),
            Code::of::<doings::ActFn>(doings::on_act::<15>),
            Code::of::<doings::ActFn>(doings::on_pod),
            Code::of::<launched::LaunchFn>(launched::on_launch),
            Code::of::<doings::ActFn>(doings::on_act::<16>),
            Code::of::<doings::ActFn>(doings::on_act::<17>),
            Code::of::<doings::ActFn>(doings::on_act::<18>),
            Code::of::<persons::StartFn>(persons::on_start),
            Code::of::<ways::WayFn>(ways::on_way),
            Code::of::<ways::LiftFn>(ways::on_lift),
            Code::of::<searched::FitsFn>(searched::on_docked),
            Code::of::<searched::FitsFn>(hurt::on_fits::<0>),
            Code::of::<searched::FitsFn>(hurt::on_fits::<1>),
            Code::of::<doings::ActFn>(taken_in::on_person),
            Code::of::<searched::FitsFn>(found::on_capturable),
            Code::of::<spots::HasFn>(spots::on_stands),
            Code::of::<spots::HasFn>(spots::on_walks),
            Code::of::<RemoveAllFn>(called_off::on_all),
            Code::of::<called_off::OwnerFn>(called_off::on_owner),
            Code::of::<doings::ActFn>(doings::on_act::<19>),
            Code::of::<job_places::TryFn>(job_places::on_try),
            Code::of::<doings::ActFn>(hulls::on_find),
            Code::of::<searched::FitsFn>(hulls::on_fits),
            Code::of::<afoot::StandFn>(afoot::on_stand),
            Code::of::<afoot::WordFn>(afoot::on_word),
            Code::of::<air::LaunchFn>(air::on_launch),
            Code::of::<freights::ArrivedFn>(air::on_arrived),
            Code::of::<air::LostFn>(air::on_lost),
            Code::of::<searched::FitsFn>(searched::on_within),
            Code::of::<searched::FitsFn>(searched::on_upon),
            Code::of::<doings::ActFn>(doings::on_act::<20>),
            Code::of::<doings::ActFn>(doings::on_act::<21>),
            Code::of::<unsafe extern "C" fn()>(given_back::x4sown_body_goes),
            Code::of::<loot::TakeFn>(crates_whole::on_take::<0>),
            Code::of::<loot::TakeFn>(crates_whole::on_take::<1>),
            Code::of::<loot::TakeFn>(crates_whole::on_take::<2>),
            Code::of::<loot::TakeFn>(crates_whole::on_take::<3>),
            Code::of::<released::FullFn>(released::on_full),
            Code::of::<released::SwitchFn>(released::on_switch),
            Code::of::<released::JoinFn>(released::on_join),
            Code::of::<released::LeaveFn>(released::on_leave),
            Code::of::<explored::SearchFn>(explored::on_search),
            Code::of::<rounds::CallFn>(rounds::on_call),
            Code::of::<aimed::AimsFn>(aimed::on_aims),
            Code::of::<DockedFn>(super::on_docked::<0>),
            Code::of::<DockedFn>(super::on_docked::<1>),
            Code::of::<DockedFn>(super::on_docked::<2>),
            Code::of::<built::BeginFn>(built::on_begin),
            Code::of::<yards::BackFn>(yards::on_abort),
            Code::of::<yards::BackFn>(yards::on_remove),
            Code::of::<yards::MakeFn>(yards::on_make),
            Code::of::<yards::FitFn>(yards::on_fit),
            Code::of::<yards::LevelFn>(yards::on_level),
            Code::of::<known::AskFn>(known::on_asked),
            Code::of::<player_news::LineFn>(player_news::on_line),
            Code::of::<berths::TieFn>(berths::on_tie),
            Code::of::<berths::CutFn>(berths::on_cut),
            Code::of::<berths::EndFn>(berths::on_end),
            Code::of::<berths::LookFn>(berths::on_look),
            Code::of::<berths::LookFn>(berths::on_look),
            Code::of::<job_ships::BeginFn>(job_ships::on_order),
            Code::of::<job_ships::BeginFn>(job_ships::on_begin),
            Code::of::<job_ships::AskFn>(job_ships::on_ask),
            Code::of::<job_notes::LifeFn>(job_notes::on_life),
            Code::of::<job_notes::NotesFn>(job_notes::on_notes),
            Code::of::<job_notes::SectorFn>(job_notes::on_sector),
            Code::of::<wanted::MakeFn>(wanted::on_make),
            Code::of::<wanted::FillFn>(wanted::on_fill),
            Code::of::<wanted::LacksFn>(wanted::on_lacks),
            Code::of::<wanted::LacksFn>(wanted::on_lacks),
            Code::of::<crews::PersonFn>(crews::on_person),
            Code::of::<crews::LookFn>(crews::on_look),
            Code::of::<crews::RadarFn>(crews::on_radar),
            Code::of::<people::CrewFn>(people::on_crew),
            Code::of::<drops::OnDropFn>(drops::on_drop),
            Code::of::<drops::OnDropFn>(drops::on_drop),
            Code::of::<drops::PocketsFn>(drops::on_pockets),
            Code::of::<drops::PocketsFn>(drops::on_pockets),
            Code::of::<exchange::GroupFn>(exchange::on_group),
            Code::of::<searches::SearchFn>(searches::on_search),
            Code::of::<searches::SearchFn>(searches::on_search),
            Code::of::<laid_out::MakeFn>(laid_out::on_make::<0>),
            Code::of::<laid_out::MakeFn>(laid_out::on_make::<1>),
            Code::of::<laid_out::MakeFn>(laid_out::on_make::<2>),
            Code::of::<laid_out::MakeFn>(laid_out::on_make::<3>),
            Code::of::<laid_out::MakeFn>(laid_out::on_make::<4>),
            Code::of::<safe::SafeFn>(laid_out::on_room),
            Code::of::<queued::QueueFn>(queued::on_queue),
            Code::of::<fleets::OrderFn>(fleets::on_order),
            Code::of::<worn::ShareFn>(worn::on_share),
            Code::of::<supplied::WishFn>(supplied::on_wish),
            Code::of::<wing_notes::WriteFn>(wing_notes::on_write),
            Code::of::<loot::PayFn>(loot::on_pay),
            Code::of::<safe::FindFn>(moves::on_find::<0>),
            Code::of::<safe::FindFn>(moves::on_find::<1>),
            Code::of::<safe::FindFn>(moves::on_find::<{ moves::SEARCH }>),
            Code::of::<missing::NoteFn>(missing::on_note),
            Code::of::<missing::NoteFn>(missing::on_note),
            Code::of::<shared_tables::FindFn>(shared_tables::on_find),
            Code::of::<shared_tables::ListFn>(shared_tables::on_list::<0x28, 0xb1>),
            Code::of::<shared_tables::AskFn>(shared_tables::on_ask::<0x38, 0xb1>),
            Code::of::<shared_tables::ListFn>(shared_tables::on_list::<0x28, 0x69>),
            Code::of::<shared_tables::AskFn>(shared_tables::on_ask::<0x38, 0x69>),
            Code::of::<shared_tables::AskFn>(shared_tables::on_ask::<0x28, 0>),
            Code::of::<shared_tables::AskFn>(shared_tables::on_ask::<0x28, 0>),
            Code::of::<shared_tables::AskFn>(shared_tables::on_ask::<0x28, 0>),
            Code::of::<shared_tables::AskFn>(shared_tables::on_ask::<0x28, 0>),
            Code::of::<shared_tables::InsertFn>(shared_tables::on_insert),
            Code::of::<shared_tables::AskFn>(shared_tables::on_clear),
            Code::of::<shared_tables::ListFn>(shared_tables::on_list::<0, 0>),
            Code::of::<shared_tables::ListFn>(shared_tables::on_list::<0, 0>),
            Code::of::<shared_tables::ListFn>(shared_tables::on_list::<0, 0>),
            Code::of::<shared_tables::ListFn>(shared_tables::on_list::<0, 0>),
            Code::of::<shared_tables::AskFn>(shared_tables::on_ask::<0, 0>),
            Code::of::<shared_tables::AskFn>(shared_tables::on_ask::<0, 0>),
            Code::of::<shared_tables::AskFn>(shared_tables::on_ask::<0, 0>),
            Code::of::<orders::CalledOffFn>(orders::on_called_off),
            Code::of::<tows::LetGoFn>(tows::on_let_go),
            Code::of::<job_places::DueFn>(job_places::on_due),
            Code::of::<TransformFn>(job_places::on_leader),
            Code::of::<job_places::DocksFn>(job_places::on_docks),
            Code::of::<job_places::DocksFn>(job_places::on_docks),
            Code::of::<job_places::DockFn>(job_places::on_dock),
            Code::of::<job_places::DockFn>(job_places::on_dock),
            Code::of::<safe::SafeFn>(safe::in_zone),
            Code::of::<gives::AnswerFn>(gives::on_answer),
            Code::of::<gives::AnswerFn>(gives::on_answer),
            Code::of::<hurt::ShareFn>(hurt::on_share),
            Code::of::<gives::AnswerFn>(exchange::on_out::<false>),
            Code::of::<gives::AnswerFn>(exchange::on_out::<true>),
            Code::of::<lowered::IsOfferFn>(lowered::on_lower),
            Code::of::<scans::BonusFn>(scans::on_bonus),
            Code::of::<scans::PriceFn>(scans::on_price),
            Code::of::<scans::CommissionFn>(scans::on_commission),
            Code::of::<scans::BlueprintFn>(scans::on_blueprint),
            Code::of::<scans::UnheardFn>(scans::on_unheard),
            Code::of::<scans::TakeOutFn>(scans::on_take_out),
            Code::of::<tallies::SearchFn>(tallies::on_count),
            Code::of::<known::AskFn>(persons::on_actor),
            Code::of::<persons::BeginFn>(persons::on_begin),
            Code::of::<persons::PutFn>(persons::on_put::<{ persons::SLOT }>),
            Code::of::<persons::PutFn>(persons::on_put::<{ persons::ROOM }>),
            Code::of::<persons::PutFn>(persons::on_put::<{ persons::ABOARD }>),
            Code::of::<persons::PutFn>(persons::on_put::<{ persons::POST }>),
            Code::of::<spots::ListFn>(spots::on_list::<{ spots::STANDS }>),
            Code::of::<spots::ListFn>(spots::on_list::<{ spots::STANDS }>),
            Code::of::<spots::ListFn>(spots::on_list::<{ spots::WALKS }>),
            Code::of::<spots::ListFn>(spots::on_list::<{ spots::WALKS }>),
            Code::of::<spots::FillFn>(spots::on_fill),
            Code::of::<spots::FillFn>(spots::on_fill),
            Code::of::<ways::BoundFn>(ways::on_bound::<{ ways::OF_ROOM }>),
            Code::of::<ways::BoundFn>(ways::on_bound::<{ ways::OF_OTHER }>),
            Code::of::<near_words::PlanFn>(near_words::on_plan),
            Code::of::<persons::FarFn>(persons::on_far),
            Code::of::<slot_places::PlaceFn>(slot_places::on_place),
            Code::of::<persons::TalkFn>(persons::on_talk),
            Code::of::<persons::CarryFn>(persons::on_carry),
            Code::of::<purse::OpenFn>(purse::on_open),
            Code::of::<purse::SumFn>(purse::on_need),
            Code::of::<purse::SumFn>(purse::on_has),
            Code::of::<purse::SettleFn>(purse::on_settle),
            Code::of::<purse::SettleFn>(purse::on_settle),
            Code::of::<purse::CloseFn>(purse::on_close_for),
            Code::of::<purse::CloseFn>(purse::on_close),
            Code::of::<purse::SumFn>(purse::on_look),
            Code::of::<purse::SumFn>(purse::on_look),
            Code::of::<purse::SumFn>(purse::on_look),
            Code::of::<known::AskFn>(welds::on_ship),
            Code::of::<welds::MakeFn>(welds::on_place),
            Code::of::<welds::MakeFn>(welds::on_turn),
            Code::of::<gives::AnswerFn>(welds::on_name),
            Code::of::<gives::AnswerFn>(welds::on_name),
            Code::of::<gives::AnswerFn>(welds::on_name),
            Code::of::<gives::AnswerFn>(welds::on_name),
            Code::of::<persons::PutFn>(persons::on_way),
            Code::of::<persons::WalkFn>(persons::on_walk),
            Code::of::<persons::WalkFn>(persons::on_walk),
            Code::of::<vacant::FilledFn>(vacant::on_filled),
            Code::of::<props::MakeFn>(props::on_make),
            Code::of::<props::TakeFn>(props::on_take),
            Code::of::<props::TakeFn>(props::on_take),
            Code::of::<dug::ListFn>(dug::on_wares),
            Code::of::<dug::ListFn>(dug::on_amounts),
            Code::of::<persons::PutFn>(seats::on_end),
            Code::of::<seats::LeaveFn>(seats::on_leave::<{ seats::PLACE }>),
            Code::of::<seats::LeaveFn>(seats::on_leave::<{ seats::CHAIR }>),
            Code::of::<stowed::StowFn>(stowed::on_stow),
            Code::of::<stowed::StowFn>(stowed::on_stow),
            Code::of::<stowed::StowFn>(stowed::on_stow),
            Code::of::<stowed::StowFn>(stowed::on_stow),
            Code::of::<stowed::StowFn>(stowed::on_stow),
            Code::of::<hurt::HullFn>(hurt::on_worth),
            Code::of::<hurt::HullFn>(hurt::on_worth),
            Code::of::<hurt::HullFn>(hurt::on_worth),
            Code::of::<sights::CopyFn>(sights::on_copy),
            Code::of::<sights::CopyOfFn>(sights::on_copy_of),
            Code::of::<sights::CopyFn>(sights::on_copy),
            Code::of::<landed::StandFn>(landed::on_stand),
            Code::of::<landed::PromisedFn>(landed::on_promised),
            Code::of::<berths::FreeFn>(landed::on_free),
            Code::of::<berths::FreeFn>(landed::on_station_free),
            Code::of::<berths::FreeFn>(landed::on_station_free),
            Code::of::<landed::LetInFn>(landed::on_let_in),
            Code::of::<arrivals::RoomFn>(arrivals::on_room),
            Code::of::<talks::StartFn>(talks::on_start),
            Code::of::<questions::EndFn>(questions::on_end),
            Code::of::<talk_lines::AddFn>(talk_lines::on_add),
            Code::of::<talk_lines::MoreFn>(talk_lines::on_more),
            Code::of::<jams::PostFn>(jams::on_change),
            Code::of::<pictures::ModelFn>(pictures::on_model),
            Code::of::<closest::ObjectFn>(closest::on_object),
            Code::of::<closest::CollectFn>(closest::on_collect),
            Code::of::<closest::CollectFn>(indoors::on_inside),
            Code::of::<closest::CollectFn>(indoors::on_inside),
            Code::of::<closest::CollectFn>(indoors::on_inside),
            Code::of::<safe::SafeFn>(safe::in_zone),
            Code::of::<safe::SafeFn>(safe::in_zone),
            Code::of::<copied::ZoneFn>(copied::on_zone),
            Code::of::<copied::ZoneFn>(copied::on_zone),
            Code::of::<copied::ZoneFn>(copied::on_zone),
            Code::of::<safe::FindFn>(put_down::on_find),
            Code::of::<safe::FindFn>(put_down::on_find),
            Code::of::<safe::FindFn>(put_down::on_find),
            Code::of::<safe::FindFn>(put_down::on_find),
            Code::of::<safe::FindFn>(put_down::on_find),
            Code::of::<safe::FindFn>(put_down::on_find),
            Code::of::<safe::FindFn>(put_down::on_find),
            Code::of::<safe::FindFn>(put_down::on_find),
            Code::of::<safe::FindFn>(put_down::on_find),
            Code::of::<safe::FindFn>(put_down::on_find),
            Code::of::<stock::HearsFn>(stock::on_hears),
            Code::of::<stock::RenewFn>(stock::on_around),
            Code::of::<fitted::ChoiceFn>(fitted::on_choice),
            Code::of::<fitted::FitFn>(fitted::on_fit),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<built::WholeFn>(idles::on_whole),
            Code::of::<idles::ChangeFn>(idles::on_change::<{ idles::MAKES[0] }>),
            Code::of::<idles::ChangeFn>(idles::on_change::<{ idles::MAKES[1] }>),
            Code::of::<idles::ChangeFn>(idles::on_change::<{ idles::MELTS[0] }>),
            Code::of::<idles::ChangeFn>(idles::on_change::<{ idles::MELTS[1] }>),
            Code::of::<idles::ChangeFn>(idles::on_change::<{ idles::BUILDS[0] }>),
            Code::of::<idles::ChangeFn>(idles::on_change::<{ idles::BUILDS[1] }>),
            Code::of::<pressed::PressFn>(pressed::on_press),
            Code::of::<air::MakeFn>(air::on_make),
            Code::of::<air::CancelFn>(air::on_cancel),
            Code::of::<air::CancelFn>(air::on_cancel),
            Code::of::<air::CancelFn>(air::on_cancel),
            Code::of::<air::CancelFn>(air::on_cancel),
            Code::of::<workers::GrowsFn>(workers::on_grows),
            Code::of::<built::LacksFn>(missing::on_look),
            Code::of::<built::LacksFn>(missing::on_look),
            Code::of::<failed::NoteFn>(failed::on_failed),
            Code::of::<player_spaces::SpaceFn>(player_spaces::on_zone),
            Code::of::<player_spaces::SpaceFn>(player_spaces::on_station),
            Code::of::<rooms::RoomsFn>(rooms::on_rooms),
            Code::of::<rooms::ShuffleFn>(rooms::on_shuffle),
            Code::of::<rooms::ShuffleFn>(rooms::on_shuffle),
            Code::of::<rooms::ShuffleFn>(rooms::on_shuffle),
            Code::of::<rooms::ShuffleFn>(rooms::on_shuffle),
            Code::of::<rooms::ShuffleFn>(rooms::on_shuffle),
            Code::of::<rooms::ShuffleFn>(rooms::on_shuffle),
            Code::of::<rooms::ShuffleFn>(rooms::on_shuffle),
            Code::of::<rooms::StoreFn>(rooms::on_store),
            Code::of::<rooms::StoreFn>(rooms::on_store),
            Code::of::<rooms::StoreFn>(rooms::on_store),
            Code::of::<rooms::StoreFn>(rooms::on_store),
            Code::of::<rooms::StoreFn>(rooms::on_store),
            Code::of::<just_put::PlaceFn>(just_put::on_place),
            Code::of::<just_put::PlaceFn>(just_put::on_place),
            Code::of::<just_put::PlaceFn>(just_put::on_place),
            Code::of::<just_put::PlaceFn>(just_put::on_place),
            Code::of::<just_put::PlaceFn>(just_put::on_place),
            Code::of::<just_put::PlaceFn>(just_put::on_place),
            Code::of::<just_put::PlaceFn>(just_put::on_place),
            Code::of::<just_put::PlaceFn>(just_put::on_place),
            Code::of::<just_put::PlaceFn>(just_put::on_place),
            Code::of::<just_put::PlaceFn>(just_put::on_place),
            Code::of::<just_put::SpeedFn>(just_put::on_speed),
            Code::of::<just_put::SpeedFn>(just_put::on_speed),
            Code::of::<just_put::SpeedFn>(just_put::on_speed),
            Code::of::<just_put::SpeedFn>(just_put::on_speed),
            Code::of::<just_put::SpeedFn>(just_put::on_speed),
            Code::of::<just_put::SpeedFn>(just_put::on_speed),
            Code::of::<just_put::SpeedFn>(just_put::on_speed),
            Code::of::<just_put::ShotFn>(just_put::on_ahead),
            Code::of::<just_put::ShotFn>(just_put::on_ahead),
            Code::of::<just_put::ShotFn>(just_put::on_shot),
            Code::of::<melts::LiesFn>(melts::on_lies),
            Code::of::<rooms_go::GoFn>(rooms_go::on_go),
            Code::of::<rooms_go::GoFn>(rooms_go::on_go),
            Code::of::<ores::NearestFn>(ores::on_nearest),
            Code::of::<key_aboard::GoFn>(key_aboard::on_go),
            Code::of::<script_chairs::TurnFn>(script_chairs::on_turn::<{ script_chairs::ON_BRIDGE }>),
            Code::of::<script_chairs::TurnFn>(script_chairs::on_turn::<{ script_chairs::IN_ROOM }>),
            Code::of::<dock_lets_go::GiveFn>(dock_lets_go::on_step),
            Code::of::<dock_lets_go::GiveFn>(dock_lets_go::on_ceased),
            Code::of::<dock_lets_go::PlaceFn>(dock_lets_go::on_place),
            Code::of::<dock_lets_go::PlaceFn>(dock_lets_go::on_place),
            Code::of::<dock_lets_go::ReadyFn>(dock_lets_go::on_alone),
            Code::of::<refits::PutFn>(refits::on_put),
            Code::of::<refits::GiveFn>(refits::on_give),
            Code::of::<loot::PutFn>(loot::on_put),
            Code::of::<job_places::KindFn>(job_places::on_way),
        ][index]
    }
}

/// The ship, the offer, the amount, the price, seven yes or no. The order made, or nothing.
pub(super) type OrderFn =
    extern "C" fn(Address, u64, u32, u64, usize, usize, usize, usize, usize, usize, usize) -> Address;
/// The station, the trade, the ship's runtime ID.
pub(super) type BookFn = extern "C" fn(Address, u64, u64);
/// The ship, the trade.
pub(super) type EndFn = extern "C" fn(Address, u64);
/// The object, where the reasons against go, where more goes, the trade, the other object, the amount, the price, renew
/// the offers, only ask, which reasons count. Whether it started.
pub(super) type StartFn =
    extern "C" fn(Address, Address, Address, u64, Address, u32, u64, u8, u8, Address) -> u8;
/// The object, the event's source, the time, the trade.
pub(super) type PurgeFn = extern "C" fn(Address, Address, usize, u64);
/// The station, the kinds, who books, the ware, the amount, for how long, in place of the old one, three marks.
pub(super) type ReserveFn = extern "C" fn(Address, Address, u64, Address, u32, f64, u8, u8, u8, u8);
/// The station, the kinds, who booked, the ware, the amount, three marks.
pub(super) type UnreserveFn = extern "C" fn(Address, Address, u64, Address, u32, u8, u8, u8);
/// The action, the script's state, its frame.
pub(super) type DepleteFn = extern "C" fn(usize, usize, usize, usize) -> usize;
/// The field, the amount asked for. What it gave.
pub(super) type YieldFn = extern "C" fn(Address, u32) -> u64;
/// The field, the ship.
pub(super) type ClaimFn = extern "C" fn(Address, Address);
/// Two objects and what X4 wants to know of their dock, the answer's place second. The answer.
pub(super) type DockedFn = extern "C" fn(Address, Address, Address, usize, usize, usize, usize) -> Address;

/// What is known of one entry: whole instructions without a relative operand are taken.
struct Spec {
    /// 9.00 entry.
    rva: u32,
    /// Offset of the instructions taken (5 and 9: behind X4's own test, which stays in place).
    offset: u32,
    /// Bytes taken.
    len: usize,
    /// SHA-256 of the entry's first 16 bytes.
    digest: &'static CStr,
}

/// The entries, in `Site` order.
const SPECS: [Spec; Site::COUNT] = [
    Spec {
        rva: 0x41_0cf0,
        offset: 0,
        len: 5,
        digest: c"efad2dad7b6eb3103e673c971db48d266c1a99da093c42dd1412a8c3268ad8e7",
    },
    Spec {
        rva: 0x41_2d40,
        offset: 9,
        len: 5,
        digest: c"7366056474ea2c840c4d17fa6a6239548e7d82a28de12ff3260e832ed4589fc0",
    },
    Spec {
        rva: 0x41_1e10,
        offset: 0,
        len: 5,
        digest: c"e60bc0f195cdfb5bdceee7a57cba744caf60efcdbff835911fb66eb15946246c",
    },
    Spec {
        rva: 0x40_bac0,
        offset: 0,
        len: 7,
        digest: c"56ed55bbc110f4e2da4446e35fd39241fe4c7ed8a06c8723201b609038011694",
    },
    Spec {
        rva: 0x40_fc20,
        offset: 9,
        len: 5,
        digest: c"59a7a3a507439883d71a950e79ccdd1fdaddc55df57515ce0457e46db87598af",
    },
    Spec {
        rva: 0x41_28c0,
        offset: 9,
        len: 7,
        digest: c"895fc1c515670ffed52d1a720190febc524346dd615fecbc4f7bd3d1828bbc83",
    },
    Spec {
        rva: 0x41_3060,
        offset: 0,
        len: 5,
        digest: c"654b0e2b7c68cf099c1573c74f331d196869f3cf0b472db09e3a14908d3e55ea",
    },
    Spec {
        rva: 0xbf_6970,
        offset: 0,
        len: 7,
        digest: c"1c634eb197eea93f1c2c099bf8f033c39400d6a7d6e60d773c7eb361d5281a1f",
    },
    Spec {
        rva: 0x78_12a0,
        offset: 0,
        len: 6,
        digest: c"d9ead1425c1d70e54da80c907c5a06be1679ecbcddf5376950cf0150a4f68ebf",
    },
    Spec {
        rva: 0x78_1300,
        offset: 0,
        len: 5,
        digest: c"cd77c506aa3417d8c78c9341d59d3ec6e6a766dc376059807f7c9823f0886941",
    },
    Spec {
        rva: 0x78_15b0,
        offset: 0,
        len: 5,
        digest: c"597dad8f170d3c0f4b19675926ad15db433e20fdbb6e46445a65563ea665d0da",
    },
    Spec {
        rva: 0xe9_7dd0,
        offset: 0,
        len: 5,
        digest: c"38988c497d6eac4467aa6af6ef077d7760a5bf7864b9a6d873f451a0fb8370d5",
    },
    Spec {
        rva: 0xe9_7a70,
        offset: 0,
        len: 5,
        digest: c"e83d15388f5f71ff5c0995d50c753902e03e272b3240210e2708dff37d120657",
    },
    Spec {
        rva: 0x6e_4fc0,
        offset: 0,
        len: 5,
        digest: c"a351b2b53e9bf06364eed2f6b73fe9baf51a38ebbce7bf96d7b941b8ba612059",
    },
    Spec {
        rva: 0x7d_b2f0,
        offset: 0,
        len: 6,
        digest: c"5bb8acbae6d6a2ebd4bf552dbc2132f8ad16bbbf6426f97fdbcc390bb4ab1442",
    },
    Spec {
        rva: 0x7d_b270,
        offset: 0,
        len: 6,
        digest: c"8f4005a12e62ea26c6f79e2806e52397dfc0f0ed8c7c56e93c84b7a1e822d1e7",
    },
    Spec {
        rva: 0x43_b560,
        offset: 9,
        len: 5,
        digest: c"a9a3a70eb81e7d0dc18bd52c073c56fa7a4b520fc776938acfe3fdd576e51f5a",
    },
    Spec {
        rva: 0x6d_3df0,
        offset: 0,
        len: 5,
        digest: c"e35305931da317644d5969f91dae5fc2a7ca563af2955e91e9d236b70c671b7c",
    },
    Spec {
        rva: 0x7e_d860,
        offset: 0,
        len: 5,
        digest: c"e35305931da317644d5969f91dae5fc2a7ca563af2955e91e9d236b70c671b7c",
    },
    Spec {
        rva: 0x55_4fa0,
        offset: 0,
        len: 5,
        digest: c"e35305931da317644d5969f91dae5fc2a7ca563af2955e91e9d236b70c671b7c",
    },
    Spec {
        rva: 0x9d_a850,
        offset: 5,
        len: 5,
        digest: c"f92f65b0875416b25df500df1a3af57bfd41f8a8ef8fd1d92c41d6079db42fc2",
    },
    Spec {
        rva: 0x55_63c0,
        offset: 9,
        len: 7,
        digest: c"dc9bf851298fe779cc5f7029594f8747add17915f2a2f5cb39a7656631f69233",
    },
    Spec {
        rva: 0x55_66f0,
        offset: 9,
        len: 7,
        digest: c"93f566d966f800707cc79a3b4a954c710a3543313e261ac802dd861ed2bdaa6f",
    },
    Spec {
        rva: 0xbf_b2c0,
        offset: 0,
        len: 5,
        digest: c"a62576bb795bb54d543f7766f0f631f886cd602cf35bfacc4152ba0d022b37fa",
    },
    Spec {
        rva: 0xc3_2260,
        offset: 0,
        len: 6,
        digest: c"fc98856163cc0e479bc8060b216ef0da23cf724e2c7a82d459368826b8f0382f",
    },
    Spec {
        rva: 0xbd_6280,
        offset: 0,
        len: 5,
        digest: c"9c6661f600f5d39d5805718b5babf580c4c832477462e3b3b77c55876baea33a",
    },
    Spec {
        rva: 0xbd_6430,
        offset: 0,
        len: 5,
        digest: c"e4317ac293505d578fbf1122106737fd74d731caf0c8f0c069c8efe230f80306",
    },
    Spec {
        rva: 0xbd_6cc0,
        offset: 0,
        len: 5,
        digest: c"b3db61db4b15886c55a4ad20441d862adf078c58f6740916e283f13f699962b1",
    },
    Spec {
        rva: 0xb9_36a0,
        offset: 0,
        len: 5,
        digest: c"e20dfca1c9cc912f1c47eee9cb9be71accc0545354ca639c1d464da931a2ec37",
    },
    Spec {
        rva: 0xb9_3880,
        offset: 0,
        len: 5,
        digest: c"36582cc2f38870fa802e61b80595760e27014b4077f5a107e424d8baccc4b55f",
    },
    Spec {
        rva: 0xc2_e510,
        offset: 0,
        len: 5,
        digest: c"df215d9ac1ac169c81c801a38fcc707a57116f008fc1edb3775f7023fdda0000",
    },
    Spec {
        rva: 0xb9_3e00,
        offset: 0,
        len: 7,
        digest: c"1c634eb197eea93f1c2c099bf8f033c39400d6a7d6e60d773c7eb361d5281a1f",
    },
    Spec {
        rva: 0xbd_87e0,
        offset: 0,
        len: 7,
        digest: c"c55da0ac0c5feba7a6e164f3b961eb53490fb11403a58cb1a0dbdde2f8d41500",
    },
    Spec {
        rva: 0xbb_d860,
        offset: 0,
        len: 7,
        digest: c"52dec34d5f191fdb7199117441cf4081699bcf2d7193c7c965e12c07decb9bb0",
    },
    Spec {
        rva: 0x57_73c0,
        offset: 0,
        len: 5,
        digest: c"2ef545848bf4048ceca30906d95bd3f22bf9a77448e73ee510dcefb39f5d8f42",
    },
    Spec {
        rva: 0x83_84b0,
        offset: 0,
        len: 5,
        digest: c"910387d611f5f9c79f433b80b3e779542995d6b5cc399da69b3b45f860bce871",
    },
    Spec {
        rva: 0x83_8600,
        offset: 0,
        len: 5,
        digest: c"910387d611f5f9c79f433b80b3e779542995d6b5cc399da69b3b45f860bce871",
    },
    Spec {
        rva: 0x83_9480,
        offset: 0,
        len: 5,
        digest: c"910387d611f5f9c79f433b80b3e779542995d6b5cc399da69b3b45f860bce871",
    },
    Spec {
        rva: 0x42_b900,
        offset: 0,
        len: 5,
        digest: c"f386f95925e3467ca37d8bb7591a753ec82ef9b065342bb810744b866bf0a4a1",
    },
    Spec {
        rva: 0xbf_aaf0,
        offset: 0,
        len: 5,
        digest: c"36582cc2f38870fa802e61b80595760e27014b4077f5a107e424d8baccc4b55f",
    },
    Spec {
        rva: 0xc0_24d0,
        offset: 0,
        len: 5,
        digest: c"0a8b346ff1b2343b6f2d79ab7b3f771fae1428718991c57aa453aa1d12a32d41",
    },
    Spec {
        rva: 0x3c_e170,
        offset: 0,
        len: 5,
        digest: c"f386f95925e3467ca37d8bb7591a753ec82ef9b065342bb810744b866bf0a4a1",
    },
    Spec {
        // Three pushes of two bytes each. With five of them the third pushed RBP, and the caller had RBP in R13 afterwards.
        rva: 0x7d_b890,
        offset: 0,
        len: 6,
        digest: c"14505f68e65f38bfd7a873db955b14d8a0b45793cacc2b66f79b2748c2ea38db",
    },
    Spec {
        rva: 0x7d_b790,
        offset: 0,
        len: 5,
        digest: c"d2bbcc9da303e79429068e26d6b89cf8848a64f0aa618b83076d5864cd71830f",
    },
    Spec {
        rva: 0xc1_1690,
        offset: 0,
        len: 7,
        digest: c"4220a6d708fb23cf717f4f6019772f9f4386930a5d10c477b59e8e215254277c",
    },
    Spec {
        rva: 0xbb_db10,
        offset: 0,
        len: 5,
        digest: c"2168650ba38f0ad6e846815f5913e06faf0afa1e6539d86c7c0c86bd8aca4435",
    },
    Spec {
        rva: 0xbc_7ba0,
        offset: 0,
        len: 7,
        digest: c"8029522d60616850f5174ed0f6c8858e77d599de161d812534a9dc026dc00dc3",
    },
    Spec {
        rva: 0x42_c720,
        offset: 0,
        len: 7,
        digest: c"5b9b29870ce509c64837d92b8c6a7b272e5c945bf117612186959417f78d535b",
    },
    Spec {
        rva: 0xbb_d710,
        offset: 0,
        len: 5,
        digest: c"d87b4f45c8f6f9853a3d8c5b1d2959146362dfc28d29d26eb1d6626021f93cee",
    },
    Spec {
        rva: 0x99_57b0,
        offset: 0,
        len: 7,
        digest: c"b97d6867d8ba63e0eb8825aa8a5a6a16346730b20153efd074d052ed433e5e20",
    },
    Spec {
        rva: 0x72_a5d0,
        offset: 0,
        len: 5,
        digest: c"8f6987fe6d6ef423a7fd6f9c408838e873c656402969f7fa18dd7b816471dcef",
    },
    Spec {
        rva: 0xc2_eef0,
        offset: 0,
        len: 5,
        digest: c"77fc7a5ef65dc0f4739157a8a698f10a46bb4d58b0663e7583c9721504753a7f",
    },
    Spec {
        rva: 0xc2_eb80,
        offset: 0,
        len: 5,
        digest: c"3be07478f78dbe1724cf735894d47ba5001ba2342f9e805a7f5cfab55b1db69b",
    },
    Spec {
        rva: 0x41_9aa0,
        offset: 0,
        len: 6,
        digest: c"19d76165e16bc9d960ed6855fe5358a8eb50652f4e75c73884115bb359383896",
    },
    Spec {
        rva: 0xbd_6680,
        offset: 0,
        len: 5,
        digest: c"c8dedb5dc640726bfc0478a1d1300d98134be21cd19403915b1a7fd29d83bd31",
    },
    Spec {
        rva: 0xbd_6830,
        offset: 0,
        len: 5,
        digest: c"721c0927c59ad38e98c4d19ef86ceb4251b46f6aa2f5c6c6750255855d113528",
    },
    Spec {
        rva: 0xbc_64b0,
        offset: 0,
        len: 5,
        digest: c"1d312493aca52642e7b369dbc9b977f442982c9fbeedd082bffe05a0854fc9a9",
    },
    Spec {
        rva: 0x37_da20,
        offset: 0,
        len: 5,
        digest: c"612cb22a310368bde102343c8d77d81b41db7b48723a2c4fabd1c6292fe65270",
    },
    Spec {
        rva: 0x6c_1b10,
        offset: 0,
        len: 5,
        digest: c"dfde51f0465e410fdaaae402862fa2fd69805ad37fc9ff214b0b06357fd9fcb5",
    },
    Spec {
        rva: 0x75_5d50,
        offset: 0,
        len: 5,
        digest: c"65b0e00e9c540fcedb6e539c8d03aa095caf0188766d430d9e7c2a164d50ec41",
    },
    Spec {
        rva: 0x79_a630,
        offset: 0,
        len: 5,
        digest: c"75862074f004d21bedc0287a7d7e9097074e9088c48d3c6fdb0fac3988d36779",
    },
    Spec {
        rva: 0x51_4b10,
        offset: 0,
        len: 5,
        digest: c"75862074f004d21bedc0287a7d7e9097074e9088c48d3c6fdb0fac3988d36779",
    },
    Spec {
        rva: 0x51_4cb0,
        offset: 0,
        len: 5,
        digest: c"63505132b787d26f970cad1587d8f0457ba48f6633b05d44100c24440d38951a",
    },
    Spec {
        rva: 0xbe_e250,
        offset: 0,
        len: 5,
        digest: c"df215d9ac1ac169c81c801a38fcc707a57116f008fc1edb3775f7023fdda0000",
    },
    Spec {
        rva: 0x58_a6a0,
        offset: 0,
        len: 5,
        digest: c"75862074f004d21bedc0287a7d7e9097074e9088c48d3c6fdb0fac3988d36779",
    },
    Spec {
        rva: 0x6b_2bc0,
        offset: 0,
        len: 6,
        digest: c"04fe457fb2b6b796e1da8cef48b22cc82ee5eb0e990d7929e7170f3dc2ca5fd4",
    },
    Spec {
        rva: 0x6b_2c10,
        offset: 0,
        len: 6,
        digest: c"04fe457fb2b6b796e1da8cef48b22cc82ee5eb0e990d7929e7170f3dc2ca5fd4",
    },
    Spec {
        rva: 0x46_3d10,
        offset: 0,
        len: 5,
        digest: c"442a19659fe9096de3a84e01a789d0005ab6710232eaa0a6a807ab732a813780",
    },
    Spec {
        rva: 0x44_d150,
        offset: 0,
        len: 7,
        digest: c"cdb6d5347c85ed13263ece3c81a0e34c8edafc90f247589bf3a8d7ef53802ef8",
    },
    Spec {
        rva: 0xbc_f550,
        offset: 0,
        len: 5,
        digest: c"690e05abbf5b862f2d7e159bc5592fa40b3dadfb1485e1dc41f876a1df1d4086",
    },
    Spec {
        rva: 0xf0_3e40,
        offset: 0,
        len: 7,
        digest: c"983533c0799b4ca747101ebc49a67b431234ef13970c9945570e130ba8750485",
    },
    Spec {
        rva: 0xbd_e7e0,
        offset: 0,
        len: 7,
        digest: c"1c634eb197eea93f1c2c099bf8f033c39400d6a7d6e60d773c7eb361d5281a1f",
    },
    Spec {
        rva: 0x79_5cd0,
        offset: 0,
        len: 5,
        digest: c"75862074f004d21bedc0287a7d7e9097074e9088c48d3c6fdb0fac3988d36779",
    },
    Spec {
        rva: 0xd8_28f0,
        offset: 0,
        len: 6,
        digest: c"fc9800b666e8e0fe5072b994173a6edaf636184db43c3a9519ded43c7f93e2f0",
    },
    Spec {
        rva: 0xcd_5910,
        offset: 0,
        len: 7,
        digest: c"30216306b0b1efad3b5a30f0d115d0cbfdbd7c3c0b4725aafb7bd9c1b38511bf",
    },
    Spec {
        rva: 0x82_c650,
        offset: 0,
        len: 7,
        digest: c"a8b2fea33e2d9b72caa80ea0b2358ce81c5d741c3dddc813eb92c5fa7f1ed550",
    },
    Spec {
        // Behind X4's test whether the event is its own, as with the next one.
        rva: 0x40_e810,
        offset: 9,
        len: 7,
        digest: c"f7d6541feebb1f08c059e4d2ce1755281540f02cfd6101ee9a949ce2bb0dff47",
    },
    Spec {
        rva: 0x40_ef90,
        offset: 9,
        len: 6,
        digest: c"1622e3eef8b90957ada53bf899bd61153a6cd7295f9cd64503210cfab4141dd9",
    },
    Spec {
        rva: 0x99_3fa0,
        offset: 0,
        len: 5,
        digest: c"c4bcfa2628935934b04a3e59b6bada3ddb26ca115ca88407331027669f747869",
    },
    Spec {
        rva: 0x99_3db0,
        offset: 0,
        len: 7,
        digest: c"b86c1a7eb1540df160b4989c5f03bb5ea7f593dce590b468e4c3909bd825fae5",
    },
    Spec {
        rva: 0xbf_8cb0,
        offset: 0,
        len: 5,
        digest: c"0a8b346ff1b2343b6f2d79ab7b3f771fae1428718991c57aa453aa1d12a32d41",
    },
    Spec {
        rva: 0xbc_77f0,
        offset: 0,
        len: 5,
        digest: c"df215d9ac1ac169c81c801a38fcc707a57116f008fc1edb3775f7023fdda0000",
    },
    Spec {
        rva: 0x0b_eb20,
        offset: 0,
        len: 5,
        digest: c"fc65c25030149c1c535a802db8e2c93c9ce78afad90deb7f67f55c762476023e",
    },
    Spec {
        rva: 0x3c_d040,
        offset: 0,
        len: 5,
        digest: c"d7e72d34de2d4e41fbf6aa30c54fb82151336a3d1e83edb0943894a667c1e8e8",
    },
    Spec {
        rva: 0x3c_c2a0,
        offset: 0,
        len: 5,
        digest: c"629e9c3f0e9fb642c395d0383b2dc974a06c2315bc6d19262f5987f09cb2924b",
    },
    Spec {
        rva: 0x3d_0800,
        offset: 9,
        len: 5,
        digest: c"9ea204bef958072292c8a0dce45fe33b79b912ad7f2dafc2e883b8757adc3f22",
    },
    Spec {
        rva: 0x3c_f6c0,
        offset: 9,
        len: 5,
        digest: c"7e64069d2537c0a9f40d3626ada927556c7a77174b878b2be4f79c65eacf8881",
    },
    Spec {
        rva: 0x108_50a0,
        offset: 0,
        len: 5,
        digest: c"b817a795804cf22c0e8d819ecbf42448b69fbf42d774b744cddf5b9873f7bc88",
    },
    Spec {
        rva: 0x108_4f20,
        offset: 0,
        len: 5,
        digest: c"080dbbdfaab51ad52435070aae6fcefd59101cd9345dc51adccc809531ee2bed",
    },
    Spec {
        rva: 0x108_5350,
        offset: 0,
        len: 5,
        digest: c"d23c2e216550883693f4a0825ab82089a8594a53d7c1f15f53422c09de48415b",
    },
    Spec {
        rva: 0x108_5540,
        offset: 0,
        len: 5,
        digest: c"25c910e813e83fa9cfe334203f4e5af7411bf1ab4ece7184b6d02542f6612d5c",
    },
    Spec {
        rva: 0x10b_5bc0,
        offset: 0,
        len: 7,
        digest: c"ad8271c9679f975dd818aabb897e36600fca5f2ff4bd004a22f3ccd0ff8763ce",
    },
    Spec {
        rva: 0x106_eca0,
        offset: 0,
        len: 5,
        digest: c"a2609886e6da0f23f1a37ae455e4eef376ad58fe62f536d076f8809823b85659",
    },
    Spec {
        rva: 0x4f_1a10,
        offset: 0,
        len: 5,
        digest: c"f1f17cc6edd7b3ab5df04fcaab63021602d697af79d4f78c6b029e14d03f97f9",
    },
];

/// X4's question whether two objects are docked.
const DOCKED: u32 = 0x3d_8cd0;
/// The calls we stand in (9.00), with what they call: the three of `DOCKED` inside `Site::Start`, then those of a script's
/// actions, of each function the only one, but for the logbook, which has other writers (`player_news`). Two of a slot's are
/// jumps, the last thing the action does. Then the two where X4 looks for the dock of a ship it makes: a new one, and one
/// that was there. Then what a script does with a ship of a job, two jumps and a question for a ship, and its three that
/// note something about one. At last the two where a script has ships made, and two that look what a fleet lacks: for the
/// second of those, and for a script. Behind them where a script has somebody made for a post, where X4 looks up who, where
/// a script gives an object its radar, where it gives a ship the crew it was ordered with, the two where it throws
/// wares out of one, the two where it empties somebody's pockets, and where it names what the crates go
/// into. Two are where a script looks for offers, of sellers and of buyers, five where X4 makes what a ship lays out,
/// and one where it looks for room for that beside the ship. Then
/// where a script orders a ship at a yard, and where it has a fleet put in order, a jump. Then where X4 asks how worn a
/// module is, to count what it makes, and where it asks what a station wants for its drones and missiles, where a script
/// writes a note at somebody, and where a ship gets the money it picks up. Then three where a move looks for the zone it
/// goes to, and where the search for its way does. Two are where X4 notes since when a waiting build lacks its wares: when
/// it is asked for a price or for a station's shortages, and when a script asks what that build needs. Behind these the
/// calls of `shared_tables`, the one with which the end of a script tells that its order was called off, the one with which
/// a script lets go of what its ship tows (`tows`), and the seven where X4's job engine puts a new ship (`job_places`). Then
/// where a script hears whether a yard was given its task (`gives`), a ship's things and to take it apart, and the one where
/// a slot asks how much of that comes back (`hurt`), the two where it hears which wares it threw out and how much of them
/// (`exchange`), and where it lowers a deal (`lowered`). At last the four where a leak gives a player something, and the two
/// where the wares of a station the player has gone too far from vanish (`scans`). Then where a mission's condition counts
/// what is in a place (`tallies`). Then two where a script looks up whose animation it wants, and where it has it begin at
/// once, and the four where it puts somebody somewhere (`persons`). Then the four where a search copies the free places of a
/// station's module, and the two where X4 fills them (`spots`). Then the two where a script asks who is on the way to a
/// place (`ways`), and the one where it looks for a place on a floor (`near_words`). Then where it asks how far something is
/// from something else, which may be somebody, where it asks whether somebody is near enough to speak to the player, and where
/// it sends somebody through a transporter (all three: `persons`). Then ten
/// about the account a ship trades with (`purse`): three where X4 opens and fills it for an order, two where it looks at the
/// end of a trade what is too much, two, one a jump, where a script does away with it, and three where X4 looks whether a
/// deal can be paid. The last seven are the action that looks where somebody can weld a ship (`welds`): where it asks which
/// one, makes values of the place and of the turn, and names both, with what it has found or with nothing. Behind them the
/// one where somebody without a body is at the end of their way at once, and the two where somebody walks there (`persons`),
/// and the one where X4 counts who is at a place (`vacant`). Then where X4 makes the small rooms and things at a dock, and
/// the two where it takes them away (`props`). Then the two where a search lists what is in a hold (`dug`). Then where X4
/// puts somebody into a room whose walk is over, and the two where it takes a place and a chair from whom it has put into
/// one (`seats`). Then the five where a ship takes something aboard beside a player: a rock its script collects, one it
/// touches, a crate, and two for what a drone brings (`stowed`). Then the three where X4 asks how much hull a part of a ship
/// or station, a ship, or any other thing has left, to say what it is worth (`hurt`). Then the two where a condition counts
/// whom a radar sees, and the one where a script takes them (`sights`). Last, the two where a script asks a dock which ships
/// stand on it, and whom it is promised to, the one where its search asks whether a dock is free, and the two where X4 looks
/// for one of a station's that suits a ship, and where a script's ship asks to be let in (`landed`). And the one
/// where a teleport looks for the room it ends in (`arrivals`). And the one where a script begins a talk (`talks`)
/// and the one where it ends a call (`questions`), and the two where it adds a line to a talk (`talk_lines`).
/// Then where a station's level of traffic has changed (`jams`), and where X4 throws which ship a picture of the small traffic
/// shows (`pictures`). Then two in the action that looks for what is closest to a ship: where it asks to which one, and
/// where it lists what is in that one's zone (`closest`). Then the three where a script's search goes through all that hangs
/// on something (`indoors`): in one it goes into everything, in the other two not into things of one class, and in the last
/// it does not find those either. Then the two where X4 tries a place for a station out of its
/// list of the galaxy's first ones, which a script has built again (`safe`). Then three where it asks, for the way of a
/// trade's drones, which zone an end of it is in: the first, that one again, and the other (`copied`). Then ten where
/// it looks for the zone something new is to stand in (`put_down`): a factory, an object, a ship, a station, a lockbox, a
/// leak, a waiting ship of a job, the two for the galaxy's first ones, and a player's plot. Then where a player
/// hears of the station around them, and where X4 renews its offers (`stock`). Then two where it fits out a ship of the small
/// traffic by its job: what goes aboard, and that it goes there (`fitted`). Then seventeen about modules that break (`idles`):
/// eleven where X4 asks whether one is whole, the two that bring a station's wares up to date, the one that makes its offers, the one
/// that asks whether a slot builds, the two at a module that is finished, the one with which X4 lists the working modules of
/// a station for whatever it wants of them, the one that says when a station's next build is due, the one behind a module's
/// work, and the two where a player and a script let one go on; and where a change of the hull stops one or lets it go on,
/// two each for those that make wares, that melt scrap, both jumps, and for the slots of those that build. Then the one where
/// a module presses a cube (`pressed`). Then five about a deal's drones (`air`): where X4 makes their traffic, and the four
/// where it has nobody left to bring the rest and calls the deal off. Then where the people of a station grow (`workers`).
/// Then the two where a look whether a slot can go on notes what the slot lacks (`missing`). Then where a script says that
/// an order has failed (`failed`). Then the two of X4's words for the zone and the station a player is in (`player_spaces`).
/// The last thirteen are about the rooms a search for a place goes through (`rooms`): where X4 has collected those of a ship,
/// the seven where it shuffles such a list, and the five where a script gets the places found. Behind those of `just_put`
/// the one where X4 works out what a station is short of and looks for the wreck in one of its modules (`melts`). Then
/// the two where X4 takes the rooms out of a ship or station nobody is near any longer (`rooms_go`). Then where a miner's
/// script gets the nearest rock with ore (`ores`). And the one where the undock key takes a player on foot aboard
/// (`key_aboard`). And the two where a script has X4 turn a chair (`script_chairs`). The last two are where a refit gives back
/// half of what it takes off: a station's modules and a docked ship (`refits`).
pub(super) const CALLS: [(u32, u32); 266] = [
    (0x40_c11b, DOCKED),
    (0x40_c1fb, DOCKED),
    (0x40_c256, DOCKED),
    (0xb9_b471, built::BEGIN),
    (0xb9_dbde, yards::ABORT),
    (0xb9_ae69, yards::REMOVE),
    (0xc2_958d, yards::MAKE),
    (0xc2_a921, yards::FIT),
    (0xc2_b23b, yards::LEVEL),
    (0xbd_d356, COMPONENT.rva),
    (0xb7_f7cc, ADD_ENTRY.rva),
    (0xb9_d6be, berths::TIE),
    (0xb9_d790, berths::CUT),
    (0xb9_daf0, berths::END),
    (0x39_4099, berths::LOOK),
    (0x39_4229, berths::LOOK),
    (0xbb_f150, job_ships::ORDER),
    (0xbb_f161, job_ships::BEGIN),
    (0xbc_16f1, job_ships::ASK),
    (0xbb_f57d, job_notes::LIFE),
    (0xbb_f2cf, job_notes::NOTES),
    (0xbb_f2e3, job_notes::SECTOR),
    (0xbc_13d1, wanted::MAKE),
    (0xbc_34db, wanted::FILL),
    (0xef_e6c4, wanted::LACKS),
    (0xbb_fd2f, wanted::LACKS),
    (0xbe_cb89, crews::PERSON),
    (0xc7_7769, crews::LOOK),
    (0xc1_b0af, crews::RADAR),
    (0xb9_9f6d, people::CREW),
    (0xbb_c3a8, drops::DROP),
    (0xbb_c413, drops::DROP),
    (0xbb_c2c3, drops::POCKETS),
    (0x55_a95e, drops::POCKETS),
    (0xbb_c432, exchange::FIND),
    (0xb8_fd22, searches::SEARCH),
    (0xb9_0009, searches::SEARCH),
    (0xc2_e6b0, laid_out::MAKERS[0]),
    (0xc2_e705, laid_out::MAKERS[1]),
    (0xc2_e75a, laid_out::MAKERS[2]),
    (0xc2_e7af, laid_out::MAKERS[3]),
    (0xc2_e805, laid_out::MAKERS[4]),
    (0x41_a3f4, safe::ROOM),
    (0xb9_47fc, queued::QUEUE),
    (0xbb_ffd9, fleets::ORDER),
    (0x76_084a, worn::SHARE),
    (0x40_7deb, supplied::WISH),
    (0xcc_6859, wing_notes::WRITE),
    (0xbc_75d4, loot::PAY),
    (0x109_c6a0, moves::FIND),
    (0x109_d79f, moves::FIND),
    (0x5c_ae24, moves::FIND),
    (0x44_05b4, missing::NOTE),
    (0x43_b059, missing::NOTE),
    (0xcd_732a, shared_tables::FIND),
    (0xbe_57fa, shared_tables::LIST),
    (0xbe_5810, shared_tables::ASK),
    (0xbe_5df8, shared_tables::LIST),
    (0xbe_5e10, shared_tables::ASK),
    (0xbe_6192, shared_tables::ASK),
    (0xbe_6411, shared_tables::ASK),
    (0xbe_69fc, shared_tables::ASK),
    (0xbe_73f1, shared_tables::ASK),
    (0xc5_b46f, shared_tables::INSERT),
    (0xbe_8d78, shared_tables::ASK),
    (0xd2_a64f, shared_tables::LIST),
    (0xd2_a7cf, shared_tables::LIST),
    (0xd2_a995, shared_tables::LIST),
    (0xd2_abbc, shared_tables::LIST),
    (0xbf_84cf, shared_tables::ASK),
    (0xc0_f695, shared_tables::ASK),
    (0xc1_038d, shared_tables::ASK),
    (0x106_7246, orders::CALLED_OFF),
    (0xc3_98ae, tows::LET_GO),
    (0xf0_589c, job_places::DUE),
    (0xf0_6051, job_places::PLACE),
    (0xf0_5fda, job_places::DOCKS),
    (0xf0_61ac, job_places::DOCKS),
    (0xf0_d0a3, job_places::DOCK),
    (0xf0_dcdb, job_places::DOCK),
    (0xf0_e17d, safe::ROOM),
    (0xb9_80f3, gives::ANSWER),
    (0xb9_528a, gives::ANSWER),
    (0x51_e28e, hurt::SHARE),
    (0xbb_c749, exchange::ANSWER),
    (0xbb_c767, exchange::ANSWER),
    (0xc0_673a, lowered::IS_OFFER),
    (0x71_e7c6, scans::BONUS),
    (0x71_e845, scans::PRICE),
    (0x71_e896, scans::COMMISSION),
    (0x71_e8ba, scans::BLUEPRINT),
    (0x71_d114, scans::UNHEARD),
    (0x71_d11c, scans::TAKE_OUT),
    (0xc4_f43b, tallies::SEARCH),
    (0xc0_1047, persons::WHO),
    (0xc0_18f1, persons::BEGIN),
    (0xbe_9721, persons::SLOT),
    (0xbe_9a9a, persons::ROOM),
    (0xbe_9b4f, persons::ABOARD),
    (0xbe_bdee, persons::POST),
    (0x6b_0ced, spots::STANDS),
    (0x6b_18f4, spots::STANDS),
    (0x6b_1e1e, spots::WALKS),
    (0x6b_2870, spots::WALKS),
    (0x80_e7af, spots::FILL),
    (0x80_e7df, spots::FILL),
    (0xcf_aac4, ways::OF_ROOM),
    (0xcf_aafe, ways::OF_OTHER),
    (0xb8_5163, near_words::PLAN),
    (0xcf_253f, persons::FAR),
    (0xcf_26dd, slot_places::PLACE),
    (0xcf_a20f, persons::TALK),
    (0xbe_b825, persons::CARRY),
    (0x41_1275, purse::OPEN),
    (0x41_16e1, purse::NEED),
    (0x41_16ec, purse::HAS),
    (0x41_20f8, purse::SETTLE),
    (0x40_fd71, purse::SETTLE),
    (0xbf_df18, purse::CLOSE_FOR),
    (0xbf_df22, purse::CLOSE),
    (0xc0_6698, purse::HAS),
    (0x3f_e797, purse::HAS),
    (0x3f_e7b2, purse::HAS),
    (0xbe_a1f3, welds::SHIP),
    (0xbe_a981, welds::PLACE),
    (0xbe_ad7b, welds::TURN),
    (0xbe_a996, welds::ANSWER),
    (0xbe_a79e, welds::ANSWER),
    (0xbe_ad93, welds::ANSWER),
    (0xbe_a7ba, welds::ANSWER),
    (0xbf_fa83, persons::SLOT),
    (0xbf_f8e4, persons::WALK),
    (0xbf_fb3f, persons::WALK),
    (0x3d_60ea, vacant::FILLED),
    (0x80_ee6c, props::MAKE),
    (0x3f_785f, props::TAKE),
    (0x3f_7926, props::TAKE),
    (0x3e_e66e, dug::WARES),
    (0x3e_e481, dug::AMOUNTS),
    (0x6c_28fd, persons::ROOM),
    (0x6c_6238, seats::PLACE),
    (0x6c_6240, seats::CHAIR),
    (0xbb_cd27, stowed::STOW),
    (0x36_e67f, stowed::STOW),
    (0x3c_e298, stowed::STOW),
    (0x7d_40e7, stowed::STOW),
    (0x7d_431b, stowed::STOW),
    (0x4f_750a, hurt::HULL),
    (0x4f_81b8, hurt::HULL),
    (0x6e_2bf8, hurt::HULL),
    (0xc4_f953, sights::COPY),
    (0xc4_fa49, sights::COPY_OF),
    (0xb8_d210, sights::COPY),
    (0xd0_2cb2, landed::STAND),
    (0xd0_2d2b, landed::PROMISED),
    (0x58_580d, berths::FREE),
    (0x53_393d, berths::FREE),
    (0x53_3ded, berths::FREE),
    (0xbb_04e7, landed::LET_IN),
    (0x71_5b5a, arrivals::ROOM),
    (0xbc_7105, talks::START),
    (0x10d_3ac6, questions::END),
    (0xbf_2a62, talk_lines::ADD),
    (0xbf_2a6b, talk_lines::MORE),
    (0x41_a244, jams::POST),
    (0xf0_6586, pictures::MODEL),
    (0xb8_8249, closest::OBJECT),
    (0xb8_836d, closest::COLLECT),
    (0xc5_ee25, closest::COLLECT),
    (0xc5_ef22, closest::COLLECT),
    (0xc5_f027, closest::COLLECT),
    (0x5d_23a9, safe::ROOM),
    (0x5d_26a3, safe::ROOM),
    (0x8a_240c, copied::ZONE),
    (0x8a_242e, copied::ZONE),
    (0x8a_2449, copied::ZONE),
    (0xb9_ebca, moves::FIND),
    (0xb9_fe89, moves::FIND),
    (0xba_1f65, moves::FIND),
    (0xba_3561, moves::FIND),
    (0xba_91b4, moves::FIND),
    (0xba_a923, moves::FIND),
    (0xbc_295b, moves::FIND),
    (0x5d_2aca, moves::FIND),
    (0x5d_2fdf, moves::FIND),
    (0x1d_a6a7, moves::FIND),
    (0x70_4e46, stock::HEARS),
    (0x70_4e53, RENEW),
    (0xf0_6987, fitted::CHOICE),
    (0xf0_69cc, fitted::FIT),
    (0x41_ad63, built::WHOLE),
    (0x41_b0cd, built::WHOLE),
    (0x41_fec5, built::WHOLE),
    (0x38_c2ae, built::WHOLE),
    (0x76_0024, built::WHOLE),
    (0x3a_0a71, built::WHOLE),
    (0x58_91fd, built::WHOLE),
    (0x42_827b, built::WHOLE),
    (0x76_5414, built::WHOLE),
    (0x1b_52b9, built::WHOLE),
    (0xc3_2a8d, built::WHOLE),
    (0x76_5623, idles::MAKES[0]),
    (0x76_56fa, idles::MAKES[1]),
    (0x57_bf94, idles::MELTS[0]),
    (0x57_c01b, idles::MELTS[1]),
    (0x3a_627f, idles::BUILDS[0]),
    (0x3a_640c, idles::BUILDS[1]),
    (0x58_012b, pressed::PRESS),
    (0x40_c82a, air::MAKE),
    (0x82_cc4d, air::CANCEL),
    (0x89_f5ac, air::CANCEL),
    (0x89_f5fd, air::CANCEL),
    (0x8a_d104, air::CANCEL),
    (0x43_25b6, workers::GROWS),
    (0x38_e71b, built::LACKS),
    (0x38_e830, built::LACKS),
    (0xbb_9062, failed::NOTE),
    (0xcd_b061, player_spaces::ZONE),
    (0xcd_afe3, player_spaces::STATION),
    (0x45_14bb, rooms::ROOMS),
    (0x45_2810, rooms::SHUFFLE),
    (0x45_29d8, rooms::SHUFFLE),
    (0x6b_0f4a, rooms::SHUFFLE),
    (0x6b_2060, rooms::SHUFFLE),
    (0x6b_9463, rooms::SHUFFLE),
    (0x6b_9ec4, rooms::SHUFFLE),
    (0x80_f28b, rooms::SHUFFLE),
    (0xb8_21ed, rooms::STORE),
    (0xb8_2cc6, rooms::STORE),
    (0xb8_4814, rooms::STORE),
    (0xb8_5a6d, rooms::STORE),
    (0xb8_661b, rooms::STORE),
    (0x7e_7222, just_put::PLACE),
    (0x7e_76e9, just_put::PLACE),
    (0x7e_7a4f, just_put::PLACE),
    (0x7e_7d5d, just_put::PLACE),
    (0x7e_7f4f, just_put::PLACE),
    (0x7e_7fb5, just_put::PLACE),
    (0x7e_82de, just_put::PLACE),
    (0x7e_8470, just_put::PLACE),
    (0x60_6a96, just_put::PLACE),
    (0xd5_34c8, just_put::PLACE),
    (0x7e_73b8, just_put::SPEED),
    (0x7e_77be, just_put::SPEED),
    (0x7e_9fc1, just_put::SPEED),
    (0x7e_a133, just_put::SPEED),
    (0x7e_a308, just_put::SPEED),
    (0x81_8098, just_put::SPEED),
    (0xd5_34e7, just_put::SPEED),
    (0x60_6ad4, just_put::SHOT),
    (0x7e_79de, just_put::SHOT),
    (0x81_8831, just_put::SHOT),
    (0x42_cd21, melts::LIES),
    (0x46_42c1, rooms_go::GO),
    (0x4d_5097, rooms_go::GO),
    (0xbf_64df, ores::NEAREST),
    (0x71_b609, key_aboard::GO),
    (0xbc_fb26, script_chairs::ON_BRIDGE),
    (0xbc_fb54, script_chairs::IN_ROOM),
    (0x53_4595, dock_lets_go::GIVE),
    (0x53_48e3, dock_lets_go::GIVE),
    (0x54_436f, dock_lets_go::PLACE),
    (0x54_44a7, dock_lets_go::PLACE),
    (0x53_451c, dock_lets_go::READY),
    (0x3a_5227, refits::PUT),
    (0x38_ffa3, refits::GIVE),
];
/// The calls through the table of an object's kind, and where in that table: the wares of a crate go into pockets; and is
/// the zone of a leader a highway?
const TABLE_CALLS: [(u32, usize); 2] = [(0x3c_e933, loot::PUT), (0xf0_46eb, job_places::KIND)];
/// How such a call begins, `call [rax + ..]`, and its bytes.
const TABLE_CALL: ([u8; 2], usize) = ([0xff, 0x90], 6);
/// Does nothing: behind our call, which is one byte shorter.
const NOTHING: u8 = 0x90;
/// X4's renewal of a station's offers. Its entry has another owner (presentation/ui/replay/ui_lazy), who asks us.
const RENEW: u32 = 0x40_79e0;
/// The first byte of a jump: what that owner puts there, and what an action of X4's ends with.
const JUMP: u8 = 0xe9;

/// Places we write to.
const PLACES: usize = Site::COUNT + CALLS.len() + TABLE_CALLS.len();
/// Spacing of the places on the page.
const STRIDE: u32 = 64;
/// Distance from the jump to our function to X4's first instructions.
const BACK: u32 = 16;

/// Bytes of our page: X4's process has no smaller piece of its address space to give than twice that.
const ROOM: usize = 32768;
const _: () = assert!(PLACES * STRIDE as usize <= ROOM, "a larger page, please");
/// Our page.
type Page = CodePage<ROOM>;
/// Bytes taken or written.
type Head = [u8; 8];

/// One place, ready to be exchanged.
#[derive(Clone, Copy)]
struct Place {
    /// 9.00 address of the bytes.
    rva: u32,
    /// How many.
    len: usize,
    /// X4's.
    original: Head,
    /// Ours.
    own: Head,
}

/// The page and the places that lead to it.
#[derive(Clone, Copy)]
struct Ready {
    /// Never written again once a call can reach it.
    page: Page,
    /// The entries in `Site` order, then `CALLS`, then `TABLE_CALLS`.
    places: [Place; PLACES],
}

/// Prepared once.
static READY: Cell<Option<Ready>> = Cell::new(None);
/// Our bytes stand in X4.
static IN_PLACE: AtomicBool = AtomicBool::new(false);
/// The 9.00 address of the place that did not go in at the last try, `NONE`, `PAGE` or `FREEZE`.
static LEFT_OUT: AtomicU32 = AtomicU32::new(NONE);
/// All went in, or it was not tried.
const NONE: u32 = 0;
/// Nothing was prepared.
const PAGE: u32 = 1;
/// The other threads did not stand still.
const FREEZE: u32 = 2;

/// `bytes` with ours in front, which lead from `at` to `to`; None: too far.
fn lead(at: Address, to: Address, call: bool, bytes: &Head, len: usize) -> Option<Head> {
    let rel = patch::rel32(at, to);
    i32::try_from(rel).ok()?;
    let mut own = *bytes;
    own[..5].copy_from_slice(&if call { patch::call_bytes(rel) } else { patch::jump_bytes(rel) });
    own[5..len].fill(if call { NOTHING } else { 0xcc });
    Some(own)
}

/// X4's bytes at each place, all checked: rva, how many, the bytes, whether it is a call. None: another build, or
/// somebody else's.
fn originals() -> Option<[(u32, usize, Head, bool); PLACES]> {
    let mut all = [(0, 0, [0u8; 8], false); PLACES];
    let (entries, calls) = all.split_at_mut(Site::COUNT);
    let (calls, table_calls) = calls.split_at_mut(CALLS.len());
    for (to, spec) in entries.iter_mut().zip(&SPECS) {
        if !image::mapped(spec.rva) || image::address(spec.rva).value() & 15 != 0 {
            return None;
        }
        let bytes = image::address(spec.rva).read::<[u8; 16]>()?;
        if !mem::hash_ok(&bytes, spec.digest) {
            return None;
        }
        let from = spec.offset as usize;
        let mut head = [0; 8];
        head[..spec.len].copy_from_slice(bytes.get(from..from + spec.len)?);
        *to = (spec.rva + spec.offset, spec.len, head, false);
    }
    for (to, (rva, called)) in calls.iter_mut().zip(CALLS) {
        if !image::mapped(rva) || !image::mapped(called) {
            return None;
        }
        let is_call = image::address(rva).read::<u8>()? != JUMP;
        let head = lead(image::address(rva), image::address(called), is_call, &[0; 8], 5)?;
        if image::address(rva).read::<[u8; 5]>()? != head[..5] {
            return None;
        }
        *to = (rva, 5, head, is_call);
    }
    for (to, (rva, at)) in table_calls.iter_mut().zip(TABLE_CALLS) {
        let (begins, len) = TABLE_CALL;
        let mut head = [0; 8];
        head[..2].copy_from_slice(&begins);
        head[2..len].copy_from_slice(&(at as u32).to_le_bytes());
        if !image::mapped(rva) || image::address(rva).read::<[u8; 6]>()? != head[..len] {
            return None;
        }
        *to = (rva, len, head, true);
    }
    Some(all)
}

/// Check every place and build the page.
fn prepare() -> Option<Ready> {
    let mut functions = deal::CALLED
        .iter()
        .chain([&wings::REMOVE, &standing::LEADS, &laid_out::GIVE, &laid_out::CHOOSE])
        .chain(&ahead::CALLED)
        .chain(&melts::CALLED)
        .chain(&vacant::CALLED)
        .chain(&props::CALLED)
        .chain(&people::CALLED)
        .chain(&hurt::CALLED)
        .chain(&skills::CALLED)
        .chain(&taken_in::CALLED)
        .chain(&found::CALLED)
        .chain(&newer::CALLED)
        .chain(&takers::CALLED)
        .chain(&purse::CALLED)
        .chain(&landed::CALLED)
        .chain(&dock_lets_go::CALLED)
        .chain(&radars::CALLED)
        .chain(&air::CALLED)
        .chain(&wounds::CALLED);
    let called = functions.all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    });
    if !called || !image::mapped(RENEW) || !image::mapped(order_registry::global::INSTANCE.rva) {
        return None;
    }
    let all = originals()?;
    let own = |page: Page, i: usize| {
        let (rva, len, bytes, call) = all[i];
        lead(image::address(rva), page.address_at(i as u32 * STRIDE)?, call, &bytes, len)
    };
    let page = Page::near(&order_registry::proposed::function::LOOKUP, |page| {
        (0..PLACES).all(|i| own(page, i).is_some())
    })?;
    let mut places = [Place { rva: 0, len: 0, original: [0; 8], own: [0; 8] }; PLACES];
    for (i, (place, (rva, len, original, _))) in places.iter_mut().zip(all).enumerate() {
        *place = Place { rva, len, original, own: own(page, i)? };
    }
    let written = page.write(|w| {
        places.iter().enumerate().all(|(i, place)| {
            let at = i as u32 * STRIDE;
            w.jump(at, Site::hook(i))
                && (i >= Site::COUNT
                    || w.trampoline(
                        at + BACK,
                        &place.original[..place.len],
                        image::address(place.rva).offset(place.len),
                    ))
        })
    });
    written.then_some(Ready { page, places })
}

/// Our bytes stand in X4: a function with one of the entries no longer looks like X4's own.
pub(in crate::perf::sector_owner) fn stand() -> bool {
    IN_PLACE.load(Relaxed)
}

/// Every place is X4's own and the page is there. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    if READY.get().is_none() {
        READY.set(prepare());
    }
    READY.get().is_some()
}

/// Our bytes into every place, or into none, on the frame thread, with the other threads stopped.
pub(super) fn install() -> bool {
    if IN_PLACE.load(Relaxed) {
        return true;
    }
    let left_out = |place| {
        LEFT_OUT.store(place, Relaxed);
        false
    };
    if image::address(RENEW).read::<u8>() != Some(JUMP) {
        return left_out(RENEW);
    }
    let Some(ready) = READY.get() else {
        return left_out(PAGE);
    };
    let Some(frozen) = patch::freeze() else {
        return left_out(FREEZE);
    };
    // Some calls lie across two of the 16-byte blocks that one exchange can write.
    let swap = |place: &Place, from: &Head, to: &Head| {
        patch::cas_bytes(place.rva, &from[..place.len], &to[..place.len])
    };
    let done = ready.places.iter().take_while(|place| swap(place, &place.original, &place.own)).count();
    if done < PLACES {
        for place in &ready.places[..done] {
            swap(place, &place.own, &place.original);
        }
    }
    frozen.thaw();
    IN_PLACE.store(done == PLACES, Relaxed);
    LEFT_OUT.store(ready.places.get(done).map_or(NONE, |place| place.rva), Relaxed);
    done == PLACES
}

/// The part of the BACKGROUND row: the place that did not go in, when there is one.
pub(super) fn fields(row: &mut Row<'_>) {
    match LEFT_OUT.load(Relaxed) {
        NONE => {}
        PAGE => _ = row.text("sown_td_place", "page"),
        FREEZE => _ = row.text("sown_td_place", "freeze"),
        rva => _ = row.hex("sown_td_place", rva),
    }
}

/// X4's own function behind the entry `site`.
pub(in crate::perf::sector_owner) fn original<F: CFn>(site: Site) -> F {
    let page = READY.get().expect("trade: the page").page;
    let at = page.address_at(site as u32 * STRIDE + BACK);
    at.and_then(Address::as_c_fn::<F>).expect("trade: X4's own function")
}

/// X4's own answer whether two objects are docked.
pub(super) fn docked() -> DockedFn {
    image::address(DOCKED).as_c_fn::<DockedFn>().expect("trade: X4's docks")
}

/// X4's renewal of a station's offers, through its entry's owner.
pub(in crate::perf::sector_owner) fn renew(station: Address, now: bool) {
    let renew = image::address(RENEW).as_c_fn::<stock::RenewFn>().expect("trade: X4's offers");
    renew(station, u64::from(now), 0, 0);
}
