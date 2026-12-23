/// This Mac's name on its local network, without the `.local` that network adds,
/// when the kernel gives one.
pub(super) fn host_name() -> Option<String> {
    kernel_host_name()
        .map(|name| without_local_domain(&name))
        .filter(|name| !name.is_empty())
}

/// This computer's host name, as the kernel holds it, when it can be read.
#[cfg(unix)]
fn kernel_host_name() -> Option<String> {
    let mut name = [0_u8; 256];
    // SAFETY: gethostname writes at most `name.len()` bytes into `name`, which
    // lives until it returns.
    let read = unsafe { libc::gethostname(name.as_mut_ptr().cast(), name.len()) } == 0;
    if !read {
        return None;
    }

    let end = name
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(name.len());
    Some(String::from_utf8_lossy(&name[..end]).into_owned())
}

#[cfg(not(unix))]
const fn kernel_host_name() -> Option<String> {
    None
}

/// `host_name` without the `.local` macOS gives a name on the local network,
/// `ada-studio.local`.
fn without_local_domain(host_name: &str) -> String {
    host_name
        .strip_suffix(".local")
        .unwrap_or(host_name)
        .to_owned()
}

#[cfg(test)]
mod tests;
