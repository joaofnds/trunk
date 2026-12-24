//! The commands on the history of a file and of its lines.

mod changes;
mod lines;
mod press;
mod starts;

pub(crate) use changes::*;
pub(crate) use lines::*;
pub(crate) use press::*;
pub(crate) use starts::*;

/// How many changes one page of a history holds.
const PAGE: u32 = 100;
