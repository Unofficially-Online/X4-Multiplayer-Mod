//! X4's three books and the mark of a line's company in them.
use x4::{Address, image};

/// The marks: 0 for none, a company's number from 2 on, and these two.
pub(super) const EVERYBODY: u8 = 9;
/// Cleared by its player.
pub(super) const NOBODY: u8 = 10;

/// What our mark in a picture's name begins with; one byte follows.
const KEY: [u8; 5] = *b"x4lan";
/// The room a text of X4's has in itself.
const SHORT: u64 = 15;

/// X4's three books, of one make.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Book {
    /// The logbook.
    Logbook,
    /// The messages.
    Messages,
    /// The notices that were shown.
    Notices,
}

/// All of them.
pub(super) const BOOKS: [Book; 3] = [Book::Logbook, Book::Messages, Book::Notices];

/// The fields of a book.
pub(super) mod book {
    /// Its lists: begin and end; one list for each kind of line.
    pub(in super::super) const LISTS: usize = 0x08;
    /// The end of them.
    pub(in super::super) const LISTS_END: usize = 0x10;
    /// How many of each list are unread: begin.
    pub(in super::super) const UNREAD: usize = 0x20;
    /// The number of the next line.
    pub(in super::super) const NEXT: usize = 0x40;
    /// The words we know of it.
    pub(in super::super) const WORDS: usize = 9;
}

/// The fields of a list: a ring of pointers to lines, its room a power of two.
pub(super) mod list {
    /// The pointers.
    pub(in super::super) const LINES: usize = 0x08;
    /// The room.
    pub(in super::super) const ROOM: usize = 0x10;
    /// Where the oldest is.
    pub(in super::super) const FIRST: usize = 0x18;
    /// How many.
    pub(in super::super) const COUNT: usize = 0x20;
    /// The words of one list.
    pub(in super::super) const WORDS: usize = 5;
}

/// The fields of a line.
mod line {
    /// Money that came with it, in cents: a message's and a notice's is always 0, a message's is shown in whole credits.
    pub(super) const BONUS: usize = 0xe8;
    /// The name of its picture; a line of the logbook has none.
    pub(super) const PICTURE: usize = 0xf0;
    /// How long that name is.
    pub(super) const PICTURE_SIZE: usize = 0x100;
    /// The room for it.
    pub(super) const PICTURE_ROOM: usize = 0x108;
    /// 1: read.
    pub(super) const READ: usize = 0x11a;
}

impl Book {
    /// Where X4 keeps its address.
    const fn rva(self) -> u32 {
        match self {
            Self::Logbook => 0x6cf_18b8,
            Self::Messages => 0x6cf_18c0,
            Self::Notices => 0x6cf_18d0,
        }
    }

    /// The place of its address.
    pub(super) fn cell(self) -> Address {
        image::address(self.rva())
    }

    /// The kinds of lines it has, at most.
    pub(super) const fn lists(self) -> usize {
        match self {
            Self::Logbook => 8,
            Self::Messages => 2,
            Self::Notices => 1,
        }
    }

    /// The lines of one kind X4 keeps, at most, rounded up to a power of two.
    pub(super) const fn room(self) -> usize {
        match self {
            Self::Logbook | Self::Messages => 8192,
            Self::Notices => 128,
        }
    }

    /// Whether the mark lies in the picture's name, else in the money.
    fn is_in_name(self) -> bool {
        self == Self::Logbook
    }

    /// The mark of `line`.
    pub(super) fn mark(self, line: Address) -> u8 {
        if self.is_in_name() {
            let size = line.offset(line::PICTURE_SIZE).load_plain::<u64>();
            if size as usize != KEY.len() + 1 {
                return 0;
            }
            let name = line.offset(line::PICTURE).load_plain::<[u8; 6]>();
            let mark = name[KEY.len()].wrapping_sub(b'0');
            return if name.starts_with(&KEY) && mark <= NOBODY { mark } else { 0 };
        }
        u8::try_from(line.offset(line::BONUS).load_plain::<u64>())
            .ok()
            .filter(|&mark| mark <= NOBODY)
            .unwrap_or(0)
    }

