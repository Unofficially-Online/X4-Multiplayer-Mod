//! The thunks of `heap_search` with X4's registers and X4's frames, but without X4: the frames below have the stack and
//! the registers of X4's two functions at the place of the jump, and note what a thunk leaves in them and where it goes.
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]
use crate::heap_search::{self, WAYS};

/// The registers and stack places a frame loads and notes, by the thunks' names for them.
#[repr(C)]
#[derive(Clone, Copy)]
struct Frame {
    /// r15.
    list: *const u64,
    /// rdx in the search, rbp in the returned piece.
    count: u64,
    /// r10 and r13: the bytes wanted, the alignment less 1; r14 and r12: where the piece starts and ends.
    asked: [u64; 2],
    /// rdi and r12, or r10 and r9: before the thunk what X4 has there, behind it the answer.
    answer: [u64; 2],
    /// rbx and rsi (and r13, rdi in the returned piece): the thunk must leave them.
    kept: [u64; 2],
    /// The way it took.
    way: u64,
    /// r8 (what X4's loop starts from).
    zero: u64,
    /// r14 behind the search: the alignment's complement.
    complement: u64,
    /// The answer's places on the stack.
    stored: [u64; 2],
    /// The stack pointer against the frame's: 0.
    stack: u64,
}

#[cfg(windows)]
core::arch::global_asm!(
    ".text",
    ".p2align 4",
    ".globl x4_test_heap_search_frame",
    "x4_test_heap_search_frame:",
    "push rbp",
    "push rbx",
    "push rsi",
    "push rdi",
    "push r12",
    "push r13",
    "push r14",
    "push r15",
    "mov rbp, rsp",
    "sub rsp, 0x58",
    "mov qword ptr [rbp + 0x48], rdx",
    "mov rax, rcx",
    "mov r15, qword ptr [rdx]",
    "mov r10, qword ptr [rdx + 16]",
    "mov r13, qword ptr [rdx + 24]",
    "mov rdi, qword ptr [rdx + 32]",
    "mov r12, qword ptr [rdx + 40]",
    "mov rbx, qword ptr [rdx + 48]",
    "mov rsi, qword ptr [rdx + 56]",
    "mov rdx, qword ptr [rdx + 8]",
    "mov qword ptr [rbp + 0x60], rdi",
    "mov qword ptr [rbp - 0x20], r12",
    "mov r8d, 77",
    "mov r11d, 77",
    "jmp rax",
    "5:",
    "mov rax, qword ptr [rbp + 0x48]",
    "mov qword ptr [rax], r15",
    "mov qword ptr [rax + 8], rdx",
    "mov qword ptr [rax + 16], r10",
    "mov qword ptr [rax + 24], r13",
    "mov qword ptr [rax + 32], rdi",
    "mov qword ptr [rax + 40], r12",
    "mov qword ptr [rax + 48], rbx",
    "mov qword ptr [rax + 56], rsi",
    "mov qword ptr [rax + 64], rcx",
    "or r8, r11", // both 0 in front of X4's loop
    "mov qword ptr [rax + 72], r8",
    "mov qword ptr [rax + 80], r14",
    "mov rcx, qword ptr [rbp + 0x60]",
    "mov qword ptr [rax + 88], rcx",
    "mov rcx, qword ptr [rbp - 0x20]",
    "mov qword ptr [rax + 96], rcx",
    "lea rcx, [rsp + 0x58]",
    "sub rcx, rbp",
    "mov qword ptr [rax + 104], rcx",
    "mov rsp, rbp",
    "jmp 7f",
    ".p2align 4",
    ".globl x4_test_heap_return_frame",
    "x4_test_heap_return_frame:",
    "push rbx",
    "push rbp",
    "push rsi",
    "push rdi",
    "push r12",
    "push r13",
    "push r14",
    "push r15",
    "sub rsp, 0x38",
    "mov qword ptr [rsp + 0x90], rdx",
    "mov rax, rcx",
    "mov r15, qword ptr [rdx]",
    "mov rbp, qword ptr [rdx + 8]",
    "mov r14, qword ptr [rdx + 16]",
    "mov r12, qword ptr [rdx + 24]",
    "mov r10, qword ptr [rdx + 32]",
    "mov r9, qword ptr [rdx + 40]",
    "mov rbx, qword ptr [rdx + 48]",
    "mov rsi, qword ptr [rdx + 56]",
    "mov r13, rbx",
    "mov rdi, rsi",
    "mov qword ptr [rsp + 0x80], r9",
    "mov r8d, 77",
    "jmp rax",
    "6:",
    "mov rax, qword ptr [rsp + 0x90]",
    "mov qword ptr [rax], r15",
    "mov qword ptr [rax + 8], rbp",
    "mov qword ptr [rax + 16], r14",
    "mov qword ptr [rax + 24], r12",
    "mov qword ptr [rax + 32], r10",
    "mov qword ptr [rax + 40], r9",
    "and rbx, r13",
    "mov qword ptr [rax + 48], rbx",
    "and rsi, rdi",
    "mov qword ptr [rax + 56], rsi",
    "mov qword ptr [rax + 64], rdx",
    "mov qword ptr [rax + 72], r8",
    "mov qword ptr [rax + 80], rcx", // the list again in front of X4's loop
    "mov rcx, qword ptr [rsp + 0x80]",
    "mov qword ptr [rax + 88], rcx",
    "mov qword ptr [rax + 96], rcx",
    "mov qword ptr [rax + 104], 0",
    "add rsp, 0x38",
    "pop r15",
    "pop r14",
    "pop r13",
    "pop r12",
    "pop rdi",
    "pop rsi",
    "pop rbp",
    "pop rbx",
    "ret",
    "7:",
    "pop r15",
    "pop r14",
    "pop r13",
    "pop r12",
    "pop rdi",
    "pop rsi",
    "pop rbx",
    "pop rbp",
    "ret",
    // the ways, 16 bytes each
    ".p2align 4",
    ".globl x4_test_heap_ways",
    "x4_test_heap_ways:",
    "mov ecx, 0",
    "jmp 5b",
    ".p2align 4",
    "mov ecx, 1",
    "jmp 5b",
    ".p2align 4",
    "mov ecx, 2",
    "jmp 5b",
    ".p2align 4",
    "mov ecx, 3",
    "jmp 5b",
    ".p2align 4",
    "mov edx, 4",
    "jmp 6b",
    ".p2align 4",
    "mov edx, 5",
    "jmp 6b",
    ".p2align 4",
    "mov edx, 6",
    "jmp 6b",
    ".p2align 4",
    "mov edx, 7",
    "jmp 6b",
    ".p2align 4",
    "mov edx, 8",
    "jmp 6b",
    ".p2align 4",
    "mov edx, 9",
    "jmp 6b",
);

