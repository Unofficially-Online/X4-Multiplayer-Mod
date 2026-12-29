//! X4's functions for its books, ours first: a new line gets its company's mark, a page gets its company's lines.
use core::ffi::c_char;

use x4::data::faction;
use x4::float::to_u64_c;
use x4::hook::Code;
use x4::lua::{Lua, LuaState};
use x4::patch::{Door, Doors};
use x4::{Address, Cell, Row, ffi, gate, image};

use super::lines::{BOOKS, Book, EVERYBODY, NOBODY, is_unread};
use super::{companies, views};
use crate::players::factions::faction_present::step_works;
use crate::presentation::ui::menus::md_presentation::{Writer, own_slot, written_for};

/// (list) -> the new, empty line at its end; every line X4 makes is made here.
type NewLine = extern "C" fn(usize) -> usize;
/// (book, where to) -> 1: X4 saves a book, one after the other.
type SaveBook = extern "C" fn(usize, usize) -> usize;
/// A function of X4's Lua.
type LuaFunction = extern "C" fn(LuaState) -> i32;
/// (book, place, from, how many) -> how many lines were written, all kinds together.
type LinesOfAll = extern "C" fn(usize, usize, usize, usize) -> usize;
/// The same of one kind, its number from 0 on.
type LinesOfKind = extern "C" fn(usize, usize, usize, usize, usize) -> usize;
/// (the messages, the kind from 1 on or 0 for all, only unread ones) -> how many.
type CountMessages = extern "C" fn(usize, i32, u8) -> usize;
/// The two counts of unread messages: (their place, -, -, the messages) -> their place. Taken behind the read of the book.
type CountUnread = extern "C" fn(usize, usize, usize, usize) -> usize;
/// (the kind's name or null) -> how many notices.
type CountNotices = extern "C" fn(usize) -> u32;
/// (the kind's name) : RemoveReadMessages.
type RemoveRead = extern "C" fn(*const c_char);
/// (-, the name's text and length) -> the number of a kind of a book's lines from 1 on, 0 for none.
type KindNamed = extern "C" fn(usize, usize) -> i32;

/// The doors by number.
const NEW_LINE: usize = 0;
/// A page's lines, all kinds together.
const LINES_OF_ALL: usize = 1;
/// A page's lines of one kind.
const LINES_OF_KIND: usize = 2;
/// How many messages.
const COUNT_MESSAGES: usize = 3;
/// How many unread ones.
const COUNT_UNREAD: usize = 4;
/// How many lines of the logbook.
const COUNT_LOGBOOK: usize = 5;
/// How many notices.
const COUNT_NOTICES: usize = 6;
/// The logbook page's button that clears it.
const CLEAR_LOGBOOK: usize = 7;
/// The map's button for one line of the logbook.
const REMOVE_LINE: usize = 8;
/// The messages that were read go.
const REMOVE_READ: usize = 9;
/// A book goes into a save.
const SAVE_BOOK: usize = 10;
/// How many.
const DOORS: usize = 11;

/// A page names no greater number of lines.
const MOST: f64 = 1e9;

/// X4's name of a kind of the logbook's lines to its number.
const KIND_NAMED: u32 = 0x30_6ab0;
/// The same of the messages.
const MESSAGES_NAMED: u32 = 0x30_d370;

/// The doors.
static TAKEN: Doors<DOORS> = Doors::untaken();
/// The line made last and its mark: X4 fills its fields in behind our door, so it is marked a moment later, before the next
/// line, read or save.
static NEW: Cell<Option<(Book, Address, u8)>> = Cell::new(None);
/// Lines marked, lines X4's own field left no room for, lines cleared, pages' reads through a view.
static COUNTS: Cell<[usize; 4]> = Cell::new([0; 4]);
/// The count of lines marked.
const MARKED: usize = 0;
/// The count of lines X4's own field left no room for.
const FULL: usize = 1;
/// The count of lines cleared.
const CLEARED: usize = 2;
/// The count of pages' reads through a view.
const READS: usize = 3;

