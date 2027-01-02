//! One PC decides for a sector (X4MP_SECTOR_OWNER, off by default). From the plan's first step the other PCs neither move
//! the sector nor run its scripts; they take its state from the owner at named steps (session/own_snap, driven by the
//! probe). What the sector does is kept out of what all PCs must have equal between two such steps: the random stream,
//! the shared runtime IDs, the scripts' budget and the step's digest.
//! Goal: every sector has an owner, those with players too, so that each PC works out a share of the universe.
pub(crate) mod able;
#[cfg(test)]
mod able_tests;
mod aboard;
#[cfg(test)]
mod aboard_tests;
mod absent;
#[cfg(test)]
mod absent_tests;
mod adrift;
#[cfg(test)]
mod adrift_tests;
mod afoot;
#[cfg(test)]
mod afoot_tests;
mod after;
#[cfg(test)]
mod after_tests;
mod again;
#[cfg(test)]
mod again_tests;
mod against;
#[cfg(test)]
mod against_tests;
mod agents;
#[cfg(test)]
mod agents_tests;
mod ahead;
#[cfg(test)]
mod ahead_tests;
pub(crate) mod aim_rows;
pub(crate) mod aimed;
#[cfg(test)]
mod aimed_tests;
mod alike;
#[cfg(test)]
mod alike_tests;
mod all_jobs;
#[cfg(test)]
mod all_jobs_tests;
mod anew;
#[cfg(test)]
mod anew_tests;
mod answered_rocks;
#[cfg(test)]
mod answered_rocks_tests;
mod answers;
pub(crate) mod around;
#[cfg(test)]
mod around_tests;
pub(crate) mod arrivals;
#[cfg(test)]
mod arrivals_tests;
pub(crate) mod asked;
#[cfg(test)]
mod asked_tests;
mod asks;
#[cfg(test)]
mod asks_tests;
mod at_once;
#[cfg(test)]
mod at_once_tests;
mod at_posts;
#[cfg(test)]
mod at_posts_tests;
pub(crate) mod attention;
#[cfg(test)]
mod attention_tests;
mod awaited;
#[cfg(test)]
mod awaited_tests;
mod awake;
#[cfg(test)]
mod awake_tests;
mod back;
#[cfg(test)]
mod back_tests;
pub(crate) mod bailed;
#[cfg(test)]
mod bailed_tests;
mod bails;
#[cfg(test)]
mod bails_tests;
mod bare;
#[cfg(test)]
mod bare_tests;
mod banks;
#[cfg(test)]
mod banks_tests;
mod bases;
#[cfg(test)]
mod bases_tests;
mod bays;
#[cfg(test)]
mod bays_tests;
mod bends;
#[cfg(test)]
mod bends_tests;
mod berths;
#[cfg(test)]
mod berths_tests;
pub(crate) mod beyond;
#[cfg(test)]
mod beyond_tests;
mod boarded;
#[cfg(test)]
mod boarded_tests;
mod boarding_pods;
#[cfg(test)]
mod boarding_pods_tests;
mod boarding_waits;
#[cfg(test)]
mod boarding_waits_tests;
mod boards;
#[cfg(test)]
mod boards_tests;
mod bodied;
#[cfg(test)]
mod bodied_tests;
mod bodies_along;
#[cfg(test)]
mod bodies_along_tests;
mod books;
#[cfg(test)]
mod books_tests;
mod borders;
#[cfg(test)]
mod borders_tests;
mod bound_for;
#[cfg(test)]
mod bound_for_tests;
pub(crate) mod box_sizes;
#[cfg(test)]
mod box_sizes_tests;
pub(crate) mod boxes;
#[cfg(test)]
mod boxes_tests;
mod broken_off;
#[cfg(test)]
mod broken_off_tests;
mod broken_ore;
mod broken_since;
#[cfg(test)]
mod broken_since_tests;
#[cfg(test)]
mod broken_ore_tests;
mod budgets;
#[cfg(test)]
mod budgets_tests;
mod builders;
#[cfg(test)]
mod builders_tests;
pub(crate) mod built;
#[cfg(test)]
mod built_tests;
pub(crate) mod by_scene;
pub(crate) mod by_sector;
#[cfg(test)]
mod by_sector_tests;
pub(crate) mod call_persons;
mod called_off;
#[cfg(test)]
mod called_off_tests;
mod carried;
#[cfg(test)]
mod carried_tests;
pub(crate) mod cell_rows;
pub(crate) mod cells;
pub(crate) mod cells_anew;
#[cfg(test)]
mod cells_anew_tests;
#[cfg(test)]
mod cells_tests;
mod chairs;
#[cfg(test)]
mod chairs_tests;
mod chased;
#[cfg(test)]
mod chased_tests;
mod checks;
#[cfg(test)]
mod checks_tests;
mod chipped;
#[cfg(test)]
mod chipped_tests;
mod choices;
#[cfg(test)]
mod choices_tests;
pub(crate) mod claim_marks;
#[cfg(test)]
mod claim_marks_tests;
mod claims;
#[cfg(test)]
mod claims_tests;
mod clicks;
#[cfg(test)]
mod clicks_tests;
mod clicks_wait;
#[cfg(test)]
mod clicks_wait_tests;
pub(crate) mod climbs;
#[cfg(test)]
mod climbs_tests;
mod clips;
#[cfg(test)]
mod clips_tests;
pub(crate) mod clock;
#[cfg(test)]
mod clock_tests;
mod closest;
#[cfg(test)]
mod closest_tests;
pub(crate) mod come_near;
#[cfg(test)]
mod come_near_tests;
mod comes_off;
#[cfg(test)]
mod comes_off_tests;
pub(crate) mod comes_out;
#[cfg(test)]
mod comes_out_tests;
pub(crate) mod commands;
#[cfg(test)]
mod commands_tests;
pub(crate) mod compared;
#[cfg(test)]
mod compared_tests;
mod computers;
#[cfg(test)]
mod computers_tests;
mod copied;
#[cfg(test)]
mod copied_tests;
mod courses;
#[cfg(test)]
mod courses_tests;
pub(crate) mod craft;
#[cfg(test)]
mod craft_tests;
mod crates_whole;
#[cfg(test)]
mod crates_whole_tests;
mod crews;
#[cfg(test)]
mod crews_tests;
mod crossed;
#[cfg(test)]
mod crossed_tests;
pub(crate) mod crystals;
#[cfg(test)]
mod crystals_tests;
mod decks;
#[cfg(test)]
mod decks_tests;
pub(crate) mod deeds;
#[cfg(test)]
mod deeds_tests;
mod delays;
#[cfg(test)]
mod delays_tests;
pub(crate) mod dice;
#[cfg(test)]
mod dice_tests;
mod dies_docked;
#[cfg(test)]
mod dies_docked_tests;
mod dock_lets_go;
#[cfg(test)]
mod dock_lets_go_tests;
mod dock_notes;
#[cfg(test)]
mod dock_notes_tests;
mod dock_pairs;
#[cfg(test)]
mod dock_pairs_tests;
mod dock_watch;
#[cfg(test)]
mod dock_watch_tests;
mod doings;
#[cfg(test)]
mod doings_tests;
mod doorways;
#[cfg(test)]
mod doorways_tests;
mod drained;
#[cfg(test)]
mod drained_tests;
mod drops;
#[cfg(test)]
mod drops_tests;
mod dug;
#[cfg(test)]
mod dug_tests;
pub(crate) mod duties;
#[cfg(test)]
mod duties_tests;
mod empties;
#[cfg(test)]
mod empties_tests;
mod ends;
pub(crate) mod ends_stay;
#[cfg(test)]
mod ends_stay_tests;
#[cfg(test)]
mod ends_tests;
mod equal;
#[cfg(test)]
mod equal_tests;
pub(crate) mod errands;
#[cfg(test)]
mod errands_tests;
pub(crate) mod events;
#[cfg(test)]
mod events_tests;
pub(crate) mod everybodys;
#[cfg(test)]
mod everybodys_tests;
mod every_step;
#[cfg(test)]
mod every_step_tests;
mod exchange;
#[cfg(test)]
mod exchange_tests;
mod exhaust;
#[cfg(test)]
mod exhaust_tests;
pub(crate) mod exits;
#[cfg(test)]
mod exits_tests;
mod expands;
#[cfg(test)]
mod expands_tests;
mod explored;
#[cfg(test)]
mod explored_tests;
pub(crate) mod facing;
#[cfg(test)]
mod facing_tests;
mod failed;
#[cfg(test)]
mod failed_tests;
pub(crate) mod fallen;
#[cfg(test)]
mod fallen_tests;
mod far_parts;
#[cfg(test)]
mod far_parts_tests;
mod far_people;
#[cfg(test)]
mod far_people_tests;
mod fences;
#[cfg(test)]
mod fences_tests;
mod field_finds;
#[cfg(test)]
mod field_finds_tests;
pub(crate) mod filed;
#[cfg(test)]
mod filed_tests;
pub(crate) mod fired;
#[cfg(test)]
mod fired_tests;
mod first_answers;
#[cfg(test)]
mod first_answers_tests;
mod first_looks;
#[cfg(test)]
mod first_looks_tests;
mod first_steps;
#[cfg(test)]
mod first_steps_tests;
mod firsts;
#[cfg(test)]
mod firsts_tests;
mod fitted;
#[cfg(test)]
mod fitted_tests;
mod fleets;
#[cfg(test)]
mod fleets_tests;
pub(crate) mod flies;
#[cfg(test)]
mod flies_tests;
mod floors;
#[cfg(test)]
mod floors_tests;
mod flow;
#[cfg(test)]
mod flow_tests;
mod flown;
mod flown_by;
#[cfg(test)]
mod flown_by_tests;
#[cfg(test)]
mod flown_tests;
mod folk;
#[cfg(test)]
mod folk_tests;
mod formed;
#[cfg(test)]
mod formed_tests;
mod forts;
#[cfg(test)]
mod forts_tests;
mod fought;
#[cfg(test)]
mod fought_tests;
mod found;
#[cfg(test)]
mod found_tests;
mod fronts;
#[cfg(test)]
mod fronts_tests;
mod fresh_looks;
#[cfg(test)]
mod fresh_looks_tests;
pub(crate) mod full_pace;
#[cfg(test)]
mod full_pace_tests;
mod given_back;
#[cfg(test)]
mod given_back_tests;
mod gives;
#[cfg(test)]
mod gives_tests;
pub(crate) mod gives_order;
#[cfg(test)]
mod gives_order_tests;
mod gives_way;
#[cfg(test)]
mod gives_way_tests;
mod glides;
#[cfg(test)]
mod glides_tests;
pub(crate) mod goals;
#[cfg(test)]
mod goals_tests;
mod granted;
#[cfg(test)]
mod granted_tests;
mod grazes;
#[cfg(test)]
mod grazes_tests;
pub(crate) mod greetings;
#[cfg(test)]
mod greetings_tests;
mod groups;
#[cfg(test)]
mod groups_tests;
mod guided;
#[cfg(test)]
mod guided_tests;
mod hand_models;
#[cfg(test)]
mod hand_models_tests;
mod handed_near;
#[cfg(test)]
mod handed_near_tests;
mod hands;
#[cfg(test)]
mod hands_tests;
mod hangs;
#[cfg(test)]
mod hangs_tests;
mod happened;
#[cfg(test)]
mod happened_tests;
mod hauls;
#[cfg(test)]
mod hauls_tests;
mod hearers;
mod held;
#[cfg(test)]
mod held_tests;
mod helm_banks;
#[cfg(test)]
mod helm_banks_tests;
mod helm_chairs;
#[cfg(test)]
mod helm_chairs_tests;
pub(crate) mod highways;
#[cfg(test)]
mod highways_tests;
mod hired;
#[cfg(test)]
mod hired_tests;
pub(crate) mod hold;
mod hit_here;
#[cfg(test)]
mod hit_here_tests;
mod holders;
#[cfg(test)]
mod holders_tests;
mod home_hears;
#[cfg(test)]
mod home_hears_tests;
mod homeward;
#[cfg(test)]
mod homeward_tests;
mod heard_order;
#[cfg(test)]
mod heard_order_tests;
mod how_hard;
#[cfg(test)]
mod how_hard_tests;
mod hulls;
#[cfg(test)]
mod hulls_tests;
mod hung_sizes;
#[cfg(test)]
mod hung_sizes_tests;
mod hurt;
#[cfg(test)]
mod hurt_tests;
mod hushed;
#[cfg(test)]
mod hushed_tests;
mod idles;
#[cfg(test)]
mod idles_tests;
mod in_fields;
#[cfg(test)]
mod in_fields_tests;
mod in_order;
#[cfg(test)]
mod in_order_tests;
pub(crate) mod in_wait;
#[cfg(test)]
mod in_wait_tests;
mod in_zone;
#[cfg(test)]
mod in_zone_tests;
mod indoors;
#[cfg(test)]
mod indoors_tests;
mod inert;
#[cfg(test)]
mod inert_tests;
mod influences;
#[cfg(test)]
mod influences_tests;
mod insides;
#[cfg(test)]
mod insides_tests;
mod jams;
#[cfg(test)]
mod jams_tests;
mod job_notes;
#[cfg(test)]
mod job_notes_tests;
mod job_places;
#[cfg(test)]
mod job_places_tests;
mod job_ships;
#[cfg(test)]
mod job_ships_tests;
mod joiners;
#[cfg(test)]
mod joiners_tests;
pub(crate) mod judge;
#[cfg(test)]
mod judge_tests;
mod jumps;
#[cfg(test)]
mod jumps_tests;
mod just_open;
#[cfg(test)]
mod just_open_tests;
pub(crate) mod just_put;
#[cfg(test)]
mod just_put_tests;
mod kept;
#[cfg(test)]
mod kept_tests;
pub(crate) mod key_aboard;
#[cfg(test)]
mod key_aboard_tests;
mod kid_lines;
#[cfg(test)]
mod kid_lines_tests;
mod kids;
#[cfg(test)]
mod kids_tests;
pub(crate) mod kinds;
#[cfg(test)]
mod kinds_tests;
mod knew;
#[cfg(test)]
mod knew_tests;
pub(crate) mod known;
#[cfg(test)]
mod known_tests;
mod lacks;
#[cfg(test)]
mod lacks_tests;
pub(crate) mod laid_out;
#[cfg(test)]
mod laid_out_tests;
mod landed;
#[cfg(test)]
mod landed_tests;
pub(crate) mod last_near;
#[cfg(test)]
mod last_near_tests;
mod last_save;
mod lasts;
#[cfg(test)]
mod lasts_tests;
pub(crate) mod last_word;
#[cfg(test)]
mod last_word_tests;
pub(crate) mod late;
#[cfg(test)]
mod late_tests;
mod launch_ends;
#[cfg(test)]
mod launch_ends_tests;
mod launch_over;
#[cfg(test)]
mod launch_over_tests;
mod later_places;
#[cfg(test)]
mod later_places_tests;
mod launched;
#[cfg(test)]
mod launched_tests;
pub(crate) mod lead_on;
#[cfg(test)]
mod lead_on_tests;
mod leaders;
#[cfg(test)]
mod leaders_tests;
mod lean;
#[cfg(test)]
mod lean_tests;
mod learned;
#[cfg(test)]
mod learned_tests;
pub(crate) mod leave;
#[cfg(test)]
mod leave_tests;
mod left_over;
#[cfg(test)]
mod left_over_tests;
pub(crate) mod left_out;
#[cfg(test)]
mod left_out_tests;
mod legs;
#[cfg(test)]
mod legs_tests;
mod lent;
#[cfg(test)]
mod lent_tests;
pub(crate) mod less;
#[cfg(test)]
mod less_tests;
pub(crate) mod let_fall;
#[cfg(test)]
mod let_fall_tests;
mod lets_go;
#[cfg(test)]
mod lets_go_tests;
mod level;
#[cfg(test)]
mod level_tests;
mod list_missiles;
mod listed;
#[cfg(test)]
mod listed_tests;
mod loaded;
#[cfg(test)]
mod loaded_tests;
pub(crate) mod local;
mod lone;
#[cfg(test)]
mod lone_tests;
pub(crate) mod looks;
#[cfg(test)]
mod looks_tests;
pub(crate) mod loops;
#[cfg(test)]
mod loops_tests;
mod loose;
#[cfg(test)]
mod loose_tests;
mod loot;
#[cfg(test)]
mod loot_tests;
mod lots;
#[cfg(test)]
mod lots_tests;
mod meanwhile;
#[cfg(test)]
mod meanwhile_tests;
mod melts;
#[cfg(test)]
mod melts_tests;
mod mend;
#[cfg(test)]
mod mend_tests;
pub(crate) mod menu_word;
#[cfg(test)]
mod menu_word_tests;
pub(crate) mod menus_told;
#[cfg(test)]
mod menus_told_tests;
mod might;
#[cfg(test)]
mod might_tests;
mod minds;
#[cfg(test)]
mod minds_tests;
mod mined;
#[cfg(test)]
mod mined_tests;
mod misfits;
#[cfg(test)]
mod misfits_tests;
pub(crate) mod missed;
#[cfg(test)]
mod missed_tests;
mod missile_bodies;
#[cfg(test)]
mod missile_bodies_tests;
mod missiles;
#[cfg(test)]
mod missiles_tests;
pub(crate) mod missing;
#[cfg(test)]
mod missing_tests;
mod moors;
#[cfg(test)]
mod moors_tests;
mod mounts;
#[cfg(test)]
mod mounts_tests;
mod moves;
#[cfg(test)]
mod moves_tests;
mod nameless_ends;
#[cfg(test)]
mod nameless_ends_tests;
mod near;
mod near_parts;
#[cfg(test)]
mod near_parts_tests;
mod near_row;
#[cfg(test)]
mod near_row_tests;
#[cfg(test)]
mod near_tests;
mod near_words;
#[cfg(test)]
mod near_words_tests;
mod nearby;
#[cfg(test)]
mod nearby_tests;
mod newborn;
#[cfg(test)]
mod newborn_tests;
mod newer;
#[cfg(test)]
mod newer_tests;
pub(crate) mod news;
#[cfg(test)]
mod news_tests;
pub(crate) mod no_name_yet;
#[cfg(test)]
mod no_name_yet_tests;
mod no_way;
#[cfg(test)]
mod no_way_tests;
mod not_compared;
#[cfg(test)]
mod not_compared_tests;
mod not_yet;
#[cfg(test)]
mod not_yet_tests;
pub(crate) mod numbers;
mod octrees;
#[cfg(test)]
mod octrees_tests;
mod offered;
#[cfg(test)]
mod offered_tests;
pub(crate) mod older;
#[cfg(test)]
mod older_tests;
pub(crate) mod on_ropes;
#[cfg(test)]
mod on_ropes_tests;
pub(crate) mod one_sum;
mod onward;
#[cfg(test)]
mod onward_tests;
mod open_zones;
#[cfg(test)]
mod open_zones_tests;
mod opened;
#[cfg(test)]
mod opened_tests;
mod order_kinds;
#[cfg(test)]
mod order_kinds_tests;
mod order_lists;
#[cfg(test)]
mod order_lists_tests;
mod order_names;
#[cfg(test)]
mod order_names_tests;
pub(crate) mod orders;
#[cfg(test)]
mod orders_tests;
mod ores;
#[cfg(test)]
mod ores_tests;
mod over_border;
#[cfg(test)]
mod over_border_tests;
mod pack;
#[cfg(test)]
mod pack_tests;
mod parked;
#[cfg(test)]
mod parked_tests;
mod part_masses;
#[cfg(test)]
mod part_masses_tests;
mod part_order;
#[cfg(test)]
mod part_order_tests;
mod part_turns;
#[cfg(test)]
mod part_turns_tests;
mod parts;
#[cfg(test)]
mod parts_tests;
mod passes;
#[cfg(test)]
mod passes_tests;
mod passes_end;
#[cfg(test)]
mod passes_end_tests;
mod passing;
#[cfg(test)]
mod passing_tests;
pub(crate) mod paused;
#[cfg(test)]
mod paused_tests;
mod pending;
#[cfg(test)]
mod pending_tests;
mod people;
pub(crate) mod people_list;
#[cfg(test)]
mod people_list_tests;
#[cfg(test)]
mod people_tests;
mod persons;
#[cfg(test)]
mod persons_tests;
mod picked;
#[cfg(test)]
mod picked_tests;
pub(crate) mod pictures;
#[cfg(test)]
mod pictures_tests;
mod pieces;
#[cfg(test)]
mod pieces_tests;
mod pilot;
#[cfg(test)]
mod pilot_tests;
mod plan;
mod plans;
mod plans_apart;
#[cfg(test)]
mod plans_apart_tests;
#[cfg(test)]
mod plans_tests;
mod played_waits;
#[cfg(test)]
mod played_waits_tests;
pub(crate) mod player_news;
#[cfg(test)]
mod player_news_tests;
mod player_spaces;
#[cfg(test)]
mod player_spaces_tests;
mod points;
#[cfg(test)]
mod points_tests;
mod poses;
#[cfg(test)]
mod poses_tests;
mod powers;
#[cfg(test)]
mod powers_tests;
mod pressed;
#[cfg(test)]
mod pressed_tests;
pub(crate) mod price_memory;
#[cfg(test)]
mod price_memory_tests;
mod promised;
#[cfg(test)]
mod promised_tests;
mod proofs;
#[cfg(test)]
mod proofs_tests;
mod props;
#[cfg(test)]
mod props_tests;
mod published;
#[cfg(test)]
mod published_tests;
mod purse;
#[cfg(test)]
mod purse_tests;
mod pursuits;
#[cfg(test)]
mod pursuits_tests;
mod put_back;
#[cfg(test)]
mod put_back_tests;
pub(crate) mod put_down;
#[cfg(test)]
mod put_down_tests;
mod put_stays;
#[cfg(test)]
mod put_stays_tests;
pub(crate) mod questions;
#[cfg(test)]
mod questions_tests;
mod queued;
#[cfg(test)]
mod queued_tests;
mod quick;
#[cfg(test)]
mod quick_tests;
mod quiet_looks;
#[cfg(test)]
mod quiet_looks_tests;
pub(crate) mod quotas;
#[cfg(test)]
mod quotas_tests;
mod radars;
#[cfg(test)]
mod radars_tests;
mod ran;
#[cfg(test)]
mod ran_tests;
mod reach;
#[cfg(test)]
mod reach_tests;
pub(crate) mod reached;
pub(crate) mod records;
pub(crate) mod region_rests;
#[cfg(test)]
mod region_rests_tests;
mod region_things;
#[cfg(test)]
mod region_things_tests;
mod relations;
#[cfg(test)]
mod relations_tests;
mod released;
#[cfg(test)]
mod released_tests;
mod remade;
#[cfg(test)]
mod remade_tests;
mod remains;
#[cfg(test)]
mod remains_tests;
mod reserved;
#[cfg(test)]
mod reserved_tests;
mod returning;
#[cfg(test)]
mod returning_tests;
mod rests;
#[cfg(test)]
mod rests_tests;
mod resumes;
#[cfg(test)]
mod resumes_tests;
mod rezoned;
#[cfg(test)]
mod rezoned_tests;
pub(crate) mod rides;
#[cfg(test)]
mod rides_tests;
pub(crate) mod road_signs;
#[cfg(test)]
mod road_signs_tests;
mod roads;
#[cfg(test)]
mod roads_tests;
pub(crate) mod rock_ore;
#[cfg(test)]
mod rock_ore_tests;
mod rock_sums;
#[cfg(test)]
mod rock_sums_tests;
mod rolls;
#[cfg(test)]
mod rolls_tests;
mod rooms;
mod rooms_anew;
#[cfg(test)]
mod rooms_anew_tests;
mod rooms_go;
#[cfg(test)]
mod rooms_go_tests;
mod rooms_ready;
#[cfg(test)]
mod rooms_ready_tests;
#[cfg(test)]
mod rooms_tests;
mod rounds;
#[cfg(test)]
mod rounds_tests;
mod rubble;
#[cfg(test)]
mod rubble_tests;
pub(crate) mod safe;
#[cfg(test)]
mod safe_tests;
mod salvage;
#[cfg(test)]
mod salvage_tests;
mod salvos;
#[cfg(test)]
mod salvos_tests;
mod same_places;
#[cfg(test)]
mod same_places_tests;
mod sampled;
mod saves;
#[cfg(test)]
mod saves_tests;
pub(crate) mod scans;
#[cfg(test)]
mod scans_tests;
mod script_chairs;
#[cfg(test)]
mod script_chairs_tests;
mod script_ends;
#[cfg(test)]
mod script_ends_tests;
mod searched;
#[cfg(test)]
mod searched_tests;
mod seated;
#[cfg(test)]
mod seated_tests;
mod seats;
#[cfg(test)]
mod seats_tests;
mod seen_lists;
#[cfg(test)]
mod seen_lists_tests;
mod sent;
mod sent_out;
#[cfg(test)]
mod sent_out_tests;
#[cfg(test)]
mod sent_tests;
mod settled;
#[cfg(test)]
mod settled_tests;
mod share;
#[cfg(test)]
mod share_tests;
mod shared_tables;
#[cfg(test)]
mod shared_tables_tests;
mod ship_states;
#[cfg(test)]
mod ship_states_tests;
pub(crate) mod shots;
#[cfg(test)]
mod shots_tests;
mod sighted;
#[cfg(test)]
mod sighted_tests;
mod sights;
#[cfg(test)]
mod sights_tests;
pub(crate) mod sign_bodies;
#[cfg(test)]
mod sign_bodies_tests;
mod signs;
#[cfg(test)]
mod signs_tests;
pub(crate) mod since;
#[cfg(test)]
mod since_tests;
mod singled;
#[cfg(test)]
mod singled_tests;
mod skills;
#[cfg(test)]
mod skills_tests;
mod slot_places;
#[cfg(test)]
mod slot_places_tests;
mod slow_lines;
#[cfg(test)]
mod slow_lines_tests;
mod solid;
#[cfg(test)]
mod solid_tests;
mod solvers;
#[cfg(test)]
mod solvers_tests;
mod spaces;
#[cfg(test)]
mod spaces_tests;
pub(crate) mod spent;
#[cfg(test)]
mod spent_tests;
pub(crate) mod spoken;
#[cfg(test)]
mod spoken_tests;
mod spots;
#[cfg(test)]
mod spots_tests;
pub(crate) mod spun;
#[cfg(test)]
mod spun_tests;
mod squeeze;
#[cfg(test)]
mod squeeze_tests;
mod stages;
#[cfg(test)]
mod stages_tests;
mod staff;
#[cfg(test)]
mod staff_tests;
mod standing;
#[cfg(test)]
mod standing_tests;
pub(crate) mod starts;
#[cfg(test)]
mod starts_tests;
mod station_list;
#[cfg(test)]
mod station_list_tests;
mod steered;
#[cfg(test)]
mod steered_tests;
mod stepped;
#[cfg(test)]
mod stepped_tests;
mod stock;
#[cfg(test)]
mod stock_tests;
pub(crate) mod stopped;
#[cfg(test)]
mod stopped_tests;
mod stores;
#[cfg(test)]
mod stores_tests;
pub(crate) mod strewn;
#[cfg(test)]
mod strewn_tests;
mod struck;
#[cfg(test)]
mod struck_tests;
pub(crate) mod suit_home;
#[cfg(test)]
mod suit_home_tests;
mod sums;
mod supplied;
#[cfg(test)]
mod supplied_tests;
mod swift;
#[cfg(test)]
mod swift_tests;
mod swivels;
#[cfg(test)]
mod swivels_tests;
mod taken_in;
#[cfg(test)]
mod taken_in_tests;
mod tags;
#[cfg(test)]
mod tags_tests;
pub(crate) mod takers;
#[cfg(test)]
mod takers_tests;
mod talk_lines;
#[cfg(test)]
mod talk_lines_tests;
mod talks;
#[cfg(test)]
mod talks_tests;
mod tallies;
#[cfg(test)]
mod tallies_tests;
mod targets;
#[cfg(test)]
mod targets_tests;
#[cfg(test)]
mod tests;
mod their_drives;
#[cfg(test)]
mod their_drives_tests;
mod theirs;
#[cfg(test)]
mod theirs_tests;
mod throttles;
#[cfg(test)]
mod throttles_tests;
mod thrust;
#[cfg(test)]
mod thrust_tests;
mod ties;
#[cfg(test)]
mod ties_tests;
mod timed;
#[cfg(test)]
mod timed_tests;
mod to_and_fro;
#[cfg(test)]
mod to_and_fro_tests;
pub(crate) mod told;
#[cfg(test)]
mod told_tests;
mod too_early;
#[cfg(test)]
mod too_early_tests;
mod top_speeds;
#[cfg(test)]
mod top_speeds_tests;
mod touched;
#[cfg(test)]
mod touched_tests;
mod touches;
#[cfg(test)]
mod touches_tests;
mod tows;
#[cfg(test)]
mod tows_tests;
pub(crate) mod trade;
pub(crate) mod trade_computer;
mod traffic;
#[cfg(test)]
mod traffic_tests;
mod travel;
#[cfg(test)]
mod travel_tests;
pub(crate) mod triggers;
#[cfg(test)]
mod triggers_tests;
mod truths;
#[cfg(test)]
mod truths_tests;
pub(crate) mod tunnel_ends;
#[cfg(test)]
mod tunnel_ends_tests;
mod tunnels;
#[cfg(test)]
mod tunnels_tests;
mod turned;
#[cfg(test)]
mod turned_tests;
pub(crate) mod turns;
#[cfg(test)]
mod turns_tests;
pub(crate) mod unattended;
#[cfg(test)]
mod unattended_tests;
pub(crate) mod unbegun;
#[cfg(test)]
mod unbegun_tests;
mod underway;
#[cfg(test)]
mod underway_tests;
mod undock_times;
#[cfg(test)]
mod undock_times_tests;
mod undock_way;
#[cfg(test)]
mod undock_way_tests;
mod undocked;
#[cfg(test)]
mod undocked_tests;
mod undone;
#[cfg(test)]
mod undone_tests;
mod unnamed;
#[cfg(test)]
mod unnamed_tests;
mod unsaid;
mod unseen;
#[cfg(test)]
mod unseen_tests;
mod unsteered;
#[cfg(test)]
mod unsteered_tests;
mod vacant;
#[cfg(test)]
mod vacant_tests;
mod values;
#[cfg(test)]
mod values_tests;
pub(crate) mod views_apart;
mod waited;
#[cfg(test)]
mod waited_tests;
mod waits;
mod waits_first;
#[cfg(test)]
mod waits_first_tests;
#[cfg(test)]
mod waits_tests;
pub(crate) mod walked;
#[cfg(test)]
mod walked_tests;
mod wanted;
#[cfg(test)]
mod wanted_tests;
mod was_afoot;
#[cfg(test)]
mod was_afoot_tests;
mod warmth;
#[cfg(test)]
mod warmth_tests;
pub(crate) mod way_around;
mod way_out;
#[cfg(test)]
mod way_out_tests;
mod ways;
#[cfg(test)]
mod ways_tests;
mod welds;
#[cfg(test)]
mod welds_tests;
mod wheeled;
#[cfg(test)]
mod wheeled_tests;
mod whereto;
#[cfg(test)]
mod whereto_tests;
pub(crate) mod who_asks;
#[cfg(test)]
mod who_asks_tests;
mod who_crosses;
#[cfg(test)]
mod who_crosses_tests;
mod whole_words;
#[cfg(test)]
mod whole_words_tests;
mod who_moved;
#[cfg(test)]
mod who_moved_tests;
mod whose;
#[cfg(test)]
mod whose_tests;
mod wing_notes;
#[cfg(test)]
mod wing_notes_tests;
mod wings;
#[cfg(test)]
mod wings_tests;
mod wishes;
#[cfg(test)]
mod wishes_tests;
mod with_a_drone;
mod woken;
#[cfg(test)]
mod woken_tests;
mod word_census;
#[cfg(test)]
mod word_census_tests;
mod word_list;
mod workers;
#[cfg(test)]
mod workers_tests;
pub(crate) mod works;
#[cfg(test)]
mod works_tests;
mod worn;
#[cfg(test)]
mod worn_tests;
mod wounds;
#[cfg(test)]
mod wounds_tests;
pub(crate) mod wreck_ends;
#[cfg(test)]
mod wreck_ends_tests;
pub(crate) mod wrecks;
#[cfg(test)]
mod wrecks_tests;
mod writes;
#[cfg(test)]
mod writes_tests;
pub(crate) mod wrote;
#[cfg(test)]
mod wrote_tests;
mod yard_ends;
#[cfg(test)]
mod yard_ends_tests;
mod yards;
#[cfg(test)]
mod yards_tests;
mod zones;
#[cfg(test)]
mod zones_tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::data::{celestial_body, cluster, region, universe, vbi_table};
use x4::facts::Global;
use x4::{Address, Row, gate, image, net, registry};

