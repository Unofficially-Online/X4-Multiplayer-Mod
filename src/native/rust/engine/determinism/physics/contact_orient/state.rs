//! What contact orient keeps. Armed, checked and restored on the UI thread; the order's counters are written by
//! X4's simulation and Jolt job threads through the stubs (interlocked); the tests set the mode and the page.
use x4::data::jolt_contact_constraint_manager::proposed::pin::{
    ADD_BODY_PAIR_ORDER_BLOCK, ADD_CONTACT_CONSTRAINT_ORDER_BLOCK, GET_CONTACTS_FROM_CACHE_ORDER_BLOCK,
    ON_CCD_CONTACT_ADDED_ORDER_BLOCK,
};
use x4::data::jolt_contact_constraint_manager::proposed::site::{
    ADD_BODY_PAIR_ORDER, ADD_CONTACT_CONSTRAINT_ORDER, GET_CONTACTS_FROM_CACHE_ORDER,
    ON_CCD_CONTACT_ADDED_ORDER,
};
use x4::data::jolt_contact_constraint_manager::proposed::{
    ADD_BODY_PAIR_ORDER_RESUME, ADD_CONTACT_CONSTRAINT_ORDER_KEEP, ADD_CONTACT_CONSTRAINT_ORDER_RESUME,
    GET_CONTACTS_FROM_CACHE_ORDER_RESUME, ON_CCD_CONTACT_ADDED_ORDER_KEEP, ON_CCD_CONTACT_ADDED_ORDER_RESUME,
};
use x4::data::jolt_physics_system::proposed::pin::PROCESS_BODY_PAIR_ORDER_BLOCK;
use x4::data::jolt_physics_system::proposed::site::PROCESS_BODY_PAIR_ORDER;
use x4::data::jolt_physics_system::proposed::{PROCESS_BODY_PAIR_ORDER_KEEP, PROCESS_BODY_PAIR_ORDER_RESUME};
use x4::{Address, AtomicI64, CText, Cell, Flag};

use super::types::{OFF, SITES, Site};

/// The registers of C's CR_* enum the places use.
mod register {
    /// rcx.
    pub const RCX: u8 = 1;
    /// rsi.
    pub const RSI: u8 = 6;
    /// rdi.
    pub const RDI: u8 = 7;
    /// r8.
    pub const R8: u8 = 8;
    /// r9.
    pub const R9: u8 = 9;
    /// r14.
    pub const R14: u8 = 14;
    /// r15.
    pub const R15: u8 = 15;
}

/// The bytes of a replay list padded to its room.
const fn padded<const N: usize>(bytes: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut i = 0;
    while i < bytes.len() {
        out[i] = bytes[i];
        i += 1;
    }
    out
}