/// The doors, where they are and X4's first instructions there.
fn doors() -> [Door; DOORS] {
    let door = |at: u32, head: &'static [u8], ours: Code| Door { at, head, ours };
    [
        door(0xe3_08c0, &[0x48, 0x89, 0x5c, 0x24, 0x08], Code::of::<NewLine>(new_line)),
        door(0xe3_22d0, &[0x48, 0x89, 0x5c, 0x24, 0x08], Code::of::<LinesOfAll>(lines_of_all)),
        door(0xe3_2450, &[0x48, 0x89, 0x5c, 0x24, 0x08], Code::of::<LinesOfKind>(lines_of_kind)),
        door(
            0xe3_51a0,
            &[0x48, 0x83, 0xec, 0x28, 0x45, 0x0f, 0xb6, 0xd0],
            Code::of::<CountMessages>(count_messages),
        ),
        // behind the first instruction, which reads the book's address into the fourth argument's register
        door(0xb0_59e7, &[0x4c, 0x8b, 0xc1, 0x33, 0xc9], Code::of::<CountUnread>(count_unread)),
        door(0x2b_cb70, &[0x48, 0x89, 0x5c, 0x24, 0x08], Code::of::<LuaFunction>(count_logbook)),
        door(0x19_ecd0, &[0x48, 0x83, 0xec, 0x38, 0x48, 0x85, 0xc9], Code::of::<CountNotices>(count_notices)),
        door(0x2b_c910, &[0x48, 0x89, 0x5c, 0x24, 0x08], Code::of::<LuaFunction>(clear_logbook)),
        door(0x2b_ddd0, &[0x40, 0x53, 0x48, 0x83, 0xec, 0x50], Code::of::<LuaFunction>(remove_line)),
        door(0x1b_68d0, &[0x48, 0x83, 0xec, 0x68, 0x48, 0x85, 0xc9], Code::of::<RemoveRead>(remove_read)),
        door(0xe3_0a60, &[0x48, 0x8b, 0xc4, 0x48, 0x89, 0x50, 0x10], Code::of::<SaveBook>(save_book)),
    ]
}

/// One more of `what`.
fn count(what: usize) {
    COUNTS.set_at(what, COUNTS.at(what) + 1);
}

/// The company whose lines this PC's pages show; None: all of them (one company, or it is not known yet).
fn own_company() -> Option<u8> {
    let own = companies::of(own_slot());
    (own != 0 && companies::are_several() && gate::on_frame_thread()).then_some(own)
}

/// Once a step, behind it, when the companies are known: the doors as soon as there is more than one.
pub(super) fn step() {
    mark_new();
    if companies::are_several() {
        TAKEN.take(&faction::proposed::function::SET_RELATION, doors);
    }
}

/// The gate stops: X4's functions back.
pub(super) fn restore() -> bool {
    mark_new();
    TAKEN.give_back(doors)
}

/// A new world.
pub(super) fn forget() {
    NEW.set(None);
    views::forget();
}

/// The status row's field, in a game of more than one company: the doors (1: ours); lines marked, lines that kept X4's own
/// field (must stay 0), lines cleared, reads of a page.
pub(super) fn fields(row: &mut Row<'_>) {
    if TAKEN.state() != 0 {
        row.key("own_books").append_uint(TAKEN.state());
        (0..COUNTS.get().len()).for_each(|i| {
            row.append_text("/").append_u64(COUNTS.at(i) as u64);
        });
    }
}

/// The mark of a new line of `book`: whose script writes it.
fn mark_now(book: Book) -> u8 {
    let own = companies::of(own_slot());
    let company = match written_for() {
        Writer::Player(player) if book != Book::Notices => companies::of(player),
        // this PC shows and keeps only the notices that are for its player
        Writer::Player(_) => own,
        Writer::Everybody => 0,
        // no script: a hint this PC's own page writes down
        Writer::NoScript => {
            if step_works() {
                0
            } else {
                own
            }
        }
    };
    match company {
        0 => EVERYBODY,
        1 => 0,
        company => company,
    }
}