use crate::determinism::attention::view_points;
use crate::determinism::creation::runtime_ids::routes_resolve;
use crate::determinism::flight::spline_phase::ways_kept;
use crate::perf::v3_events::touches as event_touches;
use crate::session::seta;
use plan::{Named, Plan};

/// `<sector key>:<slot>[,..][@<first step>]`, or `all`, `far` or `near` `[@<first step>]` (`share`, `travel`); unset or 0: off.
const SWITCH: &CStr = c"X4MP_SECTOR_OWNER";

/// The switch has not been read.
const UNREAD: u32 = 0;
/// Unset or 0.
const OFF: u32 = 1;
/// A plan holds.
const ON: u32 = 2;
/// Set to something that is not a plan.
const BAD: u32 = 3;

/// UNREAD, OFF, ON or BAD.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// The owners, written before MODE says ON.
static PLAN: Plan = Plan::new();
/// Moves of a sector left to its owner.
static MOVES_LEFT: AtomicU64 = AtomicU64::new(0);
/// Moves of a sector this PC decides for.
static MOVES_OWN: AtomicU64 = AtomicU64::new(0);

/// Things in a player's clicks that another PC may not have.
static CLICKS_NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Those of them that are there for the looks alone: billboards. X4 would let a player take one for a target and send ships
/// against it (READING); here that is done on no PC.
static CLICKS_SIGNS: AtomicU64 = AtomicU64::new(0);
/// What X4 made here for the looks of something: each PC's own number.
static FOR_LOOKS: AtomicU64 = AtomicU64::new(0);
/// What a script made that heard of somebody coming near, in that very call: the world's, but each PC's own number.
static BY_SCRIPT: AtomicU64 = AtomicU64::new(0);

