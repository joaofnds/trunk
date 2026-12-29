use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;
use trunk_git::error::TrunkError;

use super::program::unanswered;
use crate::serve::SERVE_PORT;

pub(super) fn mapped_to(printed: &[u8]) -> Result<Option<String>, TrunkError> {
    let status: ServeStatus = serde_json::from_slice(printed).map_err(|error| {
        unanswered(format!(
            "Tailscale said something Trunk does not understand about Serve: {error}"
        ))
    })?;
    let suffix = format!(":{SERVE_PORT}");
    let served = status
        .web
        .iter()
        .find(|(host, _)| host.ends_with(&suffix))
        .map(|(_, served)| &served.handlers);
    if let Some(handlers) = served {
        if let Some(proxy) = handlers.get("/").and_then(|root| root.proxy.clone()) {
            return Ok(Some(proxy));
        }

        return Ok(Some(described(handlers)));
    }

    let Some(listened) = status.tcp.get(&SERVE_PORT.to_string()) else {
        return Ok(None);
    };

    Ok(Some(listened.tcp_forward.as_ref().map_or_else(
        || "a port Serve listens on with nothing behind it".to_owned(),
        |to| format!("tcp://{to}"),
    )))
}

fn described(handlers: &BTreeMap<String, Handler>) -> String {
    handlers
        .iter()
        .map(|(mount, handler)| {
            let to = handler
                .proxy
                .as_deref()
                .or(handler.path.as_deref())
                .unwrap_or("text");
            format!("{mount} → {to}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Deserialize)]
struct ServeStatus {
    #[serde(rename = "Web", default)]
    web: HashMap<String, Served>,
    #[serde(rename = "TCP", default)]
    tcp: HashMap<String, Listened>,
}

#[derive(Deserialize)]
struct Served {
    #[serde(rename = "Handlers", default)]
    handlers: BTreeMap<String, Handler>,
}

#[derive(Deserialize)]
struct Handler {
    #[serde(rename = "Proxy")]
    proxy: Option<String>,
    #[serde(rename = "Path")]
    path: Option<String>,
}

#[derive(Deserialize)]
struct Listened {
    #[serde(rename = "TCPForward")]
    tcp_forward: Option<String>,
}

#[cfg(test)]
mod tests;
