//! OMA-Uninstaller shell: runs package-manager commands, nothing else.
//! Listing and previews need no root. Removal runs only after the user
//! confirms (a dry-run preview by default, or one confirmation when the
//! user chose "remove without preview" -- the safety dry-run still runs
//! internally so companion removals are checked against the system-core
//! block and shown in that confirmation). Execution runs exactly the
//! previewed list (explicit names, no --auto-remove) with a scope guard
//! re-simulated inside the privileged script. All privileged groups of
//! a batch run under ONE pkexec call, so the password is asked at most
//! once.
//! The app never asks for or stores a password itself.

use omauninstaller_core as core;

mod cleaner;
pub use cleaner::{run_clean_due_notify, run_clean_safe};
use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;

#[derive(Serialize, Clone)]
struct SourceInfo {
    source: String,
    available: bool,
    count: usize,
    error: String,
}

#[derive(Serialize, Clone)]
pub(crate) struct ListView {
    pub(crate) packages: Vec<core::Package>,
    pub(crate) sources: Vec<SourceInfo>,
    pub(crate) warnings: Vec<String>,
    /// How long the full listing took (v9 speed work; shown in the UI).
    #[serde(default)]
    pub(crate) elapsed_ms: u64,
}

#[derive(Serialize)]
struct StateView {
    settings: core::Settings,
    data_path: String,
    has_pkexec: bool,
}

#[derive(Serialize)]
struct RemoveResult {
    pub(crate) ok: bool,
    command_text: String,
    output: String,
    verified_gone: bool,
    /// "", "cancelled" (pkexec dismissed), "no-pkexec", "still-there"
    note_key: String,
}

pub(crate) fn data_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x).join("omauninstaller");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/omauninstaller")
}

pub(crate) fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

/// Write a file atomically: temp file in the same directory, fsync,
/// rename over the target. A crash/power loss mid-write can never leave
/// a half-written settings/history/manifest file behind.
pub(crate) fn write_atomic(path: &std::path::Path, text: &str) -> Result<(), String> {
    let dir = path.parent().ok_or("bad path")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(".{}.tmp-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        std::process::id()));
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

pub(crate) fn load_settings() -> core::Settings {
    let text = std::fs::read_to_string(settings_path()).ok();
    let parsed = text.as_deref().and_then(core::parse_settings_resilient);
    if text.is_some() && parsed.is_none() {
        // Not JSON at all: keep the corrupt file for inspection instead
        // of silently overwriting it on the next save.
        let stamp = now_string().replace([' ', ':'], "-").replace("-UTC", "");
        let _ = std::fs::rename(settings_path(),
            data_dir().join(format!("settings.json.corrupt-{stamp}")));
    }
    let mut settings: core::Settings = parsed.unwrap_or_default();
    if !settings.lang_set {
        settings.lang = "ko".into();
    }
    if !settings.manual_default_applied {
        // v6: show only programs I installed, by default (once).
        settings.manual_only = true;
        settings.manual_default_applied = true;
    }
    settings
}

/// True when running inside a Flatpak sandbox. Package managers,
/// pkexec, systemctl etc. do not exist inside the sandbox, so host
/// commands go through `flatpak-spawn --host` (the manifest grants
/// --talk-name=org.freedesktop.Flatpak for exactly this).
pub(crate) fn in_flatpak() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
        || std::env::var_os("FLATPAK_ID").is_some()
}

const HOST_PROGS: &[&str] = &[
    "apt-get", "apt-mark", "apt-cache", "dpkg-query", "dpkg", "pacman",
    "flatpak", "snap", "pkexec", "systemctl", "journalctl", "curl",
    "df", "notify-send", "xdg-open", "find", "rm",
];

static HOST_WHICH_CACHE: std::sync::Mutex<
    Option<std::collections::HashMap<String, bool>>> =
    std::sync::Mutex::new(None);

pub(crate) fn which(prog: &str) -> bool {
    if in_flatpak() {
        if let Ok(guard) = HOST_WHICH_CACHE.lock() {
            if let Some(map) = guard.as_ref() {
                if let Some(&found) = map.get(prog) { return found; }
            }
        }
        let found = Command::new("flatpak-spawn")
            .args(["--host", "/bin/sh", "-c",
                   "command -v -- \"$1\" >/dev/null 2>&1", "sh", prog])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if let Ok(mut guard) = HOST_WHICH_CACHE.lock() {
            guard.get_or_insert_with(Default::default)
                .insert(prog.to_string(), found);
        }
        return found;
    }
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|d| {
                let p = d.join(prog);
                p.is_file()
            })
        })
        .unwrap_or(false)
}

pub(crate) struct CmdOut {
    pub(crate) ok: bool,
    pub(crate) code: i32,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

pub(crate) fn run_cmd(cmd: &[String]) -> Result<CmdOut, String> {
    if cmd.is_empty() {
        return Err("empty command".into());
    }
    // Inside Flatpak, host tools run on the host via flatpak-spawn.
    // The privileged batch (pkexec /bin/sh -c ...) is one such command,
    // so its inner commands already run on the host as root.
    let host_cmd: Vec<String> = if in_flatpak()
        && HOST_PROGS.contains(&cmd[0].as_str()) {
        let mut c = vec!["flatpak-spawn".to_string(), "--host".into(),
                         "env".into(), "LC_ALL=C".into()];
        c.extend(cmd.iter().cloned());
        c
    } else {
        cmd.to_vec()
    };
    let out = Command::new(&host_cmd[0])
        .args(&host_cmd[1..])
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| format!("{}: {e}", cmd[0]))?;
    Ok(CmdOut {
        ok: out.status.success(),
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    })
}

pub(crate) fn run_args(prog: &str, args: &[&str]) -> Result<CmdOut, String> {
    let mut cmd = vec![prog.to_string()];
    cmd.extend(args.iter().map(|s| s.to_string()));
    run_cmd(&cmd)
}

pub(crate) fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let head: String = s.chars().take(max).collect();
        format!("{head}\n…(truncated)")
    }
}

// ---------- listing ----------

// ---------- listing (v9: sources in parallel, result cached) ----------

fn list_apt() -> (SourceInfo, Vec<core::Package>) {
    let info = |available: bool, count: usize, error: String| SourceInfo {
        source: "apt".into(), available, count, error };
    if !which("dpkg-query") { return (info(false, 0, String::new()), Vec::new()); }
    // apt-mark manual/hold lists in parallel with the dpkg query.
    let (manual, holds, dpkg) = std::thread::scope(|sc| {
        let m = sc.spawn(|| run_args("apt-mark", &["showmanual"])
            .map(|o| core::parse_name_set(&o.stdout)).unwrap_or_default());
        let h = sc.spawn(|| run_args("apt-mark", &["showhold"])
            .map(|o| core::parse_name_set(&o.stdout)).unwrap_or_default());
        let d = run_args("dpkg-query", &["-W",
            "-f=${Package}\t${Version}\t${Installed-Size}\t${Priority}\t${Essential}\t${Section}\t${binary:Summary}\t${Architecture}\t${Maintainer}\t${Homepage}\t${db:Status-Abbrev}\n"]);
        (m.join().unwrap_or_default(), h.join().unwrap_or_default(), d)
    });
    match dpkg {
        Ok(o) if o.ok => {
            let pkgs = core::parse_dpkg_v6(&o.stdout, &manual, &holds);
            (info(true, pkgs.len(), String::new()), pkgs)
        }
        Ok(o) => (info(false, 0, truncate(o.stderr.trim(), 300)), Vec::new()),
        Err(e) => (info(false, 0, e), Vec::new()),
    }
}

fn list_simple(source: &str, prog: &str, args: &[&str],
               parse: fn(&str) -> Vec<core::Package>)
    -> (SourceInfo, Vec<core::Package>) {
    let info = |available: bool, count: usize, error: String| SourceInfo {
        source: source.into(), available, count, error };
    if !which(prog) { return (info(false, 0, String::new()), Vec::new()); }
    match run_args(prog, args) {
        Ok(o) if o.ok => {
            let pkgs = parse(&o.stdout);
            (info(true, pkgs.len(), String::new()), pkgs)
        }
        Ok(o) => (info(false, 0, truncate(o.stderr.trim(), 300)), Vec::new()),
        Err(e) => (info(false, 0, e), Vec::new()),
    }
}

fn list_all() -> ListView {
    let t0 = std::time::Instant::now();
    // Every source at once (v8 ran them one after another), plus the
    // desktop-entry scan and the enrich lookups (autoremove simulation,
    // running processes, system warnings) alongside.
    let (apt, pacman, flatpak, snap, desktops, enrich_bits, warnings) =
        std::thread::scope(|sc| {
            let a = sc.spawn(list_apt);
            let pm = sc.spawn(|| list_simple("pacman", "pacman", &["-Qi"],
                core::parse_pacman_qi_v6));
            let fp = sc.spawn(|| list_simple("flatpak", "flatpak",
                &["list", "--app", "--columns=application,name,version,size,origin,installation"],
                core::parse_flatpak));
            let sn = sc.spawn(|| list_simple("snap", "snap", &["list"],
                core::parse_snap));
            let de = sc.spawn(read_desktop_dirs);
            let en = sc.spawn(enrich_lookups);
            let wa = sc.spawn(system_warnings);
            (a.join().unwrap_or_else(|_| list_apt()),
             pm.join().unwrap_or_else(|_| list_simple("pacman", "pacman", &["-Qi"], core::parse_pacman_qi_v6)),
             fp.join().unwrap_or_else(|_| list_simple("flatpak", "flatpak", &["list", "--app"], core::parse_flatpak)),
             sn.join().unwrap_or_else(|_| list_simple("snap", "snap", &["list"], core::parse_snap)),
             de.join().unwrap_or_default(),
             en.join().unwrap_or_default(),
             wa.join().unwrap_or_default())
        });
    let mut packages = Vec::new();
    let mut sources = Vec::new();
    for (info, pkgs) in [apt, pacman, flatpak, snap] {
        sources.push(info);
        packages.extend(pkgs);
    }
    let locals = local_packages(&desktops);
    sources.push(SourceInfo { source: "local".into(), available: true,
        count: locals.len(), error: String::new() });
    packages.extend(locals);
    // Icons: resolve each unique Icon= value once (cached across calls),
    // instead of once per desktop entry per listing.
    let mut icon_by_key: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for d in &desktops {
        if d.entry.icon.is_empty() { continue; }
        let url = resolve_icon_cached(&d.entry.icon);
        if url.is_empty() { continue; }
        for key in [norm_key(&d.stem), norm_key(&d.entry.name),
                    norm_key(&core::exec_program(&d.entry.exec))] {
            if !key.is_empty() {
                icon_by_key.entry(key).or_insert_with(|| url.clone());
            }
        }
    }
    for pkg in packages.iter_mut() {
        if pkg.icon.is_empty() {
            if let Some(url) = icon_by_key.get(&norm_key(&pkg.name))
                .or_else(|| icon_by_key.get(&norm_key(&pkg.display_name)))
            {
                pkg.icon = url.clone();
            }
        }
    }
    enrich_packages(&mut packages, &enrich_bits);
    packages.sort_by(|a, b| {
        a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase())
            .then(a.source.as_str().cmp(b.source.as_str()))
    });
    ListView { packages, sources, warnings,
               elapsed_ms: t0.elapsed().as_millis() as u64 }
}

// The full listing is expensive on a machine with thousands of packages
// (v8 re-ran it for every preview group, 3-4x per executed group, and
// again after removal). Cache it briefly; manual refresh forces a
// re-list, and a removal updates the cache incrementally with the names
// that are gone. The cache EXPIRES (v12 kept it forever: a browser
// installed after the first listing still looked uninstalled, so its
// live profile was offered as a leftover and could be trashed), and
// every destructive path re-lists fresh before acting.
pub(crate) const LIST_CACHE_TTL_SECS: u64 = 30;
static LIST_CACHE: std::sync::Mutex<
    Option<(PathBuf, std::time::Instant, ListView)>> =
    std::sync::Mutex::new(None);

pub(crate) fn cached_list(force: bool) -> ListView {
    let home = home_dir();
    if !force {
        if let Ok(guard) = LIST_CACHE.lock() {
            if let Some((cached_home, at, view)) = guard.as_ref() {
                if *cached_home == home
                    && at.elapsed().as_secs() < LIST_CACHE_TTL_SECS {
                    return view.clone();
                }
            }
        }
    }
    let view = list_all();
    if let Ok(mut guard) = LIST_CACHE.lock() {
        *guard = Some((home, std::time::Instant::now(), view.clone()));
    }
    view
}

/// Fresh listing for destructive paths (execute / cleanup preview):
/// never act on a stale view of what is installed.
pub(crate) fn fresh_list() -> ListView {
    cached_list(true)
}

/// Listing for the execute step right after a preview: the preview
/// just forced a fresh list, so reuse it while it is seconds old
/// instead of paying a second full listing; anything older re-lists.
/// The fingerprint + in-script scope guard still pin the scope.
pub(crate) fn list_for_execute() -> ListView {
    let home = home_dir();
    if let Ok(guard) = LIST_CACHE.lock() {
        if let Some((cached_home, at, view)) = guard.as_ref() {
            if *cached_home == home && at.elapsed().as_secs() < 15 {
                return view.clone();
            }
        }
    }
    fresh_list()
}

/// Drop removed packages from the cache and fix the source counts, so the
/// next preview/list does not need a full re-query.
pub(crate) fn cache_remove(removed: &[(core::Source, String)]) {
    if removed.is_empty() { return; }
    if let Ok(mut guard) = LIST_CACHE.lock() {
        if let Some((_, _, view)) = guard.as_mut() {
            view.packages.retain(|p| !removed.iter()
                .any(|(src, name)| *src == p.source && *name == p.name));
            for info in view.sources.iter_mut() {
                info.count = view.packages.iter()
                    .filter(|p| p.source.as_str() == info.source).count();
            }
        }
    }
}

pub(crate) fn find_package(
    all: &[core::Package],
    source: core::Source,
    name: &str,
) -> Result<core::Package, String> {
    all.iter()
        .find(|p| p.source == source && p.name == name)
        .cloned()
        .ok_or_else(|| format!("package not found (already removed?): {name}"))
}

// ---------- icons + local (OMA / Bufflo) installs ----------

pub(crate) fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

