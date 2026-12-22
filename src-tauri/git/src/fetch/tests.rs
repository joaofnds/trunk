use crate::error::Code;
use git2::{Oid, Repository, Signature, WorktreeAddOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::JoinHandle;
use tempfile::TempDir;

use super::FetchRequest;

fn isolate_repository(repo: &Repository) {
    // Repository-owned config avoids global/system Git policy without
    // changing the process environment shared with other test threads.
    repo.set_config(&git2::Config::open(&repo.commondir().join("config")).unwrap())
        .unwrap();
}

fn execute_with_receipt(request: &FetchRequest) -> super::FetchOutcome {
    let repo = Repository::open(&request.path).unwrap();
    isolate_repository(&repo);
    match super::execute_repository(&repo, request, super::append_fetch_head) {
        Ok(outcome) => outcome,
        Err(error) => super::FetchOutcome {
            result: Err(error),
            metadata_written: false,
        },
    }
}

fn execute(request: &FetchRequest) -> Result<(), crate::error::TrunkError> {
    execute_with_receipt(request).result
}

struct RequestAuthorization {
    host: String,
    value: Option<String>,
}

struct HttpRemote {
    address: SocketAddr,
    stopping: Arc<AtomicBool>,
    require_auth: Arc<AtomicBool>,
    authenticated_redirect: Arc<Mutex<Option<String>>>,
    authorized: Arc<Mutex<Vec<String>>>,
    observed_auth: Arc<Mutex<Vec<RequestAuthorization>>>,
    requests: Arc<Mutex<Vec<String>>>,
    server: Option<JoinHandle<()>>,
}

impl HttpRemote {
    fn new(repo: &Repository, commit: Oid) -> Self {
        Self::with_redirect(repo, commit, None)
    }

    fn public(repo: &Repository, commit: Oid) -> Self {
        let remote = Self::new(repo, commit);
        remote.require_auth.store(false, Ordering::Release);
        remote
    }

    #[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
    fn with_redirect(repo: &Repository, commit: Oid, redirect_username: Option<&str>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let redirect = redirect_username.map(|username| format!("Location: http://{username}@{address}/remote.git/info/refs?service=git-upload-pack\r\n"));
        let stopping = Arc::new(AtomicBool::new(false));
        let server_stopping = Arc::clone(&stopping);
        let require_auth = Arc::new(AtomicBool::new(true));
        let server_require_auth = Arc::clone(&require_auth);
        let authenticated_redirect = Arc::new(Mutex::new(None::<String>));
        let server_authenticated_redirect = Arc::clone(&authenticated_redirect);
        let authorized = Arc::new(Mutex::new(Vec::new()));
        let server_authorized = Arc::clone(&authorized);
        let observed_auth = Arc::new(Mutex::new(Vec::new()));
        let server_observed_auth = Arc::clone(&observed_auth);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let server_requests = Arc::clone(&requests);
        let advertisement = [
            packet(b"# service=git-upload-pack\n"),
            b"0000".to_vec(),
            packet(
                format!("{commit} HEAD\0multi_ack ofs-delta symref=HEAD:refs/heads/main\n")
                    .as_bytes(),
            ),
            packet(format!("{commit} refs/heads/main\n").as_bytes()),
            packet(format!("{commit} refs/tags/v1\n").as_bytes()),
            b"0000".to_vec(),
        ]
        .concat();
        let mut pack = repo.packbuilder().unwrap();
        pack.insert_commit(commit).unwrap();
        let mut contents = git2::Buf::new();
        pack.write_buf(&mut contents).unwrap();
        let pack = [packet(b"NAK\n"), contents.to_vec()].concat();
        let server = std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    break;
                };
                if server_stopping.load(Ordering::Acquire) {
                    break;
                }
                let Some((method, headers)) = read_http_request(&mut stream) else {
                    continue;
                };
                server_requests.lock().unwrap().push(method.clone());
                server_observed_auth
                    .lock()
                    .unwrap()
                    .push(RequestAuthorization {
                        host: headers.get("host").cloned().unwrap_or_default(),
                        value: headers.get("authorization").cloned(),
                    });
                if let Some(redirect) = &redirect
                    && server_requests.lock().unwrap().len() == 1
                {
                    write_http(&mut stream, "302 Found", redirect, &[]);
                    continue;
                }
                if method == "CONNECT" {
                    write_http(&mut stream, "502 Bad Gateway", "", &[]);
                    continue;
                }
                if server_require_auth.load(Ordering::Acquire)
                    && headers.get("authorization").map(String::as_str)
                        != Some("Basic ZmV0Y2hlcjpzZWNyZXQ=")
                {
                    write_http(
                        &mut stream,
                        "401 Unauthorized",
                        "WWW-Authenticate: Basic realm=\"fetch-fixture\"\r\n",
                        &[],
                    );
                    continue;
                }
                server_authorized.lock().unwrap().push(method.clone());
                if method == "GET"
                    && let Some(location) = server_authenticated_redirect.lock().unwrap().as_ref()
                {
                    write_http(
                        &mut stream,
                        "302 Found",
                        &format!(
                            "Location: {location}\r\nWWW-Authenticate: Basic realm=\"fetch-fixture\"\r\n"
                        ),
                        &[],
                    );
                    continue;
                }
                let (content_type, body) = if method == "GET" {
                    (
                        "application/x-git-upload-pack-advertisement",
                        advertisement.as_slice(),
                    )
                } else {
                    ("application/x-git-upload-pack-result", pack.as_slice())
                };
                write_http(
                    &mut stream,
                    "200 OK",
                    &format!("Content-Type: {content_type}\r\n"),
                    body,
                );
            }
        });
        Self {
            address,
            stopping,
            require_auth,
            authenticated_redirect,
            authorized,
            observed_auth,
            requests,
            server: Some(server),
        }
    }

    fn url(&self) -> String {
        format!("http://{}/remote.git", self.address)
    }

    fn redirect_after_auth(&self, location: String) {
        *self.authenticated_redirect.lock().unwrap() = Some(location);
    }
}

