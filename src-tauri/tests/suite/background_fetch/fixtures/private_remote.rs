use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

/// The header of a request signed in as `fetcher` with the password `secret`.
const SIGNED_IN: &str = "Authorization: Basic ZmV0Y2hlcjpzZWNyZXQ=";

/// Serves a repository's files over HTTP to whoever signs in, which git can fetch from.
pub(crate) struct PrivateRemote {
    address: SocketAddr,
    stopping: Arc<AtomicBool>,
    server: Option<JoinHandle<()>>,
}

impl PrivateRemote {
    pub(crate) fn serving(repository: &Path) -> Self {
        let listed = Command::new("git")
            .arg("update-server-info")
            .current_dir(repository)
            .status()
            .unwrap();
        assert!(listed.success());

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let stopping = Arc::new(AtomicBool::new(false));
        let server = thread::spawn({
            let (repository, stopping) = (repository.to_owned(), Arc::clone(&stopping));
            move || serve(&listener, &repository, &stopping)
        });

        Self {
            address,
            stopping,
            server: Some(server),
        }
    }

    pub(crate) fn url(&self) -> String {
        format!("http://{}", self.address)
    }
}

impl Drop for PrivateRemote {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        drop(TcpStream::connect(self.address));
        self.server.take().unwrap().join().unwrap();
    }
}

fn serve(listener: &TcpListener, repository: &Path, stopping: &AtomicBool) {
    for stream in listener.incoming() {
        if stopping.load(Ordering::Acquire) {
            return;
        }

        let mut stream = stream.unwrap();
        let answer = answer(&request(&stream), repository);
        stream.write_all(&answer).unwrap();
    }
}

fn request(stream: &TcpStream) -> Vec<String> {
    BufReader::new(stream)
        .lines()
        .map(Result::unwrap)
        .take_while(|line| !line.is_empty())
        .collect()
}

fn answer(request: &[String], repository: &Path) -> Vec<u8> {
    if !request.iter().any(|line| line == SIGNED_IN) {
        return response(
            "401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"private\"",
            &[],
        );
    }

    std::fs::read(requested_file(request, repository)).map_or_else(
        |_| response("404 Not Found", &[]),
        |contents| response("200 OK", &contents),
    )
}

fn requested_file(request: &[String], repository: &Path) -> PathBuf {
    let target = request[0].split_whitespace().nth(1).unwrap();
    let path = target.split('?').next().unwrap();

    repository.join(path.trim_start_matches('/'))
}

fn response(status: &str, body: &[u8]) -> Vec<u8> {
    let head = format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );

    [head.as_bytes(), body].concat()
}
