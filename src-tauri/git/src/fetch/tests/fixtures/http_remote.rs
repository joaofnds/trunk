use git2::{Buf, Oid, Repository};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// The header of a request signed in as `fetcher` with the password `secret`.
const SIGNED_IN: &str = "Basic ZmV0Y2hlcjpzZWNyZXQ=";

/// What a request meets before the remote serves the repository.
pub(crate) enum Gate {
    Open,
    SignIn,
    /// Sends the first request to the remote's own IP address, under `username`, and asks it
    /// to sign in there.
    RedirectThenSignIn {
        username: &'static str,
    },
    SignInThenRedirect {
        location: String,
    },
}

/// Serves `main` and the tag `v1` at one commit over plain HTTP, until it is dropped.
pub(crate) struct HttpRemote {
    address: SocketAddr,
    stopping: Arc<AtomicBool>,
    requests: Arc<Mutex<Vec<HttpRequest>>>,
    server: Option<JoinHandle<()>>,
}

#[derive(Clone)]
pub(crate) struct HttpRequest {
    pub method: String,
    pub authorization: Option<String>,
}

impl HttpRemote {
    pub(crate) fn new(repo: &Repository, commit: Oid, gate: Gate) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let stopping = Arc::new(AtomicBool::new(false));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let answers = Answers {
            address,
            gate,
            advertisement: advertisement_of(commit),
            pack: pack_of(repo, commit),
        };
        let server = std::thread::spawn({
            let (stopping, requests) = (Arc::clone(&stopping), Arc::clone(&requests));
            move || serve(&listener, &answers, &stopping, &requests)
        });

        Self {
            address,
            stopping,
            requests,
            server: Some(server),
        }
    }

    pub(crate) const fn address(&self) -> SocketAddr {
        self.address
    }

    /// The repository, on the host `localhost`.
    pub(crate) fn url(&self) -> String {
        format!("http://localhost:{}/remote.git", self.address.port())
    }

    /// The repository, on the host's IP address.
    pub(crate) fn ip_url(&self) -> String {
        format!("http://{}/remote.git", self.address)
    }

    pub(crate) fn requests(&self) -> Vec<HttpRequest> {
        self.requests.lock().unwrap().clone()
    }

    /// Every `Authorization` header a request carried.
    pub(crate) fn authorizations(&self) -> Vec<String> {
        self.requests()
            .into_iter()
            .filter_map(|request| request.authorization)
            .collect()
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

fn serve(
    listener: &TcpListener,
    answers: &Answers,
    stopping: &AtomicBool,
    requests: &Mutex<Vec<HttpRequest>>,
) {
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            return;
        };
        if stopping.load(Ordering::Acquire) {
            return;
        }
        let Some(request) = read_request(&mut stream) else {
            continue;
        };

        let is_first = requests.lock().unwrap().is_empty();
        requests.lock().unwrap().push(request.clone());
        answers.to(&request, is_first).write_to(&mut stream);
    }
}

struct Answers {
    address: SocketAddr,
    gate: Gate,
    advertisement: Vec<u8>,
    pack: Vec<u8>,
}

impl Answers {
    fn to(&self, request: &HttpRequest, is_first: bool) -> Response {
        if let Gate::RedirectThenSignIn { username } = &self.gate
            && is_first
        {
            return Response::redirect(&format!(
                "http://{username}@{}/remote.git/info/refs?service=git-upload-pack",
                self.address
            ));
        }
        if request.method == "CONNECT" {
            return Response::empty("502 Bad Gateway", String::new());
        }
        if !matches!(self.gate, Gate::Open) && request.authorization.as_deref() != Some(SIGNED_IN) {
            return Response::empty(
                "401 Unauthorized",
                "WWW-Authenticate: Basic realm=\"fetch-fixture\"\r\n".to_string(),
            );
        }
        if let Gate::SignInThenRedirect { location } = &self.gate {
            return Response::redirect(location);
        }
        if request.method == "GET" {
            return Response::of(
                "application/x-git-upload-pack-advertisement",
                &self.advertisement,
            );
        }

        Response::of("application/x-git-upload-pack-result", &self.pack)
    }
}

struct Response {
    status: &'static str,
    headers: String,
    body: Vec<u8>,
}

impl Response {
    fn empty(status: &'static str, headers: String) -> Self {
        Self {
            status,
            headers,
            body: Vec::new(),
        }
    }

    fn redirect(location: &str) -> Self {
        Self::empty("302 Found", format!("Location: {location}\r\n"))
    }

    fn of(content_type: &str, body: &[u8]) -> Self {
        Self {
            status: "200 OK",
            headers: format!("Content-Type: {content_type}\r\n"),
            body: body.to_vec(),
        }
    }

    fn write_to(&self, stream: &mut TcpStream) {
        let head = format!(
            "HTTP/1.1 {}\r\nConnection: close\r\n{}Content-Length: {}\r\n\r\n",
            self.status,
            self.headers,
            self.body.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&self.body);
    }
}

fn advertisement_of(commit: Oid) -> Vec<u8> {
    [
        packet(b"# service=git-upload-pack\n"),
        b"0000".to_vec(),
        packet(
            format!("{commit} HEAD\0multi_ack ofs-delta symref=HEAD:refs/heads/main\n").as_bytes(),
        ),
        packet(format!("{commit} refs/heads/main\n").as_bytes()),
        packet(format!("{commit} refs/tags/v1\n").as_bytes()),
        b"0000".to_vec(),
    ]
    .concat()
}

fn pack_of(repo: &Repository, commit: Oid) -> Vec<u8> {
    let mut builder = repo.packbuilder().unwrap();
    builder.insert_commit(commit).unwrap();
    let mut pack = Buf::new();
    builder.write_buf(&mut pack).unwrap();

    [packet(b"NAK\n"), pack.to_vec()].concat()
}

fn packet(contents: &[u8]) -> Vec<u8> {
    let length = format!("{:04x}", contents.len() + 4);

    [length.as_bytes(), contents].concat()
}

fn read_request(stream: &mut TcpStream) -> Option<HttpRequest> {
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    let method = first.split_whitespace().next()?.to_owned();
    let headers = read_headers(&mut reader)?;
    if headers.get("expect").is_some_and(|it| it == "100-continue") {
        let answer = b"HTTP/1.1 100 Continue\r\n\r\n";
        reader.get_mut().write_all(answer).ok()?;
    }
    skip_body(&mut reader, &headers)?;

    Some(HttpRequest {
        method,
        authorization: headers.get("authorization").cloned(),
    })
}

fn read_headers(reader: &mut impl BufRead) -> Option<BTreeMap<String, String>> {
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        if line == "\r\n" {
            return Some(headers);
        }
        let (name, value) = line.split_once(':')?;
        headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
    }
}

/// The client waits for its whole body to be read before it reads the answer.
fn skip_body(reader: &mut impl BufRead, headers: &BTreeMap<String, String>) -> Option<()> {
    if let Some(length) = headers.get("content-length") {
        let mut body = vec![0; length.parse().ok()?];
        return reader.read_exact(&mut body).ok();
    }
    if headers
        .get("transfer-encoding")
        .is_some_and(|it| it == "chunked")
    {
        return skip_chunks(reader);
    }

    Some(())
}

fn skip_chunks(reader: &mut impl BufRead) -> Option<()> {
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let length = usize::from_str_radix(line.trim(), 16).ok()?;
        let mut chunk = vec![0; length + "\r\n".len()];
        reader.read_exact(&mut chunk).ok()?;
        if length == 0 {
            return Some(());
        }
    }
}