impl Drop for HttpRemote {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        let _ = TcpStream::connect(self.address);
        if let Some(server) = self.server.take() {
            server.join().unwrap();
        }
    }
}

fn packet(contents: &[u8]) -> Vec<u8> {
    [
        format!("{:04x}", contents.len() + 4).into_bytes(),
        contents.to_vec(),
    ]
    .concat()
}

fn read_http_request(
    stream: &mut TcpStream,
) -> Option<(String, std::collections::BTreeMap<String, String>)> {
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    let method = first.split_whitespace().next()?.to_owned();
    let mut headers = std::collections::BTreeMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line == "\r\n" {
            break;
        }
        let (name, value) = line.split_once(':')?;
        headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
    }
    if headers
        .get("expect")
        .is_some_and(|value| value == "100-continue")
    {
        reader
            .get_mut()
            .write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
            .ok()?;
    }
    if let Some(length) = headers.get("content-length") {
        let mut body = vec![0; length.parse().ok()?];
        reader.read_exact(&mut body).ok()?;
    } else if headers
        .get("transfer-encoding")
        .is_some_and(|value| value == "chunked")
    {
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).ok()?;
            let length = usize::from_str_radix(line.trim(), 16).ok()?;
            let mut body = vec![0; length + 2];
            reader.read_exact(&mut body).ok()?;
            if length == 0 {
                break;
            }
        }
    }
    Some((method, headers))
}

fn write_http(stream: &mut TcpStream, status: &str, headers: &str, body: &[u8]) {
    let response = format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\n{headers}Content-Length: {}\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.write_all(body);
}

struct FetchFixture {
    directory: TempDir,
    remote: Repository,
    local: Repository,
    first: Oid,
}

impl FetchFixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let remote = Repository::init_bare(directory.path().join("remote.git")).unwrap();
        isolate_repository(&remote);
        let signature = Signature::now("Fetcher", "fetcher@example.com").unwrap();
        let tree = remote.treebuilder(None).unwrap().write().unwrap();
        let tree = remote.find_tree(tree).unwrap();
        let first = remote
            .commit(
                Some("refs/heads/main"),
                &signature,
                &signature,
                "first",
                &tree,
                &[],
            )
            .unwrap();
        drop(tree);
        remote.set_head("refs/heads/main").unwrap();
        remote
            .reference("refs/tags/v1", first, false, "tag")
            .unwrap();
        let local = Repository::init(directory.path().join("local")).unwrap();
        isolate_repository(&local);
        local
            .config()
            .unwrap()
            .set_str("remote.origin.proxy", "")
            .unwrap();
        local
            .remote("origin", remote.path().to_str().unwrap())
            .unwrap();
        Self {
            directory,
            remote,
            local,
            first,
        }
    }

    fn request(&self) -> FetchRequest {
        FetchRequest {
            path: self.local.workdir().unwrap().to_string_lossy().into_owned(),
            remote: "origin".into(),
            append_fetch_head: false,
        }
    }

    fn advance(&self) -> Oid {
        let parent = self.remote.find_commit(self.first).unwrap();
        let signature = Signature::now("Fetcher", "fetcher@example.com").unwrap();
        self.remote
            .commit(
                Some("refs/heads/main"),
                &signature,
                &signature,
                "second",
                &parent.tree().unwrap(),
                &[&parent],
            )
            .unwrap()
    }

    fn linked(&self, branch: &str) -> Repository {
        let reference = self
            .local
            .reference(
                &format!("refs/heads/{branch}"),
                self.first,
                false,
                "linked branch",
            )
            .unwrap();
        let mut options = WorktreeAddOptions::new();
        options.reference(Some(&reference));
        let worktree = self
            .local
            .worktree(branch, &self.directory.path().join(branch), Some(&options))
            .unwrap();
        Repository::open_from_worktree(&worktree).unwrap()
    }
}

#[test]
fn fetches_branches_tags_and_the_remote_head() {
    let fixture = FetchFixture::new();

    execute(&fixture.request()).unwrap();

    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        fixture.first
    );
    assert_eq!(
        fixture.local.refname_to_id("refs/tags/v1").unwrap(),
        fixture.first
    );
    assert_eq!(
        fixture
            .local
            .find_reference("refs/remotes/origin/HEAD")
            .unwrap()
            .symbolic_target()
            .unwrap(),
        Some("refs/remotes/origin/main")
    );
}

#[test]
fn all_remotes_excludes_the_explicitly_skipped_remote() {
    let fixture = FetchFixture::new();
    fixture
        .local
        .remote("skipped", fixture.remote.path().to_str().unwrap())
        .unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_bool("remote.skipped.skipFetchAll", true)
        .unwrap();

    let remotes = super::applicable_remotes(&fixture.local).unwrap();

    assert_eq!(remotes, vec!["origin"]);
}

#[test]
fn refuses_a_forced_destination_that_is_checked_out_before_any_ref_changes() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    fixture
        .local
        .reference("refs/heads/main", fixture.first, false, "local")
        .unwrap();
    fixture.local.set_head("refs/heads/main").unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "+refs/heads/main:refs/heads/main")
        .unwrap();
    fixture.advance();
    let fetch_head = std::fs::read(fixture.local.path().join("FETCH_HEAD")).unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchDestinationCheckedOut);
    assert_eq!(
        fixture.local.refname_to_id("refs/heads/main").unwrap(),
        fixture.first
    );
    assert_eq!(
        std::fs::read(fixture.local.path().join("FETCH_HEAD")).unwrap(),
        fetch_head
    );
}