/// The session stops, and X4's world still stands: what is held of it goes, so that X4 can take all of it away. A mission
/// script's tables lent to ships stayed at every Resync, each with the group of what was laid and its places (MEASURED:
/// 3, 8 or 9 such groups left in 33 games; that they are these is READING), and X4's save walks all groups. Never when the
/// world is gone already, or goes: the end of a group reads its objects, and X4 would end there.
pub(crate) fn world_ends() {
    in_wait::ends();
    last_save::ends(); // while all of ours is in X4 still
    if requested() && gate::on_frame_thread() && gate::boot_phase() == 3 && world_stands() {
        lent::let_go();
        remains::let_go();
    }
}

/// X4 has a universe, and loads nothing.
fn world_stands() -> bool {
    let of = |global: &Global| {
        Some(global).filter(|own| image::mapped(own.rva)).map(image::load_global).filter(|own| !own.is_null())
    };
    let loads = |table: Address| table.offset(vbi_table::proposed::LOADING).load_plain::<i32>() != 0;
    of(&universe::global::INSTANCE).is_some()
        && of(&vbi_table::global::INSTANCE).is_some_and(|own| !loads(own))
}

/// Read the switch, at the session's arm; nothing told or kept back before counts any longer.
fn read() -> u32 {
    leave::forget();
    aboard::forget();
    events::forget();
    happened::forget();
    clicks_wait::forget();
    quick::forget();
    spoken::forget();
    clicks::forget();
    theirs::forget();
    looks::forget();
    truths::forget();
    alike::forget();
    answers::forget();
    asks::forget();
    station_list::forget();
    walked::forget();
    news::forget();
    absent::forget();
    lean::forget();
    slow_lines::forget();
    at_posts::forget();
    less::forget();
    spent::forget();
    by_sector::forget();
    late::forget();
    later_places::forget();
    pieces::begins();
    stock::forget();
    records::forget();
    reached::forget();
    numbers::forget();
    trade::forget();
    orders::forget();
    turns::forget();
    parts::forget();
    travel::forget();
    settled::forget();
    loose::forget();
    paused::forget();
    everybodys::forget();
    flow::forget();
    borders::forget();
    meanwhile::forget();
    flies::forget();
    triggers::forget();
    missed::forget();
    minds::forget();
    homeward::forget();
    able::forget();
    anew::forget();
    around::forget();
    flown::forget();
    level::forget();
    against::forget();
    told::forget();
    on_ropes::forget();
    with_a_drone::forget();
    worn::forget();
    workers::forget();
    idles::forget();
    struck::forget();
    hurt::forget();
    might::forget();
    misfits::forget();
    hauls::forget();
    budgets::forget();
    jams::forget();
    bases::forget();
    at_once::forget();
    attention::forget();
    rezoned::forget();
    hulls::forget();
    persons::forget();
    builders::forget();
    unnamed::forget();
    over_border::forget();
    newborn::forget();
    tunnel_ends::forget();
    unsaid::forget();
    unseen::forget();
    near_words::forget();
    top_speeds::forget();
    spots::forget();
    vacant::forget();
    scans::forget();
    supplied::forget();
    hangs::forget();
    empties::forget();
    zones::forget();
    radars::forget();
    knew::forget();
    remade::forget();
    first_looks::forget();
    published::forget();
    banks::forget();
    missiles::forget();
    lone::forget();
    no_name_yet::forget();
    last_word::forget();
    shots::forget();
    signs::forget();
    highways::forget();
    roads::forget();
    formed::forget();
    near::forget();
    picked::forget();
    sights::forget();
    aimed::forget();
    way_around::forget();
    sign_bodies::forget();
    landed::forget();
    moors::forget();
    clips::forget();
    agents::forget();
    floors::forget();
    nearby::forget();
    mined::forget();
    rock_ore::forget();
    crystals::forget();
    chipped::forget();
    open_zones::forget();
    wheeled::forget();
    undone::forget();
    whereto::forget();
    computers::forget();
    courses::forget();
    full_pace::forget();
    arrivals::forget();
    reach::forget();
    to_and_fro::forget();
    whole_words::forget();
    timed::forget();
    kept::forget();
    works::forget();
    swift::forget();
    stages::forget();
    forts::forget();
    adrift::forget();
    wounds::forget();
    fought::forget();
    hired::forget();
    hit_here::forget();
    how_hard::forget();
    exhaust::forget();
    exits::forget();
    explored::forget();
    unattended::forget();
    price_memory::forget();
    rounds::forget();
    road_signs::forget();
    beyond::forget();
    facing::forget();
    lead_on::forget();
    in_order::forget();
    heard_order::forget();
    seen_lists::forget();
    gives_order::forget();
    throttles::forget();
    goals::forget();
    bailed::forget();
    ends_stay::forget();
    in_fields::forget();
    holders::forget();
    field_finds::forget();
    call_persons::forget();
    flown_by::forget();
    whose::forget();
    compared::forget();
    kids::forget();
    kinds::forget();
    equal::forget();
    singled::forget();
    plans::forget();
    plans_apart::forget();
    after::forget();
    stepped::forget();
    steered::forget();
    no_way::forget();
    pursuits::forget();
    undocked::forget();
    dock_watch::forget();
    first_answers::forget();
    first_steps::forget();
    thrust::forget();
    gives_way::forget();
    guided::forget();
    missile_bodies::forget();
    grazes::forget();
    passes::forget();
    passes_end::forget();
    dock_pairs::forget();
    home_hears::forget();
    who_asks::forget();
    handed_near::forget();
    views_apart::forget();
    touched::forget();
    played_waits::forget();
    points::forget();
    bare::forget();
    who_moved::forget();
    kid_lines::forget();
    was_afoot::forget();
    warmth::forget();
    afoot::forget();
    again::forget();
    left_over::forget();
    resumes::forget();
    saves::forget();
    last_save::forget();
    onward::forget();
    launched::forget();
    launch_ends::forget();
    lets_go::forget();
    launch_over::forget();
    influences::forget();
    salvos::forget();
    fired::forget();
    slot_places::forget();
    menu_word::forget();
    their_drives::forget();
    solid::forget();
    craft::forget();
    quotas::forget();
    returning::forget();
    ends::forget();
    tunnels::forget();
    powers::forget();
    region_things::forget();
    broken_off::forget();
    broken_ore::forget();
    region_rests::forget();
    mend::forget();
    back::forget();
    sums::forget();
    held::forget();
    helm_banks::forget();
    clock::forget();
    every_step::forget();
    in_wait::forget();
    wings::forget();
    waits::forget();
    berths::forget();
    books::forget();
    fences::forget();
    local::forget();
    spaces::forget();
    job_ships::forget();
    built::forget();
    yards::forget();
    stores::forget();
    yard_ends::forget();
    traffic::forget();
    gives::forget();
    hands::forget();
    called_off::forget();
    expands::forget();
    claim_marks::forget();
    claims::forget();
    takers::forget();
    leaders::forget();
    left_out::forget();
    known::forget();
    lent::forget();
    learned::forget();
    melts::forget();
    salvage::forget();
    octrees::forget();
    promised::forget();
    granted::forget();
    greetings::forget();
    far_people::forget();
    dock_notes::forget();
    poses::forget();
    part_order::forget();
    far_parts::forget();
    near_parts::forget();
    box_sizes::forget();
    hung_sizes::forget();
    broken_since::forget();
    unsteered::forget();
    fresh_looks::forget();
    answered_rocks::forget();
    mounts::forget();
    decks::forget();
    doorways::forget();
    chairs::forget();
    script_chairs::forget();
    seated::forget();
    put_stays::forget();
    bodied::forget();
    given_back::forget();
    bodies_along::forget();
    older::forget();
    put_back::forget();
    inert::forget();
    hand_models::forget();
    dies_docked::forget();
    not_compared::forget();
    comes_out::forget();
    trade_computer::forget();
    chased::forget();
    props::forget();
    offered::forget();
    ores::forget();
    climbs::forget();
    player_spaces::forget();
    rooms::forget();
    rooms_go::forget();
    script_ends::forget();
    rooms_anew::forget();
    quiet_looks::forget();
    just_put::forget();
    crossed::forget();
    just_open::forget();
    opened::forget();
    last_near::forget();
    fallen::forget();
    let_fall::forget();
    spun::forget();
    strewn::forget();
    cells_anew::forget();
    cell_rows::forget();
    wreck_ends::forget();
    wrecks::forget();
    hushed::forget();
    carried::forget();
    awake::forget();
    drained::forget();
    boxes::forget();
    comes_off::forget();
    way_out::forget();
    dock_lets_go::forget();
    ties::forget();
    same_places::forget();
    unbegun::forget();
    underway::forget();
    bends::forget();
    list_missiles::forget();
    solvers::forget();
    glides::forget();
    fronts::forget();
    tags::forget();
    parked::forget();
    duties::forget();
    errands::forget();
    player_news::forget();
    talks::forget();
    menus_told::forget();
    failed::forget();
    talk_lines::forget();
    questions::forget();
    relations::forget();
    job_notes::forget();
    standing::forget();
    wanted::forget();
    crews::forget();
    asked::forget();
    wing_notes::forget();
    doings::forget();
    reserved::forget();
    tows::forget();
    people::forget();
    people_list::forget();
    who_crosses::forget();
    helm_chairs::forget();
    taken_in::forget();
    suit_home::forget();
    key_aboard::forget();
    turned::forget();
    found::forget();
    newer::forget();
    order_lists::forget();
    order_names::forget();
    queued::forget();
    drops::forget();
    pressed::forget();
    dug::forget();
    rubble::forget();
    remains::forget();
    rooms_ready::forget();
    come_near::forget();
    exchange::forget();
    loot::forget();
    nameless_ends::forget();
    crates_whole::forget();
    purse::forget();
    skills::forget();
    missing::forget();
    targets::forget();
    moves::forget();
    job_places::forget();
    fleets::forget();
    choices::forget();
    laid_out::forget();
    searched::forget();
    indoors::forget();
    tallies::forget();
    shared_tables::forget();
    deeds::forget();
    dice::forget();
    pictures::forget();
    closest::forget();
    copied::forget();
    put_down::forget();
    word_census::forget();
    judge::forget();
    writes::forget();
    since::forget();
    wrote::forget();
    woken::forget();
    let mut text = [0u8; 4096];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    let mode = match text.get(..length) {
        Some(b"" | b"0") => OFF,
        Some(text) if PLAN.take(text).is_some() => ON,
        _ => BAD,
    };
    MODE.store(mode, Release);
    mode
}

