//! App icons for the add list: a launcher's `Icon` key turned into a small
//! `data:` URL the window's content policy allows (`img-src data:`).
//!
//! An `Icon` is a file path or a name looked up in icon themes, as the
//! freedesktop icon theme spec has it: the user's theme, the themes it
//! inherits, then `hicolor`, then the `pixmaps` folders. Only PNG and SVG
//! are used, since the web view draws those. Themes are read once, only
//! their app icon folders, and every answer is kept, so a list of a few
//! hundred apps costs one lookup each.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// A bigger file isn't worth sending for a 32px tile.
const MAX_BYTES: u64 = 512 * 1024;

/// The size the tile is drawn at on a 2x screen.
const WANT_PX: u32 = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    path: PathBuf,
    /// Lower is better.
    score: u32,
}

/// How well an icon of `px` pixels, or a scalable one, fits the tile.
fn score(px: Option<u32>, svg: bool) -> u32 {
    match px {
        _ if svg => 0,
        None => 0,
        Some(px) if px >= WANT_PX => px - WANT_PX,
        Some(px) => (WANT_PX - px) * 2 + 1,
    }
}

/// One folder of a theme, from its `index.theme`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Dir {
    path: String,
    /// Pixels, `None` for scalable.
    px: Option<u32>,
}

/// The app icon folders and parents a theme's `index.theme` lists.
fn parse_index(text: &str) -> (Vec<Dir>, Vec<String>) {
    let mut listed: Vec<String> = Vec::new();
    let mut inherits = Vec::new();
    let mut groups: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut group = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(g) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            group = g.to_string();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if group == "Icon Theme" {
            match k {
                "Directories" | "ScaledDirectories" => listed.extend(
                    v.split(',')
                        .map(str::trim)
                        .filter(|d| !d.is_empty())
                        .map(String::from),
                ),
                "Inherits" => inherits.extend(
                    v.split(',')
                        .map(str::trim)
                        .filter(|d| !d.is_empty())
                        .map(String::from),
                ),
                _ => {}
            }
        } else {
            groups
                .entry(group.clone())
                .or_default()
                .insert(k.to_string(), v.to_string());
        }
    }
    let mut seen = HashSet::new();
    let dirs = listed
        .into_iter()
        .filter(|d| seen.insert(d.clone()))
        .filter_map(|d| {
            let g = groups.get(&d);
            let get = |k: &str| g.and_then(|g| g.get(k)).map(String::as_str);
            let apps = match get("Context") {
                Some(c) => c == "Applications",
                None => d.contains("app"),
            };
            if !apps || d.contains("symbolic") {
                return None;
            }
            let size: u32 = get("Size")?.parse().ok()?;
            let scale: u32 = get("Scale").and_then(|s| s.parse().ok()).unwrap_or(1);
            let scalable = get("Type") == Some("Scalable");
            Some(Dir {
                px: (!scalable).then_some(size * scale.max(1)),
                path: d,
            })
        })
        .collect();
    (dirs, inherits)
}

/// Pixels from a folder name like `48x48`, `48x48@2x`, `48` or `scalable`.
fn px_from_name(name: &str) -> Option<Option<u32>> {
    if name == "scalable" {
        return Some(None);
    }
    let (size, scale) = match name.split_once('@') {
        Some((s, k)) => (s, k.trim_end_matches('x').parse::<u32>().ok()?),
        None => (name, 1),
    };
    let first = size.split('x').next()?;
    Some(Some(first.parse::<u32>().ok()? * scale))
}

