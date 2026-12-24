use serde_json::Value;

/// What the server answered one request with.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Ok(Value),
    Err(Value),
    Refused { code: String },
    Raw { mime: String, bytes: Vec<u8> },
}

/// One message from the server: its line, and the raw bytes the line names.
pub(super) struct Message {
    pub(super) line: Value,
    pub(super) raw: Vec<u8>,
}

impl Message {
    pub(super) fn answers(&self, id: u64) -> bool {
        self.line["id"].as_u64() == Some(id)
    }

    pub(super) fn is_event(&self, name: &str) -> bool {
        self.line["event"].as_str() == Some(name)
    }

    pub(super) fn into_answer(self) -> Answer {
        let Value::Object(mut line) = self.line else {
            panic!("a message that is no object: {}", self.line);
        };

        if let Some(value) = line.remove("ok") {
            Answer::Ok(value)
        } else if let Some(error) = line.remove("err") {
            Answer::Err(error)
        } else if let Some(refusal) = line.remove("refused") {
            let code = refusal["code"].as_str().expect("a refusal carries a code");
            Answer::Refused { code: code.into() }
        } else if line.contains_key("bytes") {
            let mime = line["mime"].as_str().expect("raw bytes carry a MIME type");
            Answer::Raw {
                mime: mime.into(),
                bytes: self.raw,
            }
        } else {
            panic!("a message that answers nothing: {line:?}");
        }
    }
}
