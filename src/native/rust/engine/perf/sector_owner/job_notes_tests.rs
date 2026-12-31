//! What a record says of a ship's notes for its job.
use super::job_notes::Note;
use super::lacks;

/// The same note comes out on every PC; no number of it is taken for the mark of a change that could not be done.
#[test]
fn a_record_says_what_is_noted() {
    let gone_at_once = (-1.0_f64).to_bits();
    for note in
        [Note::Sector(0x2001), Note::Sector(0), Note::Life(gone_at_once), Note::Life(7_200.05_f64.to_bits())]
    {
        let numbers = note.numbers(0x77, 1_200);
        assert_eq!((numbers[0], numbers[lacks::STEP]), (0x77, 1_200));
        assert_eq!(Note::of(&numbers), note);
        assert!(!lacks::is_lacking(&numbers));
        assert!(lacks::is_lacking(&lacks::lacking(&numbers)));
    }
}
