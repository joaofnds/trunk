use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct PrefixCases {
    pub(super) tones: Vec<ToneCase>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ToneCase {
    pub(super) prefix: String,
    pub(super) tone: String,
}
