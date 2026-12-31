//! What the yard of a player's company builds is what THAT company has the blueprints for, on every PC and for whoever asks.
//! X4 looks into blueprints at a yard of its one player faction alone. Any other yard counts as one of X4's own companies: it
//! builds what the ware list names its owner for. No list names a player's company, and for such an owner X4 takes the list of
//! some other company, drawn by lot at each question. So player 2 was shown ships of one company at player 1's wharf and engines
//! of the next, and could order nothing (row 334); at the yards of players 2 to 8 X4's own companies were offered the same.
//! A yard keeps its list of parts until something changes, too: on the PC whose player looked first it was another one.
//! Behind the doors X4's player faction is the yard's company for the length of the question, and X4's player shows that
//! company's library: what X4 does at player 1's yard in player 1's own menus. Both go back when X4 is done. Work beside the
//! scripts that reads either is waited for first, as when a player's scope opens (`pipe_path::before_scope`).
//! Who asks may name the buyer. X4 goes by blueprints only when that is its player faction; the menu's lists name nobody or
//! the yard's owner, but a preset names the company of the player who looks. It found no part at another company's wharf, and
//! the page took no order (row 334). A buyer from a company of players counts as the yard's own company here; one of X4's
//! companies stays the buyer it is.
//! In one shared company every yard of the players is X4's player's, and nothing changes. What a buyer pays, and whether the
//! two are at war, is asked elsewhere, and stays X4's.
//! A company can be without a library: its player is away, or the session's first steps have not made that player yet. Such a
//! company knows nothing, and its yards keep no list until it does: X4 makes a list anew only behind an order.
//! A yard keeps the average of the wares its ships need as well, and offers to buy by it; without ships it keeps none, and
//! wants other amounts. So behind a Continue the wharf of player 2, asked before the company had its library, wanted twice the
//! hull parts, but not on the PC where a page had asked beside the load. A step alone makes the average now, in the name of
//! the yard's company and with its library. Before the first step everything the yards keep is out of date once more, whatever
//! a page asked for while the world was loading.
//! `yards=` in COMPANY_ACCOUNTS: questions answered so in a step (the same on every PC), in a player's menus or while the world
//! loads (each PC's own), those that came on another thread, lists left for later in a step (the same on every PC; a menu's
//! count as its own), and yards of players 2 to 8 that had an average before the first step (0 on every PC).
use x4::data::{container, universe};
use x4::hook::Code;
use x4::patch::{Door, Doors};
use x4::{Address, AtomicI64, AtomicU32, Ordering, Row, gate, image};

use super::{c_api, offers_sum};
use crate::perf::pipe_path;
use crate::players::factions::faction_present;
use crate::players::factions::research_owner::{self, Library, NO_LIBRARY};

/// (container, list, buyer, by blueprints, five choices, a set of kinds, empty first).
type Ships = extern "C" fn(Address, u64, Address, u64, u64, u64, u64, u64, u64, u64) -> u64;
/// (container, list, buyer, by blueprints, a kind left out, empty first).
type Parts = extern "C" fn(Address, u64, Address, u64, u64, u64) -> u64;
/// (container, macro, buyer, by blueprints) -> a byte.
type Builds = extern "C" fn(Address, u64, Address, u64) -> u64;
/// (container, also when nothing has changed, -).
type Renew = extern "C" fn(Address, u64, u64) -> u64;
/// (container).
type Average = extern "C" fn(Address) -> u64;

/// The players of a session, at most.
const PLAYERS: u32 = 8;

