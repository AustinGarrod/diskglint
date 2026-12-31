//! Diskglint's headless scanning, space accounting and analysis engine.
//!
//! All functions that touch the filesystem are synchronous. The desktop
//! application calls them from workers and only shares finished snapshots.
mod analysis;
mod model;
mod platform;
mod progress;
mod report;
mod scan;

pub use analysis::{Category, Column, FileType, Index, Listing, Query, TypeColumn, View};
pub use model::{Id, Metric, Node, Omissions, Problem, ROOT, Tree, UserPath};
pub use platform::{Volume, volumes};
pub use progress::{ActiveFolder, Phase, Progress, Stage};
pub use report::export_csv;
pub use scan::{Options, rescan, scan, verify_trash};