/// UNREAD at no caller: the switch is read when the first one asks.
fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => read(),
        known => known,
    }
}

/// Some sector has an owner in this session.
pub(crate) fn requested() -> bool {
    mode() == ON
}

/// Where the zone with runtime ID `runtime` lies, as one number: the same on every PC, as its ID is not when it was made
/// while its sector had an owner. None: sectors have no owners, or it lies nowhere.
pub(crate) fn zone_place(runtime: u64) -> Option<u64> {
    if requested() { share::place_of(runtime) } else { None }
}

/// What every PC calls the thing with runtime ID `runtime`, for an order that must be the same on all: its portable key, else
/// where it lies, as with a zone made while its sector had an owner. Without owners it is the ID itself. None: it has no name.
pub(crate) fn name_for_all(runtime: u64) -> Option<u64> {
    if runtime == 0 || !requested() {
        return Some(runtime);
    }
    leave::key_by_all(runtime).or_else(|| share::place_of(runtime))
}

/// At the session's arm: the switch is set to something that is not a plan, and this PC does not start.
pub(crate) fn unreadable() -> bool {
    read() == BAD
}

/// The sectors are to be shared out by the rule, and are not yet.
fn waits() -> bool {
    requested() && PLAN.waits()
}

/// Every PC in the same step, in which the world is the same everywhere: share the live sectors `all`, each its address
/// and the count of its objects, out among the `players` of the session. The sectors that have an owner now; None: not
/// every player is in one of them yet, or there are too many. By the rule `far` they are named only.
fn share_out(all: &[[u64; 2]], players: usize) -> Option<usize> {
    let mut places = [share::Place::default(); plan::NAMED_MAX];
    let mut count = 0;
    for place in all.iter().filter_map(|&[at, objects]| share::place(Address::new(at as usize), objects)) {
        *places.get_mut(count)? = place;
        count += 1;
    }
    let mut seats = [(0, 0); view_points::PLAYERS_MAX];
    let seats = view_points::player_sectors(&mut seats);
    let places = &mut places[..count];
    let mut named = [Named::default(); plan::NAMED_MAX];
    if PLAN.is_far() {
        // All are nobody's until the players have been away from them for a while (`travel`).
        places.sort_unstable_by_key(|place| place.key);
        for (named, &share::Place { key, cluster, objects, .. }) in named.iter_mut().zip(&*places) {
            *named = Named { key, slot: 0, cluster, objects };
        }
        return (PLAN.fill(&named[..places.len()]) && travel::take_joined()).then_some(0);
    }
    if seats.len() != players {
        return None;
    }
    let mut owned = 0;
    share::share(places, seats, |key, slot| {
        named[owned] = Named { key, slot, cluster: 0, objects: 0 };
        owned += 1;
    })?;
    PLAN.fill(&named[..owned]).then_some(owned)
}

