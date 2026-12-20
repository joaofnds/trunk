//! The working tree's text in the form Git stores it.
//!
//! The bytes go through libgit2's clean filters, for line endings and `ident`, the
//! step libgit2's diff applies before it compares a working-tree file. git2 cleans
//! only on the way to writing an object, so the three filter-list calls are declared
//! here against the libgit2 git2 links.

use std::ffi::{CString, c_char, c_int};
use std::ops::Range;
use std::path::Path;
use std::ptr;

use git2::{AttrCheckFlags, AttrValue, Binding, Repository};
use libgit2_sys::{git_blob, git_buf, git_buf_dispose, git_repository};

use crate::error::TrunkError;
use crate::line_origin::Refusal;

/// libgit2's opaque `git_filter_list`.
#[repr(C)]
struct RawFilterList {
    _private: [u8; 0],
}

/// `GIT_FILTER_TO_ODB` of `git_filter_mode_t`, the clean direction.
const TO_ODB: c_int = 1;
/// `GIT_FILTER_ALLOW_UNSAFE`. libgit2's diff passes it (`diff_file.c`), and without it
/// `core.safecrlf` makes the clean of an irreversible file fail.
const ALLOW_UNSAFE: u32 = 1;

// From libgit2's `include/git2/filter.h`, which libgit2-sys does not declare. The
// compiler cannot check these against a libgit2 bump, so the fixture tests below,
// which compare the result with the user's git, are their guard.
unsafe extern "C" {
    fn git_filter_list_load(
        filters: *mut *mut RawFilterList,
        repo: *mut git_repository,
        blob: *mut git_blob,
        path: *const c_char,
        mode: c_int,
        flags: u32,
    ) -> c_int;
    fn git_filter_list_apply_to_buffer(
        out: *mut git_buf,
        filters: *mut RawFilterList,
        input: *const c_char,
        in_len: usize,
    ) -> c_int;
    fn git_filter_list_free(filters: *mut RawFilterList);
}

/// A loaded filter list, freed when it drops. libgit2 loads none, a null list, for
/// a path no filter applies to.
struct FilterList(*mut RawFilterList);

impl FilterList {
    fn load(repo: &Repository, path: &str) -> Result<Self, TrunkError> {
        let path = CString::new(path)
            .map_err(|_| TrunkError::new("invalid_path", "a path cannot hold a NUL byte"))?;
        let mut list = ptr::null_mut();
        // SAFETY: `repo.raw()` is a live repository for the borrow, `path` outlives the
        // call, a null blob is allowed, and libgit2 writes `list` only on success.
        let code = unsafe {
            git_filter_list_load(
                &raw mut list,
                repo.raw(),
                ptr::null_mut(),
                path.as_ptr(),
                TO_ODB,
                ALLOW_UNSAFE,
            )
        };
        if code < 0 {
            return Err(git2::Error::last_error(code).into());
        }
        Ok(Self(list))
    }

    fn apply(&self, raw: &[u8]) -> Result<Vec<u8>, TrunkError> {
        if self.0.is_null() {
            return Ok(raw.to_vec());
        }
        let mut out = git_buf {
            ptr: ptr::null_mut(),
            reserved: 0,
            size: 0,
        };
        // SAFETY: the list is live until `self` drops, `raw` is valid for its length,
        // and `out` starts as libgit2's empty buffer.
        let code = unsafe {
            git_filter_list_apply_to_buffer(&raw mut out, self.0, raw.as_ptr().cast(), raw.len())
        };
        let text = if code < 0 || out.ptr.is_null() {
            Vec::new()
        } else {
            // SAFETY: on success libgit2 filled `out` with `size` initialised bytes.
            unsafe { std::slice::from_raw_parts(out.ptr.cast::<u8>(), out.size) }.to_vec()
        };
        // SAFETY: `out` was filled by libgit2 or is still empty, and is disposed once.
        unsafe { git_buf_dispose(&raw mut out) };
        if code < 0 {
            return Err(git2::Error::last_error(code).into());
        }
        Ok(text)
    }
}

impl Drop for FilterList {
    fn drop(&mut self) {
        // SAFETY: the list came from `git_filter_list_load` and is freed once. libgit2
        // accepts a null list.
        unsafe { git_filter_list_free(self.0) };
    }
}