#[test]
fn refuses_a_tag_rewrite_without_a_forced_tag_refspec() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let second = fixture.advance();
    fixture
        .remote
        .reference("refs/tags/v1", second, true, "retag")
        .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchTagConflict);
    assert_eq!(
        fixture.local.refname_to_id("refs/tags/v1").unwrap(),
        fixture.first
    );
}

#[test]
fn accumulates_fetch_head_metadata_across_remotes() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    fixture
        .local
        .remote("backup", fixture.remote.path().to_str().unwrap())
        .unwrap();
    let original = std::fs::read(fixture.local.path().join("FETCH_HEAD")).unwrap();
    let mut request = fixture.request();
    request.remote = "backup".into();
    request.append_fetch_head = true;

    execute(&request).unwrap();

    let accumulated = std::fs::read(fixture.local.path().join("FETCH_HEAD")).unwrap();
    assert!(accumulated.starts_with(&original));
    assert!(accumulated.len() > original.len());
}

#[test]
fn reports_a_negative_refspec_as_an_unsupported_capability() {
    let fixture = FetchFixture::new();
    fixture
        .local
        .config()
        .unwrap()
        .set_multivar("remote.origin.fetch", "^missing$", "^refs/heads/private")
        .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
}

#[test]
fn prunes_a_deleted_branch_through_a_custom_destination() {
    let fixture = FetchFixture::new();
    fixture
        .remote
        .reference("refs/heads/obsolete", fixture.first, false, "branch")
        .unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "+refs/heads/*:refs/custom/*")
        .unwrap();
    execute(&fixture.request()).unwrap();
    fixture
        .remote
        .find_reference("refs/heads/obsolete")
        .unwrap()
        .delete()
        .unwrap();

    execute(&fixture.request()).unwrap();

    assert!(
        fixture
            .local
            .find_reference("refs/custom/obsolete")
            .is_err()
    );
    assert_eq!(
        fixture.local.refname_to_id("refs/custom/main").unwrap(),
        fixture.first
    );
    assert_eq!(
        fixture.local.refname_to_id("refs/tags/v1").unwrap(),
        fixture.first
    );
}

#[test]
fn preserves_a_locally_existing_tag_when_the_remote_tag_disappears() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    fixture
        .remote
        .find_reference("refs/tags/v1")
        .unwrap()
        .delete()
        .unwrap();

    execute(&fixture.request()).unwrap();

    assert_eq!(
        fixture.local.refname_to_id("refs/tags/v1").unwrap(),
        fixture.first
    );
}

#[test]
fn applies_a_tag_rewrite_when_its_configured_refspec_is_forced() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_multivar(
            "remote.origin.fetch",
            "^missing$",
            "+refs/tags/*:refs/tags/*",
        )
        .unwrap();
    let second = fixture.advance();
    fixture
        .remote
        .reference("refs/tags/v1", second, true, "retag")
        .unwrap();

    execute(&fixture.request()).unwrap();

    assert_eq!(fixture.local.refname_to_id("refs/tags/v1").unwrap(), second);
}

#[test]
fn refuses_a_destination_checked_out_in_another_linked_worktree() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let linked = fixture.linked("checked");
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "+refs/heads/main:refs/heads/checked")
        .unwrap();
    fixture.advance();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchDestinationCheckedOut);
    assert_eq!(linked.head().unwrap().target(), Some(fixture.first));
}

#[test]
fn fetches_while_a_linked_worktree_directory_is_missing() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let gone = fixture.linked("gone");
    std::fs::remove_dir_all(gone.workdir().unwrap()).unwrap();
    let second = fixture.advance();

    execute(&fixture.request()).unwrap();

    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        second
    );
}

#[test]
fn refuses_a_destination_checked_out_in_a_linked_worktree_whose_directory_is_missing() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let gone = fixture.linked("gone");
    std::fs::remove_dir_all(gone.workdir().unwrap()).unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "+refs/heads/main:refs/heads/gone")
        .unwrap();
    fixture.advance();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchDestinationCheckedOut);
    assert_eq!(
        fixture.local.refname_to_id("refs/heads/gone").unwrap(),
        fixture.first
    );
}

#[test]
fn refuses_a_destination_whose_linked_worktree_head_omits_the_space_after_ref() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    fixture.linked("held");
    let head = fixture.local.path().join("worktrees/held/HEAD");
    std::fs::write(&head, "ref:refs/heads/held\n").unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "+refs/heads/main:refs/heads/held")
        .unwrap();
    fixture.advance();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchDestinationCheckedOut);
    assert_eq!(
        fixture.local.refname_to_id("refs/heads/held").unwrap(),
        fixture.first
    );
}

#[test]
fn refuses_a_destination_a_linked_worktree_is_rebasing() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    fixture.linked("held");
    let admin = fixture.local.path().join("worktrees/held");
    std::fs::write(admin.join("HEAD"), format!("{}\n", fixture.first)).unwrap();
    std::fs::create_dir(admin.join("rebase-merge")).unwrap();
    std::fs::write(admin.join("rebase-merge/head-name"), "refs/heads/held\n").unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "+refs/heads/main:refs/heads/held")
        .unwrap();
    fixture.advance();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchDestinationCheckedOut);
    assert_eq!(
        fixture.local.refname_to_id("refs/heads/held").unwrap(),
        fixture.first
    );
}

