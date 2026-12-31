//! Diskglint's headless scanning, space accounting and analysis engine.
//!
//! All functions that touch the filesystem are synchronous. The desktop
//! application calls them from workers and only shares finished snapshots.
mod analysis;
mod model;
mod platform;
mod progress;
mod removal;
mod report;
mod scan;

pub use analysis::{Category, Column, FileType, Index, Listing, Query, TypeColumn, View};
pub use model::{Id, Metric, Node, Omissions, Problem, ROOT, Tree, UserPath};
pub use platform::check_removal_path;
#[cfg(windows)]
pub use platform::shell_path;
pub use platform::{Volume, volumes};
pub use progress::{ActiveFolder, Phase, Progress, Stage};
pub use removal::delete_permanently;
pub use report::export_csv;
pub use scan::{Options, rescan, scan, verify_removal, verify_removal as verify_trash};
