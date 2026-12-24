use std::fmt;

/// Who can sign in to this Mac.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SignIns {
    /// Each account this Mac keeps that counts.
    pub accounts: Vec<Account>,
    /// The node of each directory server this Mac also signs accounts in from.
    pub directories: Vec<String>,
}

impl SignIns {
    /// Who besides one account can sign in, which keeps this Mac from sharing, or
    /// `None` when one account alone can. A directory server's accounts cannot be
    /// counted, so any directory server keeps it from sharing.
    #[must_use]
    pub(crate) fn others(&self) -> Option<OthersSignIn> {
        if !self.directories.is_empty() {
            return Some(OthersSignIn::Directories(self.directories.clone()));
        }

        (self.accounts.len() > 1).then(|| {
            OthersSignIn::Accounts(
                self.accounts
                    .iter()
                    .map(|account| account.name.clone())
                    .collect(),
            )
        })
    }
}

/// Who besides one account can sign in to a Mac, which keeps it from sharing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OthersSignIn {
    /// Each account that counts, by name.
    Accounts(Vec<String>),
    /// The node of each directory server it also signs accounts in from.
    Directories(Vec<String>),
}

impl fmt::Display for OthersSignIn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Accounts(names) => write!(
                formatter,
                "more than one account can sign in: {}",
                names.join(", ")
            ),
            Self::Directories(nodes) => write!(
                formatter,
                "accounts of a directory server can sign in too, which Trunk cannot count: {}",
                nodes.join(", ")
            ),
        }
    }
}

/// An account a person can sign in to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Account {
    pub name: String,
    /// `None` for the guest account, which has no record while it is turned off.
    pub uid: Option<i64>,
}

#[cfg(test)]
mod tests;
