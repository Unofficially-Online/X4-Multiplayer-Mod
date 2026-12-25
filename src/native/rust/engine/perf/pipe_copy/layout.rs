//! How an export's arguments and result lie in registers, on the stack and in memory (Win64): enough to repeat a call
//! with the same arguments, to hand its answer to another caller and to compare two answers.
use core::ffi::CStr;

/// A struct X4 fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Layout {
    /// Its size.
    pub(super) bytes: usize,
    /// Offsets of its texts (`const char *`).
    pub(super) texts: &'static [usize],
    /// Ranges of padding (never compared).
    pub(super) pads: &'static [(usize, usize)],
}

/// One argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Arg {
    /// An integer, a bool or an ID of so many bytes.
    Word(usize),
    /// A float of so many bytes.
    Float(usize),
    /// A text.
    Text,
    /// The caller's struct to fill.
    Out(Layout),
    /// The caller's array to fill; the next argument is its room, the result the count.
    List(Layout),
}

/// The result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    /// In rax.
    Word(usize),
    /// In xmm0.
    Float(usize),
    /// A text's address in rax.
    Text,
    /// In the caller's memory: its address comes first, before the arguments, and goes back in rax.
    Struct(Layout),
}

/// One export the wall can ask ahead.
pub(super) struct Ask {
    /// X4's name of it.
    pub(super) name: &'static CStr,
    /// Its arguments.
    pub(super) args: &'static [Arg],
    /// Its result.
    pub(super) answer: Answer,
}

impl Ask {
    /// The struct result's address takes the first place.
    pub(super) fn first(&self) -> usize {
        usize::from(matches!(self.answer, Answer::Struct(_)))
    }

    /// Where the memory argument `i` has filled starts in the memory of one answer: after the struct result and the
    /// structs of the arguments before it, 16 bytes aligned. For `args.len()`: the bytes of all but a list, which comes
    /// last.
    pub(super) fn place(&self, i: usize) -> usize {
        let result =
            if let Answer::Struct(layout) = &self.answer { layout.bytes.next_multiple_of(16) } else { 0 };
        let before = self.args[..i].iter().map(|arg| match arg {
            Arg::Out(layout) => layout.bytes.next_multiple_of(16),
            _ => 0,
        });
        result + before.sum::<usize>()
    }
}

/// The low `bytes` bytes of `value`.
pub(super) fn low(value: u64, bytes: usize) -> u64 {
    if bytes >= 8 { value } else { value & ((1 << (8 * bytes)) - 1) }
}

/// `a` and `b` hold the same value of this layout: the same bytes outside texts and padding (texts are compared by
/// the caller, which knows where they point).
pub(super) fn same(layout: &Layout, a: &[u8], b: &[u8]) -> bool {
    (0..layout.bytes).all(|i| {
        a[i] == b[i]
            || layout.pads.iter().any(|(from, to)| (*from..*to).contains(&i))
            || layout.texts.iter().any(|at| (*at..at + 8).contains(&i))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Padding and texts do not count, every other byte does.
    #[test]
    fn only_real_bytes_are_compared() {
        let layout = Layout { bytes: 24, texts: &[0], pads: &[(21, 24)] };
        let a = [1u8; 24];
        let mut b = a;
        b[0] = 9;
        b[23] = 9;
        assert!(same(&layout, &a, &b));
        b[20] = 9;
        assert!(!same(&layout, &a, &b));
        assert_eq!((low(0x1234, 1), low(u64::MAX, 4), low(5, 8)), (0x34, 0xffff_ffff, 5));
    }

    /// Two structs of one answer do not lie on each other (a list's room comes after both).
    #[test]
    fn every_filled_argument_has_its_own_memory() {
        const EIGHT: Layout = Layout { bytes: 8, texts: &[], pads: &[] };
        const ARGS: &[Arg] = &[
            Arg::Word(8),
            Arg::Out(Layout { bytes: 48, ..EIGHT }),
            Arg::Out(Layout { bytes: 1, ..EIGHT }),
            Arg::List(EIGHT),
        ];
        let args = ARGS;
        let ask = Ask { name: c"two", args, answer: Answer::Word(8) };
        assert_eq!((ask.place(1), ask.place(2), ask.place(3), ask.place(4)), (0, 48, 64, 64));
        let result = Answer::Struct(Layout { bytes: 24, texts: &[], pads: &[] });
        assert_eq!(Ask { name: c"three", args, answer: result }.place(1), 32);
    }
}