#[test]
fn refuses_a_destination_a_linked_worktree_is_rebasing_with_the_apply_backend() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    fixture.linked("held");
    let admin = fixture.local.path().join("worktrees/held");
    std::fs::write(admin.join("HEAD"), format!("{}\n", fixture.first)).unwrap();
    std::fs::create_dir(admin.join("rebase-apply")).unwrap();
    std::fs::write(admin.join("rebase-apply/head-name"), "refs/heads/held\n").unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "+refs/heads/main:refs/heads/held")
        .unwrap();
    fixture.advance();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchDestinationCheckedOut);
    assert_eq!(
        fixture.local.refname_to_id("refs/heads/held").unwrap(),
        fixture.first
    );
}

#[test]
fn refuses_a_destination_a_linked_worktree_is_bisecting() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    fixture.linked("held");
    let admin = fixture.local.path().join("worktrees/held");
    std::fs::write(admin.join("HEAD"), format!("{}\n", fixture.first)).unwrap();
    std::fs::write(admin.join("BISECT_START"), "held\n").unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "+refs/heads/main:refs/heads/held")
        .unwrap();
    fixture.advance();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchDestinationCheckedOut);
    assert_eq!(
        fixture.local.refname_to_id("refs/heads/held").unwrap(),
        fixture.first
    );
}

#[test]
fn refuses_from_a_linked_worktree_a_destination_the_main_worktree_is_rebasing() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let linked = fixture.linked("linked");
    fixture
        .local
        .reference("refs/heads/rebased", fixture.first, false, "rebased")
        .unwrap();
    std::fs::write(
        fixture.local.path().join("HEAD"),
        format!("{}\n", fixture.first),
    )
    .unwrap();
    std::fs::create_dir(fixture.local.path().join("rebase-merge")).unwrap();
    std::fs::write(
        fixture.local.path().join("rebase-merge/head-name"),
        "refs/heads/rebased\n",
    )
    .unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "+refs/heads/main:refs/heads/rebased")
        .unwrap();
    fixture.advance();
    let mut request = fixture.request();
    request.path = linked.workdir().unwrap().to_string_lossy().into_owned();

    let error = execute(&request).unwrap_err();

    assert_eq!(error.code, Code::FetchDestinationCheckedOut);
    assert_eq!(
        fixture.local.refname_to_id("refs/heads/rebased").unwrap(),
        fixture.first
    );
}

#[test]
fn fetches_while_a_linked_worktree_head_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;

    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    fixture.linked("sealed");
    let head = fixture.local.path().join("worktrees/sealed/HEAD");
    std::fs::set_permissions(&head, std::fs::Permissions::from_mode(0o000)).unwrap();
    let second = fixture.advance();

    execute(&fixture.request()).unwrap();

    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        second
    );
}

#[test]
fn updates_private_destinations_and_fetch_metadata_in_each_worktree() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let linked = fixture.linked("linked");
    fixture
        .local
        .config()
        .unwrap()
        .set_str(
            "remote.origin.fetch",
            "+refs/heads/main:refs/worktree/from-origin",
        )
        .unwrap();
    execute(&fixture.request()).unwrap();
    let primary_metadata = std::fs::read(fixture.local.path().join("FETCH_HEAD")).unwrap();
    let second = fixture.advance();
    let mut request = fixture.request();
    request.path = linked.workdir().unwrap().to_string_lossy().into_owned();

    execute(&request).unwrap();

    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/worktree/from-origin")
            .unwrap(),
        fixture.first
    );
    assert_eq!(
        linked.refname_to_id("refs/worktree/from-origin").unwrap(),
        second
    );
    assert_eq!(
        std::fs::read(fixture.local.path().join("FETCH_HEAD")).unwrap(),
        primary_metadata
    );
    assert!(
        std::fs::read_to_string(linked.path().join("FETCH_HEAD"))
            .unwrap()
            .contains(&second.to_string())
    );
}

#[test]
fn reports_written_metadata_when_preserving_the_batch_prefix_fails() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let prefix = std::fs::read(fixture.local.path().join("FETCH_HEAD")).unwrap();
    let advanced = fixture.advance();
    let mut request = fixture.request();
    request.append_fetch_head = true;

    let outcome = super::execute_repository(&fixture.local, &request, |gitdir, earlier| {
        assert_eq!(earlier, prefix);
        let written = std::fs::read_to_string(gitdir.join("FETCH_HEAD")).unwrap();
        assert!(written.contains(&advanced.to_string()));
        Err(super::fetch_head::metadata_error())
    })
    .unwrap();

    assert_eq!(outcome.result.unwrap_err().code, Code::FetchMetadata);
    assert!(outcome.metadata_written);
    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        advanced
    );
}

#[test]
fn restores_earlier_fetch_metadata_when_a_ref_update_fails() {
    let fixture = FetchFixture::new();
    let seed = Repository::init_bare(fixture.directory.path().join("earlier.git")).unwrap();
    isolate_repository(&seed);
    let signature = Signature::now("Seed", "seed@example.com").unwrap();
    let tree = seed.treebuilder(None).unwrap().write().unwrap();
    let seed_oid = seed
        .commit(
            Some("refs/heads/main"),
            &signature,
            &signature,
            "earlier remote",
            &seed.find_tree(tree).unwrap(),
            &[],
        )
        .unwrap();
    seed.set_head("refs/heads/main").unwrap();
    fixture
        .local
        .remote("earlier", seed.path().to_str().unwrap())
        .unwrap();
    let mut earlier = fixture.request();
    earlier.remote = "earlier".into();
    execute(&earlier).unwrap();
    let original = std::fs::read(fixture.local.path().join("FETCH_HEAD")).unwrap();
    assert!(String::from_utf8_lossy(&original).contains("earlier.git"));
    assert!(String::from_utf8_lossy(&original).contains(&seed_oid.to_string()));
    fixture
        .remote
        .reference("refs/tags/v2", fixture.first, false, "new tag")
        .unwrap();
    std::fs::write(fixture.local.path().join("refs/tags/v2.lock"), b"occupied").unwrap();
    let mut request = fixture.request();
    request.append_fetch_head = true;

    let error = execute(&request).unwrap_err();

    assert_eq!(error.code, Code::GitError);
    assert!(
        std::fs::read(fixture.local.path().join("FETCH_HEAD"))
            .unwrap()
            .starts_with(&original)
    );
}

