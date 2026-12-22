use serde::Deserialize;

#[derive(Clone)]
pub(super) struct Release {
    pub(super) version: String,
    pub(super) notes: Option<String>,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
}

pub(super) fn newer(bytes: &[u8], current: &str) -> Result<Option<Release>, String> {
    let invalid = || "GitHub returned invalid release metadata".to_string();
    let release: GithubRelease = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let tag = release.tag_name.strip_prefix('v').ok_or_else(invalid)?;
    let version = semver::Version::parse(tag).map_err(|_| invalid())?;
    if version.to_string() != tag || !version.pre.is_empty() || !version.build.is_empty() {
        return Err(invalid());
    }

    if release.draft || release.prerelease {
        return Err(invalid());
    }

    let installed = semver::Version::parse(current)
        .map_err(|_| "The installed Trunk version is invalid".to_string())?;
    if version.cmp_precedence(&installed).is_le() {
        return Ok(None);
    }

    Ok(Some(Release {
        version: version.to_string(),
        notes: release.body.map(|body| body.chars().take(4096).collect()),
    }))
}

#[cfg(test)]
mod tests;
