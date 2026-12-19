//! `ojbs-replay` entry point. All work is in the library so tests can call
//! [`ojbs_replay::cli::execute`] without spawning a process.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(ojbs_replay::cli::run(&args));
}