/// The doors at X4's functions.
static DOORS: Doors<5> = Doors::untaken();
/// Questions answered in the name of the yard's company in a step,
static STEPS: AtomicI64 = AtomicI64::new(0);
/// in a player's menus,
static MENUS: AtomicI64 = AtomicI64::new(0);
/// those that came on another thread,
static ELSEWHERE: AtomicI64 = AtomicI64::new(0);
/// and a yard's own list left as it is in a step, until the question comes again.
static LATER: AtomicI64 = AtomicI64::new(0);
/// Yards of the players' companies but player 1's that had an average already when the first step began: 0 on every PC, since
/// nobody can make one before.
static EARLY: AtomicI64 = AtomicI64::new(0);
/// 1: no step has begun since the doors were taken.
static FRESH: AtomicU32 = AtomicU32::new(0);

/// What this needs of X4.
trait X4 {
    /// Whose the yard is.
    fn owner(&self, yard: Address) -> Address;
    /// It bears the name of a company of players 2 to 8, here or away.
    fn is_named_so(&self, company: Address) -> bool;
    /// Player 1's company, whatever X4's player faction is now.
    fn first(&self) -> Address;
    /// X4's player faction now.
    fn faction(&self) -> Address;
    /// From now on it is this one.
    fn set_faction(&self, company: Address);
    /// The player whose library X4 reads,
    fn reader(&self) -> Address;
    /// and the one who holds that company's library now; null: nobody does.
    fn holder(&self, company: Address) -> Address;
    /// These two change libraries.
    fn exchange(&self, a: Address, b: Address);
    /// This one's library and `other` change places.
    fn exchange_with(&self, player: Address, other: &mut Library);
    /// X4's player faction may change here for a moment: the frame thread, with nothing left that runs beside it.
    fn is_alone(&self) -> bool;
    /// A player's menus ask, on one PC.
    fn is_menu(&self) -> bool;
    /// The world is loading, and no step has run.
    fn is_loading(&self) -> bool;
    /// X4 makes the list of the yard's ships anew at the next question.
    fn is_list_due(&self, yard: Address) -> bool;
    fn set_list_due(&self, yard: Address);
}

/// It is the company of players, here or away. In the menus of players 2 to 8 their company and player 1's bear each other's
/// names, so theirs does not say it there: X4's player faction of the moment is one, whatever its name.
fn is_players(x4: &impl X4, company: Address) -> bool {
    company == x4.faction() || company == x4.first() || x4.is_named_so(company)
}

/// The same in the game, for what a yard is paid (`delivery`).
pub(super) fn is_a_players(company: Address) -> bool {
    is_players(&Game, company)
}

/// `ask` X4 about `yard` in the name of the company that owns it; it is told whether that made a difference. `is_kept`: X4
/// keeps the answer in the yard, so there is none before it can be the right one.
fn in_its_name(x4: &impl X4, yard: Address, is_kept: bool, ask: impl FnOnce(bool) -> u64) -> u64 {
    let (company, now) = (x4.owner(yard), x4.faction());
    if company.is_null() || now.is_null() || company == now || !is_players(x4, company) {
        return ask(false);
    }
    let reader = if x4.is_alone() { x4.reader() } else { Address::NULL };
    if reader.is_null() {
        let side = if x4.is_loading() { &MENUS } else { &ELSEWHERE };
        side.fetch_add(1, Ordering::Relaxed);
        return if is_kept { 0 } else { ask(false) };
    }
    let holder = x4.holder(company);
    let is_early = is_kept && holder.is_null();
    let side = match (x4.is_menu(), is_early) {
        (true, _) => &MENUS,
        (false, true) => &LATER,
        (false, false) => &STEPS,
    };
    side.fetch_add(1, Ordering::Relaxed);
    if is_early {
        return 0;
    }
    let mut empty = NO_LIBRARY;
    lend(x4, reader, holder, &mut empty);
    x4.set_faction(company);
    let answer = ask(true);
    x4.set_faction(now);
    lend(x4, reader, holder, &mut empty);
    answer
}

