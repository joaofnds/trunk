use git2::Config;

use super::{fetch_error, unsupported};
use crate::error::TrunkError;
use crate::setting;

pub(super) fn validate_http_headers(config: &Config, url: &str) -> Result<(), TrunkError> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Ok(());
    }

    let mut has_global_header = false;
    let mut entries = config.entries(Some("http.*")).map_err(fetch_error)?;
    while let Some(entry) = entries.next() {
        let entry = entry.map_err(fetch_error)?;
        let name = entry.name().map_err(fetch_error)?;
        let value = setting::value_of(entry).map_err(fetch_error)?;
        if name == "http.extraheader" {
            has_global_header = !value.is_empty();
        } else if name.ends_with(".extraheader") {
            let scope = name
                .strip_prefix("http.")
                .and_then(|name| name.strip_suffix(".extraheader"))
                .unwrap_or_default();
            if HttpScope(scope).covers(url) {
                return Err(unsupported(
                    "URL-scoped HTTP headers require a manual fetch",
                ));
            }
        }
        if matches!(
            name,
            "http.sslcainfo" | "http.sslcapath" | "http.sslcert" | "http.sslkey"
        ) || (name == "http.sslverify" && !Config::parse_bool(value).map_err(fetch_error)?)
        {
            return Err(unsupported(
                "custom HTTP TLS configuration requires a manual fetch",
            ));
        }
        for option in ["sslverify", "sslcainfo", "sslcapath", "sslcert", "sslkey"] {
            if let Some(scope) = name
                .strip_prefix("http.")
                .and_then(|name| name.strip_suffix(&format!(".{option}")))
                && HttpScope(scope).covers(url)
            {
                return Err(unsupported(
                    "URL-scoped HTTP TLS configuration requires a manual fetch",
                ));
            }
        }
    }
    if has_global_header {
        return Err(unsupported(
            "global HTTP extra headers require a manual fetch",
        ));
    }
    Ok(())
}

/// The address an `http.<url>.*` setting is for.
struct HttpScope<'a>(&'a str);

impl HttpScope<'_> {
    fn covers(&self, url: &str) -> bool {
        let authority = |url: &str| {
            let (scheme, rest) = url.split_once("://")?;
            let host = rest.split('/').next()?.rsplit('@').next()?;
            let host = match scheme {
                "https" => host.strip_suffix(":443").unwrap_or(host),
                "http" => host.strip_suffix(":80").unwrap_or(host),
                _ => host,
            };
            Some((scheme.to_ascii_lowercase(), host.to_ascii_lowercase()))
        };
        // Conservatively include other paths on the same authority. Git's matching
        // also permits omitted usernames and default ports; a prefix check misses
        // those policies and would silently send a fetch without its required header.
        self.0.contains('*') || authority(self.0).is_some_and(|scope| Some(scope) == authority(url))
    }
}

/// What a remote's own `remote.<name>.proxy` says, which git reads before `http.proxy`
/// and the environment.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum RemoteProxy<'config> {
    Through(&'config str),
    Disabled,
    Unset,
}

impl<'config> RemoteProxy<'config> {
    pub(super) fn of(config: &'config Config, remote: &str) -> Self {
        match config.get_str(&format!("remote.{remote}.proxy")) {
            Ok("") => Self::Disabled,
            Ok(url) => Self::Through(url),
            Err(_) => Self::Unset,
        }
    }
}

pub(super) fn validate_http_proxy(
    config: &Config,
    remote_proxy: &RemoteProxy<'_>,
    url: &str,
) -> Result<(), TrunkError> {
    if !url.starts_with("http://") {
        return Ok(());
    }
    let configured = match remote_proxy {
        RemoteProxy::Through(_) => true,
        RemoteProxy::Disabled => false,
        RemoteProxy::Unset => {
            let mut found = false;
            let mut entries = config.entries(Some("http.*")).map_err(fetch_error)?;
            while let Some(entry) = entries.next() {
                let entry = entry.map_err(fetch_error)?;
                let name = entry.name().map_err(fetch_error)?;
                let value = setting::value_of(entry).map_err(fetch_error)?;
                found |= !value.is_empty()
                    && (name == "http.proxy"
                        || name
                            .strip_prefix("http.")
                            .and_then(|name| name.strip_suffix(".proxy"))
                            .is_some_and(|scope| HttpScope(scope).covers(url)));
            }
            found || environment_http_proxy_applies(url)
        }
    };
    if configured {
        return Err(unsupported(
            "the native transport cannot preserve a proxy for a plain HTTP remote; use HTTPS or fetch manually",
        ));
    }
    Ok(())
}

#[expect(
    clippy::disallowed_methods,
    reason = "libgit2 reads its proxy from the process, so nothing else can say what it will use"
)]
fn environment_http_proxy_applies(url: &str) -> bool {
    let proxy = std::env::var_os("http_proxy").or_else(|| std::env::var_os("HTTP_PROXY"));
    if proxy.is_none_or(|proxy| proxy.is_empty()) {
        return false;
    }
    let bypass = std::env::var("no_proxy")
        .or_else(|_| std::env::var("NO_PROXY"))
        .unwrap_or_default();
    let authority = url
        .strip_prefix("http://")
        .unwrap_or_default()
        .split('/')
        .next()
        .unwrap_or_default()
        .rsplit('@')
        .next()
        .unwrap_or_default();
    let (host, port) = authority.rsplit_once(':').unwrap_or((authority, "80"));
    !bypass.split(',').any(|pattern| {
        if pattern == "*" {
            return true;
        }
        let (domain, pattern_port) = pattern
            .split_once(':')
            .map_or((pattern, None), |(domain, port)| (domain, Some(port)));
        if pattern_port.is_some_and(|pattern_port| pattern_port != port) {
            return false;
        }
        domain
            .strip_prefix("*.")
            .or_else(|| domain.strip_prefix('.'))
            .map_or_else(
                || !domain.is_empty() && host == domain,
                |domain| {
                    host == domain
                        || host
                            .strip_suffix(domain)
                            .is_some_and(|prefix| prefix.ends_with('.'))
                },
            )
    })
}

#[cfg(test)]
mod tests;
