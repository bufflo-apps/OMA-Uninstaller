//! OMA-Uninstaller shell: runs package-manager commands, nothing else.
//! Listing and previews need no root. Removal runs only after the user
//! confirms a preview, through pkexec (flatpak uses its own polkit prompt).
//! The app never asks for or stores a password itself.

use omauninstaller_core as core;
use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;

#[derive(Serialize)]
struct SourceInfo {
    source: String,
    available: bool,
    count: usize,
    error: String,
}

#[derive(Serialize)]
struct ListView {
    packages: Vec<core::Package>,
    sources: Vec<SourceInfo>,
}

#[derive(Serialize)]
struct StateView {
    settings: core::Settings,
    data_path: String,
    has_pkexec: bool,
}

#[derive(Serialize)]
struct RemoveResult {
    ok: bool,
    command_text: String,
    output: String,
    verified_gone: bool,
    /// "", "cancelled" (pkexec dismissed), "no-pkexec", "still-there"
    note_key: String,
}

fn data_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x).join("omauninstaller");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/omauninstaller")
}

fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

fn load_settings() -> core::Settings {
    let mut settings: core::Settings = std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if !settings.lang_set {
        settings.lang = "ko".into();
    }
    settings
}

fn which(prog: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|d| {
                let p = d.join(prog);
                p.is_file()
            })
        })
        .unwrap_or(false)
}

struct CmdOut {
    ok: bool,
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_cmd(cmd: &[String]) -> Result<CmdOut, String> {
    if cmd.is_empty() {
        return Err("empty command".into());
    }
    let out = Command::new(&cmd[0])
        .args(&cmd[1..])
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

fn run_args(prog: &str, args: &[&str]) -> Result<CmdOut, String> {
    let mut cmd = vec![prog.to_string()];
    cmd.extend(args.iter().map(|s| s.to_string()));
    run_cmd(&cmd)
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let head: String = s.chars().take(max).collect();
        format!("{head}\n…(truncated)")
    }
}

// ---------- listing ----------

fn list_all() -> ListView {
    let mut packages = Vec::new();
    let mut sources = Vec::new();

    // apt / dpkg
    if which("dpkg-query") {
        let manual = run_args("apt-mark", &["showmanual"])
            .map(|o| core::parse_name_set(&o.stdout))
            .unwrap_or_default();
        match run_args(
            "dpkg-query",
            &[
                "-W",
                "-f=${Package}\\t${Version}\\t${Installed-Size}\\t${Priority}\\t${Essential}\\t${Section}\\t${binary:Summary}\\n",
            ],
        ) {
            Ok(o) if o.ok => {
                let pkgs = core::parse_dpkg(&o.stdout, &manual);
                sources.push(SourceInfo {
                    source: "apt".into(),
                    available: true,
                    count: pkgs.len(),
                    error: String::new(),
                });
                packages.extend(pkgs);
            }
            Ok(o) => sources.push(SourceInfo {
                source: "apt".into(),
                available: false,
                count: 0,
                error: truncate(o.stderr.trim(), 300),
            }),
            Err(e) => sources.push(SourceInfo {
                source: "apt".into(),
                available: false,
                count: 0,
                error: e,
            }),
        }
    } else {
        sources.push(SourceInfo {
            source: "apt".into(),
            available: false,
            count: 0,
            error: String::new(),
        });
    }

    // pacman (Arch)
    if which("pacman") {
        match run_args("pacman", &["-Qi"]) {
            Ok(o) if o.ok => {
                let pkgs = core::parse_pacman_qi(&o.stdout);
                sources.push(SourceInfo {
                    source: "pacman".into(),
                    available: true,
                    count: pkgs.len(),
                    error: String::new(),
                });
                packages.extend(pkgs);
            }
            Ok(o) => sources.push(SourceInfo {
                source: "pacman".into(),
                available: false,
                count: 0,
                error: truncate(o.stderr.trim(), 300),
            }),
            Err(e) => sources.push(SourceInfo {
                source: "pacman".into(),
                available: false,
                count: 0,
                error: e,
            }),
        }
    } else {
        sources.push(SourceInfo {
            source: "pacman".into(),
            available: false,
            count: 0,
            error: String::new(),
        });
    }

    // flatpak apps
    if which("flatpak") {
        match run_args(
            "flatpak",
            &[
                "list",
                "--app",
                "--columns=application,name,version,size,origin,installation",
            ],
        ) {
            Ok(o) if o.ok => {
                let pkgs = core::parse_flatpak(&o.stdout);
                sources.push(SourceInfo {
                    source: "flatpak".into(),
                    available: true,
                    count: pkgs.len(),
                    error: String::new(),
                });
                packages.extend(pkgs);
            }
            Ok(o) => sources.push(SourceInfo {
                source: "flatpak".into(),
                available: false,
                count: 0,
                error: truncate(o.stderr.trim(), 300),
            }),
            Err(e) => sources.push(SourceInfo {
                source: "flatpak".into(),
                available: false,
                count: 0,
                error: e,
            }),
        }
    } else {
        sources.push(SourceInfo {
            source: "flatpak".into(),
            available: false,
            count: 0,
            error: String::new(),
        });
    }

    // snap
    if which("snap") {
        match run_args("snap", &["list"]) {
            Ok(o) if o.ok => {
                let pkgs = core::parse_snap(&o.stdout);
                sources.push(SourceInfo {
                    source: "snap".into(),
                    available: true,
                    count: pkgs.len(),
                    error: String::new(),
                });
                packages.extend(pkgs);
            }
            Ok(o) => sources.push(SourceInfo {
                source: "snap".into(),
                available: false,
                count: 0,
                error: truncate(o.stderr.trim(), 300),
            }),
            Err(e) => sources.push(SourceInfo {
                source: "snap".into(),
                available: false,
                count: 0,
                error: e,
            }),
        }
    } else {
        sources.push(SourceInfo {
            source: "snap".into(),
            available: false,
            count: 0,
            error: String::new(),
        });
    }

    // Local home installs (OMA / Bufflo etc.) + icons for every source.
    let desktops = read_desktop_dirs();
    let locals = local_packages(&desktops);
    sources.push(SourceInfo {
        source: "local".into(),
        available: true,
        count: locals.len(),
        error: String::new(),
    });
    packages.extend(locals);
    let mut icon_by_key: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for d in &desktops {
        let url = resolve_icon(&d.entry.icon);
        if url.is_empty() {
            continue;
        }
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

    packages.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
            .then(a.source.as_str().cmp(b.source.as_str()))
    });
    ListView { packages, sources }
}

