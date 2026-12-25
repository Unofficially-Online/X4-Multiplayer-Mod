//! Two or three PCs play the same steps, each with its own part of the world, and exchange what they tell.
extern crate std;

use std::vec::Vec;

use super::*;

/// The money of the one company.
const MONEY: Item = Item::money(1);
/// Its standing with a faction.
const STANDING: Item = Item::standing(1, 0xbeef);
/// What player 2 carries of a ware.
const CRATES: Item = Item::ware(2, 0xc4a7e);
/// Steps an input needs to get to its step on every PC.
const DELAY: u64 = 7;

/// One PC: its values and its book.
struct Pc {
    /// Its player.
    me: u8,
    /// Its values.
    values: [(Item, i64); 3],
    /// Its book.
    book: Book,
}

impl Pc {
    /// A PC at the start.
    fn new(me: u8) -> Self {
        Self { me, values: [(MONEY, 1_000), (STANDING, 0), (CRATES, 4)], book: Book::new() }
    }

    /// The value of `item`.
    fn value(&self, item: Item) -> i64 {
        self.values.iter().find(|own| own.0 == item).expect("a known item").1
    }

    /// The world of this PC changes `item`, `player`'s PC decides.
    fn change(&mut self, player: u8, item: Item, by: i64) {
        self.set(item, by);
        self.book.note(player, item, by);
    }

    /// `item` changes by `by`.
    fn set(&mut self, item: Item, by: i64) {
        self.values.iter_mut().find(|own| own.0 == item).expect("a known item").1 += by;
    }

    /// A message arrives.
    fn apply(&mut self, from: u8, message: &Message) {
        let corrections =
            if message.kind == TOLD { self.book.settle(from, message) } else { self.book.heal(message) };
        for &(item, by) in corrections.items() {
            self.set(item, by);
        }
    }
}

/// A game of some PCs.
struct Game {
    /// The PCs, the host first.
    pcs: Vec<Pc>,
    /// Messages on their way: the step they are applied in, the sender, they.
    wire: Vec<(u64, u8, Message)>,
    /// The step.
    now: u64,
}

impl Game {
    /// A game of `count` PCs.
    fn new(count: u8) -> Self {
        Self { pcs: (1..=count).map(Pc::new).collect(), wire: Vec::new(), now: 0 }
    }

    /// The players in the game.
    fn there(&self) -> u8 {
        self.pcs.iter().fold(0, |there, pc| there | 1 << (pc.me - 1))
    }

    /// The next step begins: messages are applied, then every PC does what `steps_run::step` does.
    fn step(&mut self) {
        self.now += 1;
        let (now, there) = (self.now, self.there());
        for (at, from, message) in &self.wire {
            if *at == now {
                self.pcs.iter_mut().for_each(|pc| pc.apply(*from, message));
            }
        }
        for pc in &mut self.pcs {
            if Book::looks(now) {
                pc.book.look(now);
                pc.values.iter().for_each(|&(item, value)| pc.book.value(item, value));
            }
            if let Some(message) = pc.book.tell(pc.me, now) {
                pc.book.told(pc.me, &message, now);
                self.wire.push((now + DELAY, pc.me, message));
            } else if let Some((message, next)) = pc.book.look_tells(pc.me) {
                pc.book.look_told(next);
                self.wire.push((now + DELAY, pc.me, message));
            }
            pc.book.begin(now, there);
        }
    }

    /// `count` steps.
    fn steps(&mut self, count: u64) {
        (0..count).for_each(|_| self.step());
    }

    /// Every PC has `money` and `standing`.
    fn all(&self, money: i64, standing: i64) {
        for pc in &self.pcs {
            assert_eq!((pc.value(MONEY), pc.value(STANDING)), (money, standing), "PC {}", pc.me);
        }
    }
}

/// The fault that was measured: a bounty and a standing on player 2's PC alone get to everybody within a second.
#[test]
fn a_reward_near_player_2_reaches_everybody() {
    let mut game = Game::new(3);
    game.steps(20);
    game.pcs[1].change(2, MONEY, 30_000);
    game.pcs[1].change(2, STANDING, 5_000_000);
    game.steps(TELL_STEPS + DELAY);
    game.all(31_000, 5_000_000);
    game.steps(2 * LOOK_STEPS);
    game.all(31_000, 5_000_000);
}