/// `make` the average of the wares the ships of `yard` need, unless a player's menus ask: they get what is there.
fn average_of(x4: &impl X4, yard: Address, make: impl FnOnce() -> u64) -> u64 {
    let company = x4.owner(yard);
    if x4.is_menu() && !company.is_null() && is_players(x4, company) {
        MENUS.fetch_add(1, Ordering::Relaxed);
        return 0;
    }
    in_its_name(x4, yard, true, |_| make())
}

/// `ask` X4 for the ships of `yard`. It names none while nobody has its company's library, and would keep that answer: a list
/// that was to be made stays to be made. One that is kept stays, also when a player's menus ask on one PC.
fn ships_of(x4: &impl X4, yard: Address, ask: impl FnOnce(bool) -> u64) -> u64 {
    let was_due = x4.is_list_due(yard);
    let answer = in_its_name(x4, yard, false, ask);
    if was_due && is_unread(x4, yard) {
        x4.set_list_due(yard);
    }
    answer
}

/// Nobody has the library of the players' company that owns `yard`.
fn is_unread(x4: &impl X4, yard: Address) -> bool {
    let company = x4.owner(yard);
    !company.is_null() && is_players(x4, company) && x4.holder(company).is_null()
}

/// `reader` gets the library `holder` has, or the empty one when nobody holds any; a second time everything goes back.
fn lend(x4: &impl X4, reader: Address, holder: Address, empty: &mut Library) {
    if holder.is_null() {
        x4.exchange_with(reader, empty);
    } else if holder != reader {
        x4.exchange(reader, holder);
    }
}

/// X4's flag "by the player's blueprints" (its lowest byte) in the name of the company: whoever asks "is the owner the player
/// faction" before X4's function was told no.
fn by_blueprints(flag: u64, is_ours: bool) -> u64 {
    if is_ours { flag & !0xff | 1 } else { flag }
}

/// The buyer X4 is told of at `yard`, for the one it was asked with (null: nobody was named).
fn buyer_at(x4: &impl X4, yard: Address, named: Address) -> Address {
    if named.is_null() || !is_players(x4, named) {
        return named;
    }
    let company = x4.owner(yard);
    if company.is_null() || !is_players(x4, company) { named } else { company }
}

/// The game.
struct Game;

impl X4 for Game {
    fn owner(&self, yard: Address) -> Address {
        c_api::owner_of(yard)
    }

    fn is_named_so(&self, company: Address) -> bool {
        c_api::is_players_faction(company)
    }

    fn first(&self) -> Address {
        faction_present::first_company()
    }

    fn faction(&self) -> Address {
        c_api::player_faction_now()
    }

    fn set_faction(&self, company: Address) {
        c_api::set_player_faction_now(company);
    }

    fn reader(&self) -> Address {
        let universe = image::load_global(&universe::global::INSTANCE);
        if universe.is_null() {
            universe
        } else {
            universe.offset(universe::PLAYER.offset).load_plain::<Address>()
        }
    }

    fn holder(&self, company: Address) -> Address {
        (1..=PLAYERS)
            .filter(|&k| faction_present::slot_faction(k) == company)
            .map(research_owner::holder)
            .find(|holder| !holder.is_null())
            .unwrap_or(Address::NULL)
    }

    fn exchange(&self, a: Address, b: Address) {
        research_owner::exchange_libraries(a, b);
    }

    fn exchange_with(&self, player: Address, other: &mut Library) {
        research_owner::exchange_library_with(player, other);
    }

    fn is_alone(&self) -> bool {
        let is_ours = gate::on_frame_thread();
        if is_ours {
            pipe_path::before_scope();
        }
        is_ours
    }

    fn is_menu(&self) -> bool {
        faction_present::is_view_open()
    }

    fn is_loading(&self) -> bool {
        gate::loading() || gate::tick() == 0
    }

    fn is_list_due(&self, yard: Address) -> bool {
        let list = yard.offset(container::proposed::SHIPS_LIST.offset).load_plain::<Address>();
        list.is_null() || yard.offset(container::proposed::SHIPS_STALE.offset).load_plain::<u8>() != 0
    }