fn find_package(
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

fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

fn norm_key(s: &str) -> String {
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

fn dir_size_kb(path: &std::path::Path, depth: u32) -> u64 {
    if depth > 6 {
        return 0;
    }
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => m.len() / 1024,
        Ok(m) if m.is_dir() => std::fs::read_dir(path)
            .map(|rd| rd.flatten().map(|e| dir_size_kb(&e.path(), depth + 1)).sum())
            .unwrap_or(0),
        _ => 0,
    }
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
        let size = dir_size_kb(&prog_path, 0);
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
            protected_reason: String::new(),
            warn_reason: String::new(),
            icon: resolve_icon(&d.entry.icon),
            install_path: prog_path.display().to_string(),
            desktop_path: d.path.display().to_string(),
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
        let size = dir_size_kb(&p, 0);
        out.push(core::Package {
            id: format!("local:{stem}"),
            source: core::Source::Local,
            name: stem.clone(),
            display_name: stem,
            version: String::new(),
            size_kb: if size > 0 { Some(size) } else { None },
            description: String::new(),
            manual: true,
            essential: false,
            priority: String::new(),
            scope: "oma-bufflo".into(),
            protected_reason: String::new(),
            warn_reason: String::new(),
            icon: String::new(),
            install_path: p.display().to_string(),
            desktop_path: String::new(),
        });
    }
    out
}

