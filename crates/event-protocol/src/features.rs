use crate::socket::{parent_dir, private_dir_ok, private_socket_ok};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions, Permissions},
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};

const FILE_NAME: &str = "features.json";
const SCHEMA_VERSION: u8 = 1;
const MAX_BYTES: u64 = 1024;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HookFeatures {
    pub prompt_topics: bool,
    pub shell_kinds: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FeaturesFile {
    schema_version: u8,
    prompt_topics: bool,
    shell_kinds: bool,
}

pub fn read_features(socket: &Path) -> HookFeatures {
    if !private_socket_ok(socket) {
        return HookFeatures::default();
    }
    read_private_file(&parent_dir(socket).join(FILE_NAME)).unwrap_or_default()
}

fn read_private_file(path: &Path) -> Option<HookFeatures> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file()
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o7777 != 0o600
        || meta.len() > MAX_BYTES
    {
        return None;
    }
    let mut bytes = Vec::new();
    (&mut file).take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    if file.metadata().ok()?.len() != bytes.len() as u64
        || bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{')
    {
        return None;
    }
    let flags: FeaturesFile = serde_json::from_slice(&bytes).ok()?;
    (flags.schema_version == SCHEMA_VERSION).then_some(HookFeatures {
        prompt_topics: flags.prompt_topics,
        shell_kinds: flags.shell_kinds,
    })
}

pub fn write_features(socket: &Path, flags: HookFeatures) -> io::Result<()> {
    write_features_checked(socket, flags, || Ok(()))
}

/// Recheck the listener's identity just before publishing the prepared file.
pub fn write_features_checked(
    socket: &Path,
    flags: HookFeatures,
    check_owner: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let dir = parent_dir(socket);
    if !private_dir_ok(dir) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let temp = dir.join(format!(".features-{}.tmp", uuid::Uuid::new_v4()));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let result = (|| {
        // Ensure exact permissions even under a restrictive umask.
        file.set_permissions(Permissions::from_mode(0o600))?;
        serde_json::to_writer(
            &file,
            &FeaturesFile {
                schema_version: SCHEMA_VERSION,
                prompt_topics: flags.prompt_topics,
                shell_kinds: flags.shell_kinds,
            },
        )?;
        file.sync_all()?;
        check_owner()?;
        fs::rename(&temp, dir.join(FILE_NAME))
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::socket::bind;
    use std::{
        ffi::CString,
        fs::{self, DirBuilder, Permissions},
        os::unix::{
            ffi::OsStrExt,
            fs::{chown, symlink, DirBuilderExt, PermissionsExt},
        },
        path::PathBuf,
        sync::mpsc,
        time::Duration,
    };

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            // Keep the socket path under macOS's 104-byte sun_path limit ($TMPDIR is long there).
            let id = uuid::Uuid::new_v4().simple().to_string();
            let dir = std::env::temp_dir().join(format!("u2f-{}", &id[..12]));
            DirBuilder::new().mode(0o700).create(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const ON: HookFeatures = HookFeatures {
        prompt_topics: true,
        shell_kinds: true,
    };
    const VALID: &str = r#"{"schema_version":1,"prompt_topics":true,"shell_kinds":true}"#;

    #[test]
    fn unsafe_flag_file_is_off() {
        let dir = Fixture::new();
        let socket = dir.0.join("ingress.sock");
        let path = dir.0.join("features.json");
        let put = |bytes: &str| {
            fs::write(&path, bytes).unwrap();
            fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();
        };
        put(VALID);
        assert_eq!(read_features(&socket), HookFeatures::default());
        let _listener = bind(&socket).unwrap();
        assert_eq!(read_features(&socket), ON);
        fs::set_permissions(&path, Permissions::from_mode(0o640)).unwrap();
        assert_eq!(read_features(&socket), HookFeatures::default());
        if unsafe { libc::geteuid() } == 0 {
            put(VALID);
            chown(&path, Some(65534), None).unwrap();
            assert_eq!(read_features(&socket), HookFeatures::default());
        }
        fs::remove_file(&path).unwrap();
        assert_eq!(read_features(&socket), HookFeatures::default());
        for invalid in [
            "invalid",
            r#"[1,true,true]"#,
            r#"{"schema_version":2,"prompt_topics":true,"shell_kinds":true}"#,
            r#"{"schema_version":1,"prompt_topics":true}"#,
            r#"{"schema_version":1,"prompt_topics":1,"shell_kinds":true}"#,
            r#"{"schema_version":1,"prompt_topics":true,"shell_kinds":true,"other":false}"#,
            r#"{"schema_version":1,"prompt_topics":true,"shell_kinds":true,"shell_kinds":false}"#,
            &(VALID.to_owned() + &" ".repeat(1024 - VALID.len() + 1)),
        ] {
            put(invalid);
            assert_eq!(read_features(&socket), HookFeatures::default());
        }
        put(&(VALID.to_owned() + &" ".repeat(1024 - VALID.len())));
        assert_eq!(read_features(&socket), ON);
        let target = dir.0.join("target");
        fs::rename(&path, &target).unwrap();
        symlink(&target, &path).unwrap();
        assert_eq!(read_features(&socket), HookFeatures::default());
        fs::remove_file(&path).unwrap();
        let fifo = CString::new(path.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_features(&socket));
        });
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(1)).unwrap(),
            HookFeatures::default()
        );
    }

    #[test]
    fn writes_private_flags_and_cleans_up_failed_replacement() {
        let dir = Fixture::new();
        let socket = dir.0.join("ingress.sock");
        let path = dir.0.join("features.json");
        fs::set_permissions(&dir.0, Permissions::from_mode(0o755)).unwrap();
        assert!(write_features(&socket, ON).is_err());
        assert!(!path.exists());
        fs::set_permissions(&dir.0, Permissions::from_mode(0o700)).unwrap();
        write_features(&socket, ON).unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o7777,
            0o600
        );
        let _listener = bind(&socket).unwrap();
        assert_eq!(read_features(&socket), ON);
        write_features(&socket, HookFeatures::default()).unwrap();
        assert_eq!(read_features(&socket), HookFeatures::default());
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap(),
            serde_json::json!({"schema_version": 1, "prompt_topics": false, "shell_kinds": false})
        );
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(write_features(&socket, ON).is_err());
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    }
}