/// What only the host's drifting world had near player 2 did not happen; what both had in other sums counts once, as
/// player 2's PC had it.
#[test]
fn the_player_who_was_there_decides() {
    let mut game = Game::new(2);
    game.steps(3);
    game.pcs[0].change(2, MONEY, 700);
    game.steps(QUIET_STEPS + DELAY);
    game.all(1_000, 0);
    game.pcs[0].change(2, MONEY, 700);
    game.pcs[1].change(2, MONEY, 900);
    game.steps(2);
    game.pcs[1].change(2, MONEY, 5);
    game.steps(3 * TELL_STEPS + DELAY);
    game.all(1_905, 0);
}

/// A click is the same on every PC in the same step: nobody's money ever jumps.
#[test]
fn a_purchase_never_jumps() {
    let mut game = Game::new(3);
    for round in 1..=30 {
        for pc in &mut game.pcs {
            pc.change(2, MONEY, -10);
        }
        game.steps(1);
        game.all(1_000 - 10 * round, 0);
    }
    game.steps(LOOK_STEPS);
    game.all(700, 0);
    assert!(game.pcs.iter().all(|pc| pc.book.counts.settled == 0 && pc.book.counts.healed == 0));
}

/// Each player's own changes, while messages of all of them are under way.
#[test]
fn everybody_at_once() {
    let mut game = Game::new(3);
    for round in 0..500i64 {
        game.pcs[(round % 3) as usize].change((round % 3) as u8 + 1, MONEY, round);
        game.pcs[1].change(3, STANDING, 1); // never happened: it was near player 3
        game.steps(1);
    }
    game.steps(QUIET_STEPS + 2 * TELL_STEPS + DELAY);
    game.all(1_000 + (0..500).sum::<i64>(), 0);
}

/// Who joins late has the host's world, with what the host had only worked out itself: the next look sets it right.
#[test]
fn a_late_joiner_is_set_right() {
    let mut game = Game::new(2);
    game.steps(3);
    game.pcs[0].change(2, MONEY, 40);
    game.pcs[1].change(2, MONEY, 50);
    let mut joiner = Pc::new(3);
    joiner.values = game.pcs[0].values;
    game.steps(1);
    game.pcs.push(joiner);
    game.steps(LOOK_STEPS + DELAY + u64::from(LOOK_MESSAGES));
    game.all(1_050, 0);
    assert_eq!(game.pcs[2].book.counts.healed, 1);
}

/// A way round the doors on one PC, and a rounding: the first is set to the host's, the second stays.
#[test]
fn the_look_finds_what_no_door_saw() {
    let mut game = Game::new(2);
    game.pcs[1].set(MONEY, -300);
    game.pcs[1].set(STANDING, ROUNDING);
    game.steps(LOOK_STEPS + DELAY + 1);
    assert_eq!(game.pcs[1].value(MONEY), 1_000);
    assert_eq!(game.pcs[1].value(STANDING), ROUNDING);
    game.pcs[1].set(STANDING, 1);
    game.steps(LOOK_STEPS);
    game.all(1_000, 0);
}

/// A player who left decides nothing any more: the host's word holds.
#[test]
fn a_player_leaves() {
    let mut game = Game::new(3);
    game.steps(1);
    game.pcs[0].change(3, MONEY, 77);
    game.pcs.truncate(2);
    game.steps(LOOK_STEPS + DELAY + 1);
    game.all(1_077, 0);
}