#[test]
fn honors_url_rewriting_before_choosing_the_transport() {
    let fixture = FetchFixture::new();
    fixture
        .local
        .remote_set_url("origin", "fixture:remote")
        .unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str(
            &format!("url.{}.insteadOf", fixture.remote.path().to_str().unwrap()),
            "fixture:remote",
        )
        .unwrap();

    execute(&fixture.request()).unwrap();

    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        fixture.first
    );
}

#[test]
fn refuses_a_tag_destination_rewrite_from_a_nonforced_branch_refspec() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    fixture
        .local
        .reference("refs/tags/mirror", fixture.first, false, "tag")
        .unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "refs/heads/main:refs/tags/mirror")
        .unwrap();
    fixture.advance();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchTagConflict);
    assert_eq!(
        fixture.local.refname_to_id("refs/tags/mirror").unwrap(),
        fixture.first
    );
}

#[test]
fn reports_a_non_fast_forward_local_branch_destination() {
    let fixture = FetchFixture::new();
    let second = fixture.advance();
    execute(&fixture.request()).unwrap();
    fixture
        .local
        .reference("refs/heads/tracking", second, false, "local")
        .unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "refs/heads/main:refs/heads/tracking")
        .unwrap();
    fixture
        .remote
        .reference("refs/heads/main", fixture.first, true, "rewind")
        .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::GitNotFastForward);
    assert_eq!(
        fixture.local.refname_to_id("refs/heads/tracking").unwrap(),
        second
    );
}

#[test]
fn authenticated_http_challenge_refuses_without_calling_a_helper() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::new(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!("http://localhost:{}/remote.git", http.address.port()),
        )
        .unwrap();
    let captured = capture_helper(&fixture);

    let outcome = execute_with_receipt(&fixture.request());

    assert_eq!(outcome.result.unwrap_err().code, Code::UnsupportedTransport);
    assert!(!outcome.metadata_written);
    assert!(!captured.exists());
    assert!(!http.requests.lock().unwrap().is_empty());
    assert!(
        http.observed_auth
            .lock()
            .unwrap()
            .iter()
            .all(|auth| auth.value.is_none())
    );
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
    assert!(!fixture.local.path().join("FETCH_HEAD").exists());
}

#[test]
fn an_http_url_with_embedded_credentials_is_refused_before_network_access() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::public(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!(
                "http://fetcher:dummy-secret@localhost:{}/remote.git",
                http.address.port()
            ),
        )
        .unwrap();
    let captured = capture_helper(&fixture);

    let outcome = execute_with_receipt(&fixture.request());

    assert_eq!(outcome.result.unwrap_err().code, Code::UnsupportedTransport);
    assert!(!outcome.metadata_written);
    assert!(!captured.exists());
    assert!(http.requests.lock().unwrap().is_empty());
    assert!(!fixture.local.path().join("FETCH_HEAD").exists());
}

#[test]
fn a_scoped_empty_helper_reset_never_runs_a_global_helper() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::new(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!("http://localhost:{}/remote.git", http.address.port()),
        )
        .unwrap();
    let captured = capture_helper(&fixture);
    fixture
        .local
        .config()
        .unwrap()
        .set_str("credential.http://localhost.helper", "")
        .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(!captured.exists());
    assert!(!http.requests.lock().unwrap().is_empty());
    assert!(
        http.observed_auth
            .lock()
            .unwrap()
            .iter()
            .all(|auth| auth.value.is_none())
    );
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
}

#[test]
fn a_public_domain_remote_ignores_configured_helpers() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::public(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!("http://localhost:{}/remote.git", http.address.port()),
        )
        .unwrap();
    let captured = capture_helper(&fixture);
    fixture
        .local
        .config()
        .unwrap()
        .set_str("credential.http://unrelated.example.helper", "")
        .unwrap();

    execute(&fixture.request()).unwrap();

    assert!(!captured.exists());
    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        fixture.first
    );
}

fn assert_http_auth_refusal_prevents_redirected_credential(destination_host: &str) {
    let fixture = FetchFixture::new();
    let origin = HttpRemote::new(&fixture.remote, fixture.first);
    let destination = HttpRemote::public(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!("http://localhost:{}/remote.git", origin.address.port()),
        )
        .unwrap();
    origin.redirect_after_auth(format!(
        "http://{destination_host}:{}/remote.git/info/refs?service=git-upload-pack",
        destination.address.port()
    ));
    let captured = capture_helper(&fixture);

    let outcome = execute_with_receipt(&fixture.request());

    assert_eq!(outcome.result.unwrap_err().code, Code::UnsupportedTransport);
    assert!(!outcome.metadata_written);
    assert!(!captured.exists());
    assert!(!origin.requests.lock().unwrap().is_empty());
    assert!(origin.authorized.lock().unwrap().is_empty());
    assert!(
        origin
            .observed_auth
            .lock()
            .unwrap()
            .iter()
            .all(|auth| auth.value.is_none())
    );
    assert!(destination.requests.lock().unwrap().is_empty());
    assert!(
        destination
            .observed_auth
            .lock()
            .unwrap()
            .iter()
            .all(|auth| auth.value.as_deref() != Some("Basic ZmV0Y2hlcjpzZWNyZXQ="))
    );
}

#[test]
fn http_auth_refusal_prevents_a_different_host_redirect() {
    assert_http_auth_refusal_prevents_redirected_credential("127.0.0.1");
}

