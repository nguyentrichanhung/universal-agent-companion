use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub struct TestDir(PathBuf);

impl TestDir {
    pub fn new() -> Self {
        // A short, real path also avoids the Unix socket path limit on macOS.
        let output = Command::new("mktemp")
            .args(["-d", "/tmp/u2ac-t6.XXXXXXXX"])
            .output()
            .unwrap();
        assert!(output.status.success());
        Self(
            Path::new(std::str::from_utf8(&output.stdout).unwrap().trim())
                .canonicalize()
                .unwrap(),
        )
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
