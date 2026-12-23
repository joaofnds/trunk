//! The commands on the history of a file and of its lines.

mod changes;
mod lines;
mod press;
mod starts;

pub use changes::*;
pub use lines::*;
pub use press::*;
pub use starts::*;

/// How many changes one page of a history holds.
const PAGE: u32 = 100;