#[test]
fn http_auth_refusal_prevents_a_different_port_redirect() {
    assert_http_auth_refusal_prevents_redirected_credential("localhost");
}

#[test]
fn a_public_ip_remote_ignores_configured_helpers() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::public(&fixture.remote, fixture.first);
    fixture.local.remote_set_url("origin", &http.url()).unwrap();
    let captured = capture_helper(&fixture);

    execute(&fixture.request()).unwrap();

    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        fixture.first
    );
    assert!(!captured.exists());
    assert!(!http.requests.lock().unwrap().is_empty());
}

#[test]
fn an_ip_challenge_never_reads_or_sends_helper_credentials() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::new(&fixture.remote, fixture.first);
    fixture.local.remote_set_url("origin", &http.url()).unwrap();
    let captured = capture_helper(&fixture);

    let error = execute(&fixture.request()).unwrap_err();

    assert!(
        http.observed_auth
            .lock()
            .unwrap()
            .iter()
            .all(|auth| auth.value.is_none())
    );
    assert!(!captured.exists());
    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
    assert!(!fixture.local.path().join("FETCH_HEAD").exists());
}

#[test]
fn a_redirect_to_an_ip_challenge_never_reads_or_sends_helper_credentials() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::with_redirect(&fixture.remote, fixture.first, Some("fetcher"));
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!("http://localhost:{}/remote.git", http.address.port()),
        )
        .unwrap();
    let captured = capture_helper(&fixture);

    let error = execute(&fixture.request()).unwrap_err();

    assert!(
        http.observed_auth
            .lock()
            .unwrap()
            .iter()
            // libgit2 may first try the username from the redirect URL
            // with an empty password, before asking our callback.
            .all(|auth| auth
                .value
                .as_deref()
                .is_none_or(|value| value == "Basic ZmV0Y2hlcjo="))
    );
    assert!(!captured.exists());
    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(http.requests.lock().unwrap().len() >= 2);
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
}

#[test]
fn a_global_authorization_header_never_reaches_a_redirected_host() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::with_redirect(&fixture.remote, fixture.first, Some("fetcher"));
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!("http://localhost:{}/remote.git", http.address.port()),
        )
        .unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("http.extraheader", "Authorization: Bearer dummy-header")
        .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert!(http.observed_auth.lock().unwrap().iter().all(|auth| {
        !auth.host.starts_with("127.0.0.1:") || auth.value.as_deref() != Some("Bearer dummy-header")
    }));
    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(http.requests.lock().unwrap().is_empty());
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
}

#[test]
fn an_empty_global_header_reset_keeps_the_direct_http_fetch_available() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::public(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!("http://localhost:{}/remote.git", http.address.port()),
        )
        .unwrap();
    let mut config = fixture.local.config().unwrap();
    config
        .set_str("http.extraheader", "Authorization: Bearer stale")
        .unwrap();
    config.set_multivar("http.extraheader", "^$", "").unwrap();
    drop(config);
    let captured = capture_helper(&fixture);

    execute(&fixture.request()).unwrap();

    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        fixture.first
    );
    assert!(
        http.observed_auth
            .lock()
            .unwrap()
            .iter()
            .all(|auth| { auth.value.as_deref() != Some("Bearer stale") })
    );
    assert!(!captured.exists());
}

#[test]
fn applies_a_nonforced_ref_rewind_outside_local_branches_and_tags() {
    let fixture = FetchFixture::new();
    fixture.advance();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "refs/heads/main:refs/custom/main")
        .unwrap();
    execute(&fixture.request()).unwrap();
    fixture
        .remote
        .reference("refs/heads/main", fixture.first, true, "rewind")
        .unwrap();

    execute(&fixture.request()).unwrap();

    assert_eq!(
        fixture.local.refname_to_id("refs/custom/main").unwrap(),
        fixture.first
    );
}

#[test]
fn resolves_a_local_remote_url_relative_to_the_open_worktree() {
    let fixture = FetchFixture::new();
    fixture
        .local
        .remote_set_url("origin", "../remote.git")
        .unwrap();

    execute(&fixture.request()).unwrap();

    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        fixture.first
    );
}

#[test]
fn disabled_submodule_recursion_does_not_parse_worktree_submodule_metadata() {
    let fixture = FetchFixture::new();
    fixture
        .local
        .config()
        .unwrap()
        .set_bool("fetch.recurseSubmodules", false)
        .unwrap();
    std::fs::write(
        fixture.local.workdir().unwrap().join(".gitmodules"),
        b"not a config\n",
    )
    .unwrap();

    execute(&fixture.request()).unwrap();

    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        fixture.first
    );
}

#[test]
fn initialized_submodules_require_an_explicit_nonrecursive_policy() {
    let fixture = FetchFixture::new();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("submodule.nested.url", "../nested.git")
        .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
}

#[test]
fn refuses_a_nonforced_tag_rewrite_from_an_object_id_source() {
    let fixture = FetchFixture::new();
    let second = fixture.advance();
    execute(&fixture.request()).unwrap();
    fixture
        .local
        .reference("refs/tags/private", second, true, "existing tag")
        .unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str(
            "remote.origin.fetch",
            &format!("{}:refs/tags/private", fixture.first),
        )
        .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchTagConflict);
    assert_eq!(
        fixture.local.refname_to_id("refs/tags/private").unwrap(),
        second
    );
}

#[test]
fn reports_scoped_http_tls_policy_as_an_unsupported_capability() {
    let fixture = FetchFixture::new();
    fixture
        .local
        .config()
        .unwrap()
        .set_bool("http.https://127.0.0.1:1/.sslVerify", false)
        .unwrap();

    let error = super::http::validate_http_headers(
        &fixture.local.config().unwrap(),
        "https://127.0.0.1:1/repo.git",
    )
    .unwrap_err();

    assert_eq!(error.code, Code::UnsupportedTransport);
}