/// A theme's app icon folders when it has no `index.theme`: any folder two
/// levels down with `apps` in one level and a size in the other, as in
/// `48x48/apps` or `apps/48`.
fn guess_dirs(root: &Path) -> Vec<Dir> {
    let mut out = Vec::new();
    let names = |p: &Path| -> Vec<String> {
        std::fs::read_dir(p)
            .map(|r| {
                r.flatten()
                    .filter(|e| e.path().is_dir())
                    .filter_map(|e| e.file_name().to_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    for a in names(root) {
        for b in names(&root.join(&a)) {
            let px = if b.contains("app") {
                px_from_name(&a)
            } else if a.contains("app") {
                px_from_name(&b)
            } else {
                None
            };
            if let Some(px) = px {
                out.push(Dir {
                    path: format!("{a}/{b}"),
                    px,
                });
            }
        }
    }
    out
}

/// Every app icon of one theme, by name, with the best file for each.
type Theme = HashMap<String, Found>;

fn index_theme(bases: &[PathBuf], name: &str) -> (Theme, Vec<String>) {
    let roots: Vec<PathBuf> = bases
        .iter()
        .map(|b| b.join(name))
        .filter(|r| r.is_dir())
        .collect();
    let index = roots
        .iter()
        .find_map(|r| std::fs::read_to_string(r.join("index.theme")).ok());
    let (dirs, inherits) = match index {
        Some(text) => parse_index(&text),
        None => (
            roots.first().map(|r| guess_dirs(r)).unwrap_or_default(),
            Vec::new(),
        ),
    };
    let mut theme = Theme::new();
    for root in &roots {
        for dir in &dirs {
            let Ok(read) = std::fs::read_dir(root.join(&dir.path)) else {
                continue;
            };
            for f in read.flatten() {
                let file = f.file_name();
                let Some(file) = file.to_str() else {
                    continue;
                };
                let (stem, svg) = if let Some(s) = file.strip_suffix(".svg") {
                    (s, true)
                } else if let Some(s) = file.strip_suffix(".png") {
                    (s, false)
                } else {
                    continue;
                };
                let found = Found {
                    path: f.path(),
                    score: score(dir.px, svg),
                };
                match theme.get(stem) {
                    Some(old) if old.score <= found.score => {}
                    _ => {
                        theme.insert(stem.to_string(), found);
                    }
                }
            }
        }
    }
    (theme, inherits)
}

/// Folders that hold icon themes, most important first.
fn icon_bases() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut out: Vec<PathBuf> = home.iter().map(|h| h.join(".icons")).collect();
    out.extend(data_home.map(|d| d.join("icons")));
    out.extend(
        data_dirs
            .split(':')
            .filter(|d| !d.is_empty())
            .map(|d| Path::new(d).join("icons")),
    );
    if let Some(h) = &home {
        out.push(h.join(".local/share/flatpak/exports/share/icons"));
    }
    out.push("/var/lib/flatpak/exports/share/icons".into());
    let mut seen = HashSet::new();
    out.retain(|p| seen.insert(p.clone()));
    out
}

/// Folders of loose icons, looked in last.
fn pixmap_dirs() -> Vec<PathBuf> {
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut out: Vec<PathBuf> = data_dirs
        .split(':')
        .filter(|d| !d.is_empty())
        .map(|d| Path::new(d).join("pixmaps"))
        .collect();
    out.push("/usr/share/pixmaps".into());
    let mut seen = HashSet::new();
    out.retain(|p| seen.insert(p.clone()));
    out
}

/// The desktop's icon theme, from GNOME's setting when there is one.
fn user_theme() -> Option<String> {
    let out = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "icon-theme"])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let name = String::from_utf8(out.stdout).ok()?;
    let name = name.trim().trim_matches('\'').trim();
    (out.status.success() && !name.is_empty()).then(|| name.to_string())
}

/// The themes to look in, in order, each indexed.
struct Themes {
    themes: Vec<Theme>,
    pixmaps: Vec<PathBuf>,
}

impl Themes {
    fn load(bases: &[PathBuf], first: Option<String>, pixmaps: Vec<PathBuf>) -> Self {
        let mut queue: Vec<String> = first.into_iter().collect();
        let mut done = HashSet::new();
        let mut themes = Vec::new();
        while !queue.is_empty() {
            let name = queue.remove(0);
            if name == "hicolor" || !done.insert(name.clone()) || done.len() > 8 {
                continue;
            }
            let (theme, inherits) = index_theme(bases, &name);
            themes.push(theme);
            // Breadth first, so a theme's own parents come before theirs.
            queue.extend(inherits);
        }
        // hicolor always last, as the spec says.
        themes.push(index_theme(bases, "hicolor").0);
        Themes { themes, pixmaps }
    }

    fn find(&self, key: &str) -> Option<PathBuf> {
        let key = key.trim();
        if key.is_empty() {
            return None;
        }
        if key.starts_with('/') {
            let p = Path::new(key);
            return (p.is_file() && kind_of(p).is_some()).then(|| p.to_path_buf());
        }
        // A name with an extension is an old habit; the spec says to drop it.
        let name = [".png", ".svg", ".xpm"]
            .iter()
            .find_map(|e| key.strip_suffix(e))
            .unwrap_or(key);
        if name.contains('/') {
            return None;
        }
        if let Some(f) = self.themes.iter().find_map(|t| t.get(name)) {
            return Some(f.path.clone());
        }
        self.pixmaps.iter().find_map(|d| {
            ["svg", "png"]
                .iter()
                .map(|e| d.join(format!("{name}.{e}")))
                .find(|p| p.is_file())
        })
    }
}

fn kind_of(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

/// The file as a `data:` URL, if it's a small PNG or SVG that looks like one.
fn read_data_url(path: &Path) -> Option<String> {
    let mime = kind_of(path)?;
    if std::fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let looks_right = match mime {
        "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        _ => {
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_lowercase();
            head.contains("<svg")
        }
    };
    looks_right.then(|| format!("data:{mime};base64,{}", base64(&bytes)))
}

fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(A[(n >> 18) as usize & 63] as char);
        out.push(A[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            A[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            A[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn themes() -> &'static Themes {
    static THEMES: OnceLock<Themes> = OnceLock::new();
    THEMES.get_or_init(|| Themes::load(&icon_bases(), user_theme(), pixmap_dirs()))
}

/// Reads the icon themes ahead of the first icon, so it comes quickly.
pub fn warm() {
    themes();
}

/// The icon for a launcher's `Icon` key, as a `data:` URL, or `None` when
/// there's none the window can draw. Kept once found.
pub fn data_url(key: &str) -> Option<String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().ok()?.get(key) {
        return hit.clone();
    }
    let url = themes().find(key).and_then(|p| read_data_url(&p));
    if let Ok(mut c) = cache.lock() {
        // A few hundred apps at most; this bounds it all the same.
        if c.len() > 2000 {
            c.clear();
        }
        c.insert(key.to_string(), url.clone());
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";
    const SVG: &[u8] = b"<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\"/>";

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("heymouse-icons-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn put(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe, 0x00]), "//4A");
    }

    #[test]
    fn index_theme_lists_app_folders_with_sizes() {
        let (dirs, inherits) = parse_index(
            "[Icon Theme]\nName=Yaru\nInherits=Humanity, hicolor\nDirectories=48x48/apps,48x48@2x/apps,scalable/apps,48x48/mimetypes,scalable/apps-symbolic\n\
             [48x48/apps]\nSize=48\nContext=Applications\nType=Fixed\n\
             [48x48@2x/apps]\nSize=48\nScale=2\nContext=Applications\nType=Fixed\n\
             [scalable/apps]\nSize=128\nContext=Applications\nType=Scalable\n\
             [48x48/mimetypes]\nSize=48\nContext=MimeTypes\n\
             [scalable/apps-symbolic]\nSize=16\nContext=Applications\nType=Scalable\n",
        );
        assert_eq!(inherits, ["Humanity", "hicolor"]);
        assert_eq!(
            dirs,
            [
                Dir {
                    path: "48x48/apps".into(),
                    px: Some(48)
                },
                Dir {
                    path: "48x48@2x/apps".into(),
                    px: Some(96)
                },
                Dir {
                    path: "scalable/apps".into(),
                    px: None
                },
            ]
        );
    }

    #[test]
    fn folder_names_give_sizes() {
        assert_eq!(px_from_name("scalable"), Some(None));
        assert_eq!(px_from_name("48x48"), Some(Some(48)));
        assert_eq!(px_from_name("32x32@2x"), Some(Some(64)));
        assert_eq!(px_from_name("64"), Some(Some(64)));
        assert_eq!(px_from_name("apps"), None);
    }

    #[test]
    fn themes_are_searched_in_order_with_the_best_size() {
        let base = tmp("themes");
        // The user's theme has its own Files icon; hicolor has the rest,
        // in a few sizes, and no index.theme (as in a bare container).
        put(
            &base.join("Mine/index.theme"),
            b"[Icon Theme]\nInherits=hicolor\nDirectories=48x48/apps\n[48x48/apps]\nSize=48\nContext=Applications\n",
        );
        put(&base.join("Mine/48x48/apps/files.png"), PNG);
        put(&base.join("hicolor/16x16/apps/files.png"), PNG);
        put(&base.join("hicolor/16x16/apps/slack.png"), PNG);
        put(&base.join("hicolor/64x64/apps/slack.png"), PNG);
        put(&base.join("hicolor/256x256/apps/slack.png"), PNG);
        put(&base.join("hicolor/scalable/apps/code.svg"), SVG);
        put(&base.join("hicolor/32x32/apps/code.png"), PNG);
        put(&base.join("hicolor/48x48/mimetypes/text.png"), PNG);
        let pix = base.join("pixmaps");
        put(&pix.join("old.png"), PNG);
        let t = Themes::load(
            std::slice::from_ref(&base),
            Some("Mine".into()),
            vec![pix.clone()],
        );
        assert_eq!(
            t.find("files"),
            Some(base.join("Mine/48x48/apps/files.png"))
        );
        assert_eq!(
            t.find("slack"),
            Some(base.join("hicolor/64x64/apps/slack.png"))
        );
        assert_eq!(
            t.find("code.svg"),
            Some(base.join("hicolor/scalable/apps/code.svg"))
        );
        assert_eq!(t.find("text"), None);
        assert_eq!(t.find("old"), Some(pix.join("old.png")));
        assert_eq!(t.find("nothing"), None);
        assert_eq!(t.find("../hicolor/16x16/apps/files"), None);
        let abs = base.join("hicolor/64x64/apps/slack.png");
        assert_eq!(t.find(abs.to_str().unwrap()), Some(abs.clone()));
        assert_eq!(
            read_data_url(&abs).as_deref(),
            Some(format!("data:image/png;base64,{}", base64(PNG)).as_str())
        );
        assert!(read_data_url(&base.join("hicolor/scalable/apps/code.svg"))
            .unwrap()
            .starts_with("data:image/svg+xml;base64,"));
        // A file that only claims to be a PNG isn't sent.
        put(&base.join("fake.png"), b"<html>");
        assert_eq!(read_data_url(&base.join("fake.png")), None);
        std::fs::remove_dir_all(&base).unwrap();
    }
}