/// `raw`, the bytes of the working-tree file at `path`, as Git would store them, or
/// why libgit2 cannot clean them as the user's git does.
///
/// # Errors
///
/// When the attributes cannot be read, or libgit2 cannot load the path's filters or a
/// filter fails.
pub fn cleaned(
    repo: &Repository,
    path: &str,
    raw: &[u8],
) -> Result<Result<Vec<u8>, Refusal>, TrunkError> {
    if names_a_value(repo, path, "filter")? {
        return Ok(Err(Refusal::FilterDriver));
    }
    if names_a_value(repo, path, "working-tree-encoding")? {
        return Ok(Err(Refusal::WorkingTreeEncoding));
    }
    let text = FilterList::load(repo, path)?.apply(raw)?;
    if is_set(repo, path, "ident")? && cleans_ident_differently(raw, &text) {
        return Ok(Err(Refusal::IdentCleanedDifferently));
    }
    Ok(Ok(text))
}

/// Whether libgit2's `ident` clean of `raw` into `text` differs from git's. libgit2
/// may collapse a span git keeps, which only the port of its search can tell. It may
/// also leave a span git collapses, through a branch the port lacks, such as its
/// skipping a file it guesses is binary, so that side reads libgit2's own output.
fn cleans_ident_differently(raw: &[u8], text: &[u8]) -> bool {
    let git_collapses = git_ident_spans(raw);
    libgit2_ident_spans(raw)
        .iter()
        .any(|span| !git_collapses.contains(span))
        || !git_ident_spans(text).is_empty()
}

/// Read as libgit2's filters read attributes, from the working tree, then the index.
fn attribute<'r>(
    repo: &'r Repository,
    path: &str,
    name: &str,
) -> Result<AttrValue<'r>, TrunkError> {
    let value = repo.get_attr(Path::new(path), name, AttrCheckFlags::FILE_THEN_INDEX)?;
    Ok(AttrValue::from_string(value))
}

fn names_a_value(repo: &Repository, path: &str, name: &str) -> Result<bool, TrunkError> {
    Ok(matches!(attribute(repo, path, name)?, AttrValue::String(_)))
}

fn is_set(repo: &Repository, path: &str, name: &str) -> Result<bool, TrunkError> {
    Ok(matches!(attribute(repo, path, name)?, AttrValue::True))
}

/// The span libgit2's `ident` clean collapses to `$Id$`, ported from
/// `ident_find_id` in libgit2's `src/libgit2/ident.c`: the first `$Id` through the
/// next `$` anywhere after it, newlines included. A span that already reads `$Id$`
/// changes nothing and is left out.
fn libgit2_ident_spans(text: &[u8]) -> Vec<Range<usize>> {
    let end = text.len();
    let mut start = 0;
    let mut len = end;
    let mut found = None;
    while len > 3 {
        let Some(dollar) = position(&text[start..start + len], b'$').map(|at| start + at) else {
            return Vec::new();
        };
        found = Some(dollar);
        let remaining = end - dollar - 1;
        if remaining < 3 {
            return Vec::new();
        }
        start = dollar + 1;
        len = remaining;
        if text[start] == b'I' && text[start + 1] == b'd' {
            break;
        }
    }
    let Some(id_start) = found.filter(|_| len >= 3) else {
        return Vec::new();
    };
    let Some(close) = position(&text[start + 2..start + len], b'$') else {
        return Vec::new();
    };
    changing(
        text,
        std::iter::once(id_start..start + 2 + close + 1).collect(),
    )
}

/// The spans git's `ident` clean collapses to `$Id$`, ported from `ident_to_git` in
/// git's `convert.c`: every `$Id:` whose closing `$` is on the same line.
fn git_ident_spans(text: &[u8]) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(dollar) = position(&text[at..], b'$').map(|offset| at + offset) {
        at = dollar + 1;
        let rest = &text[at..];
        if rest.len() <= 3 || !rest.starts_with(b"Id:") {
            continue;
        }
        let Some(close) = position(&rest[3..], b'$') else {
            break;
        };
        if rest[3..3 + close].contains(&b'\n') {
            continue;
        }
        let span_end = at + 3 + close + 1;
        spans.push(dollar..span_end);
        at = span_end;
    }
    changing(text, spans)
}

