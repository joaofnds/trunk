//! Resolving a conflicted file: its sides, its base, and staging what the user settled on.

mod base;
mod clean;
mod conflict;
mod highlighting;
mod index;
mod label;
pub mod mark;
mod save;
mod sides;

use super::on_repository;

pub use base::*;
pub(super) use conflict::check_text_sides;
pub use highlighting::*;
pub use save::*;
pub use sides::*;
