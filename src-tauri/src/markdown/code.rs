pub(super) struct Code {
    pub(super) language: Option<String>,
    /// Every line ends in a break, the last one too, or a line added after it would change
    /// it.
    pub(super) text: String,
}