    fn set_list_due(&self, yard: Address) {
        yard.offset(container::proposed::SHIPS_STALE.offset).store_plain(1u8);
    }
}

/// X4's ships of a yard.
#[allow(clippy::too_many_arguments)]
extern "C" fn ships(
    yard: Address,
    list: u64,
    buyer: Address,
    flag: u64,
    c5: u64,
    c6: u64,
    c7: u64,
    c8: u64,
    c9: u64,
    c10: u64,
) -> u64 {
    let buyer = buyer_at(&Game, yard, buyer);
    ships_of(&Game, yard, |is_ours| {
        let flag = by_blueprints(flag, is_ours);
        DOORS.x4::<Ships>(0).map_or(0, |x4| x4(yard, list, buyer, flag, c5, c6, c7, c8, c9, c10))
    })
}

/// X4's parts of a yard.
extern "C" fn parts(yard: Address, list: u64, buyer: Address, flag: u64, left_out: u64, empty: u64) -> u64 {
    let buyer = buyer_at(&Game, yard, buyer);
    in_its_name(&Game, yard, false, |is_ours| {
        let flag = by_blueprints(flag, is_ours);
        DOORS.x4::<Parts>(1).map_or(0, |x4| x4(yard, list, buyer, flag, left_out, empty))
    })
}

/// Whether X4 builds that ship at a yard.
extern "C" fn builds(yard: Address, ship: u64, buyer: Address, flag: u64) -> u64 {
    let buyer = buyer_at(&Game, yard, buyer);
    in_its_name(&Game, yard, false, |is_ours| {
        let flag = by_blueprints(flag, is_ours);
        DOORS.x4::<Builds>(2).map_or(0, |x4| x4(yard, ship, buyer, flag))
    })
}

/// A yard's own list of parts, made anew when something has changed.
extern "C" fn renew(yard: Address, always: u64, spare: u64) -> u64 {
    in_its_name(&Game, yard, true, |_| DOORS.x4::<Renew>(3).map_or(0, |x4| x4(yard, always, spare)))
}

/// A yard's own average of the wares its ships need, made anew when it is out of date.
extern "C" fn average(yard: Address) -> u64 {
    average_of(&Game, yard, || DOORS.x4::<Average>(4).map_or(0, |x4| x4(yard)))
}

/// Where, and X4's first instructions at each.
fn doors() -> [Door; 5] {
    let lists = &[0x44, 0x88, 0x4c, 0x24, 0x20]; // mov [rsp + 0x20], r9b
    let asks = &[0x48, 0x89, 0x5c, 0x24, 0x08]; // mov [rsp + 8], rbx
    let renews = &[0x48, 0x89, 0x5c, 0x24, 0x10]; // mov [rsp + 0x10], rbx
    let averages = &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x10]; // mov rax, rsp; mov [rax + 0x10], rbx
    [
        Door {
            at: container::proposed::function::SHIPS_IT_BUILDS.rva,
            head: lists,
            ours: Code::of::<Ships>(ships),
        },
        Door {
            at: container::proposed::function::PARTS_IT_BUILDS.rva,
            head: lists,
            ours: Code::of::<Parts>(parts),
        },
        Door {
            at: container::proposed::function::BUILDS_SHIP.rva,
            head: asks,
            ours: Code::of::<Builds>(builds),
        },
        Door {
            at: container::proposed::function::RENEW_PARTS.rva,
            head: renews,
            ours: Code::of::<Renew>(renew),
        },
        Door {
            at: container::proposed::function::RENEW_SHIP_WARES.rva,
            head: averages,
            ours: Code::of::<Average>(average),
        },
    ]
}

