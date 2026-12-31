//! Tests of a table lent to a ship: what its script changed, taken back, told and made everywhere.
use x4::Address;
use x4::data::value_table::proposed as table;
use x4::data::value_table_node::proposed as node;
use x4::data::{value, value_list, value_text};

use super::lent::{self, Change, Plan, Stood};
use super::orders_tests::{order, ship};
use super::values;

/// Words of a table, a node, a text and a list of X4's here.
const WORDS: usize = 16;

/// Memory with a table in it, which stays where it is.
#[repr(C, align(16))]
struct Memory {
    /// The table,
    own: [u64; WORDS],
    /// its nodes, each to the right of the one before,
    nodes: [[u64; WORDS]; 4],
    /// their names,
    texts: [[u64; WORDS]; 4],
    /// the list of places,
    list: [u64; WORDS],
    /// and what is in it.
    places: [[u64; 2]; 5],
}

/// Where something of ours stands.
fn at<T>(own: &mut T) -> Address {
    Address::new(core::ptr::from_mut(own).expose_provenance())
}

/// The names of the values, one more than a plan needs.
static NAMES: [&[u8]; 4] = [b"$AttemptCount\0", b"$Id\0", b"$PositionsField\0", b"$SuccessCount\0"];

/// Lay a table with `tries`, `successes` and the places `places` out in `room`; how often it was tried is of type `kind`.
fn lay(room: &mut Memory, kind: u32, tries: u64, successes: u64, places: [u64; 5]) -> Address {
    let own = at(&mut room.own);
    let end = own.offset(table::ANCHOR);
    let nodes = [0, 1, 2, 3].map(|i| at(&mut room.nodes[i]));
    let list = at(&mut room.list);
    room.places = places.map(|place| [u64::from(value::proposed::SCRIPT_VALUE_TAG_POSITION), place]);
    let first = at(&mut room.places);
    list.offset(value_list::proposed::VALUES)
        .store_plain::<[Address; 2]>([first, first.offset(5 * values::VALUE)]);
    for place in [table::ANCHOR + node::PARENT, table::ANCHOR + node::LEFT, table::FIRST] {
        own.offset(place).store_plain::<Address>(nodes[0]);
    }
    let whole = value::proposed::TYPE_INTEGER;
    let held =
        [(kind, tries), (whole, 7), (value::proposed::TYPE_LIST, list.value() as u64), (whole, successes)];
    for (i, (kind, own)) in held.into_iter().enumerate() {
        let text = at(&mut room.texts[i]);
        let letters = NAMES[i];
        text.offset(value_text::proposed::TEXT).store_plain(values::string(&letters[..letters.len() - 1]));
        nodes[i].offset(node::PARENT).store_plain::<Address>(if i == 0 { end } else { nodes[i - 1] });
        nodes[i].offset(node::RIGHT).store_plain::<Address>(if i < 3 { nodes[i + 1] } else { Address::NULL });
        let key = [u64::from(value::proposed::TYPE_TEXT), text.value() as u64];
        nodes[i].offset(node::KEY).store_plain::<[u64; 2]>(key);
        nodes[i].offset(node::HELD).store_plain::<[u64; 2]>([u64::from(kind), own]);
    }
    own
}

/// Empty memory.
fn empty() -> Memory {
    Memory {
        own: [0; WORDS],
        nodes: [[0; WORDS]; 4],
        texts: [[0; WORDS]; 4],
        list: [0; WORDS],
        places: [[0; 2]; 5],
    }
}

/// The places in their order.
fn places(room: &Memory) -> [u64; 5] {
    room.places.map(|[_, place]| place)
}

/// The owner's PC finds what its script did, takes it back, and every PC does the same with the record.
#[test]
fn a_change_goes_back_and_comes_everywhere() {
    let (mut owners, mut others) = (empty(), empty());
    let whole = value::proposed::TYPE_INTEGER;
    let before =
        [lay(&mut owners, whole, 17, 3, [1, 2, 3, 4, 5]), lay(&mut others, whole, 17, 3, [1, 2, 3, 4, 5])];
    let [own, other] = before.map(|at| Plan::of(at).expect("a plan"));
    let stood: Stood = own.stands();
    assert_eq!(stood, (17, 3, Some(1)));
    // two tries, one of them near something laid already
    let script = Change { tries: 2, successes: 1, turned: 2 };
    own.make(script);
    assert_eq!((own.stands(), places(&owners)), ((19, 4, Some(3)), [3, 4, 5, 1, 2]));
    assert_eq!(own.since(stood), Some(script));
    own.undo(script);
    assert_eq!((own.stands(), places(&owners)), (stood, [1, 2, 3, 4, 5]));
    let told = Change::of(script.word());
    for plan in [own, other] {
        plan.make(told);
    }
    assert_eq!((own.stands(), places(&owners)), (other.stands(), places(&others)));
    assert_eq!(places(&others), [3, 4, 5, 1, 2]);
}

