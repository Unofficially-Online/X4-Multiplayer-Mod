//! Leave X4's function in the middle. A worker runs X4's own Move of a weapon; where it would do what only the main
//! thread may (post an event, remove a listener, fire), our stub in its place abandons the call: `enter` keeps the
//! callee-saved registers and its stack position, `escape` goes back there. X4's frames between hold no lock and no
//! owned memory at our sites (READ: Weapon::Move, the decision); no guard frame of ours stands between them.
use x4::Cell;
use x4::hook::Code;
use x4::patch::{self, CodePage, UnwindOp};
use x4::register::Register;
use x4::tls::ThreadLocal;
use x4::{Address, image};

/// The page: both stubs, then the jumps of the re-routed sites.
pub(super) type Page = CodePage<4096>;
/// (first argument, second argument, this thread's stack word, function) -> 0 returned, 1 escaped.
type Enter = extern "C" fn(usize, usize, usize, usize) -> u64;
/// (this thread's stack word); does not return.
type Leave = extern "C" fn(usize);

/// Threads that may run X4 code under `enter` at once.
pub(super) const THREADS: usize = 16;
/// `escape`'s offset.
const LEAVE_AT: u32 = 0x100;
/// First site jump and the distance between two.
const JUMPS_AT: u32 = 0x200;
/// Bytes a site jump takes.
const JUMP_STRIDE: u32 = 16;
/// Where `enter` continues after an escape (its xor eax, eax skipped).
const DONE_AT: usize = 105;

/// `enter`: 8 pushes, 0xc8 bytes (0x20 home, xmm6..15, the stack word's address), call r9.
const ENTER_CODE: [u8; 210] = [
    0x55, 0x53, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41,
    0x57, // push rbp rbx rsi rdi r12..r15
    0x48, 0x81, 0xec, 0xc8, 0x00, 0x00, 0x00, // sub rsp, 0xc8
    0x0f, 0x29, 0x74, 0x24, 0x20, // movaps [rsp+0x20], xmm6
    0x0f, 0x29, 0x7c, 0x24, 0x30, // xmm7
    0x44, 0x0f, 0x29, 0x44, 0x24, 0x40, // xmm8
    0x44, 0x0f, 0x29, 0x4c, 0x24, 0x50, // xmm9
    0x44, 0x0f, 0x29, 0x54, 0x24, 0x60, // xmm10
    0x44, 0x0f, 0x29, 0x5c, 0x24, 0x70, // xmm11
    0x44, 0x0f, 0x29, 0xa4, 0x24, 0x80, 0x00, 0x00, 0x00, // xmm12
    0x44, 0x0f, 0x29, 0xac, 0x24, 0x90, 0x00, 0x00, 0x00, // xmm13
    0x44, 0x0f, 0x29, 0xb4, 0x24, 0xa0, 0x00, 0x00, 0x00, // xmm14
    0x44, 0x0f, 0x29, 0xbc, 0x24, 0xb0, 0x00, 0x00, 0x00, // xmm15
    0x4c, 0x89, 0x84, 0x24, 0xc0, 0x00, 0x00, 0x00, // mov [rsp+0xc0], r8
    0x49, 0x89, 0x20, // mov [r8], rsp
    0x41, 0xff, 0xd1, // call r9
    0x31, 0xc0, // xor eax, eax
    // DONE_AT
    0x48, 0x8b, 0x8c, 0x24, 0xc0, 0x00, 0x00, 0x00, // mov rcx, [rsp+0xc0]
    0x48, 0xc7, 0x01, 0x00, 0x00, 0x00, 0x00, // mov qword [rcx], 0
    0x0f, 0x28, 0x74, 0x24, 0x20, 0x0f, 0x28, 0x7c, 0x24, 0x30, // xmm6, xmm7 back
    0x44, 0x0f, 0x28, 0x44, 0x24, 0x40, 0x44, 0x0f, 0x28, 0x4c, 0x24, 0x50, // xmm8, xmm9
    0x44, 0x0f, 0x28, 0x54, 0x24, 0x60, 0x44, 0x0f, 0x28, 0x5c, 0x24, 0x70, // xmm10, xmm11
    0x44, 0x0f, 0x28, 0xa4, 0x24, 0x80, 0x00, 0x00, 0x00, // xmm12
    0x44, 0x0f, 0x28, 0xac, 0x24, 0x90, 0x00, 0x00, 0x00, // xmm13
    0x44, 0x0f, 0x28, 0xb4, 0x24, 0xa0, 0x00, 0x00, 0x00, // xmm14
    0x44, 0x0f, 0x28, 0xbc, 0x24, 0xb0, 0x00, 0x00, 0x00, // xmm15
    0x48, 0x81, 0xc4, 0xc8, 0x00, 0x00, 0x00, // add rsp, 0xc8
    0x41, 0x5f, 0x41, 0x5e, 0x41, 0x5d, 0x41, 0x5c, 0x5f, 0x5e, 0x5b, 0x5d, 0xc3, // pops, ret
];

