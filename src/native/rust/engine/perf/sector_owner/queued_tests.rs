//! The orders for new ships that are named in the row.
extern crate std;
use std::string::String;

use x4::Row;

use super::queued::{fields, forget, note};

/// What the row says.
fn show() -> String {
    let mut out = [0; 512];
    let mut row = Row::begin(&mut out);
    fields(&mut row);
    let length = row.len();
    String::from_utf8(out[..length].to_vec()).unwrap()
}

/// The last eight are named, the earliest first; all of them are in the sum, and so are the yard and the task.
#[test]
fn the_last_orders_are_named_and_all_are_in_the_sum() {
    forget();
    assert!(show().contains("sown_qu_by_all=0 "));
    let after = |yard: u64, task: u64| {
        forget();
        note([1444, yard, 0x27c77, task]);
        (0..8u64).for_each(|i| note([1500 + i, 0x7215c, 0x30 + i, 0x50 + i]));
        show()
    };
    let own = after(0x7215c, 0x4f);
    assert!(own.contains("sown_qu_by_all=9 "));
    assert!(
        own.contains("=1500:7215c:30:50+1501:7215c:31:51+") && own.trim_end().ends_with("+1507:7215c:37:57")
    );
    assert!(!own.contains("1444"));
    let sum = |row: &str| String::from(row.split("sown_qu_sum=").nth(1).unwrap().split(' ').next().unwrap());
    assert_ne!(sum(&own), sum(&after(0x87b58, 0x4f)));
    assert_ne!(sum(&own), sum(&after(0x7215c, 0x4e)));
    forget();
}
