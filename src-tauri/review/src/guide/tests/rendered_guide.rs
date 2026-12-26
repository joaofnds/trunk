use std::path::Path;

use super::BIN;
use crate::guide::render;

pub(super) fn guide() -> String {
    render(Path::new(BIN))
}