/// A step begins (frame thread). Before the first one all lists of the players' yards are out of date, as X4 leaves them
/// when it reads a yard from a save.
pub(crate) fn step_begin() {
    if FRESH.swap(0, Ordering::Relaxed) == 0 {
        return;
    }
    let kept = [
        container::proposed::PARTS_STALE,
        container::proposed::SHIPS_STALE,
        container::proposed::SHIP_WARES_STALE,
    ];
    offers_sum::each_station(|yard| {
        let company = Game.owner(yard);
        if !company.is_null() && is_players(&Game, company) {
            let average = yard.offset(container::proposed::SHIP_WARES.offset).load_plain::<Address>();
            if company != Game.first() && !average.is_null() {
                EARLY.fetch_add(1, Ordering::Relaxed);
            }
            kept.iter().for_each(|stale| yard.offset(stale.offset).store_plain(1u8));
        }
    });
}

/// Before the first step: the doors ours. False: X4 stays as it is.
pub fn take() -> bool {
    [&STEPS, &MENUS, &ELSEWHERE, &LATER, &EARLY]
        .into_iter()
        .for_each(|count| count.store(0, Ordering::Relaxed));
    FRESH.store(1, Ordering::Relaxed);
    DOORS.take(&container::proposed::function::SHIPS_IT_BUILDS, doors)
}

/// The session's end: X4's functions back.
pub fn give_back() -> bool {
    DOORS.give_back(doors)
}

/// The part of the COMPANY_ACCOUNTS row.
pub fn fields(row: &mut Row<'_>) {
    let [steps, menus, elsewhere, later, early] =
        [&STEPS, &MENUS, &ELSEWHERE, &LATER, &EARLY].map(|count| count.load(Ordering::Relaxed));
    row.key("yards").append_i64(steps).append_text("/").append_i64(menus).append_text("/");
    row.append_i64(elsewhere).append_text("/").append_i64(later).append_text("/").append_i64(early);
}

#[cfg(test)]
/// A yard is asked what it builds, through the function the game calls.
mod tests {
    use core::cell::Cell;

    use super::{Address, Library, X4, average_of, buyer_at, by_blueprints, in_its_name, ships_of};

    /// X4's player faction (player 1's company), those of players 2 and 3, one of X4's own.
    const FIRST: Address = Address::new(0x10);
    const SECOND: Address = Address::new(0x20);
    const THIRD: Address = Address::new(0x30);
    const ARGON: Address = Address::new(0x40);
    const YARD: Address = Address::new(0x1000);

    /// The objects of the three players.
    const PLAYER: [Address; 3] = [Address::new(0x100), Address::new(0x200), Address::new(0x300)];

    /// A world with one yard; `held[i]` is whose library the object of player i + 1 holds, 0 an empty one.
    struct World {
        owner: Address,
        now: Cell<Address>,
        held: Cell<[u32; 3]>,
        is_frame_thread: bool,
        /// The player who is not there (0: all are).
        away: u32,
        /// Menus ask, or a step, or the world is loading.
        asks: Asks,
        /// The list of the yard's ships is to be made.
        is_due: Cell<bool>,
    }

    /// Who asks.
    #[derive(Clone, Copy, PartialEq)]
    enum Asks {
        Menu,
        Step,
        Load,
    }

    impl World {
        /// Player `viewer`'s menus are open (1: X4 as it is in a step), and the yard is `owner`'s.
        fn seen_by(viewer: u32, owner: Address) -> Self {
            let mut held = [1, 2, 3];
            held.swap(0, viewer as usize - 1);
            let now = Cell::new([FIRST, SECOND, THIRD][viewer as usize - 1]);
            Self {
                owner,
                now,
                held: Cell::new(held),
                is_frame_thread: true,
                away: 0,
                asks: Asks::Menu,
                is_due: Cell::new(true),
            }
        }

        /// Whose library X4 reads.
        fn read(&self) -> u32 {
            self.held.get()[0]
        }

