use std::fs;

use tempfile::TempDir;

use super::TestRepository;
use crate::child;

impl TestRepository {
    /// Signs commits with a fresh SSH key and trusts it when verifying. The folder it
    /// answers holds the key and must outlive the commits it signs.
    #[must_use]
    pub(crate) fn sign_with_a_fresh_ssh_key(&self) -> TempDir {
        let keys = tempfile::tempdir().unwrap();
        let key = keys.path().join("id_ed25519");
        let made = child::command("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-C", "test", "-f"])
            .arg(&key)
            .status()
            .unwrap();
        assert!(made.success(), "ssh-keygen failed");

        let public_key = fs::read_to_string(key.with_extension("pub")).unwrap();
        let allowed_signers = keys.path().join("allowed_signers");
        fs::write(&allowed_signers, format!("test@example.com {public_key}")).unwrap();
        self.set_config(&[
            ("commit.gpgsign", "true"),
            ("gpg.format", "ssh"),
            ("user.signingkey", key.to_str().unwrap()),
            (
                "gpg.ssh.allowedSignersFile",
                allowed_signers.to_str().unwrap(),
            ),
        ]);

        keys
    }
}