fn changing(text: &[u8], spans: Vec<Range<usize>>) -> Vec<Range<usize>> {
    spans
        .into_iter()
        .filter(|span| &text[span.clone()] != b"$Id$")
        .collect()
}

fn position(text: &[u8], byte: u8) -> Option<usize> {
    text.iter().position(|candidate| *candidate == byte)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use git2::{ObjectType, Oid, Repository};

    use super::cleaned;
    use crate::line_origin::Refusal;
    use crate::test_repo::{commit_files, fixture};

    fn configure(repo: &Repository, attributes: &str) {
        let mut config = repo.config().unwrap();
        config.set_bool("core.autocrlf", false).unwrap();
        std::fs::write(repo.workdir().unwrap().join(".gitattributes"), attributes).unwrap();
    }

    fn git_stored_id(dir: &Path, path: &str) -> Oid {
        let output = Command::new("git")
            .args(["hash-object", "--", path])
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(output.status.success(), "git hash-object failed");
        Oid::from_str(String::from_utf8(output.stdout).unwrap().trim()).unwrap()
    }

    fn cleaned_id(repo: &Repository, path: &str, raw: &[u8]) -> Oid {
        std::fs::write(repo.workdir().unwrap().join(path), raw).unwrap();
        let text = cleaned(repo, path, raw).unwrap().unwrap();
        Oid::hash_object(ObjectType::Blob, &text).unwrap()
    }

    /// The id libgit2's working-tree diff reports for `path`, which it fills in only
    /// once the patch loads the file, as the views' patches do.
    fn diff_id(repo: &Repository, path: &str) -> Oid {
        let diff = repo.diff_index_to_workdir(None, None).unwrap();
        let delta = diff
            .deltas()
            .position(|delta| delta.new_file().path() == Some(Path::new(path)))
            .unwrap();
        let drawn = git2::Patch::from_diff(&diff, delta).unwrap().unwrap();
        drawn.delta().new_file().id()
    }

    /// A committed `f` whose size no fixture shares, so the diff never trusts the
    /// index's stat data over the file's content.
    const TRACKED: &str = "a committed placeholder of its own length\n";

    fn assert_git_stores(attributes: &str, raw: &[u8]) {
        let (dir, repo) = fixture();
        configure(&repo, attributes);
        commit_files(&repo, &[("f", Some(TRACKED))]);

        let id = cleaned_id(&repo, "f", raw);

        let context = format!("{attributes:?} over {raw:?}");
        assert_eq!(id, git_stored_id(dir.path(), "f"), "{context}");
        assert_eq!(id, diff_id(&repo, "f"), "{context}");
    }

    #[test]
    fn stores_crlf_text_with_lf_endings_as_git_does() {
        assert_git_stores("* text\n", b"a\r\nb\r\n");
    }

    #[test]
    fn stores_a_lone_cr_as_git_does() {
        assert_git_stores("* text\n", b"a\rb\n");
    }

    #[test]
    fn stores_mixed_endings_under_text_auto_as_git_does() {
        assert_git_stores("* text=auto\n", b"a\r\nb\nc\r\n");
    }

    #[test]
    fn collapses_an_expanded_ident_as_git_does() {
        assert_git_stores("* ident\n", b"one\n$Id: 0123456789abcdef $\nthree\n");
    }

    #[test]
    fn leaves_a_file_with_no_filters_as_it_is() {
        assert_git_stores("", b"a\r\nb\n");
    }

    #[test]
    fn stores_an_lf_file_as_git_does_under_safecrlf() {
        let (dir, repo) = fixture();
        configure(&repo, "* text eol=crlf\n");
        commit_files(&repo, &[("f", Some(TRACKED))]);
        repo.config()
            .unwrap()
            .set_bool("core.safecrlf", true)
            .unwrap();

        let id = cleaned_id(&repo, "f", b"a\nb\n");

        assert_eq!(id, git_stored_id(dir.path(), "f"));
        assert_eq!(id, diff_id(&repo, "f"));
    }

    #[test]
    fn writes_nothing_to_the_object_database() {
        let (_dir, repo) = fixture();
        configure(&repo, "* text ident\n");
        let objects = || {
            let mut count = 0;
            repo.odb()
                .unwrap()
                .foreach(|_| {
                    count += 1;
                    true
                })
                .unwrap();
            count
        };
        let before = objects();

        cleaned_id(&repo, "f", b"$Id: x $\r\n");

        assert_eq!(objects(), before);
    }

    fn refusal(attributes: &str, raw: &[u8]) -> Option<Refusal> {
        let (_dir, repo) = fixture();
        configure(&repo, attributes);
        std::fs::write(repo.workdir().unwrap().join("f"), raw).unwrap();
        cleaned(&repo, "f", raw).unwrap().err()
    }

    #[test]
    fn refuses_a_second_expanded_ident_libgit2_leaves_and_git_collapses() {
        let refused = refusal("* ident\n", b"$Id: a $\n$Id: b $\n");

        assert_eq!(refused, Some(Refusal::IdentCleanedDifferently));
    }

    #[test]
    fn refuses_a_dollar_id_word_libgit2_collapses_and_git_keeps() {
        let refused = refusal("* ident\n", b"X=$Identity\necho $HOME\n");

        assert_eq!(refused, Some(Refusal::IdentCleanedDifferently));
    }

    #[test]
    fn refuses_an_ident_libgit2_closes_on_a_later_line() {
        let refused = refusal("* ident\n", b"v=$Id: abc\nnext $ line\n");

        assert_eq!(refused, Some(Refusal::IdentCleanedDifferently));
    }

    #[test]
    fn refuses_an_ident_file_libgit2_guesses_is_binary() {
        let refused = refusal("* ident\n", b"$Id: abc $\n\x01\x01\x01\n");

        assert_eq!(refused, Some(Refusal::IdentCleanedDifferently));
    }

    #[test]
    fn refuses_an_ident_file_with_a_utf16_byte_order_mark() {
        let refused = refusal("* ident\n", b"\xff\xfe$Id: abc $\n");

        assert_eq!(refused, Some(Refusal::IdentCleanedDifferently));
    }

    #[test]
    fn stores_every_ident_file_it_does_not_refuse_as_git_does() {
        const PIECES: [&[u8]; 12] = [
            b"$Id: ",
            b"$Id: a $",
            b"$Id$",
            b"$Id",
            b"$",
            b":",
            b"a",
            b" ",
            b"\n",
            b"I",
            b"\x01",
            b"\xff\xfe",
        ];
        let mut random = 577_u64;
        let (mut collapsed, mut refused) = (0, 0);
        for case in 0..120 {
            let raw: Vec<u8> = (0..random_below(&mut random, 8))
                .flat_map(|_| {
                    PIECES[random_below(&mut random, PIECES.len())]
                        .iter()
                        .copied()
                })
                .collect();
            let (dir, repo) = fixture();
            configure(&repo, "* ident\n");
            std::fs::write(repo.workdir().unwrap().join("f"), &raw).unwrap();

            let Ok(text) = cleaned(&repo, "f", &raw).unwrap() else {
                refused += 1;
                continue;
            };
            if text != raw {
                collapsed += 1;
            }

            assert_eq!(
                Oid::hash_object(ObjectType::Blob, &text).unwrap(),
                git_stored_id(dir.path(), "f"),
                "case {case}: {:?}",
                String::from_utf8_lossy(&raw)
            );
        }
        assert!(
            collapsed >= 10 && refused >= 10,
            "{collapsed} collapsed, {refused} refused"
        );
    }

    /// A fixed-seed generator, so a failing case reproduces.
    fn random_below(state: &mut u64, bound: usize) -> usize {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(*state >> 33).unwrap() % bound
    }

    #[test]
    fn keeps_an_expanded_ident_on_a_path_without_the_attribute() {
        assert_eq!(refusal("", b"$Id: a $\n$Id: b $\n"), None);
    }

    #[test]
    fn refuses_a_path_with_a_filter_driver() {
        assert_eq!(
            refusal("* filter=lfs\n", b"a\n"),
            Some(Refusal::FilterDriver)
        );
    }

    #[test]
    fn keeps_a_path_whose_filter_is_unset() {
        assert_eq!(refusal("* -filter\n", b"a\n"), None);
    }

    #[test]
    fn refuses_a_path_with_a_working_tree_encoding() {
        let refused = refusal("* working-tree-encoding=UTF-16\n", b"a\n");

        assert_eq!(refused, Some(Refusal::WorkingTreeEncoding));
    }
}
