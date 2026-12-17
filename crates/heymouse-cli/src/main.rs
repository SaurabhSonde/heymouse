//! HeyMouse developer tools.

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    match cmd.as_str() {
        "--version" | "-V" => println!("heymouse-cli {}", env!("CARGO_PKG_VERSION")),
        _ => {
            eprintln!("usage: heymouse-cli <command>");
            eprintln!("commands arrive in the next PRs: list, dump");
        }
    }
}
