use std::{
    io::{self, IsTerminal, Write},
    process::ExitCode,
};
use u2ac_setup::{
    install::{self, Action, Options},
    status,
};

fn confirm() -> bool {
    print!("Tiếp tục? [y/N] ");
    let _ = io::stdout().flush();
    if !io::stdin().is_terminal() {
        println!();
        return false;
    }
    let mut answer = String::new();
    io::stdin().read_line(&mut answer).is_ok() && answer.trim().eq_ignore_ascii_case("y")
}

fn change(action: Action, yes: bool) -> ExitCode {
    print!("{}", install::plan(action));
    let opts = Options {
        confirmed: yes || confirm(),
    };
    let report = match action {
        Action::Install => install::install(opts),
        Action::Uninstall => install::uninstall(opts),
    };
    for message in report.messages {
        println!("{message}");
    }
    if let Some(status) = report.status {
        print!("{status}");
    }
    if report.success {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn usage() {
    eprintln!("Cách dùng: u2ac-setup install [--yes] | uninstall [--yes] | status [--json]");
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let verb = args.first().and_then(|arg| arg.to_str());
    let flag = args.get(1).and_then(|arg| arg.to_str());
    match (verb, flag, args.len()) {
        (Some("install"), None, 1) => change(Action::Install, false),
        (Some("install"), Some("--yes"), 2) => change(Action::Install, true),
        (Some("uninstall"), None, 1) => change(Action::Uninstall, false),
        (Some("uninstall"), Some("--yes"), 2) => change(Action::Uninstall, true),
        (Some("status"), None, 1) => {
            let report = status::status_with_companion(|companion| {
                print!("{companion}");
                let _ = io::stdout().flush();
            });
            print!("{}", report.providers_display());
            ExitCode::SUCCESS
        }
        (Some("status"), Some("--json"), 2) => {
            if let Ok(json) = serde_json::to_string(&status::status()) {
                println!("{json}");
                ExitCode::SUCCESS
            } else {
                eprintln!("Không thể xuất trạng thái dưới dạng JSON.");
                ExitCode::from(1)
            }
        }
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}
