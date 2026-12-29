#[path = "../cli.rs"]
mod cli;
#[path = "../perf.rs"]
mod perf;

fn main() -> std::process::ExitCode {
    cli::run()
}
