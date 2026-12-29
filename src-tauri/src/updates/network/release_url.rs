use reqwest::Url;
use trunk_git::error::TrunkError;

use super::{HTTPS_PORT, untrusted};

pub(super) fn release_url(value: &str) -> Result<Url, TrunkError> {
    let url =
        Url::parse(value).map_err(|error| untrusted(format!("Invalid update URL: {error}")))?;
    let allowed_host = matches!(
        url.host_str(),
        Some(
            "github.com" | "release-assets.githubusercontent.com" | "objects.githubusercontent.com"
        )
    );
    if url.scheme() != "https"
        || !allowed_host
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port_or_known_default() != Some(HTTPS_PORT)
    {
        return Err(untrusted(
            "Update URL is outside the trusted release service",
        ));
    }

    if url.host_str() == Some("github.com") && !url.path().starts_with("/joaofnds/trunk/releases/")
    {
        return Err(untrusted(
            "Update URL is outside the trusted release repository",
        ));
    }

    Ok(url)
}

#[cfg(test)]
mod tests;
