//! Command-line entry of the translation benchmark. See `src/bench`.

fn main() {
    if let Err(message) = transtato_lib::bench::cli(std::env::args().skip(1).collect()) {
        eprintln!("error: {message}");
        std::process::exit(1);
    }
}
