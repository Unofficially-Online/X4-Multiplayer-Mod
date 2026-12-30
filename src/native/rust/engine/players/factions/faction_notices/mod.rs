//! Faction notices: a company notice about player k's ship, or its own company's object, goes to player k. X4 asks
//! "is it the player faction's" and posts the notice on the universe's player (player 1); here each of 20 question
//! sites records the object and slot on the thread, and each of 18 post sites posts on that slot's player, the
//! scripts nobody owns first. SIMULATION-AFFECTING: the answers and the posts' targets (events reach scripts).
//! History: docs/native/history/faction_notices.md
mod c_api;
mod lua_export;
mod notices_arm;
mod originals_read;
mod posts_apply;
mod questions_resolve;
mod sites_encode;
mod sites_install;
mod sites_verify;
mod state;
mod status_write;
mod types;
