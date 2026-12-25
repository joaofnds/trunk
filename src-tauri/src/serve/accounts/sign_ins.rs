use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SignIns {
    pub accounts: Vec<Account>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OthersSignIn {
    Accounts(Vec<String>),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Account {
    pub name: String,
    /// `None` for the guest account, which has no record while it is turned off.
    pub uid: Option<i64>,
}

#[cfg(test)]
mod tests;
