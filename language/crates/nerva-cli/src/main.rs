mod bundle;
mod solution;
mod commands;
mod ir;
mod load;
mod output;
mod project;
mod registry;
mod rust_toolchain;
mod transpile;
mod toolchain;
mod watch;

fn main() {
    if let Some(code) = bundle::run_embedded() {
        std::process::exit(code);
    }
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = toolchain::launch(&mut args) {
        std::process::exit(code);
    }
    std::process::exit(commands::run(args));
}
