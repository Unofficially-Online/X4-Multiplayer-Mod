//! Whose the things are an event hands over: the ships and stations in its parameters, also in a list or a table.
//! SIMULATION-AFFECTING, read only: the values and the owners are the same on every PC.
//!
//! The slot (2..N) whose company owns the ships among them and the people aboard those; without one, the stations: a
//! ship acts, the station it trades with may be another player's. Player 1's things, two companies' and more than
//! HELD_MAX values say nobody. All values are looked at, so the order they stand in says nothing.
use x4::Address;
use x4::data::cue;

use super::ai_frames_resolve::{companies_read, company_whose, controllable_of};
use super::c_api::{self, sample_u32, sample_u64};
use super::notices_resolve::{VALUE_HELD, component_value, member_id};
use super::types::{
    EVENT_PARAMS, HELD_MAX, LIST_VALUES, SLOTS_U32, TABLE_BELOW, TABLE_ROOT, TABLE_VALUE, VALUE_GROUP,
    VALUE_LIST, VALUE_SIZE, VALUE_TABLE,
};

/// Whose the things of one sort are.
#[derive(Clone, Copy, PartialEq)]
enum Whose {
    /// None seen, or player 1's alone.
    Nobody,
    /// Slot k's company's (2..N).
    Slot(u32),
    /// Two companies'.
    Mixed,
}

/// What was found in one event's parameters.
struct Held {
    /// So many values more may be looked at.
    left: usize,
    /// The ships, and the people aboard those.
    ships: Whose,
    /// Everything else that is somebody's to steer.
    stations: Whose,
}

impl Held {
    /// One object, by its ID: counted for its owner's company.
    fn object(&mut self, id: Option<u64>) {
        let Some(id) = id else { return };
        let thing = c_api::command_component(id).value() as u64;
        // A sector is owned too, but nobody's to steer.
        let Some(on) = controllable_of(thing) else { return };
        let k = company_whose(thing);
        if k == 0 {
            return;
        }
        let whose = if c_api::command_station(Address::new(on as usize)) != 0 {
            &mut self.stations
        } else {
            &mut self.ships
        };
        *whose = match *whose {
            Whose::Nobody => Whose::Slot(k),
            Whose::Slot(same) if same == k => Whose::Slot(k),
            _ => Whose::Mixed,
        };
    }

    /// A list holds typed values, a group bare pointers to objects. None: more than we look at, or not to be read.
    fn list(&mut self, list: u64, group: bool) -> Option<()> {
        let size = if group { size_of::<u64>() } else { VALUE_SIZE };
        let values = Address::new(list as usize).offset(LIST_VALUES);
        let (first, end) = (sample_u64(values)?, sample_u64(values.offset(VALUE_HELD))?);
        let n = end.checked_sub(first)? as usize / size;
        self.left = self.left.checked_sub(n)?;
        for i in 0..n {
            let at = Address::new(first as usize + i * size);
            self.object(if group { member_id(at) } else { component_value(at, 0, VALUE_HELD) });
        }
        Some(())
    }

    /// A table is a tree: its root, and in every node the two below it. None as in `list`.
    fn table(&mut self, table: u64) -> Option<()> {
        let mut nodes = [0u64; HELD_MAX + 2];
        nodes[0] = sample_u64(Address::new(table as usize).offset(TABLE_ROOT))?;
        let mut n = usize::from(nodes[0] != 0);
        let mut i = 0;
        while i < n {
            self.left = self.left.checked_sub(1)?;
            let node = Address::new(nodes[i] as usize);
            for side in 0..2 {
                let below = sample_u64(node.offset(TABLE_BELOW + side * VALUE_HELD))?;
                if below != 0 && n < nodes.len() {
                    nodes[n] = below;
                    n += 1;
                }
            }
            self.object(component_value(node.offset(TABLE_VALUE), 0, VALUE_HELD));
            i += 1;
        }
        Some(())
    }
}

/// The slot (2..N) an event's parameters name, 0 none (mpp_handed_slot).
pub(super) fn held_slot(cue_at: Address) -> u32 {
    let mut held = Held { left: HELD_MAX, ships: Whose::Nobody, stations: Whose::Nobody };
    if !companies_read() {
        return 0;
    }
    for i in 0..EVENT_PARAMS {
        let value = cue_at.offset(cue::EVENT_PARAM_KIND + i * VALUE_SIZE);
        let (Some(kind), Some(at)) = (sample_u32(value), sample_u64(value.offset(VALUE_HELD))) else {
            continue;
        };
        if at == 0 {
            continue;
        }
        let read = match kind {
            VALUE_LIST | VALUE_GROUP => held.list(at, kind == VALUE_GROUP),
            VALUE_TABLE => held.table(at),
            _ => {
                held.object(component_value(value, 0, VALUE_HELD));
                Some(())
            }
        };
        if read.is_none() {
            return 0;
        }
    }
    let whose = if held.ships == Whose::Nobody { held.stations } else { held.ships };
    match whose {
        Whose::Slot(k) if (2..=SLOTS_U32).contains(&k) => k,
        _ => 0,
    }
}