/// The page once written.
static PAGE: Cell<Option<Page>> = Cell::new(None);
/// One stack word a thread, a cache line apart (0: not inside `enter`).
static STACKS: Cell<[[u64; 8]; THREADS]> = Cell::new([[0; 8]; THREADS]);

/// This thread's participant number under `run`.
static WHO: ThreadLocal<u32> = ThreadLocal::new(0);

/// `escape`: mov rsp, [rcx]; mov eax, 1; jmp enter's DONE_AT.
fn leave_code() -> [u8; 13] {
    let mut code = [0x48, 0x8b, 0x21, 0xb8, 1, 0, 0, 0, 0xe9, 0, 0, 0, 0];
    let rel = DONE_AT as i32 - (LEAVE_AT as i32 + code.len() as i32);
    code[9..].copy_from_slice(&rel.to_le_bytes());
    code
}

/// Write both stubs and one jump per site stub into a fresh page.
fn write(page: Page, stubs: &[Code]) -> bool {
    page.write(|w| {
        w.fill_int3(0, 4096)
            && w.copy(0, &ENTER_CODE)
            && w.copy(LEAVE_AT, &leave_code())
            && (0u32..).zip(stubs).all(|(i, &stub)| w.jump(JUMPS_AT + i * JUMP_STRIDE, stub))
    })
}

/// The jump of site `i`.
pub(super) fn jump_at(page: Page, i: usize) -> Option<Address> {
    page.address_at(JUMPS_AT + i as u32 * JUMP_STRIDE)
}

/// Build the page near X4's code (`anchor`, a 9.00 RVA all `reach` sites of which reach it by a rel32); once.
pub(super) fn prepare(anchor: u32, reach: &[u32], stubs: &[Code]) -> Option<Page> {
    if let Some(ready) = PAGE.get() {
        return Some(ready);
    }
    let base = Address::new(image::base() as usize);
    let page = Page::near_in(base, anchor, 0x7000_0000, |p| {
        reach.iter().enumerate().all(|(i, &site)| {
            jump_at(p, i).is_some_and(|to| i32::try_from(patch::rel32(image::address(site), to)).is_ok())
        })
    })?;
    if !write(page, stubs) {
        return None;
    }
    let ops = [
        UnwindOp::push(1, Register::Rbp),
        UnwindOp::push(2, Register::Rbx),
        UnwindOp::push(3, Register::Rsi),
        UnwindOp::push(4, Register::Rdi),
        UnwindOp::push(6, Register::R12),
        UnwindOp::push(8, Register::R13),
        UnwindOp::push(10, Register::R14),
        UnwindOp::push(12, Register::R15),
        UnwindOp::alloc(19, 0xc8),
    ];
    if !patch::add_unwind(base, c"fight_guns enter", page.address_at(0)?, ENTER_CODE.len() as u32, 0, &ops) {
        return None;
    }
    PAGE.set(Some(page));
    Some(page)
}

/// Thread `k`'s stack word.
fn stack_word(k: usize) -> usize {
    STACKS.as_ptr() as usize + (k % THREADS) * 64
}

/// Run X4's `function(first, second)` as thread `k`; false when a stub escaped from it.
pub(super) fn run(k: usize, function: Address, first: usize, second: usize) -> bool {
    let page = PAGE.get().expect("fight_guns page");
    WHO.set(k as u32);
    let enter = page.address_at(0).and_then(|a| a.as_c_fn::<Enter>()).expect("fight_guns enter");
    enter(first, second, stack_word(k), function.value()) == 0
}

/// Abandon X4's function this thread runs under `run`. Only from a stub X4 called, with nothing of ours to drop.
pub(super) fn escape() {
    let word = stack_word(WHO.get() as usize);
    assert!(Address::new(word).load_plain::<u64>() != 0, "fight_guns escape outside run");
    let page = PAGE.get().expect("fight_guns page");
    let leave = page.address_at(LEAVE_AT).and_then(|a| a.as_c_fn::<Leave>()).expect("fight_guns escape");
    leave(word);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stubs' bytes hold together: the continuation is where the first restore starts.
    #[test]
    fn layout() {
        assert_eq!(ENTER_CODE[DONE_AT - 2..DONE_AT + 4], [0x31, 0xc0, 0x48, 0x8b, 0x8c, 0x24]);
        assert_eq!(ENTER_CODE[209], 0xc3);
    }
}
