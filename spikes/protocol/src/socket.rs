use std::path::PathBuf;
pub fn socket_path() -> PathBuf {
    if let Some(value) = std::env::var_os("U2AC_SOCKET").filter(|v| !v.is_empty()) {
        return value.into();
    }
    if cfg!(target_os = "linux") {
        if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
            return PathBuf::from(dir).join("u2ac/ingress.sock");
        }
    }
    if cfg!(target_os = "macos") {
        if let Some(dir) = std::env::var_os("TMPDIR").filter(|v| !v.is_empty()) {
            return PathBuf::from(dir).join("u2ac/ingress.sock");
        }
    }
    PathBuf::from(format!("/tmp/u2ac-{}/ingress.sock", unsafe {
        libc::getuid()
    }))
}
#[cfg(test)]
mod tests {
    #[test]
    fn path_precedence() {
        let names = ["U2AC_SOCKET", "XDG_RUNTIME_DIR", "TMPDIR"];
        let saved = names.map(std::env::var_os);
        for n in names {
            std::env::remove_var(n);
        }
        assert_eq!(
            super::socket_path(),
            std::path::PathBuf::from(format!("/tmp/u2ac-{}/ingress.sock", unsafe {
                libc::getuid()
            }))
        );
        std::env::set_var("XDG_RUNTIME_DIR", "/run/user/test");
        if cfg!(target_os = "linux") {
            assert_eq!(
                super::socket_path(),
                std::path::PathBuf::from("/run/user/test/u2ac/ingress.sock")
            );
        }
        std::env::set_var("U2AC_SOCKET", "custom.sock");
        assert_eq!(
            super::socket_path(),
            std::path::PathBuf::from("custom.sock")
        );
        for (n, v) in names.into_iter().zip(saved) {
            if let Some(v) = v {
                std::env::set_var(n, v);
            } else {
                std::env::remove_var(n);
            }
        }
    }
}
