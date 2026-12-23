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
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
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