#[cfg(windows)]
unsafe extern "C" {
    fn x4_test_heap_search_frame(thunk: *const core::ffi::c_void, frame: *mut Frame);
    fn x4_test_heap_return_frame(thunk: *const core::ffi::c_void, frame: *mut Frame);
    fn x4_test_heap_ways();
}

/// -1 in a register: nothing found.
const NONE: u64 = u64::MAX;
/// Nine pieces: a sliver, one of 0x900 at 0x1010, an empty place, two of 0x1000, slivers, and one of 0x40000.
const LIST: [[u64; 3]; 9] = [
    [0x100, 0x20, 1],
    [0x1010, 0x900, 1],
    [0, 0, 0],
    [0x4000, 0x1000, 1],
    [0x8000, 0x1000, 1],
    [0x9100, 0x10, 1],
    [0x9200, 0x10, 1],
    [0x9300, 0x10, 1],
    [0x1_0000, 0x4_0000, 1],
];

/// Every thunk once for each kind of answer, on, off and looking only; 0, or the number of the first case that went
/// wrong. In a test's process only: the thunks' ways and counters are the game's.
pub fn thunks() -> u32 {
    #[cfg(windows)]
    {
        if !heap_search::wide() {
            return 0;
        }
        for way in 0..WAYS {
            heap_search::set_place(way, x4_test_heap_ways as *const () as usize + 16 * way);
        }
        let ([search, back, _], [look, both, one]) = (heap_search::thunks(false), heap_search::thunks(true));
        let run = |frame_of: unsafe extern "C" fn(*const core::ffi::c_void, *mut Frame),
                   thunk: Option<crate::hook::Code>,
                   asked: [u64; 2],
                   answer: [u64; 2]| {
            let mut frame = Frame {
                list: LIST.as_ptr().cast(),
                count: LIST.len() as u64,
                asked,
                answer,
                kept: [0x1111_2222_3333_4444, 0x5555_6666_7777_8888],
                way: NONE,
                zero: 0,
                complement: 0,
                stored: [0; 2],
                stack: 0,
            };
            let thunk = thunk?;
            // SAFETY: the frame has X4's registers for this thunk, and all ways lead back into it.
            unsafe { frame_of(thunk.as_c(), &mut frame) };
            let kept = frame.list == LIST.as_ptr().cast()
                && frame.asked == asked
                && frame.kept == [0x1111_2222_3333_4444, 0x5555_6666_7777_8888]
                && frame.stack == 0;
            kept.then_some(frame)
        };
        // the bytes wanted, the alignment less 1, X4's answer
        let searches = [
            ([0x900, 0xf], [1, NONE]),       // to the byte
            ([0xf80, 0xff], [3, NONE]),      // closely: the first of two
            ([0x2000, 0xfff], [NONE, 8]),    // the largest
            ([0x10_0000, 0xfff], [NONE; 2]), // none
        ];
        // where the piece starts and ends, X4's answer
        let returns = [
            ([0x5000, 0x8000], [3, 4]),
            ([0x5000, 0x5100], [3, NONE]),
            ([0x7000, 0x8000], [NONE, 4]),
            ([0x6000, 0x6100], [NONE; 2]),
        ];
        let mut case = 0;
        for on in [true, false] {
            heap_search::set(on);
            for (asked, answer) in searches {
                case += 1;
                let Some(f) = run(x4_test_heap_search_frame, search, asked, [NONE; 2]) else { return case };
                let close = f.answer[0] == answer[0] && (answer[0] != NONE || f.answer[1] == answer[1]);
                let ours = f.way == 1 && close && f.stored == f.answer;
                let x4s = f.way == 0 && f.zero == 0 && f.answer == [NONE; 2] && f.count == LIST.len() as u64;
                if !(if on { ours } else { x4s }) || f.complement != !asked[1] {
                    return case;
                }
            }
            for (asked, answer) in returns {
                case += 1;
                let Some(f) = run(x4_test_heap_return_frame, back, asked, [NONE; 2]) else { return case };
                let ours = f.way == 5 && f.answer == answer && f.stored[0] == answer[1];
                let x4s = f.way == 4 && f.zero == 0 && f.answer == [NONE; 2] && f.complement == f.list as u64;
                if !(if on { ours } else { x4s }) || f.count != LIST.len() as u64 {
                    return case;
                }
            }
        }
        heap_search::set(false);
        // what only looks: X4's answer and its registers stay, a right answer is no difference, a wrong one is
        let differences = || heap_search::counts().map(|group| group[2]);
        for wrong in [0, 1] {
            for (asked, answer) in searches {
                case += 1;
                let before = differences();
                let given =
                    [if answer[0] == NONE { NONE } else { answer[0] + wrong }, answer[1].wrapping_add(wrong)];
                let Some(f) = run(x4_test_heap_search_frame, look, asked, given) else { return case };
                let way = if given[0] == NONE { 3 } else { 2 };
                if f.way != way || f.answer != given || differences() != [before[0] + wrong, before[1]] {
                    return case;
                }
            }
            for (asked, answer) in returns {
                case += 1;
                let before = differences();
                // X4 comes to `both` when there is one behind it, to `one` when there is none
                let given = [if wrong == 0 { answer[0] } else { 0 }, answer[1]];
                let (thunk, way) = match given {
                    [NONE, NONE] => (one, 9),
                    [_, NONE] => (one, 8),
                    [NONE, _] => (both, 7),
                    _ => (both, 6),
                };
                let Some(f) = run(x4_test_heap_return_frame, thunk, asked, given) else { return case };
                if f.way != way || f.answer != given || differences() != [before[0], before[1] + wrong] {
                    return case;
                }
            }
        }
    }
    0
}