/// Exact files a local removal deletes. Everything must stay under $HOME.
fn local_removal_paths(pkg: &core::Package, purge: bool) -> Vec<PathBuf> {
    let home = home_dir();
    let mut paths: Vec<PathBuf> = Vec::new();
    let push = |p: PathBuf, paths: &mut Vec<PathBuf>| {
        if p.starts_with(&home) && p != home && p.exists() && !paths.contains(&p) {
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
        for base in [home.join(".local/share"), home.join(".config")] {
            push(base.join(&pkg.name), &mut paths);
            push(base.join(norm_key(&pkg.name)), &mut paths);
        }
    }
    paths
}

// ---------- preview ----------

fn build_preview(
    source: core::Source,
    name: &str,
    include_deps: bool,
    purge: bool,
) -> Result<core::Preview, String> {
    core::validate_package_name(source, name)?;
    let view = list_all();
    let selected = find_package(&view.packages, source, name)?;
    if source == core::Source::Local {
        let paths = local_removal_paths(&selected, purge);
        let removes: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
        let can = !removes.is_empty();
        return Ok(core::Preview {
            source,
            name: name.to_string(),
            command: removes.clone(),
            command_text: format!("delete files:\n{}", removes.join("\n")),
            removes,
            blocked: Vec::new(),
            warnings: Vec::new(),
            can_execute: can,
            dry_run_ok: can,
            dry_run_output: String::new(),
            note_key: "local-note".into(),
        });
    }
    let command = core::removal_command(source, name, include_deps, purge, &selected.scope);
    let command_text = core::shell_join(&command);

    let mut removes = vec![name.to_string()];
    let mut dry_run_ok = true;
    let mut dry_run_output = String::new();
    let mut note_key = String::new();

    match core::dry_run_command(source, name, include_deps, purge) {
        Some(dry) => match run_cmd(&dry) {
            Ok(o) => {
                dry_run_output = truncate(
                    &format!("{}{}", o.stdout, o.stderr),
                    6000,
                );
                if o.ok {
                    let parsed = match source {
                        core::Source::Apt => core::parse_apt_simulation(&o.stdout),
                        core::Source::Pacman => core::parse_pacman_print(&o.stdout),
                        _ => Vec::new(),
                    };
                    if !parsed.is_empty() {
                        removes = parsed;
                    }
                } else {
                    // e.g. pacman: another package still needs this one.
                    dry_run_ok = false;
                }
            }
            Err(e) => {
                dry_run_ok = false;
                dry_run_output = e;
            }
        },
        None => {
            note_key = match source {
                core::Source::Flatpak => "flatpak-note".into(),
                core::Source::Snap => "snap-note".into(),
                _ => String::new(),
            };
        }
    }

    let (blocked, warnings) = core::assess(source, &selected, &removes, &view.packages);
    let can_execute = dry_run_ok && blocked.is_empty();
    Ok(core::Preview {
        source,
        name: name.to_string(),
        command,
        command_text,
        removes,
        blocked,
        warnings,
        can_execute,
        dry_run_ok,
        dry_run_output,
        note_key,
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
async fn list_packages() -> Result<ListView, String> {
    tauri::async_runtime::spawn_blocking(list_all)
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
) -> Result<RemoveResult, String> {
    let src = core::Source::from_str(&source).ok_or("unknown source")?;
    tauri::async_runtime::spawn_blocking(move || {
        // Re-check the preview right before running: never trust a stale one.
        let preview = build_preview(src, &name, include_deps, purge)?;
        if !preview.can_execute {
            return Ok(RemoveResult {
                ok: false,
                command_text: preview.command_text,
                output: preview.dry_run_output,
                verified_gone: false,
                note_key: "blocked".into(),
            });
        }
        if src == core::Source::Local {
            let home = home_dir();
            let mut lines = Vec::new();
            let mut ok = true;
            for path in &preview.removes {
                let p = PathBuf::from(path);
                if !p.starts_with(&home) || p == home {
                    ok = false;
                    lines.push(format!("skip (outside home): {path}"));
                    continue;
                }
                let r = if p.is_dir() && !p.is_symlink() {
                    std::fs::remove_dir_all(&p)
                } else {
                    std::fs::remove_file(&p)
                };
                match r {
                    Ok(()) => lines.push(format!("deleted: {path}")),
                    Err(e) => { ok = false; lines.push(format!("failed: {path}: {e}")); }
                }
            }
            let view = list_all();
            let verified_gone = !view.packages.iter().any(|p| p.source == src && p.name == name);
            return Ok(RemoveResult {
                ok: ok && verified_gone,
                command_text: preview.command_text,
                output: lines.join("\n"),
                verified_gone,
                note_key: if verified_gone { String::new() } else { "still-there".into() },
            });
        }
        if preview.command.first().map(|s| s.as_str()) == Some("pkexec") && !which("pkexec") {
            return Ok(RemoveResult {
                ok: false,
                command_text: preview.command_text,
                output: String::new(),
                verified_gone: false,
                note_key: "no-pkexec".into(),
            });
        }
        let out = run_cmd(&preview.command)?;
        let output = truncate(&format!("{}{}", out.stdout, out.stderr), 8000);
        // pkexec: 126 = user dismissed / not authorized, 127 = auth failed.
        let note_key = if !out.ok && (out.code == 126 || out.code == 127) {
            "cancelled".to_string()
        } else {
            String::new()
        };
        let verified_gone = if out.ok {
            let view = list_all();
            !view
                .packages
                .iter()
                .any(|p| p.source == src && p.name == name)
        } else {
            false
        };
        Ok(RemoveResult {
            ok: out.ok,
            command_text: preview.command_text,
            output,
            verified_gone,
            note_key: if out.ok && !verified_gone {
                "still-there".into()
            } else {
                note_key
            },
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn save_settings(settings: core::Settings) -> Result<(), String> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::write(settings_path(), text).map_err(|e| e.to_string())
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_state,
            list_packages,
            preview_remove,
            execute_remove,
            save_settings,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-Uninstaller");
}