        /// What X4 sees during the question: its player faction, whose library, and whether it goes by blueprints.
        fn asked(&self) -> (Address, u32, bool) {
            let before = (self.now.get(), self.held.get());
            let mut seen = (Address::NULL, 0, false);
            let answer = in_its_name(self, YARD, false, |is_ours| {
                seen = (self.now.get(), self.read(), by_blueprints(0xab00, is_ours) == 0xab01);
                7
            });
            assert_eq!(answer, 7, "X4's answer goes on as it was");
            assert_eq!((self.now.get(), self.held.get()), before, "everything stands as before");
            seen
        }

        /// In whose name, and by whose library, the yard's average is made now; none: it stays as it is.
        fn average(&self) -> Option<(Address, u32)> {
            let mut made = None;
            average_of(self, YARD, || {
                made = Some((self.now.get(), self.read()));
                0
            });
            made
        }

        /// Whether the yard's own list is made now.
        fn is_made(&self) -> bool {
            let mut is_made = false;
            in_its_name(self, YARD, true, |_| {
                is_made = true;
                0
            });
            is_made
        }
    }

    impl X4 for World {
        fn owner(&self, yard: Address) -> Address {
            assert_eq!(yard, YARD);
            self.owner
        }
        fn is_named_so(&self, company: Address) -> bool {
            // The company of the player who looks is called `player` meanwhile, and player 1's as theirs was.
            let now = self.now.get();
            [SECOND, THIRD].contains(&company) && company != now || company == FIRST && now != FIRST
        }
        fn first(&self) -> Address {
            FIRST
        }
        fn faction(&self) -> Address {
            self.now.get()
        }
        fn set_faction(&self, company: Address) {
            self.now.set(company);
        }
        fn reader(&self) -> Address {
            PLAYER[0]
        }
        fn holder(&self, company: Address) -> Address {
            let k = [FIRST, SECOND, THIRD].iter().position(|&one| one == company).unwrap() as u32 + 1;
            let at = self.held.get().iter().position(|&whose| whose == k && k != self.away);
            at.map_or(Address::NULL, |at| PLAYER[at])
        }
        fn exchange(&self, a: Address, b: Address) {
            let at = |player| PLAYER.iter().position(|&one| one == player).unwrap();
            let mut held = self.held.get();
            held.swap(at(a), at(b));
            self.held.set(held);
        }
        fn exchange_with(&self, player: Address, other: &mut Library) {
            let at = PLAYER.iter().position(|&one| one == player).unwrap();
            let mut held = self.held.get();
            let given = u32::from(other[0]);
            other[0] = u8::try_from(held[at]).unwrap();
            held[at] = given;
            self.held.set(held);
        }
        fn is_alone(&self) -> bool {
            self.is_frame_thread
        }
        fn is_menu(&self) -> bool {
            self.asks == Asks::Menu
        }
        fn is_loading(&self) -> bool {
            self.asks == Asks::Load
        }
        fn is_list_due(&self, _yard: Address) -> bool {
            self.is_due.get()
        }
        fn set_list_due(&self, _yard: Address) {
            self.is_due.set(true);
        }
    }

    /// Row 334: whoever looks, the yard answers by its owner's blueprints.
    #[test]
    fn a_yard_goes_by_its_owners_blueprints() {
        for viewer in 1..=3 {
            for (owner, k) in [(FIRST, 1), (SECOND, 2), (THIRD, 3)] {
                let seen = World::seen_by(viewer, owner).asked();
                assert_eq!((seen.0, seen.1), (owner, k), "player {viewer} at the yard of player {k}");
                assert_eq!(seen.2, viewer != k, "at the own yard X4 was told so already");
            }
        }
    }

    /// A yard of X4's own company is asked as ever.
    #[test]
    fn x4s_own_yards_stay_as_they_are() {
        assert_eq!(World::seen_by(1, ARGON).asked(), (FIRST, 1, false));
        assert_eq!(World::seen_by(2, ARGON).asked(), (SECOND, 2, false));
        assert_eq!(World::seen_by(2, Address::NULL).asked(), (SECOND, 2, false));
    }