/// One number for the plan: every PC's must be the same.
fn plan_sum() -> u64 {
    PLAN.sum()
}

/// The slot that decides for sector `key` in this session, from whatever step on; 0: every PC.
fn owner(key: u64) -> u32 {
    if MODE.load(Acquire) != ON {
        return 0;
    }
    PLAN.owner_of(key, |slot| {
        // Owners give their sectors away by a record when a player comes near (`travel`).
        if PLAN.is_far() {
            false
        // With dynamic sector loading a player's surroundings are worked out in detail on that player's PC alone.
        } else if x4::perf_hooks::satt_mode() == 2 {
            view_points::other_player_in(key, slot)
        } else {
            view_points::is_player_sector_key(key)
        }
    })
}

/// The slot that decides for sector `key` in the step running now; 0: every PC works it out.
fn owner_now(key: u64) -> u32 {
    if may_decide() { owner(key) } else { 0 }
}

/// Sectors may have owners in the step running now. Before, whose sector something lies in need not be looked up.
fn may_decide() -> bool {
    MODE.load(Acquire) == ON && gate::tick() >= PLAN.from()
}

/// The slots somebody plays in, of the session's `slots`, in the step running now: bit slot - 1, the same on every PC.
fn there(slots: u32) -> u32 {
    let plays = |&slot: &u32| seta::is_present(slot, gate::tick());
    (1..=slots.min(view_points::PLAYERS_MAX as u32)).filter(plays).fold(0, |all, slot| all | 1 << (slot - 1))
}

/// The plan's first step, but not the load before the first one.
fn from() -> u64 {
    PLAN.from().max(1)
}

/// By the rule `near` (`near`): the view of the player in `slot`, who plays on another PC, counts on this one. None: another
/// rule holds, or none.
pub(crate) fn view_counts(slot: u32) -> Option<bool> {
    is_near().then(|| near::is_between(slot) || travel::view_counts(slot))
}

/// X4 lets a ship out of a highway's scene that it takes down here, and asks whether somebody rides in it, who `is_there` still
/// (determinism/navigation/highway_players).
pub(crate) fn scene_ends(is_there: bool) {
    tunnels::ends(is_there);
}

/// Before the views of a step are chosen: the ships of the players in `slots` (bit slot - 1) lie in no sector that can have
/// an owner (`near`).
pub(crate) fn between_sectors(slots: u32) {
    if is_near() && may_decide() {
        near::between(slots);
    }
}

/// Owners change by a rule, `near` or `far`: the sectors are shared. One answer for the whole session, on every PC.
pub(crate) fn owners_change() -> bool {
    requested() && PLAN.is_far()
}

/// Owners change by the rule `near`: each PC sees what is near its own player, and seldom what is near another one.
pub(crate) fn is_near() -> bool {
    requested() && PLAN.rule() == Some(near::Rule::Near)
}

/// X4 made something here for the looks of an object somebody came near to
/// (determinism/creation/runtime_ids/routes_resolve).
pub(crate) fn made_for_looks() {
    FOR_LOOKS.fetch_add(1, Relaxed);
}

/// A script made something while X4 told it that somebody came near an object (as above).
pub(crate) fn made_by_script() {
    BY_SCRIPT.fetch_add(1, Relaxed);
}

/// Whoever goes from the sector `from` into `to` does so by a record, on every PC in the same step: by the rule `near` one of
/// them has an owner. What tells the players' places (players/slots/pilot_places) takes none of them over that border.
pub(crate) fn is_told_border(from: u64, to: u64) -> bool {
    let has_owner = |key| decides(key) != Decides::Everyone;
    is_near() && from != to && (has_owner(from) || has_owner(to))
}

/// `put` puts this PC's copy of the ship of `player` into its dock: what X4 tells that player of it is told by whoever works their
/// place out (`theirs`).
pub(crate) fn docks_a_copy<R>(player: u32, put: impl FnOnce() -> R) -> R {
    theirs::docks_a_copy(player, put)
}

/// Sectors have owners in the step running now: the same on every PC.
fn is_shared() -> bool {
    MODE.load(Acquire) == ON && gate::tick() >= PLAN.from()
}

/// This PC decides for some sector in the step running now.
fn owns_some() -> bool {
    let own = view_points::local_slot_now();
    own != 0
        && is_shared()
        && (0..PLAN.count()).any(|index| PLAN.named(index).is_some_and(|(_, slot)| slot == own))
}

/// On the frame thread: X4 begins a script in the outermost scope `scope`; `context` is the script's of a ship or a station,
/// 0 for a mission's.
pub(crate) fn script_begins(scope: usize, context: usize) {
    ran::script_begins(context);
    news::script_begins();
    clock::script_begins(scope, context);
    spent::script_begins(scope, context);
    by_sector::script_begins(scope, context);
    event_touches::script_begins(context);
    told::script_begins(scope, context);
    woken::script_begins(scope, context);
    ahead::script_begins(scope, context);
    lent::script_begins(scope, context);
}

/// On the frame thread: X4 begins the script `context` of a ship or a station in the scope `scope`, within another script.
pub(crate) fn script_nests(scope: usize, context: usize) {
    ran::script_begins(context);
    if told::script_nests(scope, context) {
        ahead::script_begins(scope, context);
        lent::script_begins(scope, context);
    }
    woken::script_nests(scope, context);
}

/// On the frame thread: the scope `scope` ends, as it always does, also when X4 throws in it. Its dice stand at `word`.
pub(crate) fn script_ends(scope: usize, word: u64) {
    woken::script_ends(scope, word);
    trade::script_ends();
    // Puts back what must not hang in a table: before the others forget whose script it was.
    shared_tables::script_ends(scope);
    lent::script_ends(scope);
    clock::script_ends(scope);
    spent::script_ends(scope);
    by_sector::script_ends(scope);
    ahead::script_ends(scope);
    told::script_ends(scope);
}

/// X4 does `run` for this PC's own ears or picture: a script around it that every PC runs did not ask for it.
pub(crate) fn beside_scripts<R: Default>(run: impl FnOnce() -> R) -> R {
    if gate::on_frame_thread() { told::for_ears(run) } else { run() }
}

/// On the frame thread: X4 is about to carry out the orders to the autopilots that wait in `manager`.
pub(crate) fn orders_wait(manager: x4::Address) {
    ran::orders(manager);
    chased::orders(manager);
    way_out::go();
}

/// Who works out a sector in the step running now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decides {
    /// Every PC, each for itself.
    Everyone,
    /// This PC, for all.
    Here,
    /// Another PC.
    Elsewhere,
}

/// Who works out sector `key` now. A PC that does not know its own slot yet works everything out.
pub(crate) fn decides(key: u64) -> Decides {
    match (owner_now(key), view_points::local_slot_now()) {
        (0, _) | (_, 0) => Decides::Everyone,
        (slot, own) if slot == own => Decides::Here,
        _ => Decides::Elsewhere,
    }
}

/// One PC works out the place the object at `object` is in: what loading does by itself for a player elsewhere
/// (players/slots) is not needed there where a record does it.
pub(crate) fn has_owner(object: Address) -> bool {
    requested() && decides(local::sector_key(object.value())) != Decides::Everyone
}

/// X4 asks whether `ship` goes from its dock into the store of `holder`, and says `may` itself: what it hears
/// (determinism/flight/dock_store). Where a sector has an owner every PC gives the same answer for the dead (`dies_docked`).
pub(crate) fn is_stored(holder: Address, ship: Address, may: bool) -> bool {
    if has_owner(ship) { dies_docked::answer(holder, ship, may) } else { may }
}

/// X4 did not write anew what it copies of the live `ship` when that came to the live thing at `parent`: where sectors have owners it
/// is asked for it again (`banks::again`). False: they have none, or it could not be asked.
pub(crate) fn copies_anew(ship: Address, parent: Address) -> bool {
    requested() && banks::again(ship, parent)
}

/// On the frame thread: what stands in for the live highway `road`, its frame at the beginning of the way: the same on every PC
/// (`roads`).
pub(crate) fn road_for_all(road: x4::Address) -> x4::Address {
    roads::for_ways(road)
}

/// On any thread: `cut` gets what stands in for the live highway `road`, its frame at the beginning of the way and no published
/// place, the same on every PC (`roads`), and where the middle of the way is for the sector or zone `space`: by the highway
/// itself, and by that. None, and nothing is cut: `road` is no highway, or has no way.
pub(crate) fn road_to_cut<T>(
    road: Address,
    space: Address,
    cut: impl FnOnce(Address, [[f32; 3]; 2]) -> T,
) -> Option<T> {
    roads::unpublished(road, |own| cut(own, [road, own].map(|by| roads::middle(by, space))))
}

/// Where the ship with the runtime ID `runtime`, which player `player` flies, is in its sector, as that player's PC told it
/// last, while one PC works out that place: x, y, z, then yaw, pitch and roll in radians. The same on every PC; None: nothing
/// was told of it lately, or every PC has it at the same place.
pub(crate) fn told_place(player: u32, runtime: u64) -> Option<[f32; 6]> {
    let ship = if requested() { x4::registry::find(runtime).map(Address::of) } else { None };
    flown::place(player, ship.filter(|&ship| has_owner(ship))?)
}

