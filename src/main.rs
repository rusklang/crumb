use std::{
    env, fs,
    io::{self, Read, Write},
    process::ExitCode,
};
fn run() -> Result<(), String> {
    let mut input = None;
    let mut output = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-V" | "--version" => {
                println!("crumb {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-h" | "--help" => {
                println!("Usage: crumb [INPUT.crumb|-] [-o OUTPUT.ll|-]");
                println!("       crumb -V | --version");
                return Ok(());
            }
            "-o" if output.is_none() => output = Some(args.next().ok_or("missing output path")?),
            "-" if input.is_none() => input = Some(arg),
            _ if !arg.starts_with('-') && input.is_none() => input = Some(arg),
            _ => return Err(format!("unexpected argument: {arg}")),
        }
    }
    let path = input.as_deref().unwrap_or("-");
    let mut src = String::new();
    if path == "-" {
        io::stdin()
            .read_to_string(&mut src)
            .map_err(|e| e.to_string())?;
    } else {
        src = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?
    }
    let ll = crumb::compile_detailed(&src).map_err(|errors| {
        errors
            .iter()
            .map(|e| format!("{path}:{}", e.render(&src)))
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    match output.as_deref() {
        Some("-") | None => io::stdout().write_all(ll.as_bytes()),
        Some(path) => fs::write(path, ll),
    }
    .map_err(|e| e.to_string())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