/// The five places, in C's order (C's corient_sites; the RVAs and pins from the facts, the bytes C's own).
pub const PLACES: [Site; SITES] = [
    // ProcessBodyPair, equal motion types: cmp r8d,r10d (B.ID, A.ID); jae keep -> swap A (rsi) and B (rdi)
    Site {
        name: CText::of(c"pair"),
        rva: PROCESS_BODY_PAIR_ORDER.rva,
        resume: PROCESS_BODY_PAIR_ORDER_RESUME,
        taken: PROCESS_BODY_PAIR_ORDER_KEEP,
        x: register::RDI,
        y: register::RSI,
        pre_n: 0,
        post_n: 0,
        pre: [0; 8],
        post: [0; 24],
        orig: [0x45, 0x3b, 0xc2, 0x73, 0x09],
        pin: PROCESS_BODY_PAIR_ORDER_BLOCK.rva,
        pin_size: PROCESS_BODY_PAIR_ORDER_BLOCK.size,
        pin_sha: CText::from_c(PROCESS_BODY_PAIR_ORDER_BLOCK.sha),
    },
    // GetContactsFromCache: cmp r10d,[r9+0x70] (inBody1 r15, inBody2 r9); the two out flags cleared; cmovae swap
    Site {
        name: CText::of(c"cache"),
        rva: GET_CONTACTS_FROM_CACHE_ORDER.rva,
        resume: GET_CONTACTS_FROM_CACHE_ORDER_RESUME,
        taken: 0,
        x: register::R15,
        y: register::R9,
        pre_n: 0,
        post_n: 15,
        pre: [0; 8],
        post: padded(&[
            0xc6, 0x00, 0x00, 0x4d, 0x0f, 0x43, 0xf7, 0x41, 0xc6, 0x00, 0x00, 0x4d, 0x0f, 0x43, 0xf9,
        ]),
        orig: [0x45, 0x3b, 0x51, 0x70, 0xc6],
        pin: GET_CONTACTS_FROM_CACHE_ORDER_BLOCK.rva,
        pin_size: GET_CONTACTS_FROM_CACHE_ORDER_BLOCK.size,
        pin_sha: CText::from_c(GET_CONTACTS_FROM_CACHE_ORDER_BLOCK.sha),
    },
    // AddBodyPair: cmp r10d,[r9+0x70] (inBody1 r8, inBody2 r9); mov rsi,r9; mov rdi,r8; mov [rsp+0xb8],rbx; cmovae
    Site {
        name: CText::of(c"body_pair"),
        rva: ADD_BODY_PAIR_ORDER.rva,
        resume: ADD_BODY_PAIR_ORDER_RESUME,
        taken: 0,
        x: register::R8,
        y: register::R9,
        pre_n: 0,
        post_n: 22,
        pre: [0; 8],
        post: padded(&[
            0x49, 0x8b, 0xf1, 0x49, 0x8b, 0xf8, 0x48, 0x89, 0x9c, 0x24, 0xb8, 0x00, 0x00, 0x00, 0x49, 0x0f,
            0x43, 0xf9, 0x49, 0x0f, 0x43, 0xf0,
        ]),
        orig: [0x45, 0x3b, 0x51, 0x70, 0x49],
        pin: ADD_BODY_PAIR_ORDER_BLOCK.rva,
        pin_size: ADD_BODY_PAIR_ORDER_BLOCK.size,
        pin_sha: CText::from_c(ADD_BODY_PAIR_ORDER_BLOCK.sha),
    },
    // AddContactConstraint: mov eax,[r9+0x70]; mov rbp,rdx; cmp [rcx+0x70],eax (inBody2 rcx, inBody1 r9); jae keep
    Site {
        name: CText::of(c"constraint"),
        rva: ADD_CONTACT_CONSTRAINT_ORDER.rva,
        resume: ADD_CONTACT_CONSTRAINT_ORDER_RESUME,
        taken: ADD_CONTACT_CONSTRAINT_ORDER_KEEP,
        x: register::RCX,
        y: register::R9,
        pre_n: 7,
        post_n: 0,
        pre: padded(&[0x41, 0x8b, 0x41, 0x70, 0x48, 0x8b, 0xea]),
        post: [0; 24],
        orig: [0x41, 0x8b, 0x41, 0x70, 0x48],
        pin: ADD_CONTACT_CONSTRAINT_ORDER_BLOCK.rva,
        pin_size: ADD_CONTACT_CONSTRAINT_ORDER_BLOCK.size,
        pin_sha: CText::from_c(ADD_CONTACT_CONSTRAINT_ORDER_BLOCK.sha),
    },
    // OnCCDContactAdded: cmp [r15+0x70],eax (inBody2 r15, eax inBody1 r14's ID); jae keep
    Site {
        name: CText::of(c"ccd"),
        rva: ON_CCD_CONTACT_ADDED_ORDER.rva,
        resume: ON_CCD_CONTACT_ADDED_ORDER_RESUME,
        taken: ON_CCD_CONTACT_ADDED_ORDER_KEEP,
        x: register::R15,
        y: register::R14,
        pre_n: 0,
        post_n: 0,
        pre: [0; 8],
        post: [0; 24],
        orig: [0x41, 0x39, 0x47, 0x70, 0x73],
        pin: ON_CCD_CONTACT_ADDED_ORDER_BLOCK.rva,
        pin_size: ON_CCD_CONTACT_ADDED_ORDER_BLOCK.size,
        pin_sha: CText::from_c(ON_CCD_CONTACT_ADDED_ORDER_BLOCK.sha),
    },
];

/// Contact orient's state (one instance, `STATE`).
#[repr(C, align(16))]
pub struct State {
    /// The stub page near the places (allocated once, never freed; the tests set their own).
    pub page: Cell<Address>,
    /// The armed mode: OFF, OBSERVE, ON or REVERSE (the tests set it).
    pub mode: Cell<i32>,
    /// The places are patched.
    pub installed: Flag,
    /// The last restore put every place back.
    pub restored: Flag,
    /// Bit i: place i holds our jump.
    pub done: Cell<u32>,
    /// What happened last: a stage or the failure's name.
    pub stage: Cell<CText>,
    /// Unreadable bodies and other failures (the tick check stops the gate on any).
    pub failures: AtomicI64,
    /// Calls per place.
    pub calls: [AtomicI64; SITES],
    /// Calls per place whose portable order differs from this process's BodyID order.
    pub flips: [AtomicI64; SITES],
    /// Pairs with a runtime-keyed body.
    pub unkeyed: AtomicI64,
    /// Pairs with an ownerless body.
    pub bodyid: AtomicI64,
    /// Those of them with two: nothing but their BodyIDs orders these, and they are each process's own.
    pub nobodys: AtomicI64,
    /// Why the bodies of those pairs are ownerless: the bits of `why_ownerless`, all that were seen.
    pub nobodys_why: AtomicI64,
    /// The agree digest over the cache lookups (a wrapping sum of hashes).
    pub agree: AtomicI64,
    /// The last runtime-keyed owner's runtime ID.
    pub last_owner: AtomicI64,
    /// The last runtime-keyed owner's vtable as a 9.00 RVA (0 outside the image).
    pub last_vtable: AtomicI64,
    /// The places (C's corient_sites; the tests read them).
    pub sites: Cell<[Site; SITES]>,
}

/// The one instance.
pub static STATE: State = State {
    page: Cell::new(Address::NULL),
    mode: Cell::new(OFF),
    installed: Flag::new(false),
    restored: Flag::new(false),
    done: Cell::new(0),
    stage: Cell::new(CText::of(c"idle")),
    failures: AtomicI64::new(0),
    calls: [const { AtomicI64::new(0) }; SITES],
    flips: [const { AtomicI64::new(0) }; SITES],
    unkeyed: AtomicI64::new(0),
    bodyid: AtomicI64::new(0),
    nobodys: AtomicI64::new(0),
    nobodys_why: AtomicI64::new(0),
    agree: AtomicI64::new(0),
    last_owner: AtomicI64::new(0),
    last_vtable: AtomicI64::new(0),
    sites: Cell::new(PLACES),
};
