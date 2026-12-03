use std::{path::Path, process::ExitCode};
use u2ac_character_pack::{pack_view, validate_dir};
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 3 || !["validate", "view"].contains(&args[1].as_str()) {
        eprintln!("Cách dùng: u2ac-pack validate|view <thư mục>");
        return ExitCode::FAILURE;
    }
    match validate_dir(Path::new(&args[2])) {
        Ok(pack) => {
            if args[1] == "validate" {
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