pub(crate) fn norm_key(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn b64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for ch in data.chunks(3) {
        let b = [ch[0], *ch.get(1).unwrap_or(&0), *ch.get(2).unwrap_or(&0)];
        out.push(T[(b[0] >> 2) as usize] as char);
        out.push(T[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if ch.len() > 1 { T[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char } else { '=' });
        out.push(if ch.len() > 2 { T[(b[2] & 63) as usize] as char } else { '=' });
    }
    out
}

fn icon_data_url(path: &std::path::Path) -> String {
    let mime = match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "jpg" | "jpeg" => "image/jpeg",
        "xpm" => return String::new(),
        _ => return String::new(),
    };
    match std::fs::read(path) {
        Ok(bytes) if !bytes.is_empty() && bytes.len() <= 1024 * 1024 => {
            format!("data:{mime};base64,{}", b64(&bytes))
        }
        _ => String::new(),
    }
}

/// Resolve a desktop Icon= value (absolute path or theme name) to a data URL.
fn resolve_icon(icon: &str) -> String {
    if icon.is_empty() {
        return String::new();
    }
    let p = PathBuf::from(icon);
    if p.is_absolute() {
        return icon_data_url(&p);
    }
    let home = home_dir();
    let mut roots = vec![
        home.join(".local/share/icons"),
        home.join(".icons"),
        PathBuf::from("/usr/share/icons"),
        PathBuf::from("/usr/local/share/icons"),
    ];
    // Prefer a mid-size png, then svg, from hicolor-style theme folders.
    for size in ["128x128", "96x96", "64x64", "48x48", "256x256", "512x512", "scalable"] {
        for root in &roots {
            for theme in ["hicolor", "Adwaita", "breeze", "Papirus"] {
                for ext in ["png", "svg"] {
                    let cand = root.join(theme).join(size).join("apps").join(format!("{icon}.{ext}"));
                    if cand.is_file() {
                        let url = icon_data_url(&cand);
                        if !url.is_empty() {
                            return url;
                        }
                    }
                }
            }
        }
    }
    roots.push(PathBuf::from("/usr/share/pixmaps"));
    roots.push(home.join(".local/share/pixmaps"));
    for root in &roots {
        for ext in ["png", "svg"] {
            let cand = root.join(format!("{icon}.{ext}"));
            if cand.is_file() {
                let url = icon_data_url(&cand);
                if !url.is_empty() {
                    return url;
                }
            }
        }
    }
    String::new()
}

// Resolving a theme icon name stats hundreds of candidate paths; cache
// the result per Icon= value for the life of the process (v9 speed).
static ICON_CACHE: std::sync::Mutex<Option<std::collections::HashMap<String, String>>> =
    std::sync::Mutex::new(None);

fn resolve_icon_cached(icon: &str) -> String {
    if icon.is_empty() { return String::new(); }
    if let Ok(guard) = ICON_CACHE.lock() {
        if let Some(map) = guard.as_ref() {
            if let Some(url) = map.get(icon) { return url.clone(); }
        }
    }
    let url = resolve_icon(icon);
    if let Ok(mut guard) = ICON_CACHE.lock() {
        guard.get_or_insert_with(Default::default)
            .insert(icon.to_string(), url.clone());
    }
    url
}

struct DesktopInfo {
    stem: String,
    path: PathBuf,
    entry: core::DesktopEntry,
    local: bool,
}

fn read_desktop_dirs() -> Vec<DesktopInfo> {
    let home = home_dir();
    let dirs: Vec<(PathBuf, bool)> = vec![
        (home.join(".local/share/applications"), true),
        (home.join(".local/share/flatpak/exports/share/applications"), false),
        (PathBuf::from("/var/lib/flatpak/exports/share/applications"), false),
        (PathBuf::from("/usr/share/applications"), false),
        (PathBuf::from("/usr/local/share/applications"), false),
    ];
    let mut out = Vec::new();
    for (dir, local) in dirs {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let path = e.path();
                if path.extension().and_then(|x| x.to_str()) != Some("desktop") {
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(&path) {
                    let entry = core::parse_desktop_entry(&text);
                    if entry.name.is_empty() && entry.exec.is_empty() {
                        continue;
                    }
                    out.push(DesktopInfo {
                        stem: path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string(),
                        path,
                        entry,
                        local,
                    });
                }
            }
        }
    }
    out
}

/// Exact byte size (symlinks are not followed, so no cycles).
/// This is the "space freed" figure shown in previews, so a hardlinked
/// file counts once per tree (deleting two links to one inode frees it
/// once) and a sparse file counts its allocated blocks, not its
/// apparent length (a 50MB sparse cache file frees ~0). Small files
/// keep their apparent length: allocated blocks would inflate a folder
/// of tiny files several-fold.
pub(crate) fn dir_size_bytes(path: &std::path::Path, depth: u32) -> u64 {
    fn walk(
        path: &std::path::Path,
        depth: u32,
        seen: &mut std::collections::HashSet<(u64, u64)>,
    ) -> u64 {
        if depth > 64 {
            return 0;
        }
        match std::fs::symlink_metadata(path) {
            Ok(m) if m.is_file() => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    if m.nlink() > 1 && !seen.insert((m.dev(), m.ino())) {
                        return 0;
                    }
                    let allocated = m.blocks().saturating_mul(512);
                    if allocated < m.len() {
                        return allocated;
                    }
                }
                m.len()
            }
            Ok(m) if m.is_dir() => std::fs::read_dir(path)
                .map(|rd| {
                    rd.flatten()
                        .map(|e| walk(&e.path(), depth + 1, seen))
                        .sum()
                })
                .unwrap_or(0),
            _ => 0,
        }
    }
    walk(path, depth, &mut std::collections::HashSet::new())
}

/// Size in KB, rounded UP from the exact byte total. Flooring per file
/// (the old way) made a cache of 2000 small files measure 0 KB and
/// under-reported every folder full of small files.
pub(crate) fn dir_size_kb(path: &std::path::Path, _depth: u32) -> u64 {
    dir_size_bytes(path, 0).div_ceil(1024)
}

// Recursive folder sizes (browser profiles, caches, local apps) are the
// slowest part of listing/cleanup on a real machine. Cache per path,
// keyed by the top folder's mtime+length so a changed folder re-measures.
static DIR_SIZE_CACHE: std::sync::Mutex<
    Option<std::collections::HashMap<PathBuf, (u64, u64, u64)>>> =
    std::sync::Mutex::new(None);

pub(crate) fn dir_size_kb_cached(path: &std::path::Path) -> u64 {
    let (mtime, len) = match std::fs::symlink_metadata(path) {
        Ok(m) => (m.modified().ok()
                      .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                      .map(|d| d.as_secs()).unwrap_or(0),
                  m.len()),
        Err(_) => return 0,
    };
    if let Ok(guard) = DIR_SIZE_CACHE.lock() {
        if let Some(map) = guard.as_ref() {
            if let Some(&(m, l, kb)) = map.get(path) {
                if m == mtime && l == len { return kb; }
            }
        }
    }
    let kb = dir_size_kb(path, 0);
    if let Ok(mut guard) = DIR_SIZE_CACHE.lock() {
        guard.get_or_insert_with(Default::default)
            .insert(path.to_path_buf(), (mtime, len, kb));
    }
    kb
}

/// True when a package (any source) is OMA-Uninstaller itself: by name,
/// display name, install path or desktop file. Local installs had no
/// protected_reason at all in v12, so the running app could remove
/// itself and purge its settings + restore points.
pub(crate) fn is_self_package(pkg: &core::Package) -> bool {
    core::is_self_name(&pkg.name)
        || core::is_self_name(&pkg.display_name)
        || core::is_self_name(
            std::path::Path::new(&pkg.install_path)
                .file_name().and_then(|n| n.to_str()).unwrap_or(""))
        || pkg.install_path.split('/').any(core::is_self_name)
        || core::is_self_name(
            std::path::Path::new(&pkg.desktop_path)
                .file_stem().and_then(|n| n.to_str()).unwrap_or(""))
}

/// Home paths that must never be trashed/deleted by any path in this
/// app: the app's own data dir (settings, history, restore points) and
/// anything containing it, the running executable and anything
/// containing it, and the top-level data bases themselves.
pub(crate) fn is_protected_home_path(path: &std::path::Path) -> bool {
    let home = home_dir();
    if path == home { return true; }
    for base in [".config", ".local", ".local/share", ".cache",
                 ".local/state", ".var", ".var/app", "snap", ".mozilla",
                 ".local/share/Trash", ".local/share/applications",
                 ".config/autostart", ".config/systemd"] {
        if path == home.join(base) { return true; }
    }
    let data = data_dir();
    if path == data || path.starts_with(&data) || data.starts_with(path) {
        return true;
    }
    if let Ok(exe) = std::env::current_exe() {
        // Only when the exe lives under this home (local install);
        // in tests the exe is elsewhere and must not protect temp homes.
        if exe.starts_with(&home)
            && (path == exe || exe.starts_with(path)) {
            return true;
        }
    }
    false
}

/// Local installs: ~/.local desktop entries whose program lives under $HOME
/// (Studio .deb-to-~/.local installs, AppImages), plus OMA/Bufflo AppImages
/// in ~/Applications and app folders in ~/.local/opt without a desktop file.
fn local_packages(desktops: &[DesktopInfo]) -> Vec<core::Package> {
    let home = home_dir();
    let mut out: Vec<core::Package> = Vec::new();
    let mut seen_exec: Vec<String> = Vec::new();
    for d in desktops.iter().filter(|d| d.local) {
        let prog = core::exec_program(&d.entry.exec);
        let prog_path = if prog.starts_with("~/") {
            home.join(&prog[2..])
        } else {
            PathBuf::from(&prog)
        };
        let under_home = prog_path.starts_with(&home);
        let oma_bufflo = core::is_oma_bufflo(&d.stem, &d.entry.name)
            || core::is_oma_bufflo(&prog, "");
        // Only home installs can be removed here; a local shortcut to a
        // system program is not an uninstallable local install.
        if !under_home && !oma_bufflo {
            continue;
        }
        if !under_home {
            continue;
        }
        seen_exec.push(prog_path.display().to_string());
        let size = dir_size_kb_cached(&prog_path);
        out.push(core::Package {
            id: format!("local:{}", d.stem),
            source: core::Source::Local,
            name: d.stem.clone(),
            display_name: if d.entry.name.is_empty() { d.stem.clone() } else { d.entry.name.clone() },
            version: String::new(),
            size_kb: if size > 0 { Some(size) } else { None },
            description: d.entry.comment.clone(),
            manual: true,
            essential: false,
            priority: String::new(),
            scope: if oma_bufflo { "oma-bufflo".into() } else { "local".into() },
            protected_reason: if core::is_self_name(&d.stem)
                || core::is_self_name(&d.entry.name)
                || prog_path.components().any(|c|
                    core::is_self_name(&c.as_os_str().to_string_lossy()))
                { "self".into() } else { String::new() },
            warn_reason: String::new(),
            icon: resolve_icon_cached(&d.entry.icon),
            install_path: prog_path.display().to_string(),
            desktop_path: d.path.display().to_string(),
            install_date: file_date(&prog_path), arch: String::new(), maintainer: String::new(),
            homepage: String::new(), section: String::new(), running: false, orphan: false,
            residual: false, hold: false, update_available: false, duplicate: false,
            data_paths: Vec::new(), data_size_kb: 0,
        });
    }
    // AppImages / app folders with no desktop entry (OMA/Bufflo only).
    let mut extra: Vec<PathBuf> = Vec::new();
    for dir in [home.join("Applications"), home.join(".local/opt")] {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                if core::is_oma_bufflo(&name, "")
                    && !seen_exec.iter().any(|x| x.starts_with(&p.display().to_string()))
                    && !out.iter().any(|pk| pk.install_path.starts_with(&p.display().to_string()))
                {
                    extra.push(p);
                }
            }
        }
    }
    for p in extra {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("app").to_string();
        let size = dir_size_kb_cached(&p);
        out.push(core::Package {
            id: format!("local:{stem}"),
            source: core::Source::Local,
            name: stem.clone(),
            display_name: stem.clone(),
            version: String::new(),
            size_kb: if size > 0 { Some(size) } else { None },
            description: String::new(),
            manual: true,
            essential: false,
            priority: String::new(),
            scope: "oma-bufflo".into(),
            protected_reason: if core::is_self_name(&stem)
                || p.components().any(|c|
                    core::is_self_name(&c.as_os_str().to_string_lossy()))
                { "self".into() } else { String::new() },
            warn_reason: String::new(),
            icon: String::new(),
            install_path: p.display().to_string(),
            desktop_path: String::new(),
            install_date: file_date(&p), arch: String::new(), maintainer: String::new(),
            homepage: String::new(), section: String::new(), running: false, orphan: false,
            residual: false, hold: false, update_available: false, duplicate: false,
            data_paths: Vec::new(), data_size_kb: 0,
        });
    }
    out
}

/// Exact files a local removal deletes. Everything must stay under $HOME.
fn local_removal_paths(pkg: &core::Package, purge: bool) -> Vec<PathBuf> {
    if is_self_package(pkg) {
        return Vec::new();
    }
    let home = home_dir();
    let mut paths: Vec<PathBuf> = Vec::new();
    let push = |p: PathBuf, paths: &mut Vec<PathBuf>| {
        if p.starts_with(&home) && p != home && p.exists()
            && !is_protected_home_path(&p) && !paths.contains(&p) {
            paths.push(p);
        }
    };
    if !pkg.desktop_path.is_empty() {
        push(PathBuf::from(&pkg.desktop_path), &mut paths);
    }
    if !pkg.install_path.is_empty() {
        let install = PathBuf::from(&pkg.install_path);
        // ~/.local/opt/<app>/... -> remove the whole <app> folder.
        let opt = home.join(".local/opt");
        let target = if install.starts_with(&opt) {
            install
                .strip_prefix(&opt)
                .ok()
                .and_then(|rel| rel.components().next())
                .map(|c| opt.join(c.as_os_str()))
                .unwrap_or(install.clone())
        } else {
            install
        };
        push(target, &mut paths);
    }
    if purge {
        for p in data_paths_for(pkg) {
            push(p, &mut paths);
        }
    }
    paths
}

// ---------- preview ----------

/// The program's own data/settings folders in the user's home.
/// Flatpak/Snap data is removed by their own --delete-data/--purge flag;
/// apt/pacman/local folders are listed in the preview and, only when the
/// "delete data & settings too" option is on, moved to the trash after a
/// successful removal (recoverable, never permanently deleted here).
pub(crate) fn data_paths_for(pkg: &core::Package) -> Vec<PathBuf> {
    data_paths_for_in(pkg, None)
}

/// Existing top-level entries of the home data bases, read once. Checking
/// candidates against this set avoids ~10 stat() calls per package
/// (4500 packages -> tens of thousands of stats in v8 enrich).
fn home_data_entries() -> std::collections::HashSet<PathBuf> {
    let home = home_dir();
    let mut set = std::collections::HashSet::new();
    for base in [home.join(".config"), home.join(".local/share"),
                 home.join(".cache"), home.join(".local/state"),
                 home.join(".var/app"), home.join("snap")] {
        if let Ok(rd) = std::fs::read_dir(&base) {
            for e in rd.flatten() { set.insert(e.path()); }
        }
    }
    set
}

fn data_paths_for_in(pkg: &core::Package,
                     existing: Option<&std::collections::HashSet<PathBuf>>)
    -> Vec<PathBuf> {
    if is_self_package(pkg) {
        return Vec::new();
    }
    let home = home_dir();
    let mut out = Vec::new();
    match pkg.source {
        core::Source::Flatpak => out.push(home.join(".var/app").join(&pkg.name)),
        core::Source::Snap => out.push(home.join("snap").join(&pkg.name)),
        core::Source::Apt | core::Source::Pacman | core::Source::Local => {
            let cands = core::data_folder_candidates(&pkg.name, &pkg.display_name);
            for base in [home.join(".config"), home.join(".local/share"),
                         home.join(".cache"), home.join(".local/state")] {
                for cand in &cands {
                    out.push(base.join(cand));
                }
            }
            // Browsers keep profiles in places name-matching misses
            // (~/.mozilla/firefox, ~/.config/BraveSoftware/Brave-Browser).
            if let Some(spec) = core::browser_for_package(&pkg.name, &pkg.display_name) {
                for rel in core::browser_purge_paths(spec, &pkg.name) {
                    out.push(home.join(rel));
                }
            }
        }
    }
    let bases = [home.join(".config"), home.join(".local/share"),
                 home.join(".cache"), home.join(".local/state"),
                 home.join(".var/app"), home.join("snap")];
    out.retain(|p| {
        if !p.starts_with(&home) || *p == home { return false; }
        if is_protected_home_path(p) { return false; }
        match existing {
            // Direct children of a data base are decided by the set alone
            // (no stat); nested browser paths still get one stat.
            Some(set) => set.contains(p)
                || !p.parent().map(|par| bases.iter().any(|b| b == par))
                        .unwrap_or(false) && p.exists(),
            None => p.exists(),
        }
    });
    out.sort(); out.dedup();
    out
}

fn build_preview(source: core::Source, name: &str, include_deps: bool, purge: bool)
    -> Result<core::Preview, String> {
    build_preview_multi(source, &[name.to_string()], include_deps, purge, false)
}

