//! Window-independent inventory, policy and persistence.
#![cfg(windows)]
pub mod client;
pub mod coordinator;
pub mod delegation;
pub mod discovery;
pub mod distribution;
pub mod explanation;
mod file_checks;
mod listing;
pub mod meter;
pub mod migration;
mod model_http;
pub mod model_settings;
pub mod models;
pub mod monitor;
pub mod names;
pub mod overview;
pub mod processes;
mod refresh;
pub mod reports;
pub mod resident;
pub mod review;
mod scan;
pub mod service;
mod store;
pub mod tools;
mod unique;
pub mod update;
pub mod waza;
pub mod worktrees;
pub use scan::skill_roots;
pub use scan::{Grant, Image, agent_usage, scan, scan_for_desktop, scan_measured, scan_reconciled};
pub use scan::{cache, cleanup, duplicates, edits, mft, observer, projects, saved};
pub use store::{
    Folder, InventoryCleanup, Item, SpaceEntry, Summary, combined, directory_changes, folders,
    growing_files, history, history_page, map_file, model_page, page, recover, recover_for_startup,
    scoped_page, selected_page, space_page, space_query,
};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
