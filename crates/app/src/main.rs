fn main() -> std::io::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("bridge") => {
            let input = std::io::BufReader::new(std::io::stdin());
            buildframe_bridge::run(input, std::io::stdout(), &buildframe_core::home())
        }
        _ => {
            eprintln!("bframe bridge");
            Ok(())
        }
    }
}