/// More items than a message holds go out in several, and nothing is settled before it was told.
#[test]
fn a_long_batch() {
    let (mut own, mut other) = (Book::new(), Book::new());
    own.begin(10, 3);
    other.begin(10, 3);
    for key in 1..=40 {
        own.note(2, Item::standing(1, key), i64::from(key));
        other.note(2, Item::standing(1, key), i64::from(key) + 1);
    }
    other.note(2, Item::standing(1, 99), 5);
    let (mut now, mut settled) = (15, 0);
    while let Some(message) = own.tell(2, now) {
        own.told(2, &message, now);
        assert_eq!(own.settle(2, &message).items().len(), 0);
        let corrections = other.settle(2, &message);
        assert!(corrections.items().iter().all(|(item, by)| *by == if item.key == 99 { -5 } else { -1 }));
        assert_eq!(corrections.items().iter().any(|(item, _)| item.key == 99), message.last);
        settled += corrections.items().len();
        now += TELL_STEPS;
    }
    assert_eq!(settled, 41);
    assert_eq!((own.count, other.count), (0, 0));
}

/// A crate player 2 picks up exists on player 2's PC alone: everybody gets it, and the host's own idea of it goes.
#[test]
fn a_crate_near_player_2() {
    let mut game = Game::new(3);
    game.steps(9);
    game.pcs[1].change(2, CRATES, 3);
    game.pcs[0].change(2, CRATES, -4);
    game.steps(TELL_STEPS + DELAY);
    assert!(game.pcs.iter().all(|pc| pc.value(CRATES) == 7));
}

/// At a look player 2's PC says what player 2 carries, the host what the company has; a ware the host never saw is none.
#[test]
fn everybody_names_their_own() {
    let mut game = Game::new(2);
    game.pcs[0].set(CRATES, 5);
    game.pcs[1].set(MONEY, 5);
    game.steps(LOOK_STEPS + DELAY + 1);
    assert!(game.pcs.iter().all(|pc| pc.value(CRATES) == 4 && pc.value(MONEY) == 1_000));
    let (mut own, mut host) = (Book::new(), Book::new());
    [&mut own, &mut host].into_iter().for_each(|book| book.look(200));
    own.value(CRATES, 6);
    own.value(MONEY, 1);
    let (message, next) = own.look_tells(2).expect("one ware");
    assert_eq!((message.items(), next), (&[(CRATES, 6)][..], 2));
    assert_eq!(host.heal(&message).items(), [(CRATES, 6)]);
    own.look_told(next);
    assert!(own.look_tells(2).is_none() && own.look_tells(3).is_none());
}

/// More wares than one look's messages hold: the next look goes on where they ended, and starts over at the end.
#[test]
fn a_long_look_goes_on() {
    let mut book = Book::new();
    let mut named = Vec::new();
    for look in 1..=3 {
        book.look(look * LOOK_STEPS);
        for key in 1..=100 {
            book.value(Item::ware(2, key), 1);
            book.value(Item::standing(1, key), 1);
        }
        while let Some((message, next)) = book.look_tells(2) {
            named.extend(message.items().iter().map(|(item, _)| item.key));
            book.look_told(next);
        }
    }
    assert!(named.iter().copied().eq((1..=100).chain(1..=65)));
}

/// A ware that did not fit into this PC's look is not taken for none: it would be given in full at every look again.
#[test]
fn a_full_look_gives_nothing() {
    let (mut own, mut full) = (Book::new(), Book::new());
    [&mut own, &mut full].into_iter().for_each(|book| book.look(LOOK_STEPS));
    own.value(CRATES, 6);
    let (message, _) = own.look_tells(2).expect("one ware");
    for key in 1..VALUES as u32 {
        full.value(Item::ware(1, key), 1);
    }
    assert_eq!(full.heal(&message).items(), [(CRATES, 6)], "there is room: it was never seen");
    full.value(Item::ware(1, VALUES as u32), 1);
    assert_eq!(full.counts.full, 0);
    full.value(CRATES, 6);
    assert_eq!(full.counts.full, 1);
    assert!(full.heal(&message).items().is_empty());
}

/// A full book gives up its oldest change and says so.
#[test]
fn a_full_book_counts() {
    let mut book = Book::new();
    for step in 0..=ENTRIES as u64 {
        book.begin(step, 3);
        book.note(1, MONEY, 1);
    }
    assert_eq!((book.count, book.counts.full), (ENTRIES, 1));
    book.begin(ENTRIES as u64 + 1, 1);
    assert_eq!(book.count, 0);
}