/// A script that only read has changed nothing; one that took a place away did something we do not tell.
#[test]
fn what_is_no_try_is_not_told() {
    let mut room = empty();
    let own = lay(&mut room, value::proposed::TYPE_INTEGER, 5, 0, [1, 2, 3, 4, 5]);
    let plan = Plan::of(own).expect("a plan");
    let stood = plan.stands();
    assert_eq!(plan.since(stood), Some(Change::default()));
    room.places[0][1] = 9;
    assert_eq!(plan.since(stood), None);
    room.places[0][1] = 1;
    assert_eq!(plan.since((6, 0, Some(1))), None);
}

/// Another kind of table is none of ours.
#[test]
fn a_table_without_the_three_is_no_plan() {
    let mut room = empty();
    let own = lay(&mut room, value::TYPE_COMPONENT, 5, 0, [1, 2, 3, 4, 5]);
    assert!(Plan::of(own).is_none());
}

/// A script of a loaded save has its plan among its named variables, wherever in the tree; one without variables has none.
#[test]
fn a_loaded_script_has_its_plan_by_name() {
    let mut room = empty();
    let own = lay(&mut room, value::proposed::TYPE_INTEGER, 15, 0, [1, 2, 3, 4, 5]);
    let (mut script, mut nodes) = ([0u64; 64], [[0u64; WORDS]; 3]);
    let context = at(&mut script);
    let anchor = context.offset(lent::VARIABLES);
    let first = table::FIRST - table::ANCHOR;
    anchor.offset(node::PARENT).store_plain::<Address>(anchor);
    anchor.offset(first).store_plain::<Address>(anchor);
    assert!(lent::plan_of(context).is_none());
    // The root in the middle, one before it and one behind it.
    let [before, root, behind] = [0, 1, 2].map(|i| at(&mut nodes[i]));
    for (from, to, link) in [
        (anchor, root, node::PARENT),
        (anchor, root, node::LEFT),
        (anchor, before, first),
        (root, anchor, node::PARENT),
        (root, before, node::LEFT),
        (root, behind, node::RIGHT),
        (before, root, node::PARENT),
        (behind, root, node::PARENT),
    ] {
        from.offset(link).store_plain::<Address>(to);
    }
    let is_table = u64::from(value::proposed::TYPE_TABLE);
    let other = at(&mut room.list).value() as u64;
    let whole = [u64::from(value::proposed::TYPE_INTEGER), 1];
    let nothing = [is_table, 0];
    for held in
        [[whole, nothing, [is_table, own.value() as u64]], [[is_table, own.value() as u64], whole, nothing]]
    {
        for (at, held) in [before, root, behind].into_iter().zip(held) {
            at.offset(lent::VARIABLE).store_plain::<[u64; 2]>(held);
        }
        assert_eq!(lent::plan_of(context).map(Address::value), Some(own.value()));
    }
    before.offset(lent::VARIABLE).store_plain::<[u64; 2]>([u64::from(value::proposed::TYPE_LIST), other]);
    assert!(lent::plan_of(context).is_none());
}

/// THE FAULT: a ship of a loaded save that is on its way has its plan in its order alone, and nobody knew of it. It is found in
/// the queue, and in the order for want of another; other tables and other values are passed over.
#[test]
fn a_ship_on_its_way_has_its_plan_in_its_order() {
    let (mut room, mut strange) = (empty(), empty());
    let own = lay(&mut room, value::proposed::TYPE_INTEGER, 13, 11, [1, 2, 3, 4, 5]);
    let other = lay(&mut strange, value::TYPE_COMPONENT, 5, 0, [1, 2, 3, 4, 5]);
    let table = |at: Address| [u64::from(value::proposed::TYPE_TABLE), at.value() as u64];
    let whole = [u64::from(value::proposed::TYPE_INTEGER), 3];
    let idle = || order("Wait", 3, &[whole, table(Address::NULL), table(other)]);
    let deploys = || order("Deploy", 3, &[whole, table(own)]);
    let found = |queue: &[Address], last| lent::plan_ordered(ship(queue, last)).map(Address::value);
    assert_eq!(found(&[idle(), deploys()], None), Some(own.value()));
    assert_eq!(found(&[idle()], Some(deploys())), Some(own.value()));
    assert_eq!(found(&[idle()], Some(idle())), None);
    assert_eq!(found(&[], None), None);
}

/// A record holds all of a change.
#[test]
fn a_change_is_one_number() {
    let own = Change { tries: 0xffff, successes: 0x1234, turned: 0x89ab_cdef };
    assert_eq!(Change::of(own.word()), own);
}
