//! A line added to a talk that goes on.
use x4::Address;
use x4::data::conversation_manager;

use super::talk_lines::{CODE, ENDS, IS_BROKEN_OFF, QUIET, WAITS, go, longer};
use super::values::Reader;
use super::{menus_told, questions, spoken, talks};

/// News without a whole line adds none, none at all adds none, and its first word is no other's.
#[test]
fn half_a_line_is_none() {
    let head = |many: u8| {
        let mut bytes = [0u8; 44];
        bytes[..16].fill(7);
        bytes[16..19].copy_from_slice(&[1, 1, many]);
        bytes
    };
    for (many, bytes) in [(0, 0), (0, 20), (1, 20), (17, 44), (2, 44)] {
        assert!(go(Reader(&head(many)[..bytes])).is_none(), "{many} {bytes}");
    }
    let others = [talks::CODE, questions::CODE, questions::CODE_END, menus_told::CODE, spoken::CODE];
    assert!(others.iter().all(|&other| other != CODE));
}

/// THE FAULT: a talk was over half a second after its player's word, before the pilot's answer came from another PC. Its end
/// is moved once each time X4 sets it, only while nobody speaks, and only for somebody in a sector one PC works out.
#[test]
fn a_talk_waits_for_an_answer_from_another_pc() {
    let mut manager = [0u64; 64];
    let at = Address::new(manager.as_mut_ptr().expose_provenance());
    let state = |own: u32| at.offset(conversation_manager::STATE).store_plain::<u32>(own);
    let ends = || at.offset(ENDS).load_plain::<f64>();
    let set = |own: f64| at.offset(ENDS).store_plain::<f64>(own);
    set(10.5);
    state(QUIET + 2);
    assert!(longer(at, 0.0, || true).is_none(), "somebody speaks");
    state(QUIET);
    assert!(longer(at, 0.0, || false).is_none(), "everybody works them out");
    let held = longer(at, 0.0, || true).expect("it waits");
    assert!((ends() - 10.5 - WAITS).abs() < 1e-9 && held.to_bits() == ends().to_bits());
    assert!(longer(at, held, || true).is_none(), "once only");
    set(20.5);
    at.offset(IS_BROKEN_OFF).store_plain::<u8>(1);
    assert!(longer(at, held, || true).is_none(), "a farewell waits for nobody");
    at.offset(IS_BROKEN_OFF).store_plain::<u8>(0);
    assert!(longer(at, held, || true).is_some_and(|own| own > 21.9), "X4 has set it anew");
}
