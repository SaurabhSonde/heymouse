//! HeyMouse background service.
//!
//! Runs as the logged-in user (never as root), owns the connection to the
//! mouse and applies the user's settings. The settings app and the desktop
//! bridges will only talk to it over D-Bus (#11).
//!
//! For now it runs in the foreground: `cargo run -p heymoused`. It reads
//! the settings file, sends the settings to every mouse it finds, and sends
//! them again whenever a mouse comes back (wakes up, switches back to this
//! computer, reconnects) or the file changes.
//!
//! Options:
//! - `--config PATH`: use another settings file.
//! - `--once`: apply once and exit.

mod apply;
mod link;

use std::path::PathBuf;
use std::process::ExitCode;

#[cfg(target_os = "linux")]
mod service;

fn usage() -> ExitCode {
    eprintln!("usage: heymoused [--config PATH] [--once]");
    ExitCode::from(2)
}

/// Parsed command line.
#[derive(Debug, PartialEq, Eq)]
struct Options {
    config: Option<PathBuf>,
    once: bool,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Option<Options> {
    let mut opts = Options {
        config: None,
        once: false,
    };
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" => opts.config = Some(PathBuf::from(args.next()?)),
            "--once" => opts.once = true,
            _ => return None,
        }
    }
    Some(opts)
}

fn main() -> ExitCode {
    let Some(opts) = parse_args(std::env::args().skip(1)) else {
        return usage();
    };
    let Some(path) = opts.config.or_else(heymouse_config::default_path) else {
        eprintln!(
            "can't tell where the settings file goes: neither XDG_CONFIG_HOME nor HOME is set"
        );
        return ExitCode::FAILURE;
    };
    run(path, opts.once)
}

#[cfg(target_os = "linux")]
fn run(path: PathBuf, once: bool) -> ExitCode {
    service::run(path, once)
}

#[cfg(not(target_os = "linux"))]
fn run(_path: PathBuf, _once: bool) -> ExitCode {
    eprintln!("heymoused only works on Linux");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Option<Options> {
        parse_args(s.split_whitespace().map(String::from))
    }

    #[test]
    fn args() {
        assert_eq!(
            p(""),
            Some(Options {
                config: None,
                once: false
            })
        );
        assert_eq!(
            p("--config /tmp/x.toml --once"),
            Some(Options {
                config: Some("/tmp/x.toml".into()),
                once: true
            })
        );
        assert_eq!(p("--config"), None);
        assert_eq!(p("--nope"), None);
    }
}
