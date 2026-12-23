//! What a server answers about the machine it runs on, asked by a window on another
//! machine before it opens any repository there.

mod folder_entries;
mod recent_repositories;

pub use folder_entries::*;
pub use recent_repositories::*;