/// Count one Move of an owned sector.
pub(crate) fn count_move(decides: Decides) {
    match decides {
        Decides::Everyone => {}
        Decides::Here => {
            MOVES_OWN.fetch_add(1, Relaxed);
        }
        Decides::Elsewhere => {
            MOVES_LEFT.fetch_add(1, Relaxed);
        }
    }
}

/// The owner's state is written into this PC's world from now on (`on`), or no longer: what that makes has IDs from this
/// PC's own list, and what it takes away goes at once, though another PC decides for the sector.
fn carry(on: bool) {
    local::written(on);
    leave::as_is(on);
}

/// The step's check leaves out how the ships in the sector `key` fly: while it has an owner, and with owners that change until
/// all PCs have found it the same again (`back`).
fn left_out(key: u64) -> bool {
    owner(key) != 0 || requested() && PLAN.is_far() && PLAN.is_unseen(key)
}

/// The step's check leaves out how the ships fly beside a player in the space at `space`: its sector has an owner still. It is
/// not left out for having had one: what a player sees is what all must have. When no sector comes back into the check
/// (`back`) it is.
fn near_left_out(space: usize) -> bool {
    if back::brings_back() {
        requested() && owner(local::sector_key(space)) != 0
    } else {
        object_left_out(space)
    }
}

/// The object at `object` is left out of what the step's check says of the world's things and meshes: it lies in a sector
/// that has an owner, or had one, and what was made there has a number of each PC's own.
pub(crate) fn object_left_out(object: usize) -> bool {
    requested() && is_left_out(local::sector_key(object))
}

/// The object at `object` gets no row among those of the world all PCs share: one PC alone may have it. `created_of` says the
/// created key of a runtime ID, 0: none. The caller holds the lock of the table that says it.
pub(crate) fn has_no_row(object: usize, created_of: impl FnOnce(u64) -> u64) -> bool {
    if !requested() {
        return false;
    }
    let sector = local::sector_key(object);
    // No save holds a dead thing, and one PC may have it longer than the others.
    is_left_out(sector)
        || registry::is_dead(Address::new(object))
        || rubble::lies_nowhere(object, sector != 0, created_of)
}

/// See `object_left_out`, for the sector with the portable key `key`.
fn is_left_out(key: u64) -> bool {
    owner(key) != 0 || PLAN.is_far() && PLAN.is_outside(key)
}

/// What the census of the world (session/world_hash) takes of an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Counts {
    /// All.
    Whole,
    /// All but how near it is looked at.
    ButLevel,
    /// Nothing: it reads as absent.
    Not,
}

impl Counts {
    /// Of an object that is left out (`is_out`) or not and has X4's functions `kind`; `is_near`: by that rule.
    fn of(is_out: bool, kind: u32, is_near: bool) -> Self {
        match is_out {
            true => Self::Not,
            false if is_near && LOADED_BY_EACH.contains(&kind) => Self::ButLevel,
            false => Self::Whole,
        }
    }
}

/// X4's functions of a star system, and of its regions, suns and planets.
const LOADED_BY_EACH: [u32; 3] =
    [cluster::global::VTABLE.rva, region::global::VTABLE.rva, celestial_body::global::VTABLE.rva];

/// What the census takes of the object at `object`, whose functions are `kind`. By the rule `near` each PC loads the star system
/// of its own player and not the others': how near a system, its regions, suns and planets are looked at is each PC's own then,
/// and they lie in no sector. MEASURED (near97-rate): the first census, in step 3,600, was unlike in two such systems and in
/// nothing else.
/// Nothing else that lies in no sector is meant: a super highway and the ships on it have the same level on every PC
/// (`highways`), and the census checks a ship's path states against the level it has just read.
pub(crate) fn counts(object: usize, kind: u32) -> Counts {
    if !requested() {
        return Counts::Whole;
    }
    let sector = local::sector_key(object);
    let is_out = rubble::is_left_out(object, kind, sector != 0)
        || underway::is_left_out(Address::new(object), kind)
        || is_left_out(sector);
    Counts::of(is_out, kind, is_near())
}

/// Another PC may not have the object with runtime ID `runtime`: its ID is from this PC's own list, and it lies in a
/// sector one PC works out, or in one all PCs work out again since, or it is there for the looks alone. A player's click can
/// not name it (presentation/ui/replay/ui_replay): it would be done on this PC alone.
pub(crate) fn nameless(runtime: u64) -> bool {
    let is_out = |object| object_left_out(Address::of(object).value());
    if !requested() || !leave::only_here(runtime) {
        return false;
    }
    let is_sign = routes_resolve::was_for_looks(runtime);
    let own = is_sign || registry::find(runtime).is_some_and(is_out);
    CLICKS_NAMELESS.fetch_add(own.into(), Relaxed);
    CLICKS_SIGNS.fetch_add(is_sign.into(), Relaxed);
    own
}

/// The `index`-th named sector when `slot` decides for it in this session and its carry is one stop, else 0; !0 past the
/// last.
fn named_for(index: usize, slot: u32) -> u64 {
    if MODE.load(Acquire) != ON {
        return u64::MAX;
    }
    travel::count_unspread();
    PLAN.named(index)
        .map_or(u64::MAX, |(key, _)| if owner(key) == slot && !turns::has_turn(key) { key } else { 0 })
}

/// What C asks (determinism/random/event_rng.h, determinism/navigation/nav_mesh/receipt.h,
/// diagnostics/motion_digest.h, session/own_snap/own_snap.h).
mod to_c {
    x4::c_api_function! { [] x4sown named_for(index: usize, slot: u32) -> u64 = super::named_for(index, slot) }
    x4::c_api_function! { [] x4sown share_waits() -> i32 = i32::from(super::waits()) }
    x4::c_api_function! { [] x4sown share_objects(runtimes: *const u64, count: usize) -> u64 =
    super::share::objects(x4::c::slice(runtimes, count)) }
    x4::c_api_function! { [] x4sown share_out(all: *const [u64; 2], count: usize, players: usize) -> i64 =
    super::share_out(x4::c::slice(all, count), players).map_or(-1, |owned| owned as i64) }
    x4::c_api_function! { [] x4sown read() -> i32 = i32::from(super::read() == super::ON) }
    x4::c_api_function! { [] x4sown left_out(key: u64) -> i32 = i32::from(super::left_out(key)) }
    x4::c_api_function! { [] x4sown near_left_out(space: usize) -> i32 = i32::from(super::near_left_out(space)) }
    x4::c_api_function! { [] x4sown object_left_out(object: usize) -> i32 = i32::from(super::object_left_out(object)) }
    x4::c_api_function! { [] x4sown carry(on: i32) = super::carry(on != 0) }
    x4::c_api_function! { [] x4sown nameless(runtime: u64) -> i32 = i32::from(super::nameless(runtime)) }
    x4::c_api_function! { [] x4sown kept_dead(runtime: u64, object: usize) -> i32 =
    i32::from(x4::registry::is_kept_dead(runtime, x4::Address::new(object))) }
    x4::c_api_function! { [] x4sown event(source: usize) -> usize = super::local::event(source) }
    x4::c_api_function! { [] x4sown starts_image_test() -> u32 = super::starts::image_test() }
    x4::c_api_function! { [] x4sown stopped_image_test() -> u32 = super::stopped::image_test() }
}

/// The module's part of the BACKGROUND row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("sown_sectors", PLAN.count() as u64);
    row.u64("sown_from", PLAN.from());
    row.hex64("sown_plan", PLAN.sum());
    row.uint("sown_slot", view_points::local_slot_now());
    row.u64("sown_mv_own", MOVES_OWN.load(Relaxed));
    row.u64("sown_mv_left", MOVES_LEFT.load(Relaxed));
    row.u64("sown_ck_own", CLICKS_NAMELESS.load(Relaxed));
    row.u64("sown_ck_signs", CLICKS_SIGNS.load(Relaxed));
    super::switches::owner_fields(row);
    hold::fields(row);
    leave::fields(row);
    records::fields(row);
    local::fields(row);
    late::fields(row);
    stock::fields(row);
    answers::fields(row);
    starts::fields(row);
    commands::fields(row);
    safe::fields(row);
    salvage::fields(row);
    numbers::fields(row);
    filed::fields(row);
}

/// What is told and carried. A part of a row is whole or not there: so these have parts of their own.
pub(crate) fn told_fields(row: &mut Row<'_>) {
    trade::fields(row);
    orders::fields(row);
    turns::fields(row);
    parts::fields(row);
    travel::fields(row);
    settled::fields(row);
    loose::fields(row);
    flow::fields(row);
}

/// What the things in owned sectors do across their borders.
pub(crate) fn thing_fields(row: &mut Row<'_>) {
    told::fields(row);
    hangs::fields(row);
    held::fields(row);
    wings::fields(row);
    waits::fields(row);
    built::fields(row);
    yards::fields(row);
    stores::fields(row);
    gives::fields(row);
    expands::fields(row);
    claims::fields(row);
    leaders::fields(row);
}

/// Where ships lie in the yards of owned sectors, and the last build X4 did not begin.
pub(crate) fn berth_fields(row: &mut Row<'_>) {
    berths::fields(row);
    built::refusal_fields(row);
}

/// Ships of X4's jobs that a yard in an owned sector has finished.
pub(crate) fn job_ship_fields(row: &mut Row<'_>) {
    job_ships::fields(row);
}

/// All of X4's jobs, to be compared between the PCs.
pub(crate) fn all_job_fields(row: &mut Row<'_>) {
    all_jobs::fields(row);
}

/// What owned sectors do to what belongs to no sector: the row `PERF_REST` has room for it.
pub(crate) fn galaxy_fields(row: &mut Row<'_>) {
    news::again_fields(row);
    relations::fields(row);
    job_notes::fields(row);
    bails::fields(row);
    standing::fields(row);
    wanted::fields(row);
    crews::fields(row);
}

/// The newest parts: the row `PERF_MORE`. It is full: MEASURED 8,070 of 8,119 letters after 23,000 steps
/// (`kinds` grows with the game), and with one letter more all of these are left out.
pub(crate) fn more_fields(row: &mut Row<'_>) {
    leave::more_fields(row);
    hushed::more_fields(row);
    carried::fields(row);
    aboard::more_fields(row);
    doings::fields(row);
    people::fields(row);
    drops::fields(row);
    exchange::fields(row);
    loot::fields(row);
    skills::fields(row);
    missing::fields(row);
    moves::fields(row);
    climbs::place_fields(row);
    duties::fields(row);
    errands::fields(row);
    job_places::fields(row);
    books::fields(row);
    fences::fields(row);
    spaces::fields(row);
    passing::fields(row);
    laid_out::fields(row);
    fleets::fields(row);
    choices::fields(row);
    built::by_all_fields(row);
    told::more_fields(row);
    orders::more_fields(row);
    hangs::more_fields(row);
    trade::more_fields(row);
    persons::fields(row);
    found::fields(row);
    hauls::fields(row);
    highways::more_fields(row);
    offered::fields(row);
    absent::fields(row);
    craft::fields(row);
    events::more_fields(row);
}