/// The line made last gets its mark, now that X4 has filled it.
fn mark_new() {
    if let Some((book, line, mark)) = NEW.get() {
        NEW.set(None);
        count(if book.set_mark(line, mark) { MARKED } else { FULL });
    }
}

/// A list gets a new line, on the frame thread.
extern "C" fn new_line(list: usize) -> usize {
    let Some(x4) = TAKEN.x4::<NewLine>(NEW_LINE) else { return 0 };
    if !gate::on_frame_thread() {
        return x4(list);
    }
    mark_new();
    let line = x4(list);
    if companies::are_several()
        && let Some(book) = views::holder(Address::new(list))
    {
        let mark = mark_now(book);
        NEW.set((mark != 0).then_some((book, Address::new(line), mark)));
    }
    line
}

/// A book is saved: the line made last has its mark by then.
extern "C" fn save_book(book: usize, to: usize) -> usize {
    mark_new();
    TAKEN.x4::<SaveBook>(SAVE_BOOK).map_or(0, |x4| x4(book, to))
}

/// The view of `book` for this PC's company; None: all of it.
fn view(book: Book) -> Option<Address> {
    let company = own_company()?;
    if !gate::on_hud_thread() {
        mark_new();
    }
    let view = views::view(book, views::own(book)?, company, COUNTS.at(MARKED) + COUNTS.at(CLEARED))?;
    count(READS);
    Some(view)
}

/// The view of the book at `at` when it is one of X4's, else `at`.
fn seen(at: usize) -> usize {
    let book = BOOKS.into_iter().find(|&book| views::own(book) == Some(Address::new(at)));
    book.and_then(view).map_or(at, Address::value)
}

/// The pages' reads of a book, and nobody else's: the book in the first argument.
extern "C" fn lines_of_all(book: usize, place: usize, from: usize, many: usize) -> usize {
    TAKEN.x4::<LinesOfAll>(LINES_OF_ALL).map_or(0, |x4| x4(seen(book), place, from, many))
}

/// The same of one kind.
extern "C" fn lines_of_kind(book: usize, place: usize, from: usize, many: usize, kind: usize) -> usize {
    TAKEN.x4::<LinesOfKind>(LINES_OF_KIND).map_or(0, |x4| x4(seen(book), place, from, many, kind))
}

/// How many messages of a kind, or how many unread ones.
extern "C" fn count_messages(book: usize, kind: i32, is_unread: u8) -> usize {
    TAKEN.x4::<CountMessages>(COUNT_MESSAGES).map_or(0, |x4| x4(seen(book), kind, is_unread))
}

/// The two counts of unread messages.
extern "C" fn count_unread(place: usize, second: usize, third: usize, book: usize) -> usize {
    TAKEN.x4::<CountUnread>(COUNT_UNREAD).map_or(place, |x4| x4(place, second, third, seen(book)))
}

/// GetNumLogbook(the kind): X4's own counts where it stands.
extern "C" fn count_logbook(lua: LuaState) -> i32 {
    let Some(view) = view(Book::Logbook) else {
        return TAKEN.x4::<LuaFunction>(COUNT_LOGBOOK).map_or(0, |x4| x4(lua));
    };
    let mut lua = Lua::from_state(lua);
    let count: usize =
        lists_of(Book::Logbook, view, kind(&lua, 1)).map(|list| views::lines(list).count()).sum();
    lua.push_number(count as f64);
    1
}

/// GetNumTickerCache(the kind): there is one kind.
extern "C" fn count_notices(kind: usize) -> u32 {
    let view = if kind == 0 { None } else { view(Book::Notices) };
    let Some(view) = view else {
        return TAKEN.x4::<CountNotices>(COUNT_NOTICES).map_or(0, |x4| x4(kind));
    };
    views::each_list(Book::Notices, view).map(|list| views::lines(list).count() as u32).sum()
}

