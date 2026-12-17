//! Prints the default settings file: `cargo run -p heymouse-config --example print_default`.
fn main() {
    print!("{}", heymouse_config::Config::default().to_toml());
}
