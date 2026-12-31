//! A boarding that starts while its sector is being opened begins behind that: who waits.
use super::Decides;
use super::boarding_waits::{Start, start};

/// board50-ways, 0550f: the boarding of step 1,873 lay in a sector PC 1 worked out for both, which was handed over. In such a one
/// it waits on both PCs, whoever the owner is, begins in the step from which nobody is, and not at all when it is over by then.
/// Where nobody opens the sector it begins at once.
#[test]
fn a_boarding_waits_for_a_sector_that_is_being_opened() {
    const SECTOR: u64 = 0x18653;
    let begins = |own: Decides, is_opened: bool| {
        let is_it = |key| assert_eq!(key, SECTOR);
        let decides = |key| {
            is_it(key);
            own
        };
        let is_opened = |key| {
            is_it(key);
            is_opened
        };
        start(Some(SECTOR), decides, is_opened)
    };
    for own in [Decides::Here, Decides::Elsewhere] {
        assert_eq!(begins(own, true), Start::Waits);
        assert_eq!(begins(own, false), Start::Now);
    }
    assert_eq!(begins(Decides::Everyone, true), Start::Now);
    let nobody = |_| -> Decides { unreachable!("no sector") };
    assert_eq!(start(None, nobody, |_| unreachable!("no sector")), Start::Over);
    // on its way from one sector into the next it has none that could be opened
    assert_eq!(start(Some(0), nobody, |_| unreachable!("no sector")), Start::Now);
}
