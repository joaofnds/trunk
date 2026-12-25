use std::borrow::Cow;

/// The line endings of a conflicted file on disk, where they can differ from the ones in
/// the index.
///
/// Under `core.autocrlf` or `eol=crlf` git ends every line it checks out with a carriage
/// return the index does not hold, so no line of a side would match the file as stored.
#[derive(Clone, Copy)]
pub(super) enum LineEndings {
    CarriageReturns,
    AsStored,
}

impl LineEndings {
    pub(super) fn of(working: &str) -> Self {
        let breaks = working.matches('\n').count();

        if breaks > 0 && working.matches("\r\n").count() == breaks {
            Self::CarriageReturns
        } else {
            Self::AsStored
        }
    }

    /// `stored`, a file's text as the index holds it, as it reads on disk.
    pub(super) fn given_to(self, stored: &str) -> Cow<'_, str> {
        match self {
            Self::CarriageReturns => Cow::Owned(stored.replace("\r\n", "\n").replace('\n', "\r\n")),
            Self::AsStored => Cow::Borrowed(stored),
        }
    }
}