/// The lists of kind `kind` in the view of `book`, 0: all.
fn lists_of(book: Book, view: Address, kind: usize) -> impl Iterator<Item = Address> {
    views::each_list(book, view)
        .enumerate()
        .filter(move |&(i, _)| kind == 0 || kind == i + 1)
        .map(|(_, list)| list)
}

/// The number of the kind called `name` by X4's function at `rva`, from 1 on; 0: all.
fn kind_named(rva: u32, name: &[u8]) -> usize {
    let text = [name.as_ptr() as usize, name.len()];
    let named = image::address(rva).as_c_fn::<KindNamed>();
    named.map_or(0, |named| named(0, text.as_ptr() as usize)).clamp(0, 8) as usize
}

/// The kind of the logbook's lines whose name is argument `index`.
fn kind(lua: &Lua, index: i32) -> usize {
    lua.text(index).map_or(0, |name| kind_named(KIND_NAMED, name))
}

/// `line` is cleared: its player sees it no more; the others' lines are not in their view, and stay.
fn clear(book: Book, line: Address) {
    if book.set_mark(line, NOBODY) {
        count(CLEARED);
    }
}

/// ClearLogbook(how many to keep, the kind): the page's button. X4's own frees the lines, everybody's.
extern "C" fn clear_logbook(lua: LuaState) -> i32 {
    let Some(view) = view(Book::Logbook) else {
        return TAKEN.x4::<LuaFunction>(CLEAR_LOGBOOK).map_or(0, |x4| x4(lua));
    };
    let lua = Lua::from_state(lua);
    let (keep, kind) = (to_u64_c(lua.number(1).clamp(0.0, MOST)) as usize, kind(&lua, 2));
    let clear = |line| clear(Book::Logbook, line);
    lists_of(Book::Logbook, view, kind).for_each(|list| views::lines(list).rev().skip(keep).for_each(clear));
    0
}

/// RemoveReadMessages(the kind): no page of X4's asks for it, a mod's may. X4's own reads the lines through our doors and
/// then frees them by their places, which are others in the whole book.
extern "C" fn remove_read(name: *const c_char) {
    let view = view(Book::Messages);
    let (Some(view), Some(name)) = (view, ffi::cstr(name)) else {
        if let Some(x4) = TAKEN.x4::<RemoveRead>(REMOVE_READ) {
            x4(name);
        }
        return;
    };
    let clear = |line| clear(Book::Messages, line);
    lists_of(Book::Messages, view, kind_named(MESSAGES_NAMED, name))
        .for_each(|list| views::lines(list).filter(|&line| !is_unread(line)).for_each(clear));
}

/// RemoveLogbookEntry(the line's place from 1 on, the kind): the map's button for one line.
extern "C" fn remove_line(lua: LuaState) -> i32 {
    let Some(view) = view(Book::Logbook) else {
        return TAKEN.x4::<LuaFunction>(REMOVE_LINE).map_or(0, |x4| x4(lua));
    };
    let lua = Lua::from_state(lua);
    let (place, kind) = (lua.number(1), kind(&lua, 2));
    if place >= 1.0 {
        let from = to_u64_c(place.min(MOST)) as usize - 1;
        let mut line = [0usize; 1];
        let to = line.as_mut_ptr() as usize;
        let found = match kind {
            0 => TAKEN.x4::<LinesOfAll>(LINES_OF_ALL).map(|x4| x4(view.value(), to, from, 1)),
            _ => TAKEN.x4::<LinesOfKind>(LINES_OF_KIND).map(|x4| x4(view.value(), to, from, 1, kind - 1)),
        };
        if found == Some(1) {
            clear(Book::Logbook, Address::new(line[0]));
        }
    }
    0
}
