//! A book of X4's make that holds one company's lines only: the same lines, not copies. Made anew when X4's own changes.
use x4::{Address, Cell};

use super::lines::{BOOKS, Book, book, is_seen, is_unread, list};

/// The lists of a book, at most.
const LISTS: usize = 8;
/// The room for all three books' lines.
const ROOM: usize = start(BOOKS.len());
/// What a view was made from: the book's address, its next line's number, the company and how often a mark was changed; and
/// each list with its unread ones.
type Source = [usize; 4 + LISTS * (list::WORDS + 1)];

/// Where the lines of X4's book number `i` begin.
const fn start(i: usize) -> usize {
    let (mut at, mut before) = (0, 0);
    while before < i {
        at += BOOKS[before].lists() * BOOKS[before].room();
        before += 1;
    }
    at
}

/// The views' own words, the lists and the unread counts they point at, and their lines (the frame thread's).
static HEADS: Cell<[[usize; book::WORDS]; BOOKS.len()]> = Cell::new([[0; book::WORDS]; BOOKS.len()]);
/// The lists.
static LIST: Cell<[[usize; LISTS * list::WORDS]; BOOKS.len()]> =
    Cell::new([[0; LISTS * list::WORDS]; BOOKS.len()]);
/// The unread counts.
static UNREAD: Cell<[[usize; LISTS]; BOOKS.len()]> = Cell::new([[0; LISTS]; BOOKS.len()]);
/// The lines.
static LINES: Cell<[usize; ROOM]> = Cell::new([0; ROOM]);
/// What each was made from.
static SOURCES: Cell<[Source; BOOKS.len()]> = Cell::new([[0; 4 + LISTS * (list::WORDS + 1)]; BOOKS.len()]);

/// The address of row `i` of `rows`.
fn row<const N: usize>(rows: &Cell<[[usize; N]; BOOKS.len()]>, i: usize) -> Address {
    Address::new(rows.as_ptr() as usize).offset(i * N * size_of::<usize>())
}

/// The word at `at` of something of X4's.
fn word(of: Address, at: usize) -> usize {
    of.offset(at).load_plain::<usize>()
}

/// The lists of the book at `at`, when they are as many as X4 makes.
fn lists(which: Book, at: Address) -> Option<impl Iterator<Item = Address>> {
    let (begin, end) = (word(at, book::LISTS), word(at, book::LISTS_END));
    let step = list::WORDS * size_of::<usize>();
    let count = end.checked_sub(begin)? / step;
    (count == which.lists()).then(|| (0..count).map(move |i| Address::new(begin + i * step)))
}

/// The lines of a list, the oldest first.
pub(super) fn lines(list: Address) -> impl DoubleEndedIterator<Item = Address> {
    let (at, room) = (word(list, list::LINES), word(list, list::ROOM));
    let (first, count) = (word(list, list::FIRST), word(list, list::COUNT).min(room));
    (0..count)
        .map(move |i| Address::new(word(Address::new(at), ((first + i) & (room - 1)) * size_of::<usize>())))
}

/// The lists of the book or view at `at`.
pub(super) fn each_list(which: Book, at: Address) -> impl Iterator<Item = Address> {
    lists(which, at).into_iter().flatten()
}

/// The book `which` is, None while X4 has none.
pub(super) fn own(which: Book) -> Option<Address> {
    which.cell().read::<Address>().filter(|at| !at.is_null())
}

/// Whose list is `list`: the book and which kind of line.
pub(super) fn holder(list: Address) -> Option<Book> {
    BOOKS.into_iter().find(|&which| {
        own(which).and_then(|at| lists(which, at)).is_some_and(|mut lists| lists.any(|own| own == list))
    })
}

/// The view of the book `which` at `at` for company `company`; `changes`: how often a mark was changed. None when the
/// book is not as we know it.
pub(super) fn view(which: Book, at: Address, company: u8, changes: usize) -> Option<Address> {
    let i = which as usize;
    let mut source: Source = [0; 4 + LISTS * (list::WORDS + 1)];
    source[..4].copy_from_slice(&[at.value(), word(at, book::NEXT), usize::from(company), changes]);
    let unread = Address::new(word(at, book::UNREAD));
    for (n, (list, words)) in lists(which, at)?.zip(source[4..].chunks_exact_mut(list::WORDS + 1)).enumerate()
    {
        words[0] = word(unread, n * size_of::<usize>());
        (0..list::WORDS).for_each(|w| words[w + 1] = word(list, w * size_of::<usize>()));
    }
    if SOURCES.at(i) != source {
        make(which, at, company);
        SOURCES.set_at(i, source);
    }
    Some(row(&HEADS, i))
}