/// `skip_dry_run` (v9 "remove without preview"): the preview SCREEN is
/// skipped and the user goes straight to one confirmation, but the
/// safety dry-run still runs internally (v13). In v12 it did not run at
/// all, so companion removals were never checked: removing a program
/// whose dependencies pulled in systemd (or any system core) was not
/// blocked. Now the confirmation lists every package that will go,
/// companions included, and a protected companion blocks execution.
fn build_preview_multi(source: core::Source, names: &[String], include_deps: bool,
                       purge: bool, skip_dry_run: bool)
    -> Result<core::Preview, String> {
    if names.is_empty() { return Err("no package selected".into()); }
    for n in names { core::validate_package_name(source, n)?; }
    // Cached listing (v8 re-listed everything for every group); if a name
    // is missing the cache may be stale, so refresh once and retry.
    let mut view = cached_list(false);
    if names.iter().any(|n| find_package(&view.packages, source, n).is_err()) {
        view = cached_list(true);
    }
    let selected: Vec<core::Package> = names.iter()
        .map(|n| find_package(&view.packages, source, n)).collect::<Result<_, _>>()?;
    // Excluded / protected selections are blocked, never silently dropped.
    let settings = load_settings();
    let mut blocked: Vec<String> = selected.iter()
        .filter(|p| !p.protected_reason.is_empty()
            || is_self_package(p)
            || !core::protected_reason(source, &p.name, p.essential, &p.priority).is_empty()
            || settings.excluded.contains(&p.id))
        .map(|p| p.name.clone()).collect();

    if source == core::Source::Local {
        let mut paths: Vec<PathBuf> = Vec::new();
        for pkg in &selected {
            for p in local_removal_paths(pkg, purge) {
                if !paths.contains(&p) { paths.push(p); }
            }
        }
        let removes: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
        let detail: Vec<core::RemoveItem> = paths.iter().map(|p| core::RemoveItem {
            name: p.display().to_string(), size_kb: Some(dir_size_kb_cached(p)),
        }).collect();
        let frees: u64 = detail.iter().filter_map(|d| d.size_kb).sum();
        let data_paths: Vec<String> = if purge {
            let mut v: Vec<String> = selected.iter()
                .flat_map(|pkg| data_paths_for(pkg))
                .map(|p| p.display().to_string()).collect();
            v.sort(); v.dedup(); v
        } else { Vec::new() };
        let data_size: u64 = data_paths.iter()
            .map(|p| dir_size_kb_cached(std::path::Path::new(p))).sum();
        let command_text = format!("delete files:
{}", removes.join("
"));
        let warnings: Vec<String> = if selected.iter().any(|p| p.running) { vec!["running".into()] } else { Vec::new() };
        return Ok(core::Preview {
            source, name: names[0].clone(), names: names.to_vec(),
            command: removes.clone(), command_text: command_text.clone(),
            removes: removes.clone(), blocked: blocked.clone(), warnings,
            can_execute: !removes.is_empty() && blocked.is_empty(),
            dry_run_ok: !removes.is_empty(), dry_run_output: String::new(),
            note_key: "local-note".into(), removes_detail: detail, frees_kb: frees,
            data_paths, data_size_kb: data_size, installs: Vec::new(),
            fingerprint: core::preview_fingerprint(&removes, &command_text),
            dry_run_skipped: skip_dry_run, scope: selected[0].scope.clone(),
        });
    }

    let scope = selected[0].scope.clone();
    if selected.iter().any(|p| p.scope != scope) {
        return Err("mixed flatpak scopes: remove user and system apps separately".into());
    }
    let mut removes: Vec<String> = names.to_vec();
    let mut installs: Vec<String> = Vec::new();
    let mut dry_run_ok = true;
    let mut dry_run_output = String::new();
    let mut note_key = String::new();
    // Safety dry-run ALWAYS runs for apt/pacman, preview screen or not:
    // it is the only way to know the companion removals and check them
    // against the system-core / self / excluded blocks.
    let dry_cmd = core::dry_run_command_multi(source, names, include_deps, purge);
    match dry_cmd {
        Some(dry) => match run_cmd(&dry) {
            Ok(o) => {
                dry_run_output = truncate(&format!("{}{}", o.stdout, o.stderr), 6000);
                if o.ok {
                    let parsed = match source {
                        core::Source::Apt => core::parse_apt_simulation(&o.stdout),
                        core::Source::Pacman => core::parse_pacman_print(&o.stdout),
                        _ => Vec::new(),
                    };
                    if !parsed.is_empty() { removes = parsed; }
                    if source == core::Source::Apt {
                        installs = core::parse_apt_installs(&o.stdout);
                    }
                } else { dry_run_ok = false; }
            }
            Err(e) => { dry_run_ok = false; dry_run_output = e; }
        },
        None => {
            note_key = match source {
                core::Source::Flatpak => "flatpak-note".into(),
                core::Source::Snap => "snap-note".into(),
                _ => String::new(),
            };
        }
    }
    // Execution names exactly the previewed list (no --auto-remove):
    // the scope cannot grow beyond what was shown and confirmed.
    let command = core::removal_command_exact(source, &removes, purge, &scope);
    let command_text = core::shell_join(&command);
    let (mut assess_blocked, mut warnings) =
        core::assess(source, &selected[0], &removes, &view.packages);
    // Companion removals that are excluded or are this app also block.
    for n in &removes {
        let id = format!("{}:{}", source.as_str(), n);
        if (settings.excluded.contains(&id) || core::is_self_name(n))
            && !assess_blocked.contains(n) {
            assess_blocked.push(n.clone());
        }
    }
    for pkg in &selected[1..] {
        let (b, w) = core::assess(source, pkg, &removes, &view.packages);
        for x in b { if !assess_blocked.contains(&x) { assess_blocked.push(x); } }
        for x in w { if !warnings.contains(&x) { warnings.push(x); } }
    }
    for x in assess_blocked { if !blocked.contains(&x) { blocked.push(x); } }
    if !installs.is_empty() && !warnings.contains(&"installs".to_string()) {
        warnings.push("installs".into());
    }
    if selected.iter().any(|p| p.running) && !warnings.contains(&"running".to_string()) {
        warnings.push("running".into());
    }
    // Freed space: sizes of everything removed (+ data folders when purging).
    let size_map: std::collections::HashMap<&str, Option<u64>> = view.packages.iter()
        .filter(|p| p.source == source)
        .map(|p| (p.name.as_str(), p.size_kb)).collect();
    let size_of = |n: &str| size_map.get(n).copied().flatten();
    let detail: Vec<core::RemoveItem> = removes.iter().map(|n| core::RemoveItem {
        name: n.clone(), size_kb: size_of(n),
    }).collect();
    let mut frees: u64 = detail.iter().filter_map(|d| d.size_kb).sum();
    let mut data_paths: Vec<String> = Vec::new();
    let mut data_size: u64 = 0;
    if purge {
        for pkg in &selected {
            for p in data_paths_for(pkg) {
                data_size += dir_size_kb_cached(&p);
                data_paths.push(p.display().to_string());
            }
        }
        frees += data_size;
    }
    let can_execute = dry_run_ok && blocked.is_empty() && !removes.is_empty();
    // Compute the fingerprint before `data_paths` is moved into the Preview.
    let fingerprint = core::preview_fingerprint(
        &removes.iter().cloned().chain(data_paths.iter().cloned()).collect::<Vec<_>>(),
        &command_text);
    Ok(core::Preview {
        source, name: names[0].clone(), names: names.to_vec(),
        command, command_text: command_text.clone(), removes: removes.clone(),
        blocked, warnings, can_execute, dry_run_ok, dry_run_output, note_key,
        removes_detail: detail, frees_kb: frees, data_paths, data_size_kb: data_size,
        installs, fingerprint, dry_run_skipped: skip_dry_run, scope,
    })
}


// ---------- tauri commands ----------

#[tauri::command]
fn get_state() -> StateView {
    StateView {
        settings: load_settings(),
        data_path: settings_path().display().to_string(),
        has_pkexec: which("pkexec"),
    }
}

#[tauri::command]
async fn list_packages(force: Option<bool>) -> Result<ListView, String> {
    let force = force.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || cached_list(force))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn preview_remove(
    source: String,
    name: String,
    include_deps: bool,
    purge: bool,
) -> Result<core::Preview, String> {
    let src = core::Source::from_str(&source).ok_or("unknown source")?;
    tauri::async_runtime::spawn_blocking(move || {
        build_preview(src, &name, include_deps, purge)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn execute_remove(
    source: String,
    name: String,
    include_deps: bool,
    purge: bool,
    expected_fingerprint: Option<String>,
) -> Result<RemoveResult, String> {
    let src = core::Source::from_str(&source).ok_or("unknown source")?;
    let fp = expected_fingerprint.unwrap_or_default();
    let r = tauri::async_runtime::spawn_blocking(move ||
        execute_multi_inner(src, &[name], include_deps, purge, &fp))
        .await.map_err(|e| e.to_string())??;
    Ok(RemoveResult { ok: r.ok, command_text: r.command_text, output: r.output,
        verified_gone: r.verified_gone, note_key: r.note_key })
}

#[tauri::command]
fn save_settings(settings: core::Settings) -> Result<(), String> {
    core::validate_settings(&settings)?;
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    write_atomic(&settings_path(), &text)
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

// ---------- v6 helpers ----------

fn date_string(secs: u64) -> String {
    // civil-from-days (Howard Hinnant algorithm), UTC date only.
    let days = (secs / 86400) as i64 + 719468;
    let era = if days >= 0 { days } else { days - 146096 } / 146097;
    let doe = days - era * 146097;
    let yoe = (doe - doe/1460 + doe/36524 - doe/146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365*yoe + yoe/4 - yoe/100);
    let mp = (5*doy + 2)/153;
    let d = doy - (153*mp+2)/5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}
pub(crate) fn now_string() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (h, mi) = ((secs % 86400) / 3600, (secs % 3600) / 60);
    format!("{} {h:02}:{mi:02} UTC", date_string(secs))
}
fn file_date(path: &std::path::Path) -> String {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| date_string(d.as_secs())).unwrap_or_default()
}

fn running_names() -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    if let Ok(rd) = std::fs::read_dir("/proc") {
        for e in rd.flatten() {
            if e.file_name().to_str().map(|s| s.chars().all(|c| c.is_ascii_digit())).unwrap_or(false) {
                if let Ok(comm) = std::fs::read_to_string(e.path().join("comm")) {
                    out.insert(norm_key(comm.trim()));
                }
                if let Ok(exe) = std::fs::read_link(e.path().join("exe")) {
                    if let Some(n) = exe.file_name().and_then(|s| s.to_str()) {
                        out.insert(norm_key(n));
                    }
                }
            }
        }
    }
    out
}

#[derive(Default)]
struct EnrichLookups {
    running: std::collections::HashSet<String>,
    orphans: std::collections::HashSet<String>,
    snap_sizes: std::collections::HashMap<String, u64>,
    /// dpkg .list file stem -> install date, read in one directory pass
    /// instead of two stat() calls per apt package.
    dpkg_dates: std::collections::HashMap<String, String>,
    home_entries: std::collections::HashSet<PathBuf>,
}

/// The slow external lookups enrich needs; run in parallel with listing.
fn enrich_lookups() -> EnrichLookups {
    std::thread::scope(|sc| {
        let running = sc.spawn(running_names);
        let orphans = sc.spawn(|| {
            let mut orphans: std::collections::HashSet<String> = Default::default();
            if which("apt-get") {
                if let Ok(o) = run_args("apt-get", &["-s", "autoremove"]) {
                    if o.ok { orphans.extend(core::parse_apt_simulation(&o.stdout)); }
                }
            }
            if which("pacman") {
                if let Ok(o) = run_args("pacman", &["-Qdtq"]) {
                    orphans.extend(core::parse_name_set(&o.stdout));
                }
            }
            orphans
        });
        let snap_sizes = sc.spawn(|| {
            let mut sizes: std::collections::HashMap<String, u64> = Default::default();
            if let Ok(rd) = std::fs::read_dir("/var/lib/snapd/snaps") {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if let Some((app, _rev)) = name.rsplit_once('_') {
                        if let Ok(m) = e.metadata() {
                            let kb = m.len() / 1024;
                            let cur = sizes.entry(app.to_string()).or_insert(0);
                            if kb > *cur { *cur = kb; }
                        }
                    }
                }
            }
            sizes
        });
        let dpkg_dates = sc.spawn(|| {
            let mut dates: std::collections::HashMap<String, String> = Default::default();
            if let Ok(rd) = std::fs::read_dir("/var/lib/dpkg/info") {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if let Some(stem) = name.strip_suffix(".list") {
                        dates.insert(stem.to_string(), file_date(&e.path()));
                    }
                }
            }
            dates
        });
        let home_entries = sc.spawn(home_data_entries);
        EnrichLookups {
            running: running.join().unwrap_or_default(),
            orphans: orphans.join().unwrap_or_default(),
            snap_sizes: snap_sizes.join().unwrap_or_default(),
            dpkg_dates: dpkg_dates.join().unwrap_or_default(),
            home_entries: home_entries.join().unwrap_or_default(),
        }
    })
}

fn enrich_packages(packages: &mut [core::Package], lk: &EnrichLookups) {
    // Normalized keys once per package (v8 recomputed them 3x each).
    let norms: Vec<(String, String)> = packages.iter()
        .map(|p| (norm_key(&p.name), norm_key(&p.display_name))).collect();
    let mut counts: std::collections::HashMap<&str, usize> = Default::default();
    for (_, disp) in &norms {
        *counts.entry(disp.as_str()).or_insert(0) += 1;
    }
    let home = home_dir();
    for (p, (name_key, disp_key)) in packages.iter_mut().zip(norms.iter()) {
        p.running = lk.running.contains(name_key) || lk.running.contains(disp_key);
        if lk.orphans.contains(&p.name) { p.orphan = true; }
        if p.source == core::Source::Snap && p.size_kb.is_none() {
            p.size_kb = lk.snap_sizes.get(&p.name).copied();
        }
        if p.install_date.is_empty() {
            p.install_date = match p.source {
                core::Source::Apt => {
                    let bare = p.name.split(':').next().unwrap_or(&p.name);
                    let arch = if p.arch.is_empty() { "amd64" } else { &p.arch };
                    lk.dpkg_dates.get(&format!("{bare}:{arch}"))
                        .or_else(|| lk.dpkg_dates.get(bare))
                        .cloned().unwrap_or_default()
                }
                core::Source::Flatpak => file_date(&home.join(".var/app").join(&p.name)),
                core::Source::Snap => file_date(&home.join("snap").join(&p.name)),
                _ => String::new(),
            };
        }
        if counts.get(disp_key.as_str()).copied().unwrap_or(0) > 1 {
            p.duplicate = true;
        }
        let dps = data_paths_for_in(p, Some(&lk.home_entries));
        p.data_size_kb = dps.iter().map(|d| dir_size_kb_cached(d)).sum();
        p.data_paths = dps.iter().map(|d| d.display().to_string()).collect();
    }
}

fn system_warnings() -> Vec<String> {
    let mut w = Vec::new();
    if PathBuf::from("/var/run/reboot-required").exists()
        || PathBuf::from("/run/reboot-required").exists() {
        w.push("reboot-required".into());
    }
    if which("dpkg") {
        if let Ok(o) = run_args("dpkg", &["--audit"]) {
            if !o.stdout.trim().is_empty() { w.push("dpkg-broken".into()); }
        }
    }
    // Package manager busy?
    let busy = ["apt", "apt-get", "dpkg", "pacman", "snap", "flatpak"];
    if let Ok(rd) = std::fs::read_dir("/proc") {
        for e in rd.flatten() {
            if let Ok(comm) = std::fs::read_to_string(e.path().join("comm")) {
                if busy.contains(&comm.trim()) {
                    // ignore ourselves / short-lived listing helpers by cmdline check
                    let cmd = std::fs::read_to_string(e.path().join("cmdline")).unwrap_or_default();
                    if cmd.contains("remove") || cmd.contains("install") || cmd.contains("upgrade")
                        || cmd.contains("-R") || cmd.contains("-S") {
                        w.push("pm-busy".into());
                        break;
                    }
                }
            }
        }
    }
    if !which("pkexec") { w.push("no-pkexec".into()); }
    w
}

// ---------- history ----------

