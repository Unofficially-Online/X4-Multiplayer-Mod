//! An object of ours that stands for a company where X4's economy log asks whose a log is.
use x4::{Address, Cell};

use crate::players::factions::faction_present::player_faction;

/// What X4 asks an object: (the object, a class or where to) -> the answer.
type Ask = extern "C" fn(usize, usize) -> usize;

/// The questions by their place in the table: is it of exactly this class ...
const IS_OF: usize = 0x11e0;
/// ... of this class or one below ...
const IS_KIND_OF: usize = 0x11e8;
/// ... its code and its name, as texts ...
const CODE: usize = 0x12c0;
/// The name.
const NAME: usize = 0x12f0;
/// ... its owner, and its owner without a cover.
const COVER: usize = 0x1610;
/// The owner without a cover.
const OWNER: usize = 0x1620;
/// The table's length.
const ASKS: usize = OWNER / size_of::<usize>() + 1;

/// X4's classes: a container, the player, and one whose logs have no place.
const CONTAINER: u32 = 0x6f;
/// The player.
const PLAYER: u32 = 0x4c;
/// One whose logs have no place.
const PLACELESS: u32 = 0x75;

/// The object's words, those X4 reads of it here: its table, its ID (ours: the company's number), its log, and that it has
/// an account.
const WORDS: usize = 0xe2;
/// The word of its ID.
const ID: usize = 0x8 / size_of::<usize>();
/// The word of its log.
const LOG: usize = 0x6f8 / size_of::<usize>();
/// The word that says it has an account.
const ACCOUNT: usize = 0x708 / size_of::<usize>();

/// The room a text of X4's has in itself.
const SHORT: usize = 15;
/// A company's name in its log: this and its number.
const COMPANY: [u8; 12] = *b"x4lan_player";

/// The answers.
static ANSWERS: [Ask; ASKS] = answers();

/// One object.
pub(super) struct StandIn(Cell<[usize; WORDS]>);

/// The table: the questions X4 asks here, no to all others.
const fn answers() -> [Ask; ASKS] {
    let mut all = [no as Ask; ASKS];
    all[IS_OF / size_of::<usize>()] = is_of;
    all[IS_KIND_OF / size_of::<usize>()] = is_kind_of;
    all[CODE / size_of::<usize>()] = name;
    all[NAME / size_of::<usize>()] = name;
    all[COVER / size_of::<usize>()] = owner;
    all[OWNER / size_of::<usize>()] = owner;
    all
}

/// No, or nothing.
extern "C" fn no(_: usize, _: usize) -> usize {
    0
}

/// It is a container.
extern "C" fn is_of(_: usize, class: usize) -> usize {
    usize::from(class as u32 == CONTAINER)
}

/// X4 looks for no place for a log of such a one: ours gets its place from us.
extern "C" fn is_kind_of(_: usize, class: usize) -> usize {
    usize::from(class as u32 == PLACELESS)
}

/// X4 writes only for its player faction, whichever that is just now.
extern "C" fn owner(_: usize, _: usize) -> usize {
    player_faction().value()
}

/// The company's name, as X4's text at `to`.
extern "C" fn name(object: usize, to: usize) -> usize {
    let number = Address::new(object).offset(ID * size_of::<usize>()).load_plain::<usize>();
    let text = company(number as u8);
    let mut room = [0; SHORT + 1];
    room[..text.len()].copy_from_slice(&text);
    let at = Address::new(to);
    at.store_plain(room);
    at.offset(SHORT + 1).store_plain([text.len(), SHORT]);
    to
}

/// Company `number`'s name in its log.
pub(super) fn company(number: u8) -> [u8; COMPANY.len() + 1] {
    let mut text = [b'0' + number; COMPANY.len() + 1];
    text[..COMPANY.len()].copy_from_slice(&COMPANY);
    text
}

impl StandIn {
    /// A static's initial value.
    pub(super) const fn new() -> Self {
        Self(Cell::new([0; WORDS]))
    }

    /// The object, standing for company `number` whose log is `log`.
    pub(super) fn with(&self, number: u8, log: Address) -> usize {
        self.0.set_at(0, ANSWERS.as_ptr() as usize);
        self.0.set_at(ID, usize::from(number));
        self.0.set_at(LOG, log.value());
        self.0.set_at(ACCOUNT, 1);
        self.0.as_ptr() as usize
    }
}

/// X4's own answer of `object`.
fn ask(object: Address, question: usize, what: usize) -> usize {
    let answer = object.load_plain::<Address>().offset(question).load_plain::<Address>();
    answer.as_c_fn::<Ask>().map_or(0, |answer| answer(object.value(), what))
}

/// Whether X4's object is a container; its answer is one byte.
pub(super) fn is_container(object: Address) -> bool {
    ask(object, IS_OF, CONTAINER as usize) & 0xff != 0
}

/// Whether it is the player.
pub(super) fn is_player(object: Address) -> bool {
    ask(object, IS_OF, PLAYER as usize) & 0xff != 0
}

/// Its owner.
pub(super) fn owner_of(object: Address) -> Address {
    Address::new(ask(object, OWNER, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// X4 asks: a container with an account, of no place, and its name is its company's.
    #[test]
    fn it_answers_for_its_company() {
        static ONE: StandIn = StandIn::new();
        let at = Address::new(ONE.with(3, Address::new(0x500)));
        assert!(is_container(at) && !is_player(at));
        assert_eq!(ask(at, IS_KIND_OF, PLACELESS as usize), 1);
        assert_eq!(ask(at, IS_KIND_OF, PLAYER as usize), 0);
        assert_eq!(at.offset(0x6f8).load_plain::<usize>(), 0x500);
        assert_eq!(at.offset(0x708).load_plain::<u8>(), 1);
        let text = Cell::new([7_u64; 4]);
        for question in [NAME, CODE] {
            text.fill(7);
            assert_eq!(ask(at, question, text.as_ptr() as usize), text.as_ptr() as usize);
            let words = text.get();
            assert_eq!((words[2], words[3]), (13, 15));
            assert_eq!(Address::new(text.as_ptr() as usize).load_plain::<[u8; 14]>(), *b"x4lan_player3\0");
        }
    }
}