/// The view is made anew.
fn make(which: Book, at: Address, company: u8) {
    let i = which as usize;
    for (n, list) in each_list(which, at).enumerate() {
        let begin = start(i) + n * which.room();
        let (mut count, mut unread) = (0, 0);
        LINES.with_mut(|own| {
            let room = &mut own[begin..begin + which.room()];
            let seen = lines(list).filter(|&line| is_seen(which.mark(line), company));
            for (place, line) in room.iter_mut().zip(seen) {
                *place = line.value();
                count += 1;
                unread += usize::from(is_unread(line));
            }
        });
        let place = LINES.as_ptr() as usize + begin * size_of::<usize>();
        let words = [word(list, 0), place, which.room(), 0, count];
        let own = row(&LIST, i).offset(n * list::WORDS * size_of::<usize>());
        words
            .into_iter()
            .enumerate()
            .for_each(|(w, value)| own.offset(w * size_of::<usize>()).store_plain(value));
        row(&UNREAD, i).offset(n * size_of::<usize>()).store_plain(unread);
    }
    let mut head: [usize; book::WORDS] = core::array::from_fn(|w| word(at, w * size_of::<usize>()));
    let mut set = |field: usize, value: Address| head[field / size_of::<usize>()] = value.value();
    let (own, unread) = (row(&LIST, i), row(&UNREAD, i));
    set(book::LISTS, own);
    set(book::LISTS_END, own.offset(which.lists() * list::WORDS * size_of::<usize>()));
    set(book::UNREAD, unread);
    set(book::UNREAD + size_of::<usize>(), unread.offset(which.lists() * size_of::<usize>()));
    HEADS.set_at(i, head);
}

/// A new world: every view is made anew.
pub(super) fn forget() {
    SOURCES.fill([0; 4 + LISTS * (list::WORDS + 1)]);
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::boxed::Box;
    use std::vec::Vec;

    use super::super::lines::tests::Line;
    use super::super::lines::{EVERYBODY, NOBODY};
    use super::*;

    /// A book as X4 makes it: its words, its lists, its unread counts, and each list's ring.
    struct Made {
        head: Box<[usize; book::WORDS]>,
        lists: Vec<[usize; list::WORDS]>,
        unread: Vec<usize>,
        rings: Vec<Vec<usize>>,
    }

    impl Made {
        /// An empty book with rings of eight, the first line at place six: they run over the end.
        fn new(which: Book) -> Self {
            let mut rings: Vec<Vec<usize>> = (0..which.lists()).map(|_| std::vec![0; 8]).collect();
            let lists: Vec<_> =
                rings.iter_mut().map(|ring| [0, ring.as_mut_ptr() as usize, 8, 6, 0]).collect();
            let mut made =
                Self { head: Box::new([0; book::WORDS]), lists, unread: std::vec![0; which.lists()], rings };
            let begin = made.lists.as_ptr() as usize;
            made.head[1] = begin;
            made.head[2] = begin + made.lists.len() * list::WORDS * 8;
            made.head[4] = made.unread.as_ptr() as usize;
            made.head[8] = 1;
            made
        }

        /// A new line of kind `kind`.
        fn add(&mut self, kind: usize, line: Address) {
            let [.., first, count] = &mut self.lists[kind];
            self.rings[kind][(*first + *count) & 7] = line.value();
            *count += 1;
            self.unread[kind] += usize::from(is_unread(line));
            self.head[8] += 1;
        }

        fn at(&self) -> Address {
            Address::new(self.head.as_ptr() as usize)
        }
    }

    /// The lines of kind `kind` in the book at `at`, and how many it calls unread.
    fn read(which: Book, at: Address, kind: usize) -> (Vec<Address>, usize) {
        let list = lists(which, at).expect("lists").nth(kind).expect("list");
        (lines(list).collect(), word(Address::new(word(at, book::UNREAD)), kind * 8))
    }

    /// Each company reads its own lines and everybody's, in X4's order, and nobody a cleared one; X4's book stays as it is.
    #[test]
    fn a_company_reads_its_own_lines() {
        for which in [Book::Logbook, Book::Messages] {
            let marks = [0, 2, EVERYBODY, 3, 2, NOBODY];
            let mut made: Vec<Box<Line>> =
                (0..marks.len()).map(|i| Box::new(Line::new(i % 2 == 0))).collect();
            let at: Vec<Address> = made.iter_mut().map(|line| line.at()).collect();
            let mut book = Made::new(which);
            for (&line, mark) in at.iter().zip(marks) {
                if mark != 0 {
                    assert!(which.set_mark(line, mark));
                }
                book.add(1, line);
            }
            let see = |company| read(which, view(which, book.at(), company, 0).expect("view"), 1);
            assert_eq!(see(1), (std::vec![at[0], at[2]], 0));
            assert_eq!(see(2), (std::vec![at[1], at[2], at[4]], 1));
            assert_eq!(see(3), (std::vec![at[2], at[3]], 1));
            assert_eq!(read(which, book.at(), 1), (at.clone(), 3));
            let other = view(which, book.at(), 2, 0).expect("view");
            assert!(read(which, other, 0).0.is_empty() && other != book.at());
        }
    }

    /// A new line, one read since and one cleared since are seen at the next look.
    #[test]
    fn a_view_follows_the_book() {
        let which = Book::Notices;
        let mut made: Vec<Box<Line>> = (0..3).map(|_| Box::new(Line::new(false))).collect();
        let at: Vec<Address> = made.iter_mut().map(|line| line.at()).collect();
        let mut book = Made::new(which);
        book.add(0, at[0]);
        let see = |book: &Made, changes| read(which, view(which, book.at(), 1, changes).expect("view"), 0);
        assert_eq!(see(&book, 0), (std::vec![at[0]], 1));
        book.add(0, at[1]);
        assert_eq!(see(&book, 0), (std::vec![at[0], at[1]], 2));
        assert!(which.set_mark(at[0], NOBODY));
        assert_eq!(see(&book, 1), (std::vec![at[1]], 1));
    }

    /// A book with other lists than X4 9.00's is left alone.
    #[test]
    fn a_book_we_do_not_know_has_no_view() {
        let book = Made::new(Book::Messages);
        assert!(view(Book::Logbook, book.at(), 1, 0).is_none());
    }
}
