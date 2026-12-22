fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(nvb_cli::run(std::env::args().skip(1).collect()))
}