fn history_path() -> PathBuf { data_dir().join("history.json") }
pub(crate) fn load_history() -> Vec<core::HistoryRecord> {
    std::fs::read_to_string(history_path()).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub(crate) fn append_history(rec: core::HistoryRecord) {
    let mut all = load_history();
    all.push(rec);
    if all.len() > 1000 { all.drain(0..all.len() - 1000); }
    if let Ok(text) = serde_json::to_string_pretty(&all) {
        let _ = write_atomic(&history_path(), &text);
    }
}
fn record_history(kind: &str, source: core::Source, names: &[String], display: &str,
                  version: &str, res: &RemoveResult, frees_kb: u64, scope: &str) {
    append_history(core::HistoryRecord {
        id: format!("{}-{}", now_string(), names.join("-")),
        date: now_string(), kind: kind.into(), source: source.as_str().into(),
        names: names.to_vec(), display: display.into(), version: version.into(),
        command_text: res.command_text.clone(), ok: res.ok,
        verified_gone: res.verified_gone, frees_kb,
        output: truncate(&res.output, 4000),
        reinstall_command: core::reinstall_command(source, names, scope),
    });
}

#[derive(Serialize, Clone)]
struct MultiResult {
    pub(crate) ok: bool,
    command_text: String,
    output: String,
    verified_gone: bool,
    note_key: String,
    frees_kb: u64,
    failed_names: Vec<String>,
    source: String,
    names: Vec<String>,
}

#[derive(serde::Deserialize)]
struct BatchGroupInput {
    source: String,
    names: Vec<String>,
    #[serde(default)]
    expected_fingerprint: String,
}

#[derive(Serialize)]
struct RemovedRef { source: String, name: String }

#[derive(Serialize)]
struct BatchResult {
    results: Vec<MultiResult>,
    /// Everything verified gone (selected + dependencies taken along),
    /// so the UI can drop them from the list without a full re-query.
    removed: Vec<RemovedRef>,
    /// How many password prompts this batch needed (0 or 1).
    password_prompts: usize,
}

/// Lightweight "what is still installed" name set for one source, used to
/// verify a removal and to find dependencies that went with it. Much
/// cheaper than a full list_all() (no icons, sizes, enrich).
pub(crate) fn installed_names(source: core::Source) -> Option<std::collections::HashSet<String>> {
    match source {
        core::Source::Apt => {
            let o = run_args("dpkg-query",
                &["-W", "-f=${Package}\t${db:Status-Abbrev}\n"]).ok()?;
            if !o.ok { return None; }
            Some(o.stdout.lines().filter_map(|line| {
                let (name, status) = line.split_once('\t')?;
                let status = status.trim();
                // "rc" = removed, config remains -> counts as gone.
                if status.starts_with("rc") || status.starts_with("un") {
                    None
                } else { Some(name.trim().to_string()) }
            }).collect())
        }
        core::Source::Pacman => {
            let o = run_args("pacman", &["-Qq"]).ok()?;
            if o.ok { Some(core::parse_name_set(&o.stdout)) } else { None }
        }
        core::Source::Flatpak => {
            let o = run_args("flatpak",
                &["list", "--app", "--columns=application"]).ok()?;
            if o.ok { Some(core::parse_name_set(&o.stdout)) } else { None }
        }
        core::Source::Snap => {
            let o = run_args("snap", &["list"]).ok()?;
            if o.ok {
                Some(core::parse_snap(&o.stdout).into_iter().map(|p| p.name).collect())
            } else { None }
        }
        core::Source::Local => None,
    }
}

struct ExecOutcome {
    ran_ok: bool,
    output: String,
    note_key: String,
    record: bool,
}

/// Execute removal groups (one per source+scope) as one batch (v9):
/// every privileged group (apt/pacman/snap, system Flatpak) runs inside a
/// SINGLE pkexec call, so the password is asked at most once. Local
/// installs (no password) and user Flatpak run separately. Each group
/// keeps its own success/failure, output and history record; one group
/// failing does not stop the others.
fn execute_batch_inner(inputs: &[BatchGroupInput], include_deps: bool,
                       purge: bool, skip_dry_run: bool)
    -> Result<BatchResult, String> {
    struct Group {
        source: core::Source,
        names: Vec<String>,
        preview: core::Preview,
        display: String,
        version: String,
    }
    // Destructive path: fresh list (reused only if the preview made
    // it seconds ago), never a stale cache.
    let view_before = list_for_execute();
    let mut groups: Vec<Group> = Vec::new();
    let mut outcomes: Vec<Option<ExecOutcome>> = Vec::new();
    for input in inputs {
        let source = core::Source::from_str(&input.source)
            .ok_or("unknown source")?;
        let preview = build_preview_multi(source, &input.names,
                                          include_deps, purge, skip_dry_run)?;
        let display = input.names.iter().map(|n| view_before.packages.iter()
            .find(|p| p.source == source && &p.name == n)
            .map(|p| p.display_name.clone()).unwrap_or_else(|| n.clone()))
            .collect::<Vec<_>>().join(", ");
        let version = view_before.packages.iter()
            .find(|p| p.source == source && p.name == input.names[0])
            .map(|p| p.version.clone()).unwrap_or_default();
        // Empty fingerprint never authorizes execution (v12 treated it
        // as "no check", so any caller omitting it bypassed the
        // preview-scope verification entirely).
        let blocked_outcome = if !core::fingerprint_matches(
                &input.expected_fingerprint, &preview.fingerprint) {
            Some(ExecOutcome { ran_ok: false, record: false,
                output: "preview changed since confirmation (or no preview fingerprint); preview again".into(),
                note_key: "changed".into() })
        } else if !preview.can_execute {
            Some(ExecOutcome { ran_ok: false, record: false,
                output: preview.dry_run_output.clone(),
                note_key: "blocked".into() })
        } else { None };
        outcomes.push(blocked_outcome);
        groups.push(Group { source, names: input.names.clone(),
                            preview, display, version });
    }

    let is_privileged = |g: &Group| {
        core::command_needs_pkexec(&g.preview.command)
            || (g.source == core::Source::Flatpak && g.preview.scope == "system")
    };
    let mut password_prompts = 0usize;

    // --- privileged groups: ONE pkexec for all of them ---
    let priv_idx: Vec<usize> = (0..groups.len())
        .filter(|&i| outcomes[i].is_none() && is_privileged(&groups[i]))
        .collect();
    if !priv_idx.is_empty() {
        if !which("pkexec") {
            for &i in &priv_idx {
                outcomes[i] = Some(ExecOutcome { ran_ok: false, record: true,
                    output: String::new(), note_key: "no-pkexec".into() });
            }
        } else {
            password_prompts = 1;
            let commands: Vec<Vec<String>> = priv_idx.iter()
                .map(|&i| groups[i].preview.command.clone()).collect();
            // Scope guard per apt/pacman group: inside the same pkexec
            // script, re-simulate the exact command and abort the group
            // (exit 99) if it would remove anything beyond the
            // previewed list. The password wait cannot widen the scope.
            let guards: Vec<Option<core::RemovalGuard>> = priv_idx.iter()
                .map(|&i| {
                    let g = &groups[i];
                    if matches!(g.source, core::Source::Apt | core::Source::Pacman) {
                        Some(core::RemovalGuard {
                            source: g.source,
                            removes: g.preview.removes.clone(),
                            purge,
                        })
                    } else { None }
                }).collect();
            let batch_cmd = core::privileged_batch_command_guarded(
                &commands, &guards);
            match run_cmd(&batch_cmd) {
                Ok(out) => {
                    let combined = format!("{}{}", out.stdout, out.stderr);
                    let segments = core::parse_batch_output(&combined, priv_idx.len());
                    let cancelled = segments.iter().all(|(code, _)| code.is_none())
                        && (out.code == 126 || out.code == 127);
                    for (seg, &i) in segments.iter().zip(priv_idx.iter()) {
                        let (code, text) = seg;
                        outcomes[i] = Some(ExecOutcome {
                            ran_ok: *code == Some(0),
                            output: truncate(text, 8000),
                            note_key: if cancelled { "cancelled".into() }
                                      else if *code == Some(99) { "changed".into() }
                                      else { String::new() },
                            record: true,
                        });
                    }
                }
                Err(e) => {
                    for &i in &priv_idx {
                        outcomes[i] = Some(ExecOutcome { ran_ok: false,
                            record: true, output: e.clone(),
                            note_key: String::new() });
                    }
                }
            }
        }
    }

    // --- local installs: trash the exact previewed files, no password ---
    for i in 0..groups.len() {
        if outcomes[i].is_some() || groups[i].source != core::Source::Local {
            continue;
        }
        let home = home_dir();
        let mut lines = Vec::new();
        let mut ok = true;
        for path in &groups[i].preview.removes {
            let p = PathBuf::from(path);
            if !p.starts_with(&home) || p == home {
                ok = false; lines.push(format!("skip (outside home): {path}")); continue;
            }
            match trash_path(&p) {
                Ok(()) => lines.push(format!("trashed: {path}")),
                Err(e) => { ok = false; lines.push(format!("failed: {path}: {e}")); }
            }
        }
        outcomes[i] = Some(ExecOutcome { ran_ok: ok, record: true,
            output: lines.join("\n"), note_key: String::new() });
    }

    // --- user Flatpak: its own command, no password ---
    for i in 0..groups.len() {
        if outcomes[i].is_some() { continue; }
        match run_cmd(&groups[i].preview.command) {
            Ok(out) => {
                outcomes[i] = Some(ExecOutcome {
                    ran_ok: out.ok, record: true,
                    output: truncate(&format!("{}{}", out.stdout, out.stderr), 8000),
                    note_key: if !out.ok && (out.code == 126 || out.code == 127) {
                        "cancelled".into()
                    } else { String::new() },
                });
            }
            Err(e) => {
                outcomes[i] = Some(ExecOutcome { ran_ok: false, record: true,
                    output: e, note_key: String::new() });
            }
        }
    }

    // --- verify once per affected source (light name set, not list_all) ---
    let mut installed: std::collections::HashMap<&str,
        Option<std::collections::HashSet<String>>> = Default::default();
    for g in &groups {
        installed.entry(g.source.as_str())
            .or_insert_with(|| installed_names(g.source));
    }
    let still_present = |source: core::Source, name: &str| -> bool {
        match installed.get(source.as_str()) {
            Some(Some(set)) => set.contains(name),
            _ => true, // unknown: assume present, never claim success blindly
        }
    };

    let mut results: Vec<MultiResult> = Vec::new();
    let mut removed: Vec<(core::Source, String)> = Vec::new();
    for (g, outcome) in groups.iter().zip(outcomes.into_iter()) {
        let mut outcome = outcome.unwrap_or(ExecOutcome {
            ran_ok: false, record: false, output: String::new(),
            note_key: "blocked".into() });
        let verified = if g.source == core::Source::Local {
            outcome.ran_ok && g.preview.removes.iter()
                .all(|path| !PathBuf::from(path).exists())
        } else {
            outcome.ran_ok
                && g.names.iter().all(|n| !still_present(g.source, n))
        };
        if outcome.ran_ok && !verified && outcome.note_key.is_empty() {
            outcome.note_key = "still-there".into();
        }
        // "Delete data & settings too": apt/pacman purge only handles
        // system config, and a system Flatpak removed as root cannot
        // delete the user's ~/.var/app data, so trash the previewed home
        // data folders now that the program is verified gone.
        let trash_data = purge && outcome.ran_ok && verified
            && (matches!(g.source, core::Source::Apt | core::Source::Pacman)
                || (g.source == core::Source::Flatpak && g.preview.scope == "system"))
            && !g.preview.data_paths.is_empty();
        if trash_data {
            let home = home_dir();
            let mut lines: Vec<String> = Vec::new();
            let mut all_trashed = true;
            for path in &g.preview.data_paths {
                let p = PathBuf::from(path);
                if !p.exists() { continue; }
                if !p.starts_with(&home) || p == home {
                    all_trashed = false;
                    lines.push(format!("skip data folder (outside home): {path}"));
                    continue;
                }
                match trash_path(&p) {
                    Ok(()) => lines.push(format!("data folder trashed: {path}")),
                    Err(e) => {
                        all_trashed = false;
                        lines.push(format!("data folder failed: {path}: {e}"));
                    }
                }
            }
            if !lines.is_empty() {
                outcome.output = if outcome.output.is_empty() {
                    lines.join("\n")
                } else {
                    format!("{}\n{}", outcome.output, lines.join("\n"))
                };
            }
            if !all_trashed {
                outcome.ran_ok = false;
                outcome.note_key = "data-trash-failed".into();
            }
        }
        let ok = outcome.ran_ok && verified;
        let failed_names: Vec<String> = if ok {
            Vec::new()
        } else if g.source == core::Source::Local {
            if verified { Vec::new() } else { g.names.clone() }
        } else {
            g.names.iter().filter(|n| still_present(g.source, n))
                .cloned().collect()
        };
        if verified {
            for n in &g.names {
                removed.push((g.source, n.clone()));
            }
        }
        let result = RemoveResult {
            ok, command_text: g.preview.command_text.clone(),
            output: outcome.output.clone(), verified_gone: verified,
            note_key: outcome.note_key.clone(),
        };
        if outcome.record {
            record_history(if g.names.len() > 1 { "multi" } else { "remove" },
                g.source, &g.names, &g.display, &g.version, &result,
                if ok { g.preview.frees_kb } else { 0 }, &g.preview.scope);
        }
        results.push(MultiResult {
            ok, command_text: result.command_text, output: result.output,
            verified_gone: verified, note_key: result.note_key,
            frees_kb: if ok { g.preview.frees_kb } else { 0 },
            failed_names, source: g.source.as_str().into(),
            names: g.names.clone(),
        });
    }
    // Companion removals: exactly the previewed list, verified gone.
    // (v12 reported anything missing from the cached list, which could
    // claim unrelated stale entries as freshly removed.)
    for g in &groups {
        if g.source == core::Source::Local { continue; }
        for n in &g.preview.removes {
            if !still_present(g.source, n)
                && !removed.iter().any(|(src, x)| *src == g.source && x == n) {
                removed.push((g.source, n.clone()));
            }
        }
    }
    let _ = &view_before;
    cache_remove(&removed);
    Ok(BatchResult {
        results,
        removed: removed.into_iter()
            .map(|(source, name)| RemovedRef { source: source.as_str().into(), name })
            .collect(),
        password_prompts,
    })
}

fn execute_multi_inner(source: core::Source, names: &[String], include_deps: bool,
                       purge: bool, expected_fingerprint: &str)
    -> Result<MultiResult, String> {
    let batch = execute_batch_inner(&[BatchGroupInput {
        source: source.as_str().into(), names: names.to_vec(),
        expected_fingerprint: expected_fingerprint.into(),
    }], include_deps, purge, false)?;
    Ok(batch.results.into_iter().next().unwrap())
}

#[tauri::command]
async fn preview_remove_multi(source: String, names: Vec<String>,
    include_deps: bool, purge: bool, skip_dry_run: Option<bool>)
    -> Result<core::Preview, String> {
    let src = core::Source::from_str(&source).ok_or("unknown source")?;
    let skip = skip_dry_run.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move ||
        build_preview_multi(src, &names, include_deps, purge, skip))
        .await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn execute_remove_multi(source: String, names: Vec<String>,
    include_deps: bool, purge: bool, expected_fingerprint: String,
    skip_dry_run: Option<bool>)
    -> Result<MultiResult, String> {
    let src = core::Source::from_str(&source).ok_or("unknown source")?;
    let skip = skip_dry_run.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let batch = execute_batch_inner(&[BatchGroupInput {
            source: src.as_str().into(), names,
            expected_fingerprint,
        }], include_deps, purge, skip)?;
        Ok(batch.results.into_iter().next().unwrap())
    })
    .await.map_err(|e| e.to_string())?
}

/// v9: remove several source groups in one call; privileged groups share
/// a single pkexec password prompt.
#[tauri::command]
async fn execute_remove_batch(groups: Vec<BatchGroupInput>,
    include_deps: bool, purge: bool, skip_dry_run: Option<bool>)
    -> Result<BatchResult, String> {
    let skip = skip_dry_run.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move ||
        execute_batch_inner(&groups, include_deps, purge, skip))
        .await.map_err(|e| e.to_string())?
}

// ---------- trash ----------