    /// `line` is marked, when its field is free or ours. False: it is X4's own.
    pub(super) fn set_mark(self, line: Address, mark: u8) -> bool {
        if !self.is_in_name() {
            let is_free = line.offset(line::BONUS).load_plain::<u64>() <= u64::from(NOBODY);
            if is_free {
                line.offset(line::BONUS).store_plain(u64::from(mark));
            }
            return is_free;
        }
        let size = line.offset(line::PICTURE_SIZE);
        let is_free = line.offset(line::PICTURE_ROOM).load_plain::<u64>() == SHORT
            && (size.load_plain::<u64>() == 0 || self.mark(line) != 0);
        if is_free {
            let mut name = [0; 8];
            name[..KEY.len()].copy_from_slice(&KEY);
            name[KEY.len()] = b'0' + mark;
            line.offset(line::PICTURE).store_plain(name);
            size.store_plain(KEY.len() as u64 + 1);
        }
        is_free
    }
}

/// Whether a player of company `own` sees a line with this mark.
pub(super) fn is_seen(mark: u8, own: u8) -> bool {
    match mark {
        0 => own == 1,
        EVERYBODY => true,
        _ => mark == own,
    }
}

/// Whether `line` waits to be read.
pub(super) fn is_unread(line: Address) -> bool {
    line.offset(line::READ).load_plain::<u8>() == 0
}

#[cfg(test)]
pub(super) mod tests {
    extern crate std;

    use super::*;

    /// A line as X4 makes it.
    #[repr(C, align(8))]
    pub(in super::super) struct Line([u8; 0x120]);

    impl Line {
        /// A new line, read or not.
        pub(in super::super) fn new(is_read: bool) -> Self {
            let mut line = Self([0; 0x120]);
            line.0[line::PICTURE_ROOM] = SHORT as u8;
            line.0[line::READ] = u8::from(is_read);
            line
        }

        /// Its address.
        pub(in super::super) fn at(&mut self) -> Address {
            Address::new(self.0.as_mut_ptr() as usize)
        }
    }

    /// Each book keeps every mark, and takes a new one in its place.
    #[test]
    fn a_line_keeps_its_mark() {
        for book in BOOKS {
            let mut line = Line::new(true);
            assert_eq!(book.mark(line.at()), 0);
            for mark in (2..=NOBODY).chain([3]) {
                assert!(book.set_mark(line.at(), mark));
                assert_eq!(book.mark(line.at()), mark);
            }
        }
    }

    /// What X4 itself wrote there stays, and is no mark.
    #[test]
    fn a_picture_or_money_of_x4s_stays() {
        let mut line = Line::new(true);
        let at = line.at();
        at.offset(line::PICTURE).store_plain(*b"x4boso");
        at.offset(line::PICTURE_SIZE).store_plain(6u64);
        at.offset(line::BONUS).store_plain(150_000u64);
        for book in BOOKS {
            assert!(!book.set_mark(at, 2));
            assert_eq!(book.mark(at), 0);
        }
        assert_eq!(at.offset(line::PICTURE).load_plain::<[u8; 6]>(), *b"x4boso");
        assert_eq!(at.offset(line::BONUS).load_plain::<u64>(), 150_000);
    }

    /// Without a mark it is the first company's; a cleared one is nobody's.
    #[test]
    fn who_sees_a_line() {
        let seen_by = |mark| (1..=8).filter(move |&own| is_seen(mark, own)).collect::<std::vec::Vec<u8>>();
        assert_eq!(seen_by(0), [1]);
        assert_eq!(seen_by(2), [2]);
        assert_eq!(seen_by(8), [8]);
        assert_eq!(seen_by(EVERYBODY).len(), 8);
        assert!(seen_by(NOBODY).is_empty());
    }
}
