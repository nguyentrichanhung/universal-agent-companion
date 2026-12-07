use std::{path::Path, process::ExitCode};
use u2ac_character_pack::{install_pack, pack_view, validate_dir};
fn main() -> ExitCode {
    // Set process-wide permissions before creating any store files or threads.
    #[cfg(unix)]
    unsafe {
        libc::umask(0o077);
    }
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() == 4 && args[1] == "install" {
        return match install_pack(Path::new(&args[2]), Path::new(&args[3])) {
            Ok(pack) => {
                println!(
                    "Đã cài: {} {}",
                    single_line(&pack.name),
                    single_line(&pack.version)
                );
                ExitCode::SUCCESS
            }
            Err(errors) => {
                for error in errors {
                    eprintln!("{}", error.install_message());
                }
                ExitCode::FAILURE
            }
        };
    }
    if args.len() != 3 || !(args[1] == "validate" || args[1] == "view") {
        eprintln!("Cách dùng: u2ac-pack validate|view <thư mục>\n         u2ac-pack install <thư mục> <thư mục characters>");
        return ExitCode::FAILURE;
    }
    match validate_dir(Path::new(&args[2])) {
        Ok(pack) => {
            if args[1] == "validate" {
                for warning in &pack.warnings {
                    eprintln!("{warning}");
                }
                println!(
                    "Hợp lệ: {} {}, {} trạng thái có pose riêng",
                    pack.manifest.name,
                    pack.manifest.version,
                    pack.manifest.states.len()
                );
            } else {
                let view = pack_view(&pack, |p| {
                    p.strip_prefix(&pack.dir).unwrap().to_string_lossy().into()
                });
                println!("{}", serde_json::to_string_pretty(&view).unwrap());
            }
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for error in errors {
                eprintln!("{error}");
            }
            ExitCode::FAILURE
        }
    }
}

fn single_line(text: &str) -> String {
    text.replace(
        |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'),
        " ",
    )
}
