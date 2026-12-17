//! Spotting other tools that talk to Logitech mice.
//!
//! Solaar and logiops (`logid`) also change mouse settings. Running one of
//! them next to HeyMouse means the two undo each other's changes, so the
//! service tells the app, which shows a warning. HeyMouse never stops them
//! itself.

use std::fs;

/// The process names to look for, and how to name each to the user.
const KNOWN: [(&str, &str); 2] = [("solaar", "Solaar"), ("logid", "logiops")];

/// Which of the known tools appear among `names` (process names as in
/// `/proc/<pid>/comm`, or the base name of the first argument). Each tool
/// is listed once.
pub fn find<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut found = Vec::new();
    for name in names {
        let base = name.trim().rsplit('/').next().unwrap_or("");
        for (proc_name, label) in KNOWN {
            if base == proc_name && !found.iter().any(|f| f == label) {
                found.push(label.to_string());
            }
        }
    }
    found
}

/// Looks at the running processes. Solaar is a Python script, so for it
/// the first argument after the interpreter is checked too.
pub fn scan() -> Vec<String> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for e in entries.flatten() {
        let p = e.path();
        if !p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
        {
            continue;
        }
        if let Ok(comm) = fs::read_to_string(p.join("comm")) {
            names.push(comm.trim().to_string());
        }
        if let Ok(cmdline) = fs::read(p.join("cmdline")) {
            let args: Vec<&[u8]> = cmdline.split(|b| *b == 0).take(2).collect();
            for a in args {
                if let Ok(s) = std::str::from_utf8(a) {
                    names.push(s.to_string());
                }
            }
        }
    }
    find(names.iter().map(String::as_str))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_tool_once() {
        assert_eq!(
            find([
                "bash",
                "/usr/bin/python3",
                "/usr/bin/solaar",
                "solaar",
                "logid"
            ]),
            vec!["Solaar".to_string(), "logiops".to_string()]
        );
        assert!(find(["solaar-helper", "mylogid", "heymoused"]).is_empty());
    }
}