pub(crate) fn trash_path(path: &std::path::Path) -> Result<(), String> {
    let home = home_dir();
    if !path.starts_with(&home) || path == home {
        return Err("outside home".into());
    }
    if is_protected_home_path(path) {
        return Err("protected path (OMA-Uninstaller data / system folder)".into());
    }
    // The lexical check above is not enough: ~/linkdir/secret where
    // linkdir is a symlink to outside $HOME would move the outside
    // file. The canonical parent must stay inside the canonical home
    // (the final component itself may be a symlink; moving the link
    // is safe).
    let canon_home = home.canonicalize().unwrap_or_else(|_| home.clone());
    match path.parent().and_then(|par| par.canonicalize().ok()) {
        Some(canon_parent) if canon_parent.starts_with(&canon_home) => {}
        _ => return Err("outside home".into()),
    }
    let trash_files = home.join(".local/share/Trash/files");
    let trash_info = home.join(".local/share/Trash/info");
    std::fs::create_dir_all(&trash_files).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&trash_info).map_err(|e| e.to_string())?;
    let base = path.file_name().and_then(|s| s.to_str()).unwrap_or("item").to_string();
    let mut dest = trash_files.join(&base);
    let mut i = 1;
    while dest.exists() {
        dest = trash_files.join(format!("{base}.{i}"));
        i += 1;
    }
    let info_name = format!("{}.trashinfo",
        dest.file_name().and_then(|s| s.to_str()).unwrap_or("item"));
    let _ = std::fs::write(trash_info.join(info_name),
        format!("[Trash Info]\nPath={}\nDeletionDate={}\n",
            path.display(), now_string().replace(' ', "T").replace(" UTC", "")));
    match std::fs::rename(path, &dest) {
        Ok(()) => Ok(()),
        Err(_) => {
            // Cross-device: copy then delete.
            copy_recursive(path, &dest)?;
            if path.is_dir() && !path.is_symlink() {
                std::fs::remove_dir_all(path).map_err(|e| e.to_string())
            } else {
                std::fs::remove_file(path).map_err(|e| e.to_string())
            }
        }
    }
}
pub(crate) fn copy_recursive(src: &std::path::Path, dst: &std::path::Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(src).map_err(|e| e.to_string())?;
    if meta.is_dir() {
        std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
            copy_recursive(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(())
    } else if meta.file_type().is_symlink() {
        let target = std::fs::read_link(src).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, dst).map_err(|e| e.to_string())?;
        Ok(())
    } else {
        std::fs::copy(src, dst).map(|_| ()).map_err(|e| e.to_string())
    }
}

// ---------- leftover cleanup ----------

#[cfg(test)]
fn scan_leftovers_inner() -> Vec<core::LeftoverItem> {
    scan_leftovers_with_view(&list_all())
}

pub(crate) fn scan_leftovers_with_view(view: &ListView) -> Vec<core::LeftoverItem> {
    let desktops = read_desktop_dirs();
    let home = home_dir();
    let mut out: Vec<core::LeftoverItem> = Vec::new();
    let push = |kind: &str, name: String, path: String, size_kb: u64,
                    reason: &str, action: &str, source: &str, out: &mut Vec<core::LeftoverItem>| {
        out.push(core::LeftoverItem {
            id: format!("{kind}:{name}:{path}"), kind: kind.into(), name, path,
            size_kb, reason: reason.into(), action: action.into(), source: source.into(),
            removes: Vec::new(), blocked: Vec::new(), command_text: String::new(),
        });
    };
    // dpkg residual config (rc)
    for p in view.packages.iter().filter(|p| p.residual) {
        push("residual-config", p.name.clone(), String::new(), p.size_kb.unwrap_or(0),
             "removed, config remains", "purge", "apt", &mut out);
    }
    // apt autoremove candidates (orphans that are not manual)
    for p in view.packages.iter().filter(|p| p.orphan && !p.manual && !p.residual) {
        let (kind, action, src) = if p.source == core::Source::Pacman {
            ("orphan", "orphan", "pacman")
        } else { ("autoremove", "autoremove", "apt") };
        push(kind, p.name.clone(), String::new(), p.size_kb.unwrap_or(0),
             "no longer needed dependency", action, src, &mut out);
    }
    // Flatpak unused runtimes
    if which("flatpak") {
        let referenced: std::collections::HashSet<String> =
            run_args("flatpak", &["list", "--app", "--columns=runtime"])
                .map(|o| core::parse_name_set(&o.stdout)).unwrap_or_default();
        if let Ok(o) = run_args("flatpak",
            &["list", "--runtime", "--columns=application,version,size,installation"]) {
            for line in o.stdout.lines() {
                let f: Vec<&str> = line.split('\t').collect();
                if f.len() < 4 { continue; }
                let id = format!("{}/x86_64/{}", f[0].trim(), f[1].trim());
                let unused = core::unused_flatpak_runtimes(
                    &[id.clone(), f[0].trim().to_string()], &referenced);
                if unused.len() == 2 {
                    push("flatpak-runtime", f[0].trim().to_string(),
                         f[3].trim().to_string(),
                         core::parse_size_to_kb(f[2].trim()).unwrap_or(0),
                         "runtime not used by any app", "flatpak-unused", "flatpak", &mut out);
                }
            }
        }
    }
    // Snap disabled revisions
    if which("snap") {
        if let Ok(o) = run_args("snap", &["list", "--all"]) {
            for (name, _ver, rev) in core::parse_snap_disabled(&o.stdout) {
                let file = PathBuf::from(format!("/var/lib/snapd/snaps/{name}_{rev}.snap"));
                let size = std::fs::metadata(&file).map(|m| m.len() / 1024).unwrap_or(0);
                push("snap-revision", name, rev, size,
                     "old disabled revision", "snap-revision", "snap", &mut out);
            }
        }
    }
    // Browser leftovers: profile/settings/cache of a browser that is no
    // longer installed (Chrome/Chromium/Firefox/Brave/Edge/Opera/Vivaldi
    // and more, incl. Flatpak ~/.var/app and Snap ~/snap data). Only a
    // still-installed browser hides its folders; a broken shortcut or a
    // residual-config package does not count as installed.
    let mut installed_ids: std::collections::HashSet<String> = Default::default();
    for p in view.packages.iter().filter(|p| !p.residual) {
        // Source-tagged, so a Snap/Flatpak browser does not hide the
        // normal profile (and the other way round).
        installed_ids.insert(norm_key(&format!("{}:{}", p.source.as_str(), p.name)));
        installed_ids.insert(norm_key(&format!("{}:{}", p.source.as_str(), p.display_name)));
    }
    for d in &desktops {
        let prog = core::exec_program(&d.entry.exec);
        if prog.is_empty() { continue; }
        let prog_path = if prog.starts_with("~/") { home.join(&prog[2..]) }
            else { PathBuf::from(&prog) };
        let exists = if prog_path.is_absolute() { prog_path.exists() }
            else { which(&prog) };
        if exists {
            if d.path.to_string_lossy().contains("flatpak/exports") {
                installed_ids.insert(norm_key(&format!("flatpak:{}", d.stem)));
            } else {
                installed_ids.insert(norm_key(&d.stem));
                installed_ids.insert(norm_key(&d.entry.name));
                if let Some(base) = prog_path.file_name().and_then(|x| x.to_str()) {
                    installed_ids.insert(norm_key(base));
                }
            }
        }
    }
    for spec in core::BROWSERS {
        for bin in spec.binaries {
            if which(bin) { installed_ids.insert(norm_key(bin)); }
        }
    }
    let mut browser_paths: Vec<PathBuf> = Vec::new();
    for spec in core::BROWSERS {
        for bp in spec.paths {
            if !core::browser_path_is_leftover(spec, bp, &installed_ids) { continue; }
            let path = home.join(bp.rel);
            if std::fs::symlink_metadata(&path).is_err() { continue; }
            // A parent folder already listed covers its children.
            if browser_paths.iter().any(|p| path.starts_with(p)) { continue; }
            browser_paths.retain(|p| !p.starts_with(&path));
            out.retain(|i| i.action != "trash"
                || !PathBuf::from(&i.path).starts_with(&path));
            browser_paths.push(path.clone());
            let (kind, label) = if bp.what == "cache" {
                ("browser-cache", "캐시")
            } else {
                ("browser-profile", "프로필·설정")
            };
            let scope_note = match bp.scope {
                "flatpak" => "Flatpak ",
                "snap" => "Snap ",
                _ => "",
            };
            let reason = if bp.what == "cache" {
                "브라우저를 지운 뒤 남은 캐시"
            } else if bp.scope.is_empty() {
                "브라우저를 지운 뒤 남은 프로필·설정 (북마크·비밀번호 포함 가능, 확인 후 선택)"
            } else {
                "브라우저를 지운 뒤 남은 데이터 (북마크·비밀번호 포함 가능, 확인 후 선택)"
            };
            push(kind, format!("{} {}{}", spec.display, scope_note, label),
                 path.display().to_string(), dir_size_kb_cached(&path),
                 reason, "trash", "local", &mut out);
        }
    }
    // Residual data/config/cache folders: top-level folders whose normalized
    // name matches no installed program / desktop entry.
    let mut known: std::collections::HashSet<String> = Default::default();
    for p in &view.packages {
        known.insert(norm_key(&p.name));
        known.insert(norm_key(&p.display_name));
        if let Some(last) = p.name.rsplit('.').next() { known.insert(norm_key(last)); }
    }
    for d in &desktops {
        known.insert(norm_key(&d.stem));
        known.insert(norm_key(&d.entry.name));
    }
    const KEEP: &[&str] = &["gtk", "kde", "plasma", "systemd", "dbus", "fontconfig",
        "mime", "icons", "applications", "autostart", "flatpak", "Trash",
        "thumbnails", "recently-used.xbel",
        // OMA-Uninstaller's own data folder is never a leftover.
        "omauninstaller"];
    for base in [home.join(".config"), home.join(".local/share"), home.join(".cache")] {
        if let Ok(rd) = std::fs::read_dir(&base) {
            for e in rd.flatten() {
                let path = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if browser_paths.iter().any(|p| path.starts_with(p) || p.starts_with(&path)) {
                    continue;
                }
                if name.starts_with('.') && name != ".cache" { continue; }
                if KEEP.iter().any(|k| norm_key(k) == norm_key(&name)) { continue; }
                let is_dir = path.is_dir();
                if is_dir {
                    let empty = std::fs::read_dir(&path).map(|mut r| r.next().is_none()).unwrap_or(false);
                    if empty {
                        push("empty-folder", name.clone(), path.display().to_string(), 0,
                             "empty folder", "trash", "local", &mut out);
                        continue;
                    }
                }
                if !known.contains(&norm_key(&name)) {
                    let size = dir_size_kb_cached(&path);
                    // Only list sizable leftovers to avoid noise.
                    if size >= 1024 {
                        push("data-folder", name.clone(), path.display().to_string(), size,
                             "no matching installed program (check before deleting)",
                             "trash", "local", &mut out);
                    }
                }
            }
        }
    }
    // Broken desktop / autostart / user service entries
    for (dir, kind) in [
        (home.join(".local/share/applications"), "broken-desktop"),
        (home.join(".config/autostart"), "broken-autostart"),
    ] {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let path = e.path();
                if path.extension().and_then(|x| x.to_str()) != Some("desktop") { continue; }
                if let Ok(text) = std::fs::read_to_string(&path) {
                    let entry = core::parse_desktop_entry(&text);
                    let prog = core::exec_program(&entry.exec);
                    if prog.is_empty() { continue; }
                    let prog_path = if prog.starts_with("~/") { home.join(&prog[2..]) }
                        else { PathBuf::from(&prog) };
                    let exists = if prog_path.is_absolute() { prog_path.exists() }
                        else { which(&prog) };
                    if !exists {
                        push(kind, entry.name.clone(), path.display().to_string(),
                             dir_size_kb_cached(&path), "program file is gone",
                             "trash", "local", &mut out);
                    }
                }
            }
        }
    }
    let svc_dir = home.join(".config/systemd/user");
    if let Ok(rd) = std::fs::read_dir(&svc_dir) {
        for e in rd.flatten() {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("service") { continue; }
            if let Ok(text) = std::fs::read_to_string(&path) {
                for line in text.lines() {
                    if let Some(exec) = line.trim().strip_prefix("ExecStart=") {
                        let prog = core::exec_program(exec.trim_start_matches(['-', '@', '+', '!']));
                        let prog_path = PathBuf::from(&prog);
                        if prog_path.is_absolute() && !prog_path.exists() {
                            push("broken-service",
                                 path.file_name().unwrap_or_default().to_string_lossy().to_string(),
                                 path.display().to_string(), dir_size_kb_cached(&path),
                                 "service program is gone", "trash", "local", &mut out);
                        }
                    }
                }
            }
        }
    }
    // Mark items that must never run (system core companion, self,
    // excluded, protected path) so the UI shows them blocked instead
    // of pre-checking them. The cleanup preview re-checks with a
    // simulation before anything executes.
    let settings = load_settings();
    for it in out.iter_mut() {
        let mut blocked: Vec<String> = Vec::new();
        match it.action.as_str() {
            "purge" | "autoremove" | "orphan" => {
                let src = if it.action == "orphan" {
                    core::Source::Pacman } else { core::Source::Apt };
                let pkg = view.packages.iter()
                    .find(|p| p.source == src && p.name == it.name);
                let (essential, priority) = pkg
                    .map(|p| (p.essential, p.priority.as_str()))
                    .unwrap_or((false, ""));
                if !core::protected_reason(src, &it.name, essential, priority).is_empty()
                    || pkg.map(|p| is_self_package(p)).unwrap_or(false) {
                    blocked.push(it.name.clone());
                }
                if settings.excluded.contains(
                    &format!("{}:{}", src.as_str(), it.name)) {
                    blocked.push(it.name.clone());
                }
            }
            "snap-revision" => {
                if !core::protected_reason(
                    core::Source::Snap, &it.name, false, "").is_empty() {
                    blocked.push(it.name.clone());
                }
            }
            "flatpak-unused" => {
                if core::is_self_name(&it.name) {
                    blocked.push(it.name.clone());
                }
            }
            "trash" => {
                if is_protected_home_path(std::path::Path::new(&it.path)) {
                    blocked.push(it.path.clone());
                }
            }
            _ => {}
        }
        blocked.sort(); blocked.dedup();
        it.blocked = blocked;
    }
    out.sort_by(|a, b| b.size_kb.cmp(&a.size_kb));
    out
}

#[derive(Serialize)]
struct CleanupResult {
    pub(crate) ok: bool,
    output: String,
    done: usize,
    failed: usize,
    frees_kb: u64,
    /// Item ids that were cleaned / failed, so the UI can update the
    /// list in place instead of rescanning everything (v9).
    done_ids: Vec<String>,
    failed_ids: Vec<String>,
    password_prompts: usize,
}

#[derive(Serialize)]
struct CleanupPreview {
    items: Vec<core::LeftoverItem>,
    fingerprint: String,
    blocked: Vec<String>,
    stale_ids: Vec<String>,
    can_execute: bool,
}

/// Cleanup preview (v13): re-list fresh, re-scan, and SIMULATE every
/// privileged group (apt purge / autoremove / pacman orphans) so the
/// exact companion removals are known, checked against the system-core
/// / self / excluded blocks, and shown before confirmation. In v12
/// cleanup executed straight from the scan list with no simulation and
/// no protection check on companions.
fn cleanup_preview_inner(ids: &[String]) -> CleanupPreview {
    cleanup_preview_inner_fresh(ids, true)
}

