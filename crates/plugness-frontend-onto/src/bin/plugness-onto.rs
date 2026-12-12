fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(plugness_frontend_onto::cli::run(&args));
}
