use std::borrow::Cow;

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

    pub(super) fn given_to(self, stored: &str) -> Cow<'_, str> {
        match self {
            Self::CarriageReturns => Cow::Owned(stored.replace("\r\n", "\n").replace('\n', "\r\n")),
            Self::AsStored => Cow::Borrowed(stored),
        }
    }
}