fn cleanup_preview_inner_fresh(ids: &[String], fresh: bool) -> CleanupPreview {
    let view = if fresh { fresh_list() } else { list_for_execute() };
    let scanned = scan_leftovers_with_view(&view);
    let mut items: Vec<core::LeftoverItem> = scanned.into_iter()
        .filter(|it| ids.contains(&it.id)).collect();
    let stale_ids: Vec<String> = ids.iter()
        .filter(|id| !items.iter().any(|it| &it.id == *id))
        .cloned().collect();
    let settings = load_settings();

    // Privileged package groups: simulate, assess companions, pin exact.
    for action in ["purge", "autoremove", "orphan"] {
        let names: Vec<String> = items.iter()
            .filter(|i| i.action == action)
            .map(|i| i.name.clone()).collect();
        if names.is_empty() { continue; }
        let (src, purge) = match action {
            "purge" => (core::Source::Apt, true),
            "orphan" => (core::Source::Pacman, true),
            _ => (core::Source::Apt, false),
        };
        let dry = match action {
            "orphan" => {
                let mut c: Vec<String> = vec!["pacman".into(), "-Rns".into(),
                    "--print".into(), "--print-format".into(), "%n".into(),
                    "--".into()];
                c.extend(names.iter().cloned());
                c
            }
            _ => {
                let mut c: Vec<String> = vec!["apt-get".into(), "-s".into(),
                    if purge { "purge".into() } else { "remove".into() },
                    "--".into()];
                c.extend(names.iter().cloned());
                c
            }
        };
        let (removes, mut group_blocked) = match run_cmd(&dry) {
            Ok(o) if o.ok => {
                let parsed = if src == core::Source::Pacman {
                    core::parse_pacman_print(&o.stdout)
                } else {
                    core::parse_apt_simulation(&o.stdout)
                };
                if parsed.is_empty() {
                    (names.clone(),
                     vec![format!("simulation removed nothing: {}", names.join(", "))])
                } else {
                    (parsed, Vec::new())
                }
            }
            Ok(o) => (names.clone(), vec![format!(
                "dry-run failed: {}{}", o.stdout.trim(), o.stderr.trim())]),
            Err(e) => (names.clone(), vec![format!("dry-run failed: {e}")]),
        };
        for n in &removes {
            let pkg = view.packages.iter()
                .find(|p| p.source == src && &p.name == n);
            let (essential, priority) = pkg
                .map(|p| (p.essential, p.priority.as_str()))
                .unwrap_or((false, ""));
            if !core::protected_reason(src, n, essential, priority).is_empty()
                || pkg.map(|p| is_self_package(p)).unwrap_or(false)
                || settings.excluded.contains(
                    &format!("{}:{}", src.as_str(), n)) {
                group_blocked.push(n.clone());
            }
            if core::validate_package_name(src, n).is_err() {
                group_blocked.push(n.clone());
            }
        }
        group_blocked.sort(); group_blocked.dedup();
        let exact = core::removal_command_exact(src, &removes, purge, "");
        let command_text = core::shell_join(&exact);
        for it in items.iter_mut().filter(|i| i.action == action) {
            it.removes = removes.clone();
            it.command_text = command_text.clone();
            for b in &group_blocked {
                if !it.blocked.contains(b) { it.blocked.push(b.clone()); }
            }
        }
    }
    // Snap revisions / Flatpak runtimes / trash: exact single target.
    for it in items.iter_mut() {
        match it.action.as_str() {
            "snap-revision" => {
                it.removes = vec![format!("{}@{}", it.name, it.path)];
                it.command_text = format!(
                    "pkexec snap remove {} --revision={}", it.name, it.path);
                if core::validate_package_name(core::Source::Snap, &it.name).is_err()
                    || !it.path.chars().all(|c| c.is_ascii_digit())
                    || it.path.is_empty() {
                    it.blocked.push(it.name.clone());
                }
            }
            "flatpak-unused" => {
                let user = it.path.to_lowercase().contains("user");
                it.removes = vec![it.name.clone()];
                it.command_text = format!("flatpak uninstall -y {} {}",
                    if user { "--user" } else { "--system" }, it.name);
                if core::validate_package_name(core::Source::Flatpak, &it.name).is_err() {
                    it.blocked.push(it.name.clone());
                }
            }
            "trash" => {
                it.command_text = format!("trash: {}", it.path);
            }
            _ => {}
        }
        it.blocked.sort(); it.blocked.dedup();
    }
    let mut parts: Vec<String> = items.iter().map(|i| format!(
        "{}|{}|{}|{}|{}|{}", i.id, i.action, i.name, i.path,
        i.removes.join(","), i.command_text)).collect();
    for id in &stale_ids {
        parts.push(format!("stale|{id}"));
    }
    let fingerprint = core::items_fingerprint(&parts);
    let mut blocked: Vec<String> = items.iter()
        .flat_map(|i| i.blocked.iter().cloned()).collect();
    blocked.sort(); blocked.dedup();
    let can_execute = !items.is_empty() && blocked.is_empty()
        && stale_ids.is_empty();
    CleanupPreview { items, fingerprint, blocked, stale_ids, can_execute }
}

fn execute_cleanup_inner(ids: &[String], expected_fingerprint: &str)
    -> Result<CleanupResult, String> {
    if expected_fingerprint.trim().is_empty() {
        return Err("미리보기 지문이 없어요. 다시 검사하고 미리보기 후 실행하세요.".into());
    }
    // Re-derive from a fresh listing + simulation; only the exact
    // previewed scope may run.
    let preview = cleanup_preview_inner_fresh(ids, false);
    if !core::fingerprint_matches(expected_fingerprint, &preview.fingerprint) {
        return Err("미리보기 이후 목록이 바뀌어서 실행하지 않았어요. 다시 검사·미리보기하세요.".into());
    }
    let items = preview.items;
    let stale_ids = preview.stale_ids;
    if items.is_empty() {
        return Ok(CleanupResult { ok: false, output: "nothing to clean (rescan)".into(),
            done: 0, failed: ids.len(), frees_kb: 0, done_ids: Vec::new(),
            failed_ids: ids.to_vec(), password_prompts: 0 });
    }
    let mut lines = Vec::new();
    let mut done_ids: Vec<String> = Vec::new();
    let mut failed_ids: Vec<String> = Vec::new();
    let mut frees = 0u64;
    let mark = |ids: &[String], ok: bool, size: u64,
                    done_ids: &mut Vec<String>, failed_ids: &mut Vec<String>,
                    frees: &mut u64| {
        if ok { done_ids.extend(ids.iter().cloned()); *frees += size; }
        else { failed_ids.extend(ids.iter().cloned()); }
    };
    // Blocked items never run; they are reported as failures.
    let runnable: Vec<&core::LeftoverItem> = items.iter()
        .filter(|i| i.blocked.is_empty()).collect();
    for it in items.iter().filter(|i| !i.blocked.is_empty()) {
        lines.push(format!("blocked (system core/self/excluded): {} ({})",
            it.name, it.blocked.join(", ")));
        failed_ids.push(it.id.clone());
    }

    // Privileged commands: exact previewed lists, scope-guarded, all
    // inside ONE pkexec call (password at most once).
    struct PrivCmd { cmd: Vec<String>, ids: Vec<String>, size: u64,
                     removed_pkgs: Vec<(core::Source, String)>,
                     guard: Option<core::RemovalGuard> }
    let mut priv_cmds: Vec<PrivCmd> = Vec::new();
    for action in ["purge", "autoremove", "orphan"] {
        let mine: Vec<&&core::LeftoverItem> = runnable.iter()
            .filter(|i| i.action == action).collect();
        if mine.is_empty() { continue; }
        let (src, purge) = match action {
            "purge" => (core::Source::Apt, true),
            "orphan" => (core::Source::Pacman, true),
            _ => (core::Source::Apt, false),
        };
        // Every item in the group carries the same simulated removes.
        let removes = mine[0].removes.clone();
        priv_cmds.push(PrivCmd {
            cmd: core::removal_command_exact(src, &removes, purge, ""),
            ids: mine.iter().map(|i| i.id.clone()).collect(),
            size: mine.iter().map(|i| i.size_kb).sum(),
            removed_pkgs: removes.iter().map(|n| (src, n.clone())).collect(),
            guard: Some(core::RemovalGuard { source: src, removes, purge }),
        });
    }
    for it in runnable.iter().filter(|i| i.action == "snap-revision") {
        priv_cmds.push(PrivCmd {
            cmd: vec!["pkexec".into(), "snap".into(), "remove".into(),
                      it.name.clone(), format!("--revision={}", it.path)],
            ids: vec![it.id.clone()], size: it.size_kb,
            removed_pkgs: Vec::new(), guard: None,
        });
    }
    for it in runnable.iter().filter(|it| it.action == "flatpak-unused"
                                   && !it.path.to_lowercase().contains("user")) {
        priv_cmds.push(PrivCmd {
            cmd: vec!["flatpak".into(), "uninstall".into(), "-y".into(),
                      "--system".into(), it.name.clone()],
            ids: vec![it.id.clone()], size: it.size_kb,
            removed_pkgs: Vec::new(), guard: None,
        });
    }
    let mut password_prompts = 0usize;
    if !priv_cmds.is_empty() {
        if !which("pkexec") {
            for pc in &priv_cmds {
                lines.push(format!("failed (no pkexec): {}", core::shell_join(&pc.cmd)));
                mark(&pc.ids, false, 0, &mut done_ids, &mut failed_ids, &mut frees);
            }
        } else {
            password_prompts = 1;
            let commands: Vec<Vec<String>> =
                priv_cmds.iter().map(|pc| pc.cmd.clone()).collect();
            let guards: Vec<Option<core::RemovalGuard>> =
                priv_cmds.iter().map(|pc| pc.guard.clone()).collect();
            match run_cmd(&core::privileged_batch_command_guarded(
                    &commands, &guards)) {
                Ok(out) => {
                    let combined = format!("{}{}", out.stdout, out.stderr);
                    let segments = core::parse_batch_output(&combined, priv_cmds.len());
                    for (pc, (code, text)) in priv_cmds.iter().zip(segments.iter()) {
                        let ok = *code == Some(0);
                        if ok {
                            lines.push(format!("ok: {}", core::shell_join(&pc.cmd)));
                            cache_remove(&pc.removed_pkgs);
                        } else if *code == Some(99) {
                            lines.push(format!(
                                "blocked (scope changed since preview): {}\n{}",
                                core::shell_join(&pc.cmd), text.trim()));
                        } else {
                            lines.push(format!("failed: {}\n{}",
                                core::shell_join(&pc.cmd), text.trim()));
                        }
                        mark(&pc.ids, ok, pc.size,
                             &mut done_ids, &mut failed_ids, &mut frees);
                    }
                }
                Err(e) => {
                    for pc in &priv_cmds {
                        lines.push(format!("failed: {}: {e}", core::shell_join(&pc.cmd)));
                        mark(&pc.ids, false, 0, &mut done_ids, &mut failed_ids, &mut frees);
                    }
                }
            }
        }
    }
    // User Flatpak runtimes: no password.
    for it in runnable.iter().filter(|it| it.action == "flatpak-unused"
                                   && it.path.to_lowercase().contains("user")) {
        let cmd: Vec<String> = vec!["flatpak".into(), "uninstall".into(), "-y".into(),
                                    "--user".into(), it.name.clone()];
        match run_cmd(&cmd) {
            Ok(o) if o.ok => {
                lines.push(format!("ok: {}", core::shell_join(&cmd)));
                mark(&[it.id.clone()], true, it.size_kb,
                     &mut done_ids, &mut failed_ids, &mut frees);
            }
            Ok(o) => {
                lines.push(format!("failed: {}\n{}{}", core::shell_join(&cmd), o.stdout, o.stderr));
                mark(&[it.id.clone()], false, 0, &mut done_ids, &mut failed_ids, &mut frees);
            }
            Err(e) => {
                lines.push(format!("failed: {e}"));
                mark(&[it.id.clone()], false, 0, &mut done_ids, &mut failed_ids, &mut frees);
            }
        }
    }
    for it in runnable.iter().filter(|i| i.action == "trash") {
        match trash_path(&PathBuf::from(&it.path)) {
            Ok(()) => {
                lines.push(format!("trashed: {}", it.path));
                mark(&[it.id.clone()], true, it.size_kb,
                     &mut done_ids, &mut failed_ids, &mut frees);
            }
            Err(e) => {
                lines.push(format!("failed: {}: {e}", it.path));
                mark(&[it.id.clone()], false, 0, &mut done_ids, &mut failed_ids, &mut frees);
            }
        }
    }
    for id in &stale_ids {
        lines.push(format!("failed (no longer found, rescan): {id}"));
        failed_ids.push(id.clone());
    }
    let (done, failed) = (done_ids.len(), failed_ids.len());
    let ok = failed == 0;
    append_history(core::HistoryRecord {
        id: format!("cleanup-{}", now_string()), date: now_string(), kind: "cleanup".into(),
        source: "cleanup".into(),
        names: items.iter().map(|i| i.name.clone()).collect(),
        display: format!("leftover cleanup {} items", items.len()),
        version: String::new(), command_text: lines.join("\n"), ok,
        verified_gone: ok, frees_kb: frees, output: truncate(&lines.join("\n"), 4000),
        reinstall_command: String::new(),
    });
    Ok(CleanupResult { ok, output: lines.join("\n"), done, failed,
                       frees_kb: frees, done_ids, failed_ids, password_prompts })
}

#[tauri::command]
async fn scan_leftovers(force: Option<bool>) -> Result<Vec<core::LeftoverItem>, String> {
    let force = force.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let view = cached_list(force);
        scan_leftovers_with_view(&view)
    })
    .await.map_err(|e| e.to_string())
}
#[tauri::command]
async fn preview_cleanup(ids: Vec<String>) -> Result<CleanupPreview, String> {
    tauri::async_runtime::spawn_blocking(move || cleanup_preview_inner(&ids))
        .await.map_err(|e| e.to_string())
}
#[tauri::command]
async fn execute_cleanup(ids: Vec<String>,
                         expected_fingerprint: Option<String>)
    -> Result<CleanupResult, String> {
    let fp = expected_fingerprint.unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move ||
        execute_cleanup_inner(&ids, &fp))
        .await.map_err(|e| e.to_string())?
}
#[tauri::command]
fn list_history() -> Vec<core::HistoryRecord> {
    let mut h = load_history();
    h.reverse();
    h
}

pub(crate) fn downloads_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DOWNLOAD_DIR") {
        if !x.is_empty() { return PathBuf::from(x); }
    }
    // Localized systems name it e.g. ~/다운로드; the real location is in
    // ~/.config/user-dirs.dirs (XDG_DOWNLOAD_DIR env is rarely set).
    let home = home_dir();
    if let Ok(text) = std::fs::read_to_string(home.join(".config/user-dirs.dirs")) {
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("XDG_DOWNLOAD_DIR=") {
                let v = rest.trim().trim_matches('"');
                let expanded = v.replace("$HOME", &home.display().to_string());
                if !expanded.is_empty() {
                    return PathBuf::from(expanded);
                }
            }
        }
    }
    home.join("Downloads")
}
pub(crate) fn write_unique(dir: &std::path::Path, base: &str, ext: &str, content: &str)
    -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut path = dir.join(format!("{base}.{ext}"));
    let mut i = 1;
    while path.exists() {
        path = dir.join(format!("{base}-{i}.{ext}"));
        i += 1;
    }
    std::fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command]
async fn export_data(kind: String, format: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let ext = match format.as_str() { "json" => "json", "html" => "html", _ => "csv" };
        let (base, content) = if kind == "history" {
            ("omauninstaller-history", core::export_history(&load_history(), &format))
        } else {
            let view = cached_list(false);
            ("omauninstaller-packages", core::export_packages(&view.packages, &format))
        };
        write_unique(&downloads_dir(), base, ext, &content)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn backup_list() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let view = cached_list(false);
        let mut s = format!("# OMA-Uninstaller package backup {}\n\n", now_string());
        for source in [core::Source::Apt, core::Source::Pacman, core::Source::Flatpak,
                       core::Source::Snap, core::Source::Local] {
            let mine: Vec<&core::Package> = view.packages.iter()
                .filter(|p| p.source == source && p.manual && !p.residual).collect();
            if mine.is_empty() { continue; }
            s.push_str(&format!("## {} ({} programs I installed)\n", source.as_str(), mine.len()));
            for p in &mine {
                s.push_str(&format!("{} {}\n", p.name, p.version));
            }
            let names: Vec<String> = mine.iter().map(|p| p.name.clone()).collect();
            let scope = mine.first().map(|p| p.scope.as_str()).unwrap_or("");
            let cmd = core::reinstall_command(source, &names, scope);
            if !cmd.is_empty() {
                s.push_str(&format!("\n# reinstall all:\n{cmd}\n"));
            }
            s.push('\n');
        }
        write_unique(&downloads_dir(), "omauninstaller-backup", "txt", &s)
    }).await.map_err(|e| e.to_string())?
}

