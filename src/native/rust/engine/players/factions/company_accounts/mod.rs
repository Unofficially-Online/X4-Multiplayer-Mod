//! Company accounts: a player's own company keeps its ships' income, as player 1's does (factions mode). X4 asks
//! "is the owner the player faction" at three places (a container's owner update, its account's hand-over, the
//! surplus hand-over after a sale); each owner call is rewritten to call ours, which answers X4's player faction
//! when the owner is a player's own faction, and the load after it that names the money's destination calls a stub
//! that loads that owner instead. SIMULATION-AFFECTING: money and accounts (saves, the world hash); the answer
//! depends on the owner alone, the same on every PC.
//! `refund`: what such a company paid at a yard comes back when X4 takes the order back.
//! `yards`: what a yard of theirs builds is asked by its owner's blueprints.
//! `delivery`: a player has paid when they ordered, and X4's own companies pay at every player's yard.
//! `offers_sum` only looks: what the players' stations offer, need and lack, in the row. `known_sum` too: whose offers
//! each player knows. `search_watch` and `search_ask`: what the players' traders are told when they look for an offer.
//! History: docs/native/history/company_accounts.md
mod accounts_arm;
mod c_api;
mod delivery;
mod known_sum;
mod lua_export;
mod offers_sum;
mod owner_resolve;
mod refund;
mod search_ask;
pub(crate) mod search_watch;
mod sites_install;
mod sites_verify;
mod state;
mod status_write;
mod types;
pub(crate) mod yards;

pub(crate) use known_sum::end_as_given;
pub(crate) use offers_sum::each_station;
pub use refund::{overlaps, unpatch_copy};