/// The owners' newer counters: `more_fields` has no room for them. It is nearly full: new ones go into `place_fields`.
pub(crate) fn newer_fields(row: &mut Row<'_>) {
    octrees::more_fields(row);
    attention::more_fields(row);
    crossed::fields(row);
    last_near::fields(row);
    gives::more_fields(row);
    hands::fields(row);
    called_off::fields(row);
    drops::newer_fields(row);
    hurt::more_fields(row);
    anew::more_fields(row);
    roads::fields(row);
    fallen::fields(row);
    highways::newer_fields(row);
    near_words::fields(row);
    persons::more_fields(row);
    region_things::more_fields(row);
    local::more_fields(row);
    purse::fields(row);
    wrecks::fields(row);
    clicks::unlike_fields(row);
    doings::unlike_fields(row);
    job_places::unlike_fields(row);
    region_things::fields(row);
    values::unlike_fields(row);
    afoot::fields(row);
    theirs::fields(row);
    late::newer_fields(row);
    events::newer_fields(row);
    happened::newer_fields(row);
    kinds::newer_fields(row);
    clock::newer_fields(row);
    lean::fields(row);
    crate::perf::fight_move::later::own_kinds(row);
    leave::newer_fields(row);
    quick::more_fields(row);
    dice::fields(row);
    promised::fields(row);
    granted::fields(row);
    cells::fields(row);
    equal::newer_fields(row);
    zones::newer_fields(row);
    lone::newer_fields(row);
    sights::fields(row);
    landed::fields(row);
    radars::newer_fields(row);
    mined::fields(row);
    bends::fields(row);
}

/// Those of what stands beside a player: the `PERF_NEAR` row. It is nearly full by the test's count.
pub(crate) fn place_fields(row: &mut Row<'_>) {
    borders::fields(row);
    happened::fields(row);
    attention::fields(row);
    alike::fields(row);
    truths::fields(row);
    looks::waiting(row);
    tallies::fields(row);
    scans::fields(row);
    quick::fields(row);
    saves::fields(row);
    saves::more_fields(row);
    doings::rest_fields(row);
    launched::fields(row);
    settled::more_fields(row);
    told::near_fields(row);
    hurt::fields(row);
    props::fields(row);
    nearby::fields(row);
    moors::fields(row);
    afoot::newer_fields(row);
    climbs::near_fields(row);
    open_zones::fields(row);
    clips::fields(row);
    arrivals::near_fields(row);
    trade::stowed::fields(row);
    pictures::fields(row);
    quotas::fields(row);
    ends::fields(row);
    fallen::near_fields(row);
    strewn::fields(row);
    leave::place_fields(row);
    awake::fields(row);
    underway::fields(row);
    kept::near_fields(row);
    sums::near_fields(row);
    row.u64("sown_vi_made", FOR_LOOKS.load(Relaxed));
    row.u64("sown_vi_script", BY_SCRIPT.load(Relaxed));
}

/// Those of what is found otherwise on another PC and put right: the `PERF_UNLIKE` row. Nearly full: new ones go into
/// `latest_fields`.
pub(crate) fn unlike_fields(row: &mut Row<'_>) {
    records::unlike_fields(row);
    pieces::unlike_fields(row);
    less::fields(row);
    spent::fields(row);
    equal::fields(row);
    plans::fields(row);
    aboard::near_fields(row);
    leave::near_fields(row);
    lone::fields(row);
    again::fields(row);
    resumes::fields(row);
    onward::fields(row);
    flies::fields(row);
    missed::fields(row);
    anew::fields(row);
    around::fields(row);
    mend::fields(row);
    budgets::fields(row);
    spots::fields(row);
    vacant::fields(row);
    signs::fields(row);
    numbers::unlike_fields(row);
    near::fields(row);
    picked::fields(row);
    dug::fields(row);
    highways::fields(row);
    formed::fields(row);
    local::unlike_fields(row);
    hold::unlike_fields(row);
    reserved::fields(row);
    taken_in::fields(row);
    newer::fields(row);
    stock::unlike_fields(row);
    idles::unlike_fields(row);
    pressed::unlike_fields(row);
    told::unlike_fields(row);
    searched::unlike_fields(row);
    truths::unlike_fields(row);
    delays::fields(row);
    gives::unlike_fields(row);
    zones::unlike_fields(row);
    trade::unlike_fields(row);
    commands::unlike_fields(row);
    drops::unlike_fields(row);
    hurt::unlike_fields(row);
    hulls::fields(row);
    news::unlike_fields(row);
}

/// The rest of them: the `PERF_LAST` row. It is full.
pub(crate) fn last_fields(row: &mut Row<'_>) {
    queued::fields(row);
    empties::fields(row);
    zones::fields(row);
    radars::fields(row);
    missiles::fields(row);
    shots::fields(row);
    rests::fields(row);
    arrivals::fields(row);
    reach::fields(row);
    kept::fields(row);
    sums::fields(row);
    kids::fields(row);
    safe::more_fields(row);
    turns::more_fields(row);
    worn::fields(row);
    struck::fields(row);
    supplied::fields(row);
    stock::more_fields(row);
    melts::fields(row);
    carried::last_fields(row);
    groups::fields(row);
    travel::more_fields(row);
    paused::fields(row);
    awaited::fields(row);
    boarded::fields(row);
    joiners::fields(row);
    doings::last_fields(row);
    jumps::fields(row);
    searched::fields(row);
    wing_notes::fields(row);
    asked::more_fields(row);
    spoken::more_fields(row);
    clicks::more_fields(row);
    shared_tables::fields(row);
    tows::fields(row);
    takers::fields(row);
    records::last_fields(row);
    flow::last_fields(row);
    aboard::last_fields(row);
    leave::last_fields(row);
    drops::last_fields(row);
    trade::last_fields(row);
    local::last_fields(row);
    banks::fields(row);
}

/// Every PC, behind the replay of a step's clicks and keys: see `afoot::came`.
pub(crate) fn players_came() {
    afoot::came();
}

/// What players do in owned sectors, sit in and learn of them: the `PERF_HANDS` row. Nearly full, as all but `latest_fields`.
pub(crate) fn player_fields(row: &mut Row<'_>) {
    known::fields(row);
    player_news::fields(row);
    clicks_wait::fields(row);
    flown::fields(row);
    level::fields(row);
    against::fields(row);
    known::more_fields(row);
    seats::fields(row);
    solvers::fields(row);
    stepped::fields(row);
    steered::fields(row);
    onward::anew_fields(row);
    zones::brings_fields(row);
    leaders::more_fields(row);
    commands::more_fields(row);
    tunnels::fields(row);
    powers::fields(row);
    launch_over::fields(row);
    solid::fields(row);
    missed::far_fields(row);
    homeward::fields(row);
    again::group_fields(row);
    equal::hands_fields(row);
    plans::lane_fields(row);
    touches::fields(row);
    aboard::hands_fields(row);
    signs::more_fields(row);
    travel::lacks_fields(row);
    late::hands_fields(row);
    theirs::hands_fields(row);
    borders::flew_fields(row);
    meanwhile::fields(row);
    turns::ahead_fields(row);
    region_things::player_fields(row);
    attention::player_fields(row);
    rides::player_fields(row);
    strewn::player_fields(row);
    computers::fields(row);
    left_out::fields(row);
    awake::line_fields(row);
    numbers::hands_fields(row);
    underway::slow_fields(row);
    drops::hands_fields(row);
    ways::held_fields(row);
    afoot::hands_fields(row);
    talks::fields(row);
    spoken::hands_fields(row);
    menus_told::fields(row);
    talk_lines::fields(row);
    questions::fields(row);
    clicks::hands_fields(row);
    craft::hands_fields(row);
    quotas::hands_fields(row);
    starts::hands_fields(row);
    loaded::hands_fields(row);
    octrees::hands_fields(row);
    whereto::fields(row);
    might::hands_fields(row);
    bases::hands_fields(row);
    pictures::hands_fields(row);
    closest::hands_fields(row);
    copied::hands_fields(row);
    put_down::hands_fields(row);
    banks::hands_fields(row);
}

/// The newer: the `PERF_LATEST` row. Nearly full: new ones go into `newest_fields`.
pub(crate) fn latest_fields(row: &mut Row<'_>) {
    lent::fields(row);
    jams::fields(row);
    idles::hands_fields(row);
    pressed::hands_fields(row);
    sent::fields(row);
    workers::fields(row);
    stock::latest_fields(row);
    compared::player_fields(row);
    fitted::player_fields(row);
    travel::player_fields(row);
    dock_notes::player_fields(row);
    hand_models::player_fields(row);
    order_names::player_fields(row);
    glides::fields(row);
    indoors::fields(row);
    unseen::fields(row);
    rubble::fields(row);
    able::fields(row);
    expands::latest_fields(row);
    poses::fields(row);
    chairs::latest_fields(row);
    gives::latest_fields(row);
    bodied::fields(row);
    put_back::fields(row);
    trade::freights::fields(row);
    trade::air::fields(row);
    trade::follows::fields(row);
    trade::purges::fields(row);
    computers::latest_fields(row);
    full_pace::latest_fields(row);
    wing_notes::latest_fields(row);
    asked::latest_fields(row);
    searched::latest_fields(row);
    claims::latest_fields(row);
    equal::latest_fields(row);
    wanted::latest_fields(row);
    choices::latest_fields(row);
    plans::latest_fields(row);
    job_places::latest_fields(row);
    gives_way::fields(row);
    theirs::latest_fields(row);
    to_and_fro::fields(row);
    timed::fields(row);
    woken::fields(row);
    travel::latest_fields(row);
    records::latest_fields(row);
    reach::latest_fields(row);
    swift::latest_fields(row);
    level::latest_fields(row);
    radars::latest_fields(row);
    stages::latest_fields(row);
    loops::latest_fields(row);
    whole_words::latest_fields(row);
    forts::latest_fields(row);
    adrift::latest_fields(row);
    region_rests::latest_fields(row);
    bound_for::latest_fields(row);
    fought::latest_fields(row);
}

/// The newer still: the `PERF_NEWEST` row. Nearly full: new ones go into `young_fields`.
pub(crate) fn newest_fields(row: &mut Row<'_>) {
    every_step::newest_fields(row);
    hold::newest_fields(row);
    exhaust::latest_fields(row);
    thrust::fields(row);
    inert::latest_fields(row);
    aboard::newest_fields(row);
    chairs::newest_fields(row);
    poses::newest_fields(row);
    put_back::newest_fields(row);
    traffic::latest_fields(row);
    boards::latest_fields(row);
    relations::latest_fields(row);
    quick::latest_fields(row);
    order_lists::latest_fields(row);
    comes_out::fields(row);
    local::latest_fields(row);
    chased::fields(row);
    strewn::latest_fields(row);
    rock_ore::latest_fields(row);
    commands::latest_fields(row);
    builders::latest_fields(row);
    built::latest_fields(row);
    missing::latest_fields(row);
    helm_banks::fields(row);
    level::newest_fields(row);
    crate::players::slots::pilot_places::newest_fields(row);
    failed::fields(row);
    wheeled::fields(row);
    undone::fields(row);
    top_speeds::fields(row);
    zones::latest_fields(row);
    zones::newest_fields(row);
    told::latest_fields(row);
    alike::newest_fields(row);
    equal::newest_fields(row);
    drained::fields(row);
    sums::newest_fields(row);
    attention::latest_fields(row);
    player_spaces::latest_fields(row);
    carried::latest_fields(row);
    rooms::fields(row);
    reached::fields(row);
    region_things::newest_fields(row);
    near::latest_fields(row);
    wounds::latest_fields(row);
    not_yet::newest_fields(row);
    doings::newest_fields(row);
    trade_computer::fields(row);
    rubble::newest_fields(row);
    tunnels::newest_fields(row);
    underway::newest_fields(row);
    just_open::fields(row);
    opened::fields(row);
    whereto::newest_fields(row);
    open_zones::newest_fields(row);
    octrees::newest_fields(row);
    player_spaces::newest_fields(row);
    exits::fields(row);
    beyond::fields(row);
    facing::fields(row);
    in_order::fields(row);
    throttles::fields(row);
    goals::fields(row);
    just_put::fields(row);
    adrift::newest_fields(row);
    strewn::newest_fields(row);
    landed::newest_fields(row);
    theirs::newest_fields(row);
    guided::newest_fields(row);
    unseen::newest_fields(row);
}

