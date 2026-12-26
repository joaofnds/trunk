use std::io::Write;
use std::sync::mpsc;

pub(super) struct TakesNothing {
    pub(super) begun: mpsc::Sender<()>,
    pub(super) until: mpsc::Receiver<()>,
}

impl Write for TakesNothing {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let _ = self.begun.send(());
        let _ = self.until.recv();

        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
