fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        std::process::exit(plugness_frontend_onto::cli::run(&args));
    }
    let frontend = plugness_frontend_onto::operations::Frontend::new()?;
    let mut server = plugness_frontend_onto::protocol::Server::new(frontend);
    plugness_frontend_onto::protocol::serve(
        std::io::stdin().lock(),
        std::io::stdout().lock(),
        &mut server,
    )
}
