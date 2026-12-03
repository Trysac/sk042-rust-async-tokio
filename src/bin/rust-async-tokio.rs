//! CLI entrypoint for `rust-async-tokio`.

use std::process;

use rust_async_tokio::run_cli;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (code, output) = run_cli(&args);
    if code == 2 {
        eprint!("{output}");
    } else {
        print!("{output}");
    }
    process::exit(code);
}