// ---------- detail info ----------

fn detail_inner(source: core::Source, name: &str) -> Result<core::DetailInfo, String> {
    core::validate_package_name(source, name)?;
    let mut view = cached_list(false);
    if find_package(&view.packages, source, name).is_err() {
        view = cached_list(true);
    }
    let pkg = find_package(&view.packages, source, name)?;
    let mut d = core::DetailInfo::default();
    let field = |k: &str, v: &str, d: &mut core::DetailInfo| {
        if !v.is_empty() { d.fields.push((k.into(), v.into())); }
    };
    field("name", &pkg.name, &mut d);
    field("display", &pkg.display_name, &mut d);
    field("source", source.as_str(), &mut d);
    field("version", &pkg.version, &mut d);
    field("arch", &pkg.arch, &mut d);
    field("maintainer", &pkg.maintainer, &mut d);
    field("homepage", &pkg.homepage, &mut d);
    field("section", &pkg.section, &mut d);
    field("install_date", &pkg.install_date, &mut d);
    field("reason", if pkg.manual { "manual" } else { "dependency" }, &mut d);
    if pkg.hold { field("hold", "hold/pin", &mut d); }
    if pkg.running { field("running", "yes", &mut d); }
    if pkg.orphan { field("orphan", "yes", &mut d); }
    if !pkg.install_path.is_empty() { field("install_path", &pkg.install_path, &mut d); }
    if !pkg.desktop_path.is_empty() { field("desktop", &pkg.desktop_path, &mut d); }
    d.data_paths = pkg.data_paths.clone();
    d.data_size_kb = pkg.data_size_kb;

    match source {
        core::Source::Apt => {
            if let Ok(o) = run_args("apt-cache", &["show", "--", name]) {
                d.raw = truncate(&o.stdout, 6000);
                for line in o.stdout.lines() {
                    if let Some(v) = line.strip_prefix("Depends:") {
                        d.depends = v.split(',').map(|x| x.trim().split_whitespace().next()
                            .unwrap_or("").to_string()).filter(|x| !x.is_empty()).collect();
                        break;
                    }
                }
            }
            if let Ok(o) = run_args("apt-cache", &["rdepends", "--installed", "--", name]) {
                d.required_by = o.stdout.lines().skip(2)
                    .map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).take(100).collect();
            }
            if let Ok(o) = run_args("dpkg", &["-L", name]) {
                d.files = o.stdout.lines().take(200).map(|l| l.to_string()).collect();
            }
        }
        core::Source::Pacman => {
            if let Ok(o) = run_args("pacman", &["-Qi", "--", name]) {
                d.raw = truncate(&o.stdout, 6000);
                for line in o.stdout.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        match k.trim() {
                            "Depends On" => d.depends = v.split_whitespace()
                                .filter(|x| *x != "None").map(|x| x.to_string()).collect(),
                            "Required By" => d.required_by = v.split_whitespace()
                                .filter(|x| *x != "None").map(|x| x.to_string()).collect(),
                            _ => {}
                        }
                    }
                }
            }
            if let Ok(o) = run_args("pacman", &["-Ql", "--", name]) {
                d.files = o.stdout.lines().take(200)
                    .map(|l| l.splitn(2, ' ').nth(1).unwrap_or(l).to_string()).collect();
            }
        }
        core::Source::Flatpak => {
            if let Ok(o) = run_args("flatpak", &["info", name]) {
                d.raw = truncate(&format!("{}{}", o.stdout, o.stderr), 6000);
            }
            if let Ok(o) = run_args("flatpak", &["info", "--show-permissions", name]) {
                if !o.stdout.trim().is_empty() {
                    d.fields.push(("permissions".into(), truncate(o.stdout.trim(), 800)));
                }
            }
        }
        core::Source::Snap => {
            if let Ok(o) = run_args("snap", &["info", name]) {
                d.raw = truncate(&format!("{}{}", o.stdout, o.stderr), 6000);
                for line in o.stdout.lines() {
                    let t = line.trim();
                    if let Some(v) = t.strip_prefix("publisher:") {
                        d.fields.push(("publisher".into(), v.trim().into()));
                    }
                    if let Some(v) = t.strip_prefix("tracking:") {
                        d.fields.push(("channel".into(), v.trim().into()));
                    }
                }
            }
        }
        core::Source::Local => {
            if !pkg.install_path.is_empty() {
                d.files = vec![pkg.install_path.clone()];
            }
        }
    }
    Ok(d)
}

#[tauri::command]
async fn detail_info(source: String, name: String) -> Result<core::DetailInfo, String> {
    let src = core::Source::from_str(&source).ok_or("unknown source")?;
    tauri::async_runtime::spawn_blocking(move || detail_inner(src, &name))
        .await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let home = home_dir();
    // Canonical check: a symlink inside home pointing outside must not
    // open arbitrary locations.
    let canon = p.canonicalize().unwrap_or_else(|_| p.clone());
    let canon_home = home.canonicalize().unwrap_or_else(|_| home.clone());
    if !(canon.starts_with(&canon_home) || canon.starts_with("/usr")) {
        return Err("path not allowed".into());
    }
    let target = if p.is_dir() { p } else { p.parent().map(|x| x.to_path_buf()).unwrap_or(p) };
    Command::new("xdg-open").arg(&target).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_state,
            list_packages,
            preview_remove,
            execute_remove,
            preview_remove_multi,
            execute_remove_multi,
            execute_remove_batch,
            scan_leftovers,
            preview_cleanup,
            execute_cleanup,
            list_history,
            export_data,
            backup_list,
            detail_info,
            open_path,
            cleaner::scan_cleaner,
            cleaner::preview_cleaner,
            cleaner::execute_cleaner,
            cleaner::clean_stats,
            cleaner::scan_duplicates,
            cleaner::trash_paths,
            cleaner::list_startup_services,
            cleaner::toggle_startup,
            cleaner::toggle_service,
            cleaner::make_restore_point,
            cleaner::list_restore_points,
            cleaner::restore_restore_point,
            cleaner::force_remove,
            cleaner::check_update,
            cleaner::export_error_log,
            cleaner::backup_settings,
            cleaner::restore_settings,
            cleaner::set_clean_schedule,
            cleaner::cleaner_alerts,
            save_settings,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-Uninstaller");
}