#[test]
fn reports_scoped_http_headers_when_the_remote_has_a_username() {
    let fixture = FetchFixture::new();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("http.https://127.0.0.1:1/.extraHeader", "X-Fixture: true")
        .unwrap();

    let error = super::http::validate_http_headers(
        &fixture.local.config().unwrap(),
        "https://fetcher@127.0.0.1:1/repo.git",
    )
    .unwrap_err();

    assert_eq!(error.code, Code::UnsupportedTransport);
}

#[test]
fn reports_the_native_plain_http_proxy_limitation_before_connecting() {
    let fixture = FetchFixture::new();
    let proxy = HttpRemote::new(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url("origin", "http://upstream.invalid/remote.git")
        .unwrap();
    let mut config = fixture.local.config().unwrap();
    config
        .set_str("remote.origin.proxy", &format!("http://{}", proxy.address))
        .unwrap();
    config
        .set_str(
            "credential.helper",
            "!printf 'username=fetcher\\npassword=secret\\n'",
        )
        .unwrap();
    drop(config);

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(proxy.requests.lock().unwrap().is_empty());
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
}

#[test]
fn routes_an_https_fetch_attempt_to_the_configured_connect_proxy() {
    let fixture = FetchFixture::new();
    let proxy = HttpRemote::new(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url("origin", "https://upstream.invalid/remote.git")
        .unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.proxy", &format!("http://{}", proxy.address))
        .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_ne!(error.code, Code::UnsupportedTransport);
    assert_eq!(*proxy.requests.lock().unwrap(), vec!["CONNECT"]);
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
}

#[test]
fn local_shallow_fetch_reports_its_capability_without_mutating_refs() {
    let fixture = FetchFixture::new();
    std::fs::write(
        fixture.local.path().join("shallow"),
        format!("{}\n", fixture.first),
    )
    .unwrap();
    assert!(fixture.local.is_shallow());

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
    assert!(fixture.local.find_reference("refs/tags/v1").is_err());
}

#[test]
fn shallow_network_fetch_reports_its_capability_before_connecting() {
    let fixture = FetchFixture::new();
    let remote = HttpRemote::new(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url("origin", &format!("http://{}/repo.git", remote.address))
        .unwrap();
    std::fs::write(
        fixture.local.path().join("shallow"),
        format!("{}\n", fixture.first),
    )
    .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(remote.requests.lock().unwrap().is_empty());
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/main")
            .is_err()
    );
}

fn capture_helper(fixture: &FetchFixture) -> PathBuf {
    let captured = fixture.directory.path().join("helper-input");
    let path = captured.to_str().unwrap().replace('\'', "'\\''");
    fixture
        .local
        .config()
        .unwrap()
        .set_str(
            "credential.helper",
            &format!("!cat > '{path}'; printf 'username=fetcher\\npassword=secret\\n'"),
        )
        .unwrap();
    captured
}

#[test]
fn refuses_an_encoded_http_url_username_before_connecting() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::new(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!(
                "http://fetcher%0Ahost=victim.example@{}/remote.git",
                http.address
            ),
        )
        .unwrap();
    let captured = capture_helper(&fixture);

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(
        !captured.exists(),
        "malicious fields reached the credential helper"
    );
    assert!(http.requests.lock().unwrap().is_empty());
}

#[test]
fn refuses_redirected_http_auth_without_calling_a_helper() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::with_redirect(
        &fixture.remote,
        fixture.first,
        Some("fetcher%0Ahost=victim.example"),
    );
    fixture.local.remote_set_url("origin", &http.url()).unwrap();
    let captured = capture_helper(&fixture);

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::UnsupportedTransport);
    assert!(
        !captured.exists(),
        "redirected malicious fields reached the credential helper"
    );
    assert!(http.requests.lock().unwrap().len() >= 2);
}

#[test]
fn advances_other_refs_when_a_remote_tag_is_refused() {
    let fixture = FetchFixture::new();
    fixture
        .remote
        .reference("refs/heads/gone", fixture.first, false, "prune candidate")
        .unwrap();
    execute(&fixture.request()).unwrap();
    fixture
        .remote
        .find_reference("refs/heads/gone")
        .unwrap()
        .delete()
        .unwrap();
    let second = fixture.advance();
    fixture
        .remote
        .reference("refs/tags/v1", second, true, "retag")
        .unwrap();
    fixture
        .remote
        .reference("refs/tags/v2", second, false, "healthy tag")
        .unwrap();

    let outcome = execute_with_receipt(&fixture.request());
    assert!(outcome.metadata_written);
    let error = outcome.result.unwrap_err();

    assert_eq!(error.code, Code::FetchTagConflict);
    assert_eq!(
        fixture.local.refname_to_id("refs/tags/v1").unwrap(),
        fixture.first
    );
    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        second
    );
    assert_eq!(fixture.local.refname_to_id("refs/tags/v2").unwrap(), second);
    assert!(
        fixture
            .local
            .find_reference("refs/remotes/origin/gone")
            .is_err()
    );
    let metadata = std::fs::read_to_string(fixture.local.path().join("FETCH_HEAD")).unwrap();
    for line in metadata.lines() {
        assert_eq!(line.split('\t').nth(1), Some("not-for-merge"));
    }
    assert!(metadata.contains(&format!("{second}\tnot-for-merge\ttag 'v1'")));
}

