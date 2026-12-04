use std::{env, path::PathBuf};

fn main() {
    // Cargo puts the final executable in the profile directory above build/<crate>/out.
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let profile_dir = out.ancestors().nth(3).unwrap();
    println!(
        "cargo:rustc-env=U2AC_CARGO_PROFILE_DIR={}",
        profile_dir.display()
    );
}