// Tests mutate HOME/PATH and the list cache; run them one at a time.
// One shared lock for lib + cleaner tests (separate locks raced on
// the HOME/PATH environment variables).
#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[cfg(test)]
pub(crate) fn test_lock() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_leftovers_scan_and_trash() {
        let _guard = test_lock();
        let old_home = std::env::var("HOME").unwrap_or_default();
        let old_path = std::env::var("PATH").unwrap_or_default();
        let home = std::env::temp_dir()
            .join(format!("omauninstaller-v9-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let mk = |rel: &str, kb: usize| {
            let dir = home.join(rel);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("data.bin"), vec![7u8; kb * 1024]).unwrap();
        };
        mk(".config/google-chrome/Default", 300);
        mk(".cache/google-chrome", 200);
        mk(".mozilla/firefox/abc.default", 250);
        mk(".cache/mozilla/firefox/abc.default", 150);
        mk(".config/BraveSoftware/Brave-Browser/Default", 180);
        mk("snap/firefox/common/.mozilla/firefox", 120);
        mk(".var/app/org.mozilla.firefox/.mozilla/firefox", 110);
        mk(".config/some-old-app", 2048);
        std::env::set_var("HOME", &home);
        std::env::set_var("PATH", "/nonexistent-omauninstaller-test");

        let items = scan_leftovers_inner();
        let browser: Vec<&core::LeftoverItem> = items.iter()
            .filter(|i| i.kind.starts_with("browser-")).collect();
        let paths: Vec<&str> = browser.iter().map(|i| i.path.as_str()).collect();
        for rel in [".config/google-chrome", ".cache/google-chrome",
                    ".mozilla/firefox", ".cache/mozilla/firefox",
                    ".config/BraveSoftware/Brave-Browser",
                    "snap/firefox", ".var/app/org.mozilla.firefox"] {
            assert!(paths.iter().any(|p| p.ends_with(rel)), "missing {rel}: {paths:?}");
        }
        // Generic scan must not duplicate a browser folder.
        assert!(!items.iter().any(|i| i.kind == "data-folder"
            && (i.path.ends_with("google-chrome")
                || i.path.ends_with("BraveSoftware"))));
        // Unrelated orphan folder still found by the generic scan.
        assert!(items.iter().any(|i| i.kind == "data-folder"
            && i.path.ends_with("some-old-app")));
        // Sizes are real.
        let chrome = browser.iter()
            .find(|i| i.path.ends_with(".config/google-chrome")).unwrap();
        assert!(chrome.size_kb >= 300);

        // A working Chrome shortcut means Chrome is installed: hidden.
        let apps = home.join(".local/share/applications");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(apps.join("google-chrome.desktop"),
            "[Desktop Entry]\nName=Google Chrome\nExec=/bin/true %U\n").unwrap();
        let items = scan_leftovers_inner();
        assert!(!items.iter().any(|i| i.path.ends_with(".config/google-chrome")));
        assert!(items.iter().any(|i| i.path.ends_with(".mozilla/firefox")));

        // Cleaning the Firefox profile moves it to the trash (recoverable).
        let ff = items.iter().find(|i| i.path.ends_with(".mozilla/firefox")).unwrap();
        let pv = cleanup_preview_inner(&[ff.id.clone()]);
        assert!(pv.can_execute, "blocked={:?} stale={:?}", pv.blocked, pv.stale_ids);
        // Empty fingerprint must be rejected, never bypass.
        assert!(execute_cleanup_inner(&[ff.id.clone()], "").is_err());
        let res = execute_cleanup_inner(&[ff.id.clone()], &pv.fingerprint).unwrap();
        assert!(res.ok && res.done == 1, "{}", res.output);
        assert!(!home.join(".mozilla/firefox").exists());
        assert!(home.join(".local/share/Trash/files/firefox/data.bin").exists()
            || home.join(".local/share/Trash/files/firefox/abc.default/data.bin").exists());
        // Restore env: leaking HOME/PATH breaks whichever test runs next.
        std::env::set_var("HOME", old_home);
        std::env::set_var("PATH", old_path);
        if let Ok(mut g) = LIST_CACHE.lock() { *g = None; }
        let _ = std::fs::remove_dir_all(&home);
    }
    #[test]
    fn v9_batch_script_runs_and_isolates_failure() {
        let _guard = test_lock();
        let commands = vec![
            vec!["echo".to_string(), "first".to_string()],
            vec!["false".to_string()],
            vec!["echo".to_string(), "third".to_string()],
        ];
        let out = run_cmd(&["/bin/sh".into(), "-c".into(),
                            core::batch_script(&commands)]).unwrap();
        let segs = core::parse_batch_output(
            &format!("{}{}", out.stdout, out.stderr), 3);
        assert_eq!(segs[0], (Some(0), "first".to_string()));
        assert_eq!(segs[1].0, Some(1));
        assert_eq!(segs[2], (Some(0), "third".to_string()));
    }

    #[test]
    fn v9_cache_remove_updates_counts() {
        let _guard = test_lock();
        let mk = |name: &str| core::Package {
            id: format!("apt:{name}"), source: core::Source::Apt,
            name: name.into(), display_name: name.into(), version: "1".into(),
            size_kb: Some(1), description: String::new(), manual: true,
            essential: false, priority: String::new(), scope: String::new(),
            protected_reason: String::new(), warn_reason: String::new(),
            icon: String::new(), install_path: String::new(),
            desktop_path: String::new(), install_date: String::new(),
            arch: String::new(), maintainer: String::new(),
            homepage: String::new(), section: String::new(), running: false,
            orphan: false, residual: false, hold: false,
            update_available: false, duplicate: false,
            data_paths: Vec::new(), data_size_kb: 0,
        };
        let view = ListView {
            packages: vec![mk("a"), mk("b")],
            sources: vec![SourceInfo { source: "apt".into(), available: true,
                                       count: 2, error: String::new() }],
            warnings: Vec::new(), elapsed_ms: 0,
        };
        if let Ok(mut guard) = LIST_CACHE.lock() {
            *guard = Some((home_dir(), std::time::Instant::now(), view));
        }
        cache_remove(&[(core::Source::Apt, "a".to_string())]);
        let after = cached_list(false);
        assert_eq!(after.packages.len(), 1);
        assert_eq!(after.packages[0].name, "b");
        assert_eq!(after.sources[0].count, 1);
        if let Ok(mut guard) = LIST_CACHE.lock() { *guard = None; }
    }


    #[test]
    fn v9_batch_one_pkexec_end_to_end() {
        let _guard = test_lock();
        let home = std::env::temp_dir()
            .join(format!("omauninstaller-v9-batch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let bin = home.join("fakebin");
        std::fs::create_dir_all(&bin).unwrap();
        // Fake pkexec: counts invocations, then runs the command as-is.
        std::fs::write(bin.join("pkexec"), format!(
            "#!/bin/sh\necho x >> {}/pkexec-count\nexec \"$@\"\n",
            home.display())).unwrap();
        // Fake snap: vlc installed until `snap remove vlc` touches state.
        std::fs::write(bin.join("snap"), format!(
            "#!/bin/sh\nif [ \"$1\" = list ]; then\n  echo 'Name Version Rev Tracking Publisher Notes'\n  [ -f {0}/snap-gone ] || echo 'vlc 3.0 1 latest/stable videolan -'\n  exit 0\nfi\nif [ \"$1\" = remove ]; then touch {0}/snap-gone; echo removed; exit 0; fi\nexit 1\n",
            home.display())).unwrap();
        for f in ["pkexec", "snap"] {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(bin.join(f),
                    std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        // Local OMA app under the fake home.
        let opt = home.join(".local/opt/omazip");
        std::fs::create_dir_all(&opt).unwrap();
        std::fs::write(opt.join("omazip"), b"binary").unwrap();
        let apps = home.join(".local/share/applications");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(apps.join("omazip.desktop"), format!(
            "[Desktop Entry]\nName=OMA-Zip\nExec={}/omazip %u\nIcon=omazip\n",
            opt.display())).unwrap();

        let old_home = std::env::var("HOME").unwrap_or_default();
        let old_path = std::env::var("PATH").unwrap_or_default();
        std::env::set_var("HOME", &home);
        std::env::set_var("PATH", format!("{}:/usr/bin:/bin", bin.display()));

        let view = cached_list(true);
        assert!(view.packages.iter().any(|p|
            p.source == core::Source::Snap && p.name == "vlc"),
            "fake snap vlc listed");
        assert!(view.packages.iter().any(|p|
            p.source == core::Source::Local && p.name == "omazip"),
            "local omazip listed");
        let snap_pv = build_preview_multi(core::Source::Snap,
            &["vlc".to_string()], false, false, true).unwrap();
        assert!(snap_pv.can_execute && snap_pv.dry_run_skipped);
        let local_pv = build_preview_multi(core::Source::Local,
            &["omazip".to_string()], false, false, true).unwrap();
        assert!(local_pv.can_execute);

        let batch = execute_batch_inner(&[
            BatchGroupInput { source: "snap".into(), names: vec!["vlc".into()],
                              expected_fingerprint: snap_pv.fingerprint },
            BatchGroupInput { source: "local".into(), names: vec!["omazip".into()],
                              expected_fingerprint: local_pv.fingerprint },
        ], false, false, true).unwrap();

        assert_eq!(batch.password_prompts, 1);
        let count = std::fs::read_to_string(home.join("pkexec-count"))
            .unwrap_or_default();
        assert_eq!(count.lines().count(), 1,
                   "pkexec must run exactly once for the batch");
        assert_eq!(batch.results.len(), 2);
        assert!(batch.results.iter().all(|r| r.ok && r.verified_gone),
                "{:?}", batch.results.iter()
                    .map(|r| (r.source.clone(), r.ok, r.note_key.clone()))
                    .collect::<Vec<_>>());
        assert!(batch.removed.iter().any(|r| r.source == "snap" && r.name == "vlc"));
        assert!(batch.removed.iter().any(|r| r.source == "local" && r.name == "omazip"));
        assert!(!opt.exists(), "local app moved to trash");
        let after = cached_list(false);
        assert!(!after.packages.iter().any(|p| p.name == "vlc" || p.name == "omazip"),
                "cache updated incrementally");

        std::env::set_var("HOME", old_home);
        std::env::set_var("PATH", old_path);
        if let Ok(mut guard) = LIST_CACHE.lock() { *guard = None; }
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    #[ignore]
    fn v9_bench_list() {
        let _guard = test_lock();
        for i in 0..3 {
            let t = std::time::Instant::now();
            let view = cached_list(true);
            eprintln!("list_all #{i}: {} packages, {} ms (reported {} ms)",
                      view.packages.len(), t.elapsed().as_millis(),
                      view.elapsed_ms);
        }
        let t = std::time::Instant::now();
        let view = cached_list(false);
        eprintln!("cached_list: {} packages, {} us",
                  view.packages.len(), t.elapsed().as_micros());
    }


    #[test]
    fn dir_size_hardlink_sparse_symlink() {
        // Real-file probe: preview "frees" double-counted hardlinks and
        // counted a 50MB sparse file at full apparent size.
        let dir = std::env::temp_dir()
            .join(format!("omauninstaller-size-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.bin"), vec![7u8; 300 * 1024]).unwrap();
        std::fs::hard_link(dir.join("a.bin"), dir.join("b.bin")).unwrap();
        std::fs::write(dir.join("c.bin"), vec![8u8; 100 * 1024]).unwrap();
        assert_eq!(dir_size_bytes(&dir, 0), 400 * 1024, "hardlink counted once");
        // sparse: apparent 50MB, allocated ~0
        let sparse = dir.join("sparse.bin");
        {
            use std::io::{Seek, SeekFrom, Write};
            let mut f = std::fs::File::create(&sparse).unwrap();
            f.seek(SeekFrom::Start(50 * 1024 * 1024 - 1)).unwrap();
            f.write_all(b"\0").unwrap();
        }
        let with_sparse = dir_size_bytes(&dir, 0);
        assert!(with_sparse < 400 * 1024 + 64 * 1024,
                "sparse counted allocated only: {with_sparse}");
        // symlink to a big file outside counts 0
        #[cfg(unix)]
        {
            let outside = std::env::temp_dir()
                .join(format!("omauninstaller-size-outside-{}", std::process::id()));
            std::fs::write(&outside, vec![9u8; 2 * 1024 * 1024]).unwrap();
            std::os::unix::fs::symlink(&outside, dir.join("link.bin")).unwrap();
            assert_eq!(dir_size_bytes(&dir, 0), with_sparse, "symlink target not counted");
            let _ = std::fs::remove_file(&outside);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn write_exe(path: &std::path::Path, text: &str) {
        std::fs::write(path, text).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path,
                std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    /// v13: "remove without preview" must still run the safety dry-run:
    /// a companion removal of systemd blocks, the confirmation list is
    /// the full removes list, execution names exactly that list, an
    /// empty fingerprint is rejected, and cleanup autoremove is
    /// previewed + protection-checked. Fake apt only, nothing real.
    #[test]
    fn v13_skip_preview_companion_block_and_exact_execute() {
        let _guard = test_lock();
        let home = std::env::temp_dir()
            .join(format!("omauninstaller-v13-apt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let bin = home.join("fakebin");
        std::fs::create_dir_all(&bin).unwrap();
        let h = home.display().to_string();
        write_exe(&bin.join("dpkg-query"), &format!(
            "#!/bin/sh\n\
             printf 'fakeapp\\t1.0\\t100\\toptional\\tno\\tutils\\tFake\\tamd64\\tMe\\t\\tii \\n'\n\
             printf 'systemd\\t1.0\\t100\\toptional\\tno\\tadmin\\tInit\\tamd64\\tMe\\t\\tii \\n'\n\
             if [ ! -f {h}/gone ]; then\n\
             printf 'fakeapp2\\t1.0\\t100\\toptional\\tno\\tutils\\tFake2\\tamd64\\tMe\\t\\tii \\n'\n\
             printf 'libfake\\t1.0\\t50\\toptional\\tno\\tlibs\\tLib\\tamd64\\tMe\\t\\tii \\n'\n\
             fi\n"));
        write_exe(&bin.join("apt-mark"),
            "#!/bin/sh\n[ \"$1\" = showmanual ] && printf 'fakeapp\\nfakeapp2\\n'\nexit 0\n");
        write_exe(&bin.join("apt-get"), &format!(
            "#!/bin/sh\n\
             case \"$*\" in\n\
             *autoremove*) printf 'Remv libfake [1.0]\\nRemv systemd [1.0]\\n'; exit 0;;\n\
             esac\n\
             if [ \"$1\" = -s ]; then\n\
               case \"$*\" in\n\
               *fakeapp2*) printf 'Remv fakeapp2 [1.0]\\nRemv libfake [1.0]\\n';;\n\
               *fakeapp*) printf 'Remv fakeapp [1.0]\\nRemv systemd [1.0]\\n';;\n\
               *systemd*) printf 'Remv systemd [1.0]\\n';;\n\
               *libfake*) printf 'Remv libfake [1.0]\\n';;\n\
               esac\n\
               exit 0\n\
             fi\n\
             echo \"apt-get $*\" >> {h}/apt-calls\n\
             touch {h}/gone\n\
             echo removed\n"));
        write_exe(&bin.join("pkexec"), &format!(
            "#!/bin/sh\necho x >> {h}/pkexec-count\nexec \"$@\"\n"));
        let old_home = std::env::var("HOME").unwrap_or_default();
        let old_path = std::env::var("PATH").unwrap_or_default();
        let old_xdg = std::env::var("XDG_DATA_HOME").ok();
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
        std::env::set_var("PATH",
            format!("{}:/usr/bin:/bin", bin.display()));
        if let Ok(mut g) = LIST_CACHE.lock() { *g = None; }

        // Skip-preview: companion systemd must block.
        let pv = build_preview_multi(core::Source::Apt,
            &["fakeapp".to_string()], true, false, true).unwrap();
        assert!(pv.dry_run_skipped);
        assert_eq!(pv.removes, vec!["fakeapp", "systemd"],
                   "safety dry-run lists companions even when skipping");
        assert!(pv.blocked.contains(&"systemd".to_string()),
                "blocked: {:?}", pv.blocked);
        assert!(!pv.can_execute);

        // Skip-preview with a safe companion: full list, exact command.
        let pv2 = build_preview_multi(core::Source::Apt,
            &["fakeapp2".to_string()], true, false, true).unwrap();
        assert!(pv2.can_execute, "blocked={:?}", pv2.blocked);
        assert_eq!(pv2.removes, vec!["fakeapp2", "libfake"]);
        assert!(pv2.command_text.contains("fakeapp2 libfake"),
                "exact list: {}", pv2.command_text);
        assert!(!pv2.command_text.contains("--auto-remove"),
                "scope must not grow: {}", pv2.command_text);

        // Cleanup autoremove: preview + protection.
        let view = cached_list(false);
        let leftovers = scan_leftovers_with_view(&view);
        let auto: Vec<&core::LeftoverItem> = leftovers.iter()
            .filter(|i| i.kind == "autoremove").collect();
        let sys_item = auto.iter().find(|i| i.name == "systemd")
            .expect("systemd autoremove candidate listed");
        assert!(!sys_item.blocked.is_empty(),
                "systemd cleanup item must be marked blocked");
        let lib_item = auto.iter().find(|i| i.name == "libfake")
            .expect("libfake autoremove candidate listed");
        let cpv = cleanup_preview_inner(&[lib_item.id.clone()]);
        assert!(cpv.can_execute, "blocked={:?}", cpv.blocked);
        assert_eq!(cpv.items[0].removes, vec!["libfake"]);
        let cpv_sys = cleanup_preview_inner(&[sys_item.id.clone()]);
        assert!(!cpv_sys.can_execute
                && cpv_sys.blocked.contains(&"systemd".to_string()));

        // Empty fingerprint: rejected, pkexec never runs.
        let batch = execute_batch_inner(&[BatchGroupInput {
            source: "apt".into(), names: vec!["fakeapp2".into()],
            expected_fingerprint: String::new(),
        }], true, false, true).unwrap();
        assert!(!batch.results[0].ok);
        assert_eq!(batch.results[0].note_key, "changed");
        assert!(!home.join("pkexec-count").exists(),
                "empty fingerprint must not execute");

        // Correct fingerprint: exactly the previewed list, one pkexec.
        let batch = execute_batch_inner(&[BatchGroupInput {
            source: "apt".into(), names: vec!["fakeapp2".into()],
            expected_fingerprint: pv2.fingerprint.clone(),
        }], true, false, true).unwrap();
        assert!(batch.results[0].ok && batch.results[0].verified_gone,
                "{}", batch.results[0].output);
        assert_eq!(batch.password_prompts, 1);
        let calls = std::fs::read_to_string(home.join("apt-calls"))
            .unwrap_or_default();
        assert!(calls.contains("remove -y -- fakeapp2 libfake"),
                "exact execute: {calls}");
        assert!(!calls.contains("--auto-remove"), "{calls}");
        assert!(batch.removed.iter().any(|r| r.name == "libfake"));

        std::env::set_var("HOME", old_home);
        std::env::set_var("PATH", old_path);
        match old_xdg {
            Some(v) => std::env::set_var("XDG_DATA_HOME", v),
            None => std::env::remove_var("XDG_DATA_HOME"),
        }
        if let Ok(mut g) = LIST_CACHE.lock() { *g = None; }
        let _ = std::fs::remove_dir_all(&home);
    }

    /// v13: local self-install is blocked, its data is never claimed,
    /// and the data dir cannot be trashed.
    #[test]
    fn v13_local_self_blocked() {
        let _guard = test_lock();
        let home = std::env::temp_dir()
            .join(format!("omauninstaller-v13-self-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let opt = home.join(".local/opt/omauninstaller");
        std::fs::create_dir_all(&opt).unwrap();
        std::fs::write(opt.join("omauninstaller"), b"binary").unwrap();
        let apps = home.join(".local/share/applications");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(apps.join("omauninstaller.desktop"), format!(
            "[Desktop Entry]\nName=OMA-Uninstaller\nExec={}/omauninstaller %u\n",
            opt.display())).unwrap();
        let data = home.join(".local/share/omauninstaller");
        std::fs::create_dir_all(data.join("restore-points/x")).unwrap();
        std::fs::write(data.join("settings.json"), "{}").unwrap();
        std::fs::create_dir_all(home.join(".config/omauninstaller")).unwrap();
        std::fs::write(home.join(".config/omauninstaller/cfg"), b"x").unwrap();

        let old_home = std::env::var("HOME").unwrap_or_default();
        let old_path = std::env::var("PATH").unwrap_or_default();
        let old_xdg = std::env::var("XDG_DATA_HOME").ok();
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
        std::env::set_var("PATH", "/nonexistent-omauninstaller-test");
        if let Ok(mut g) = LIST_CACHE.lock() { *g = None; }

        let view = cached_list(true);
        let me = view.packages.iter()
            .find(|p| p.source == core::Source::Local
                      && p.name == "omauninstaller")
            .expect("local self listed");
        assert_eq!(me.protected_reason, "self");
        assert!(data_paths_for(me).is_empty(),
                "own data must never be claimed for purge");
        let pv = build_preview_multi(core::Source::Local,
            &["omauninstaller".to_string()], false, true, true).unwrap();
        assert!(!pv.can_execute && pv.blocked.contains(&"omauninstaller".to_string()));
        assert!(trash_path(&data).is_err(), "data dir trash must refuse");
        assert!(trash_path(&data.join("restore-points")).is_err());
        assert!(data.join("settings.json").exists());
        let leftovers = scan_leftovers_with_view(&view);
        assert!(!leftovers.iter().any(|i| i.path.contains("omauninstaller")),
                "own folders are not leftovers: {:?}",
                leftovers.iter().map(|i| &i.path).collect::<Vec<_>>());

        std::env::set_var("HOME", old_home);
        std::env::set_var("PATH", old_path);
        match old_xdg {
            Some(v) => std::env::set_var("XDG_DATA_HOME", v),
            None => std::env::remove_var("XDG_DATA_HOME"),
        }
        if let Ok(mut g) = LIST_CACHE.lock() { *g = None; }
        let _ = std::fs::remove_dir_all(&home);
    }

    /// v13: list cache expires; settings salvage + corrupt preservation.
    #[test]
    fn v13_cache_ttl_and_settings_salvage() {
        let _guard = test_lock();
        let home = std::env::temp_dir()
            .join(format!("omauninstaller-v13-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".local/share/omauninstaller")).unwrap();
        let old_home = std::env::var("HOME").unwrap_or_default();
        let old_path = std::env::var("PATH").unwrap_or_default();
        let old_xdg = std::env::var("XDG_DATA_HOME").ok();
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
        std::env::set_var("PATH", "/nonexistent-omauninstaller-test");

        // One bad field must not reset the rest.
        std::fs::write(settings_path(),
            r#"{"theme":"mint","lang":"ko","skip_preview":true,
                "excluded":["apt:firefox"],"disk_alert_gb":"oops"}"#).unwrap();
        let s = load_settings();
        assert_eq!(s.theme, "mint");
        assert!(s.skip_preview);
        assert_eq!(s.excluded, vec!["apt:firefox"]);
        assert_eq!(s.disk_alert_gb, 10, "bad field falls back alone");
        // Fully corrupt: defaults + corrupt file preserved, not overwritten.
        std::fs::write(settings_path(), "{not json").unwrap();
        let s = load_settings();
        assert_eq!(s.lang, "ko");
        assert!(!settings_path().exists());
        let preserved = std::fs::read_dir(data_dir()).unwrap().flatten()
            .any(|e| e.file_name().to_string_lossy()
                 .starts_with("settings.json.corrupt-"));
        assert!(preserved, "corrupt settings preserved for inspection");

        // Stale cache entry is refreshed, fresh one is served.
        let mk_view = |name: &str| ListView {
            packages: vec![core::Package {
                id: format!("apt:{name}"), source: core::Source::Apt,
                name: name.into(), display_name: name.into(),
                version: "1".into(), size_kb: Some(1),
                description: String::new(), manual: true, essential: false,
                priority: String::new(), scope: String::new(),
                protected_reason: String::new(), warn_reason: String::new(),
                icon: String::new(), install_path: String::new(),
                desktop_path: String::new(), install_date: String::new(),
                arch: String::new(), maintainer: String::new(),
                homepage: String::new(), section: String::new(),
                running: false, orphan: false, residual: false, hold: false,
                update_available: false, duplicate: false,
                data_paths: Vec::new(), data_size_kb: 0,
            }],
            sources: Vec::new(), warnings: Vec::new(), elapsed_ms: 0,
        };
        if let Ok(mut g) = LIST_CACHE.lock() {
            *g = Some((home.clone(),
                std::time::Instant::now()
                    - std::time::Duration::from_secs(LIST_CACHE_TTL_SECS + 5),
                mk_view("stale-pkg")));
        }
        let view = cached_list(false);
        assert!(!view.packages.iter().any(|p| p.name == "stale-pkg"),
                "expired cache must refresh");
        if let Ok(mut g) = LIST_CACHE.lock() {
            *g = Some((home.clone(), std::time::Instant::now(),
                       mk_view("fresh-pkg")));
        }
        let view = cached_list(false);
        assert!(view.packages.iter().any(|p| p.name == "fresh-pkg"));

        std::env::set_var("HOME", old_home);
        std::env::set_var("PATH", old_path);
        match old_xdg {
            Some(v) => std::env::set_var("XDG_DATA_HOME", v),
            None => std::env::remove_var("XDG_DATA_HOME"),
        }
        if let Ok(mut g) = LIST_CACHE.lock() { *g = None; }
        let _ = std::fs::remove_dir_all(&home);
    }
}
