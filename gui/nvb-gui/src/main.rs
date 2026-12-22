//! `nvb` with window support: the regular command line plus an egui backend for `Application.Run`.
mod renderer;

fn main() -> std::process::ExitCode {
    nvb_vm::gui::set_backend(renderer::run);
    std::process::ExitCode::from(nvb_cli::run(std::env::args().skip(1).collect()))
}
