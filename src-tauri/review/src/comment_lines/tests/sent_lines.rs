use serde::Deserialize as _;
use serde::de::value::{Error, MapDeserializer};

use crate::comment_lines::CommentLines;

pub(super) fn sent(lines: [u32; 2]) -> Result<CommentLines, Error> {
    let named = ["start_line", "end_line"].into_iter().zip(lines);

    CommentLines::deserialize(MapDeserializer::new(named))
}
