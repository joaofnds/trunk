use std::sync::Arc;

use super::carrier::Carrier;

/// The stream over `program`'s output and input, started with `machine` as its
/// argument and ended when the stream is let go of.
pub(super) fn run(program: &std::path::Path, machine: &str) -> Carrier {
    use std::process::Stdio;

    let mut command = trunk_git::child::command(program);
    command
        .arg(machine)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().expect("the stand-in program starts");
    let output = child.stdout.take().expect("the child's output is piped");
    let input = child.stdin.take().expect("the child's input is piped");
    let running = Arc::new(std::sync::Mutex::new(Some(child)));
    let cut = Arc::clone(&running);

    Carrier {
        output: Box::new(output),
        input: Box::new(input),
        held: Box::new(Ended(running)),
        cut: Box::new(move || {
            if let Some(child) = cut.lock().unwrap().as_mut() {
                let _ = child.kill();
            }
        }),
    }
}

/// A program that is ended and waited for when this is dropped. It is held here
/// until then, so cutting the link ends this program and never another that
/// took its id.
struct Ended(Arc<std::sync::Mutex<Option<std::process::Child>>>);

impl Drop for Ended {
    fn drop(&mut self) {
        let taken = self.0.lock().unwrap().take();
        if let Some(mut child) = taken {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