#[test]
fn marks_the_checked_out_branch_upstream_for_merge_when_a_refused_tag_narrows_the_fetch() {
    let fixture = FetchFixture::new();
    fixture
        .remote
        .reference("refs/heads/beside", fixture.first, false, "beside main")
        .unwrap();
    execute(&fixture.request()).unwrap();
    fixture.local.set_head("refs/heads/main").unwrap();
    let mut config = fixture.local.config().unwrap();
    config.set_str("branch.main.remote", "origin").unwrap();
    config
        .set_str("branch.main.merge", "refs/heads/main")
        .unwrap();
    drop(config);
    let second = fixture.advance();
    fixture
        .remote
        .reference("refs/tags/v1", second, true, "retag")
        .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::FetchTagConflict);
    let metadata = std::fs::read_to_string(fixture.local.path().join("FETCH_HEAD")).unwrap();
    assert!(metadata.contains(&format!("{second}\t\tbranch 'main' of ")));
    assert!(metadata.contains(&format!(
        "{}\tnot-for-merge\tbranch 'beside' of ",
        fixture.first
    )));
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn advances_other_refs_when_a_local_branch_rewind_is_refused() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let second = fixture.advance();
    execute(&fixture.request()).unwrap();
    fixture
        .local
        .reference(
            "refs/heads/tracking",
            second,
            true,
            "ahead local destination",
        )
        .unwrap();
    fixture
        .remote
        .reference("refs/heads/stale", fixture.first, false, "stale branch")
        .unwrap();
    fixture
        .local
        .remote_add_fetch("origin", "refs/heads/stale:refs/heads/tracking")
        .unwrap();
    let parent = fixture.remote.find_commit(second).unwrap();
    let signature = Signature::now("Fetcher", "fetcher@example.com").unwrap();
    let third = fixture
        .remote
        .commit(
            Some("refs/heads/main"),
            &signature,
            &signature,
            "third",
            &parent.tree().unwrap(),
            &[&parent],
        )
        .unwrap();
    fixture
        .remote
        .reference("refs/tags/v2", third, false, "healthy tag")
        .unwrap();

    let error = execute(&fixture.request()).unwrap_err();

    assert_eq!(error.code, Code::GitNotFastForward);
    assert_eq!(
        fixture.local.refname_to_id("refs/heads/tracking").unwrap(),
        second
    );
    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        third
    );
    assert_eq!(fixture.local.refname_to_id("refs/tags/v2").unwrap(), third);
}
#[test]
fn configured_http_username_never_reaches_a_helper_or_remote() {
    let fixture = FetchFixture::new();
    let http = HttpRemote::new(&fixture.remote, fixture.first);
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!("http://localhost:{}/remote.git", http.address.port()),
        )
        .unwrap();
    let captured = capture_helper(&fixture);
    fixture
        .local
        .config()
        .unwrap()
        .set_str("credential.username", "fetcher\nhost=victim.example")
        .unwrap();
    assert_eq!(
        execute(&fixture.request()).unwrap_err().code,
        Code::UnsupportedTransport
    );
    assert!(!captured.exists());
    assert!(
        http.observed_auth
            .lock()
            .unwrap()
            .iter()
            .all(|auth| auth.value.is_none())
    );
}

#[test]
fn reports_no_new_metadata_when_preflight_refuses_a_remote() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let original = std::fs::read(fixture.local.path().join("FETCH_HEAD")).unwrap();
    fixture
        .local
        .remote_add_fetch("origin", "^refs/heads/private")
        .unwrap();
    let outcome = execute_with_receipt(&fixture.request());
    assert_eq!(outcome.result.unwrap_err().code, Code::UnsupportedTransport);
    assert!(!outcome.metadata_written);
    assert_eq!(
        std::fs::read(fixture.local.path().join("FETCH_HEAD")).unwrap(),
        original
    );
}

#[test]
fn reports_metadata_from_a_successful_remote() {
    let fixture = FetchFixture::new();
    let outcome = execute_with_receipt(&fixture.request());
    outcome.result.unwrap();
    assert!(outcome.metadata_written);
}
#[test]
fn partial_public_http_updates_preserve_ref_and_metadata_behavior() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let second = fixture.advance();
    let http = HttpRemote::public(&fixture.remote, second);
    fixture
        .local
        .remote_set_url(
            "origin",
            &format!("http://localhost:{}/remote.git", http.address.port()),
        )
        .unwrap();
    let outcome = execute_with_receipt(&fixture.request());
    assert_eq!(outcome.result.unwrap_err().code, Code::FetchTagConflict);
    assert!(outcome.metadata_written);
    assert_eq!(
        fixture
            .local
            .refname_to_id("refs/remotes/origin/main")
            .unwrap(),
        second
    );
    assert_eq!(
        fixture.local.refname_to_id("refs/tags/v1").unwrap(),
        fixture.first
    );
    assert!(http.authorized.lock().unwrap().len() >= 3);
}

#[test]
fn partial_updates_preserve_source_only_head_fetch_metadata() {
    let fixture = FetchFixture::new();
    execute(&fixture.request()).unwrap();
    let second = fixture.advance();
    fixture
        .remote
        .reference("refs/tags/v1", second, true, "retag")
        .unwrap();
    fixture
        .local
        .config()
        .unwrap()
        .set_str("remote.origin.fetch", "HEAD")
        .unwrap();

    let outcome = execute_with_receipt(&fixture.request());

    assert_eq!(outcome.result.unwrap_err().code, Code::FetchTagConflict);
    assert!(outcome.metadata_written);
    let metadata = std::fs::read_to_string(fixture.local.path().join("FETCH_HEAD")).unwrap();
    assert!(
        metadata
            .lines()
            .any(|line| line.starts_with(&format!("{second}\t\t")))
    );
    assert!(metadata.contains(&format!("{second}\tnot-for-merge\ttag 'v1'")));
    assert_eq!(
        fixture.local.refname_to_id("refs/tags/v1").unwrap(),
        fixture.first
    );
}
