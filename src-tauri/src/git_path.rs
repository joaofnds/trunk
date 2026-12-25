use serde::Deserialize;
use ts_rs::TS;

#[derive(Debug, Deserialize, TS)]
#[serde(untagged)]
pub(crate) enum GitPath {
    Text(String),
    Bytes(Vec<u8>),
}

impl AsRef<[u8]> for GitPath {
    fn as_ref(&self) -> &[u8] {
        match self {
            Self::Text(path) => path.as_bytes(),
            Self::Bytes(bytes) => bytes,
        }
    }
}