    /// Row 334: a preset names the company of the player who looks, and X4 looks into blueprints for the yard's own alone.
    #[test]
    fn a_player_buys_at_another_companys_yard_as_its_own_company_does() {
        for viewer in 1..=3 {
            for owner in [FIRST, SECOND, THIRD] {
                let world = World::seen_by(viewer, owner);
                for named in [FIRST, SECOND, THIRD] {
                    assert_eq!(buyer_at(&world, YARD, named), owner);
                }
                assert_eq!(buyer_at(&world, YARD, ARGON), ARGON, "X4's own companies buy as ever");
                assert_eq!(buyer_at(&world, YARD, Address::NULL), Address::NULL, "nobody was named");
            }
            for owner in [ARGON, Address::NULL] {
                let world = World::seen_by(viewer, owner);
                assert_eq!(buyer_at(&world, YARD, SECOND), SECOND, "X4's own yards sell as ever");
            }
        }
    }

    /// Whoever looks: a yard of the players keeps the average a step made, in the name of its company.
    #[test]
    fn an_average_is_a_steps_alone() {
        for (owner, k) in [(FIRST, 1), (SECOND, 2), (THIRD, 3)] {
            for viewer in 1..=3 {
                assert_eq!(
                    World::seen_by(viewer, owner).average(),
                    None,
                    "player {viewer} looks at the yard of {k}"
                );
            }
            let step = World { asks: Asks::Step, ..World::seen_by(1, owner) };
            assert_eq!(step.average(), Some((owner, k)));
        }
        assert_eq!(World::seen_by(2, ARGON).average(), Some((SECOND, 2)), "X4's own yards stay as they are");
    }

    /// A page that opens while the world loads has the main thread, and leaves a yard of the players as it is.
    #[test]
    fn a_page_before_the_first_step_makes_no_average() {
        let page = World { asks: Asks::Load, is_frame_thread: false, ..World::seen_by(1, SECOND) };
        assert_eq!(page.average(), None);
        assert!(!page.is_made());
    }

    /// Whoever asks, a step or one PC's menus: the list of ships is as due behind the question as it was before, and is made
    /// when the library is there.
    #[test]
    fn a_yard_keeps_no_empty_list_of_ships() {
        for asks in [Asks::Step, Asks::Menu] {
            for (away, was_due, is_due) in
                [(2, true, true), (2, false, false), (0, true, false), (0, false, false)]
            {
                let world = World { asks, away, is_due: Cell::new(was_due), ..World::seen_by(1, SECOND) };
                // X4 makes the list when it is due, and it is not due any more
                let answer = ships_of(&world, YARD, |_| u64::from(world.is_due.replace(false)));
                assert_eq!(
                    (answer, world.is_due.get()),
                    (u64::from(was_due), is_due),
                    "player {away} is away"
                );
            }
        }
        let x4s = World { away: 2, ..World::seen_by(1, ARGON) };
        ships_of(&x4s, YARD, |_| u64::from(x4s.is_due.replace(false)));
        assert!(!x4s.is_due.get(), "X4's own yards stay as they are");
    }

    /// Another thread changes nothing that the frame thread reads.
    #[test]
    fn another_thread_changes_nothing() {
        let mut world = World::seen_by(1, SECOND);
        world.is_frame_thread = false;
        assert_eq!(world.asked(), (FIRST, 1, false));
        assert!(!world.is_made(), "a list by lot would stay in the yard");
    }

    /// A company whose player is away, or not made yet, knows nothing: no lot is drawn, and its yard keeps no list of it.
    #[test]
    fn a_company_without_a_library_knows_nothing() {
        let mut world = World::seen_by(1, SECOND);
        assert!(world.is_made());
        world.away = 2;
        assert_eq!(world.asked(), (SECOND, 0, true));
        assert!(!world.is_made(), "it is made when the library is there");
    }
}