/// The newest: the `PERF_YOUNG` row. New ones come here.
pub(crate) fn young_fields(row: &mut Row<'_>) {
    targets::newest_fields(row);
    sent_out::newest_fields(row);
    saves::young_fields(row);
    in_wait::fields(row);
    starts::newest_fields(row);
    radars::newest_fields(row);
    spun::newest_fields(row);
    agents::newest_fields(row);
    misfits::fields(row);
    knew::fields(row);
    persons::newest_fields(row);
    ores::newest_fields(row);
    rooms_go::newest_fields(row);
    people_list::newest_fields(row);
    remains::newest_fields(row);
    laid_out::newest_fields(row);
    launch_ends::newest_fields(row);
    lets_go::newest_fields(row);
    plans_apart::newest_fields(row);
    melts::newest_fields(row);
    roads::newest_fields(row);
    rooms_ready::newest_fields(row);
    skills::newest_fields(row);
    learned::newest_fields(row);
    equal::young_fields(row);
    singled::young_fields(row);
    region_things::young_fields(row);
    strewn::young_fields(row);
    come_near::young_fields(row);
    theirs::young_fields(row);
    yard_ends::young_fields(row);
    missing::young_fields(row);
    first_answers::young_fields(row);
    first_steps::young_fields(row);
    at_once::young_fields(row);
    bodies_along::young_fields(row);
    older::young_fields(row);
    doorways::young_fields(row);
    boarding_waits::young_fields(row);
    octrees::young_fields(row);
    exits::young_fields(row);
    facing::young_fields(row);
    unnamed::young_fields(row);
    over_border::young_fields(row);
    newborn::young_fields(row);
}

/// The newest of all, and those `PERF_UNLIKE` has no room for: the `PERF_FRESH` row. New ones go into `since_fields`.
pub(crate) fn fresh_fields(row: &mut Row<'_>) {
    at_once::fresh_fields(row);
    near::fresh_fields(row);
    happened::unlike_fields(row);
    traffic::unlike_fields(row);
    whose::fields(row);
    compared::fields(row);
    shots::unlike_fields(row);
    laid_out::unlike_fields(row);
    orders::unlike_fields(row);
    supplied::unlike_fields(row);
    order_lists::player_fields(row);
    undocked::young_fields(row);
    suit_home::young_fields(row);
    key_aboard::young_fields(row);
    sent::young_fields(row);
    turned::young_fields(row);
    inert::young_fields(row);
    errands::young_fields(row);
    boarding_pods::young_fields(row);
    bailed::fresh_fields(row);
    flown_by::fresh_fields(row);
    glides::young_fields(row);
    adrift::young_fields(row);
    tows::young_fields(row);
    rezoned::young_fields(row);
    boards::young_fields(row);
    unsaid::young_fields(row);
    traffic::young_fields(row);
    orders::young_fields(row);
    wreck_ends::young_fields(row);
    broken_off::young_fields(row);
    poses::fresh_fields(row);
    loops::fresh_fields(row);
    stages::fresh_fields(row);
    inert::fresh_fields(row);
    gives_order::fresh_fields(row);
    zones::young_fields(row);
    no_way::fields(row);
    pursuits::fields(row);
    claim_marks::fields(row);
    floors::fields(row);
    fences::fresh_fields(row);
    cells_anew::fresh_fields(row);
    cell_rows::fresh_fields(row);
    rooms_anew::fields(row);
    quiet_looks::fields(row);
}

/// Those since: the `PERF_SINCE` row, ahead of the guns' numbers, which take up to 2,000 bytes. New ones go into `next_fields`.
pub(crate) fn since_fields(row: &mut Row<'_>) {
    doorways::since_fields(row);
    returning::since_fields(row);
    hand_models::since_fields(row);
    bends::since_fields(row);
    dies_docked::since_fields(row);
    decks::since_fields(row);
    floors::since_fields(row);
    inert::since_fields(row);
    local::since_fields(row);
    boxes::fields(row);
    comes_off::fields(row);
    remade::since_fields(row);
    way_out::fields(row);
    roads::since_fields(row);
    unbegun::fields(row);
    ends_stay::fields(row);
    in_fields::fields(row);
    field_finds::fields(row);
    call_persons::fields(row);
    rooms_go::since_fields(row);
    script_ends::fields(row);
    leave::since_fields(row);
    later_places::since_fields(row);
    nameless_ends::fields(row);
    loot::since_fields(row);
    crates_whole::fields(row);
    bodied::since_fields(row);
    poses::since_fields(row);
    computers::since_fields(row);
    lets_go::since_fields(row);
    greetings::since_fields(row);
    sent::since_fields(row);
    asked::since_fields(row);
    road_signs::fields(row);
    lead_on::fields(row);
    given_back::since_fields(row);
    loops::since_fields(row);
    fences::since_fields(row);
    reserved::since_fields(row);
    glides::since_fields(row);
    again::since_fields(row);
    zones::since_fields(row);
    tows::since_fields(row);
    on_ropes::since_fields(row);
    with_a_drone::since_fields(row);
    list_missiles::since_fields(row);
}

/// What came after `PERF_NOW` was nearly full (MEASURED, tunnel466b-0595t, step 6,300: 3,516 of 4,096 bytes): the `PERF_NEXT` row.
/// It was nearly full, too (MEASURED, r60on-dayB-0595w14-1: 7,440 of 8,192 bytes late in an hour; one byte too many and the whole
/// part is left out), so its youngest went into `since_fields`, and from there, with eight new ones behind them, into `now_fields`
/// (MEASURED, r60on-dayB-0595w14-2: 3,669 of 8,192 bytes late in an hour). New ones come here.
pub(crate) fn next_fields(row: &mut Row<'_>) {
    passes::since_fields(row);
    forts::next_fields(row);
    passes_end::since_fields(row);
    dock_pairs::next_fields(row);
    home_hears::next_fields(row);
    waits_first::next_fields(row);
    who_asks::next_fields(row);
    waited::next_fields(row);
    handed_near::next_fields(row);
    views_apart::next_fields(row);
    crate::perf::shape_aboard::next_fields(row);
    happened::next_fields(row);
    crate::perf::oos_stride::given_back::next_fields(row);
    glides::next_fields(row);
    touched::since_fields(row);
    influences::now_fields(row);
    how_hard::now_fields(row);
    decks::next_fields(row);
    orders::now_fields(row);
    trade::refits::fields(row);
    supplied::next_fields(row);
    choices::next_fields(row);
    mounts::fields(row);
    broken_ore::now_fields(row);
    in_fields::now_fields(row);
    wing_notes::next_fields(row);
    open_zones::next_fields(row);
    octrees::next_fields(row);
    tunnel_ends::next_fields(row);
    whereto::now_fields(row);
    jumps::now_fields(row);
    salvos::fields(row);
    minds::fields(row);
    standing::next_fields(row);
    relations::next_fields(row);
    rooms_go::now_fields(row);
    crate::determinism::random::people_throw::fields(row);
    crate::determinism::random::money_word::fields(row);
    crate::determinism::random::flare_word::fields(row);
    hired::now_fields(row);
    points::fields(row);
    fired::fields(row);
    far_people::fields(row);
    missile_bodies::fields(row);
    who_crosses::fields(row);
    helm_chairs::fields(row);
    last_word::fields(row);
    holders::fields(row);
    wheeled::next_fields(row);
    bends::next_fields(row);
    signs::next_fields(row);
    strewn::next_fields(row);
    heard_order::fields(row);
    played_waits::fields(row);
    gives_order::fields(row);
    explored::fields(row);
    unattended::fields(row);
    tows::next_fields(row);
    top_speeds::next_fields(row);
    rounds::fields(row);
    slot_places::fields(row);
    kept::next_fields(row);
    menu_word::fields(row);
    their_drives::fields(row);
    aimed::fields(row);
    just_put::next_fields(row);
    way_around::fields(row);
    sign_bodies::fields(row);
    courses::fields(row);
    ways_kept::fields(row);
    quotas::next_fields(row);
    drained::next_fields(row);
    traffic::next_fields(row);
    poses::next_fields(row);
    struck::next_fields(row);
    ways::next_fields(row);
    lone::next_fields(row);
    no_name_yet::next_fields(row);
    takers::next_fields(row);
    adrift::next_fields(row);
}

/// The newest before those: the `PERF_NOW` row, and behind them what `PERF_SINCE` had no room for.
pub(crate) fn now_fields(row: &mut Row<'_>) {
    back::now_fields(row);
    crate::determinism::random::noise_word::fields(row);
    crate::determinism::random::tunnel_word::fields(row);
    local::now_fields(row);
    fronts::since_fields(row);
    tags::now_fields(row);
    traffic::now_fields(row);
    parked::since_fields(row);
    left_out::since_fields(row);
    flow::since_fields(row);
    script_chairs::since_fields(row);
    put_stays::since_fields(row);
    dock_lets_go::fields(row);
    at_once::since_fields(row);
    searched::since_fields(row);
    dice::since_fields(row);
    grazes::since_fields(row);
    bare::since_fields(row);
    far_parts::since_fields(row);
    who_moved::since_fields(row);
    crystals::since_fields(row);
    strewn::since_fields(row);
    kid_lines::since_fields(row);
    was_afoot::since_fields(row);
    ties::fields(row);
    same_places::fields(row);
    not_compared::since_fields(row);
    adrift::since_fields(row);
    seated::fields(row);
    dock_watch::fields(row);
    books::now_fields(row);
    theirs::since_fields(row);
    carried::now_fields(row);
    crate::determinism::attention::traffic_tells::now_fields(row);
    let_fall::now_fields(row);
    craft::now_fields(row);
    crates_whole::now_fields(row);
    sums::now_fields(row);
    hit_here::fields(row);
    published::fields(row);
    stages::now_fields(row);
    missiles::now_fields(row);
    chipped::fields(row);
    greetings::now_fields(row);
    // From here on they were in `PERF_SINCE` (see `next_fields`).
    returning::fields(row);
    launched::next_fields(row);
    near_parts::fields(row);
    box_sizes::fields(row);
    hung_sizes::fields(row);
    broken_since::fields(row);
    unsteered::fields(row);
    fresh_looks::fields(row);
    answered_rocks::fields(row);
    craft::next_fields(row);
    cells_anew::next_fields(row);
    dice::next_fields(row);
    warmth::fields(row);
    hit_here::next_fields(row);
    dies_docked::next_fields(row);
    aboard::next_fields(row);
    absent::next_fields(row);
    flies::next_fields(row);
    zones::next_fields(row);
    vacant::next_fields(row);
    persons::next_fields(row);
    turns::next_fields(row);
    triggers::next_fields(row);
    arrivals::next_fields(row);
    slow_lines::fields(row);
    at_posts::fields(row);
    pieces::now_fields(row);
}
