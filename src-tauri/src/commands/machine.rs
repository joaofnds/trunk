//! What a server answers about the machine it runs on, asked by a window on another
//! machine before it opens any repository there.

mod folder_entries;
mod recent_repositories;

pub(crate) use folder_entries::*;
pub(crate) use recent_repositories::*;
