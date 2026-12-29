//! v10: CCleaner-style system cleanup + startup/service manager +
//! restore points + force remove + update check + settings backup.
//!
//! Safety rules (same as the rest of the app):
//! - Scanning is read-only. Execution re-scans and only acts on item ids
//!   that still exist, so no arbitrary path can be injected.
//! - Home items go to the trash (recoverable), except emptying the trash
//!   itself. Browser cookies/history and old downloads are never
//!   pre-checked. The running kernel and the newest kernel are protected.
//! - All privileged commands of one run share ONE pkexec call.

use crate::*;
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const APP_VERSION: &str = "0.13.0";

#[derive(Serialize)]
pub struct CleanScan {
    pub items: Vec<core::CleanItem>,
    pub disk_free_kb: u64,
    pub disk_total_kb: u64,
    pub elapsed_ms: u64,
}

#[derive(Serialize)]
pub struct CleanResult {
    pub ok: bool,
    pub output: String,
    pub done: usize,
    pub failed: usize,
    pub frees_kb: u64,
    pub done_ids: Vec<String>,
    pub failed_ids: Vec<String>,
    pub password_prompts: usize,
}

fn item(category: &str, label: String, path: &Path, size_kb: u64,
        action: &str, default_checked: bool, warn: &str) -> core::CleanItem {
    core::CleanItem {
        id: format!("{category}:{}", path.display()),
        category: category.into(),
        label,
        path: path.display().to_string(),
        size_kb,
        action: action.into(),
        command: Vec::new(),
        command_text: String::new(),
        default_checked,
        warn: warn.into(),
        privileged: false,
        removes: Vec::new(),
        blocked: Vec::new(),
        paths: Vec::new(),
    }
}

fn priv_item(category: &str, label: String, size_kb: u64,
             command: Vec<String>, warn: &str) -> core::CleanItem {
    core::CleanItem {
        id: format!("{category}:{}", command.join(" ")),
        category: category.into(),
        label,
        path: String::new(),
        size_kb,
        action: "priv-command".into(),
        // Display the real command, pkexec included (the batch strips
        // it and runs everything under one password prompt).
        command_text: format!("pkexec {}", core::shell_join(&command)),
        command,
        default_checked: false,
        warn: warn.into(),
        privileged: true,
        removes: Vec::new(),
        blocked: Vec::new(),
        paths: Vec::new(),
    }
}

fn mtime_secs(path: &Path) -> u64 {
    std::fs::symlink_metadata(path).ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs()).unwrap_or(0)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or(0)
}

/// Real uid of this process. The UID environment variable is NOT
/// exported by shells/desktop sessions, so reading it (the old way)
/// silently disabled the /tmp owner check entirely.
fn current_uid() -> Option<u32> {
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("Uid:") {
                if let Some(first) = rest.split_whitespace().next() {
                    if let Ok(uid) = first.parse::<u32>() {
                        return Some(uid);
                    }
                }
            }
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(m) = std::fs::metadata("/proc/self") {
            return Some(m.uid());
        }
    }
    None
}

/// Newest mtime inside a path (the path itself included). A /tmp
/// directory created days ago can hold a file written a minute ago;
/// the directory mtime alone would mark fresh work as deletable.
fn newest_mtime_secs(path: &Path, depth: u32) -> u64 {
    let mut newest = mtime_secs(path);
    if depth > 64 { return newest; }
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.is_dir() {
            if let Ok(rd) = std::fs::read_dir(path) {
                for e in rd.flatten() {
                    newest = newest.max(newest_mtime_secs(&e.path(), depth + 1));
                }
            }
        }
    }
    newest
}

/// One /tmp entry this user may delete: owned by me and untouched
/// (including everything inside it) for more than a day.
fn temp_entry_deletable(path: &Path, uid: Option<u32>) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (uid, std::fs::symlink_metadata(path)) {
            (Some(u), Ok(m)) if m.uid() == u => {}
            _ => return false,
        }
    }
    now_secs().saturating_sub(newest_mtime_secs(path, 0)) >= 86400
}

/// Free/total space of the filesystem holding `path` (statvfs via df -kP
/// fallback-free: parse `df` output only when available).
fn disk_space_kb(path: &Path) -> (u64, u64) {
    let out = run_args("df", &["-kP", &path.display().to_string()]);
    if let Ok(o) = out {
        if let Some(line) = o.stdout.lines().nth(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() >= 4 {
                let total = f[1].parse::<u64>().unwrap_or(0);
                let free = f[3].parse::<u64>().unwrap_or(0);
                return (free, total);
            }
        }
    }
    (0, 0)
}

fn browser_cache_rels() -> HashSet<String> {
    core::BROWSERS.iter()
        .flat_map(|b| b.paths.iter())
        .filter(|p| p.what == "cache")
        .map(|p| p.rel.to_string())
        .collect()
}

fn scan_cleaner_inner() -> CleanScan {
    scan_cleaner_inner_fresh(false)
}

/// `fresh`: re-list installed programs first (destructive paths and
/// their previews must never judge leftovers/kernels from a stale
/// cache -- a just-installed browser's profile is not a leftover).
fn scan_cleaner_inner_fresh(fresh: bool) -> CleanScan {
    let started = std::time::Instant::now();
    let home = home_dir();
    let mut items: Vec<core::CleanItem> = Vec::new();
    let browser_caches = browser_cache_rels();

    // 1) App cache: each ~/.cache subfolder (browser caches are separate
    //    items below so they are not counted twice).
    let cache_dir = home.join(".cache");
    if let Ok(rd) = std::fs::read_dir(&cache_dir) {
        for e in rd.flatten() {
            let path = e.path();
            let rel = format!(".cache/{}", e.file_name().to_string_lossy());
            if rel == ".cache/thumbnails" {
                let kb = dir_size_kb(&path, 0);
                if kb > 0 {
                    items.push(item("thumbnail", "썸네일 캐시".into(), &path, kb,
                                    "trash", true, ""));
                }
                continue;
            }
            if browser_caches.contains(&rel) { continue; }
            // Never offer OMA-Uninstaller's own cache/data as cleanup.
            if core::is_self_name(&e.file_name().to_string_lossy())
                || is_protected_home_path(&path) { continue; }
            let kb = dir_size_kb(&path, 0);
            if kb >= 1024 {
                items.push(item("app-cache",
                    format!("앱 캐시: {}", e.file_name().to_string_lossy()),
                    &path, kb, "trash", true, ""));
            }
        }
    }

    // 1b) Temp files: my own files in /tmp older than a day.
    let uid = current_uid();
    let mut temp_kb = 0u64;
    let mut temp_paths: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/tmp") {
        for e in rd.flatten() {
            let path = e.path();
            if !temp_entry_deletable(&path, uid) { continue; }
            temp_kb += dir_size_kb(&path, 0);
            temp_paths.push(path);
        }
    }
    if temp_kb > 0 {
        let mut it = item("temp",
            format!("임시 파일 (/tmp, 하루 지난 내 파일 {}개)", temp_paths.len()),
            Path::new("/tmp"), temp_kb, "temp-delete", true,
            "휴지통을 거치지 않고 바로 지워요 (임시 파일이라 복원 불필요)");
        it.id = "temp:/tmp-mine".into();
        it.paths = temp_paths.iter()
            .map(|p| p.display().to_string()).collect();
        items.push(it);
    }

    // 2) Browser cache / cookies / history, per browser. Cache is
    //    pre-checked; cookies/history never are (login sessions go away).
    for spec in core::BROWSERS {
        for bp in spec.paths {
            let path = home.join(bp.rel);
            if !path.exists() { continue; }
            if bp.what == "cache" {
                let kb = dir_size_kb(&path, 0);
                if kb > 0 {
                    items.push(item("browser-cache",
                        format!("{} 캐시", spec.display),
                        &path, kb, "trash", true, ""));
                }
            }
        }
        // Cookie/history files inside the profile (Chromium + Firefox).
        for bp in spec.paths.iter().filter(|p| p.what == "profile") {
            let profile = home.join(bp.rel);
            if !profile.is_dir() { continue; }
            let mut kb = 0u64;
            let mut found: Vec<PathBuf> = Vec::new();
            let mut seen_canon: HashSet<PathBuf> = HashSet::new();
            let mut consider = |f: PathBuf, kb: &mut u64,
                                found: &mut Vec<PathBuf>| {
                if f.is_file() {
                    // Same file via a symlinked subdir counts once.
                    let canon = f.canonicalize().unwrap_or_else(|_| f.clone());
                    if seen_canon.insert(canon) {
                        *kb += dir_size_kb(&f, 0);
                        found.push(f);
                    }
                }
            };
            for name in ["Default/Cookies", "Default/History",
                         "Default/Network/Cookies", "Cookies", "History",
                         "cookies.sqlite", "places.sqlite"] {
                consider(profile.join(name), &mut kb, &mut found);
            }
            // Firefox profiles live one level down (*.default*).
            if let Ok(rd) = std::fs::read_dir(&profile) {
                for e in rd.flatten() {
                    if !e.path().is_dir() { continue; }
                    for name in ["cookies.sqlite", "places.sqlite"] {
                        consider(e.path().join(name), &mut kb, &mut found);
                    }
                }
            }
            if !found.is_empty() {
                let mut it = item("browser-data",
                    format!("{} 쿠키·방문기록 ({}개 파일)", spec.display, found.len()),
                    &profile, kb, "browser-data", false,
                    "로그인 상태와 방문기록이 사라져요. 브라우저를 닫고 실행하세요");
                it.id = format!("browser-data:{}", profile.display());
                it.paths = found.iter()
                    .map(|p| p.display().to_string()).collect();
                items.push(it);
            }
        }
    }

    // 3) Trash + old downloads.
    let trash = home.join(".local/share/Trash/files");
    // Emptying also deletes Trash/info, so count both.
    let trash_kb = (dir_size_bytes(&trash, 0)
        + dir_size_bytes(&home.join(".local/share/Trash/info"), 0))
        .div_ceil(1024);
    if trash_kb > 0 {
        let mut it = item("trash", "휴지통 비우기".into(), &trash, trash_kb,
                        "empty-trash", false,
                        "휴지통 안 파일이 영구 삭제돼요");
        // Exact entries previewed; trash added later is not emptied.
        for sub in ["files", "info"] {
            if let Ok(rd) = std::fs::read_dir(
                home.join(".local/share/Trash").join(sub)) {
                for e in rd.flatten() {
                    it.paths.push(e.path().display().to_string());
                }
            }
        }
        it.paths.sort();
        items.push(it);
    }
    let downloads = downloads_dir();
    if let Ok(rd) = std::fs::read_dir(&downloads) {
        for e in rd.flatten() {
            let path = e.path();
            if !path.is_file() { continue; }
            let age_days = now_secs().saturating_sub(mtime_secs(&path)) / 86400;
            if age_days >= 90 {
                let kb = dir_size_kb(&path, 0);
                if kb >= 1024 {
                    items.push(item("old-downloads",
                        format!("오래된 다운로드: {} ({}일 전)",
                                e.file_name().to_string_lossy(), age_days),
                        &path, kb, "trash", false, ""));
                }
            }
        }
    }

    // 4) Journal + system logs.
    if which("journalctl") {
        if let Ok(o) = run_args("journalctl", &["--disk-usage"]) {
            // "Archived and active journals take up 1.2G in the file system."
            let kb = parse_human_kb(&o.stdout);
            if kb > 200 * 1024 {
                items.push(priv_item("journal",
                    "systemd 저널 줄이기 (200MB까지만 남김)".into(), kb - 200 * 1024,
                    vec!["journalctl".into(), "--vacuum-size=200M".into()],
                    "오래된 시스템 로그가 지워져요"));
            }
        }
    }
    // Size = exactly what the command deletes (30+ day old *.gz under
    // /var/log), not the whole /var/log tree.
    fn old_gz_bytes(dir: &Path, depth: u32) -> u64 {
        if depth > 8 { return 0; }
        let mut total = 0u64;
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() && !p.is_symlink() {
                    total += old_gz_bytes(&p, depth + 1);
                } else if p.extension().map(|x| x == "gz").unwrap_or(false)
                    && now_secs().saturating_sub(mtime_secs(&p)) > 30 * 86400 {
                    total += dir_size_bytes(&p, 0);
                }
            }
        }
        total
    }
    fn old_gz_files(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
        if depth > 8 { return; }
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() && !p.is_symlink() {
                    old_gz_files(&p, depth + 1, out);
                } else if p.extension().map(|x| x == "gz").unwrap_or(false)
                    && now_secs().saturating_sub(mtime_secs(&p)) > 30 * 86400 {
                    out.push(p);
                }
            }
        }
    }
    let mut log_files: Vec<PathBuf> = Vec::new();
    old_gz_files(Path::new("/var/log"), 0, &mut log_files);
    log_files.sort();
    let log_kb = old_gz_bytes(Path::new("/var/log"), 0).div_ceil(1024);
    if log_kb > 0 && !log_files.is_empty() {
        // Exact file list, not `find -delete`: logs that age past 30
        // days after the preview are not silently included.
        let mut cmd: Vec<String> = vec!["rm".into(), "-f".into(), "--".into()];
        cmd.extend(log_files.iter().map(|p| p.display().to_string()));
        let mut it = priv_item("system-logs",
            format!("오래된 시스템 로그 삭제 (/var/log, 30일 지난 압축 로그 {}개)",
                    log_files.len()),
            log_kb, cmd,
            "오래된 시스템 로그가 영구 삭제돼요");
        it.paths = log_files.iter().map(|p| p.display().to_string()).collect();
        items.push(it);
    }

    // 5) Package caches + unused Flatpak + old Snap revisions.
    for (label, dir, cmd) in [
        ("apt 패키지 캐시", "/var/cache/apt/archives",
         vec!["apt-get", "clean"]),
        ("pacman 패키지 캐시", "/var/cache/pacman/pkg",
         vec!["pacman", "-Scc", "--noconfirm"]),
        ("dnf 패키지 캐시", "/var/cache/dnf",
         vec!["dnf", "clean", "all"]),
    ] {
        let kb = dir_size_kb(Path::new(dir), 0);
        if kb > 0 {
            items.push(priv_item("pkg-cache", label.into(), kb,
                cmd.iter().map(|s| s.to_string()).collect(),
                "다시 설치할 때 패키지를 다시 받아야 해요"));
        }
    }
    let view = if fresh { fresh_list() } else { cached_list(false) };
    let leftovers = scan_leftovers_with_view(&view);
    for it in &leftovers {
        match it.kind.as_str() {
            "flatpak-runtime" => {
                let user = it.path.to_lowercase().contains("user");
                let mut cmd = vec!["flatpak".to_string(), "uninstall".into(),
                                   "-y".into()];
                cmd.push(if user { "--user".into() } else { "--system".into() });
                cmd.push(it.name.clone());
                let mut ci = priv_item("flatpak-unused",
                    format!("안 쓰는 Flatpak 런타임: {}", it.name),
                    it.size_kb, cmd, "");
                ci.privileged = !user;
                ci.action = if user { "command".into() } else { "priv-command".into() };
                ci.default_checked = it.blocked.is_empty();
                ci.removes = vec![it.name.clone()];
                ci.blocked = it.blocked.clone();
                items.push(ci);
            }
            "snap-revision" => {
                let mut ci = priv_item("snap-revision",
                    format!("옛 Snap 리비전: {} (rev {})", it.name, it.path),
                    it.size_kb,
                    vec!["snap".into(), "remove".into(), it.name.clone(),
                         format!("--revision={}", it.path)], "");
                ci.default_checked = it.blocked.is_empty();
                ci.removes = vec![format!("{}@{}", it.name, it.path)];
                ci.blocked = it.blocked.clone();
                items.push(ci);
            }
            // 7) Broken shortcuts/autostart + empty folders + residual
            //    folders come from the leftover scan (accuracy: matched
            //    against the installed list there).
            "broken-desktop" | "broken-autostart" | "broken-service" => {
                let mut ci = item("broken",
                    format!("{}: {}", kind_label(&it.kind), it.name),
                    Path::new(&it.path), it.size_kb, "trash",
                    it.blocked.is_empty(), "");
                ci.blocked = it.blocked.clone();
                ci.paths = vec![it.path.clone()];
                items.push(ci);
            }
            "empty-folder" => {
                let mut ci = item("empty-folder",
                    format!("빈 폴더: {}", it.name),
                    Path::new(&it.path), 0, "trash",
                    it.blocked.is_empty(), "");
                ci.blocked = it.blocked.clone();
                ci.paths = vec![it.path.clone()];
                items.push(ci);
            }
            "data-folder" => {
                let mut ci = item("residual",
                    format!("주인 없는 설정·데이터 폴더: {}", it.name),
                    Path::new(&it.path), it.size_kb, "trash", false,
                    "설치된 프로그램과 이름이 맞는 곳이 없어요. 확인하고 선택하세요");
                ci.blocked = it.blocked.clone();
                ci.paths = vec![it.path.clone()];
                items.push(ci);
            }
            _ => {}
        }
    }

    // 6) Old kernels: running + newest are protected.
    let running = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string()).unwrap_or_default();
    let kernel_pkgs: Vec<(String, u64)> = view.packages.iter()
        .filter(|p| p.source == core::Source::Apt)
        .map(|p| (p.name.clone(), p.size_kb.unwrap_or(0)))
        .collect();
    for (name, kb) in core::old_kernel_packages(&kernel_pkgs, &running) {
        let mut ci = priv_item("old-kernel",
            format!("오래된 커널: {name}"), kb,
            vec!["env".into(), "DEBIAN_FRONTEND=noninteractive".into(),
                 "apt-get".into(), "purge".into(), "-y".into(), "--".into(),
                 name],
            "현재 커널과 가장 새 커널은 보호돼요");
        ci.default_checked = false;
        ci.removes = vec![ci.command.last().cloned().unwrap_or_default()];
        items.push(ci);
    }

    // No path may be counted twice: the same folder can arrive as
    // app-cache AND residual, and ~/.cache/mozilla (app-cache) contains
    // the Firefox/SeaMonkey browser caches listed separately. Keeping
    // both double-counted the preview total and made the second delete
    // fail with "No such file". Specific categories win over generic
    // ones; an item whose path contains or is contained by a kept
    // item's path is dropped.
    fn clean_priority(category: &str) -> u8 {
        match category {
            "browser-cache" | "browser-data" | "thumbnail" | "trash"
            | "old-downloads" | "broken" | "empty-folder" => 0,
            "app-cache" => 1,
            "residual" => 2,
            _ => 3,
        }
    }
    items.sort_by(|a, b| clean_priority(&a.category)
        .cmp(&clean_priority(&b.category))
        .then(b.path.len().cmp(&a.path.len())));
    let mut kept: Vec<core::CleanItem> = Vec::new();
    for it in items {
        let dup_id = kept.iter().any(|k| k.id == it.id);
        // The temp item's path is /tmp itself (display only; it deletes
        // selected entries inside), so it never overlaps home items.
        let overlaps = it.category != "temp" && !it.path.is_empty()
            && kept.iter().any(|k| {
            k.category != "temp" && !k.path.is_empty()
                && (Path::new(&it.path).starts_with(&k.path)
                    || Path::new(&k.path).starts_with(&it.path))
        });
        if !dup_id && !overlaps {
            kept.push(it);
        }
    }
    let mut items = kept;
    items.sort_by(|a, b| a.category.cmp(&b.category)
        .then(b.size_kb.cmp(&a.size_kb)));
    let (free, total) = disk_space_kb(&home);
    CleanScan {
        items,
        disk_free_kb: free,
        disk_total_kb: total,
        elapsed_ms: started.elapsed().as_millis() as u64,
    }
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "broken-desktop" => "깨진 바로가기",
        "broken-autostart" => "깨진 자동시작",
        "broken-service" => "깨진 서비스",
        _ => "깨진 항목",
    }
}

/// "1.2G" / "512.0M" / "64K" inside a line -> KB.
fn parse_human_kb(text: &str) -> u64 {
    for tok in text.split_whitespace() {
        let t = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.');
        if t.len() < 2 { continue; }
        let (num, unit) = t.split_at(t.len() - 1);
        if let Ok(v) = num.parse::<f64>() {
            let mult = match unit {
                "K" => 1.0, "M" => 1024.0, "G" => 1024.0 * 1024.0,
                "T" => 1024.0 * 1024.0 * 1024.0,
                _ => continue,
            };
            return (v * mult) as u64;
        }
    }
    0
}

#[tauri::command]
pub async fn scan_cleaner() -> Result<CleanScan, String> {
    tauri::async_runtime::spawn_blocking(scan_cleaner_inner)
        .await.map_err(|e| e.to_string())
}

fn clean_history_path() -> PathBuf { data_dir().join("clean-history.json") }

fn load_clean_records() -> Vec<core::CleanRecord> {
    std::fs::read_to_string(clean_history_path()).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn append_clean_record(rec: core::CleanRecord) {
    let mut all = load_clean_records();
    all.push(rec);
    if all.len() > 500 { all.drain(0..all.len() - 500); }
    if let Ok(text) = serde_json::to_string_pretty(&all) {
        let _ = write_atomic(&clean_history_path(), &text);
    }
}

#[derive(Serialize)]
pub struct CleanStats {
    pub total_frees_kb: u64,
    pub runs: usize,
    pub records: Vec<core::CleanRecord>,
}

#[tauri::command]
pub fn clean_stats() -> CleanStats {
    let mut records = load_clean_records();
    let total = records.iter().map(|r| r.frees_kb).sum();
    let runs = records.len();
    records.reverse();
    CleanStats { total_frees_kb: total, runs, records }
}

#[derive(Serialize)]
pub struct CleanPreview {
    pub items: Vec<core::CleanItem>,
    pub fingerprint: String,
    pub blocked: Vec<String>,
    pub stale_ids: Vec<String>,
    pub can_execute: bool,
}

/// Cleaner preview (v13): fresh re-scan + simulation of package items
/// (old kernels above all: purging one can pull companion packages,
/// which must be listed and protection-checked before confirmation).
/// Execution requires this preview's fingerprint and runs exactly the
/// previewed scope.
fn preview_cleaner_inner(ids: &[String]) -> CleanPreview {
    preview_cleaner_inner_fresh(ids, true)
}

fn preview_cleaner_inner_fresh(ids: &[String], fresh: bool) -> CleanPreview {
    let scan = scan_cleaner_inner_fresh(fresh);
    let mut items: Vec<core::CleanItem> = scan.items.into_iter()
        .filter(|it| ids.contains(&it.id)).collect();
    let stale_ids: Vec<String> = ids.iter()
        .filter(|id| !items.iter().any(|it| &it.id == *id))
        .cloned().collect();
    let settings = load_settings();
    let view = cached_list(false);
    let running = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string()).unwrap_or_default();

    for it in items.iter_mut() {
        if it.category == "old-kernel" {
            let name = it.command.last().cloned().unwrap_or_default();
            let dry: Vec<String> = vec!["apt-get".into(), "-s".into(),
                "purge".into(), "--".into(), name.clone()];
            match run_cmd(&dry) {
                Ok(o) if o.ok => {
                    let removes = core::parse_apt_simulation(&o.stdout);
                    if removes.is_empty() {
                        it.blocked.push(format!(
                            "simulation removed nothing: {name}"));
                    } else {
                        // Companions of the SAME old kernel version are
                        // the point of this item; anything else protected
                        // (running/newest kernel, system core, self,
                        // excluded) blocks it.
                        let ver = core::kernel_version_of(&name);
                        for n in &removes {
                            let same_kernel = ver.is_some()
                                && core::kernel_version_of(n) == ver;
                            let pkg = view.packages.iter().find(|p|
                                p.source == core::Source::Apt && &p.name == n);
                            let (essential, priority) = pkg
                                .map(|p| (p.essential, p.priority.as_str()))
                                .unwrap_or((false, ""));
                            if !same_kernel
                                && !core::protected_reason(core::Source::Apt,
                                    n, essential, priority).is_empty() {
                                it.blocked.push(n.clone());
                            }
                            if core::is_self_name(n)
                                || settings.excluded.contains(
                                    &format!("apt:{n}")) {
                                it.blocked.push(n.clone());
                            }
                            if let Some(kv) = core::kernel_version_of(n) {
                                let running_ver: String = running.chars()
                                    .take_while(|c| c.is_ascii_digit()
                                        || *c == '.' || *c == '-')
                                    .collect();
                                if kv == running_ver.trim_end_matches('-') {
                                    it.blocked.push(n.clone());
                                }
                            }
                        }
                        it.removes = removes;
                        it.command = core::removal_command_exact(
                            core::Source::Apt, &it.removes, true, "");
                        // Privileged batch strips pkexec; display full.
                        it.command_text = core::shell_join(&it.command);
                    }
                }
                Ok(o) => it.blocked.push(format!(
                    "dry-run failed: {}{}", o.stdout.trim(), o.stderr.trim())),
                Err(e) => it.blocked.push(format!("dry-run failed: {e}")),
            }
        }
        if matches!(it.category.as_str(), "flatpak-unused" | "snap-revision") {
            for n in &it.removes {
                let bare = n.split('@').next().unwrap_or(n);
                if core::is_self_name(bare) {
                    it.blocked.push(n.clone());
                }
            }
        }
        if it.action == "trash" && is_protected_home_path(Path::new(&it.path)) {
            it.blocked.push(it.path.clone());
        }
        it.blocked.sort(); it.blocked.dedup();
    }
    let mut parts: Vec<String> = items.iter().map(|i| format!(
        "{}|{}|{}|{}|{}|{}|{}", i.id, i.category, i.action, i.path,
        i.removes.join(","), i.paths.join(","), i.command_text)).collect();
    for id in &stale_ids {
        parts.push(format!("stale|{id}"));
    }
    let fingerprint = core::items_fingerprint(&parts);
    let mut blocked: Vec<String> = items.iter()
        .flat_map(|i| i.blocked.iter().cloned()).collect();
    blocked.sort(); blocked.dedup();
    let can_execute = !items.is_empty() && blocked.is_empty()
        && stale_ids.is_empty();
    CleanPreview { items, fingerprint, blocked, stale_ids, can_execute }
}

fn execute_cleaner_inner(ids: &[String], expected_fingerprint: &str)
    -> Result<CleanResult, String> {
    if expected_fingerprint.trim().is_empty() {
        return Err("미리보기 지문이 없어요. 다시 검사하고 미리보기 후 실행하세요.".into());
    }
    let preview = preview_cleaner_inner_fresh(ids, false);
    if !core::fingerprint_matches(expected_fingerprint, &preview.fingerprint) {
        return Err("미리보기 이후 목록이 바뀌어서 실행하지 않았어요. 다시 검사·미리보기하세요.".into());
    }
    let items = preview.items;
    let stale_ids = preview.stale_ids;
    if items.is_empty() {
        return Ok(CleanResult { ok: false,
            output: "청소할 항목이 없어요 (다시 검사하세요)".into(),
            done: 0, failed: ids.len(), frees_kb: 0,
            done_ids: Vec::new(), failed_ids: ids.to_vec(),
            password_prompts: 0 });
    }
    let home = home_dir();
    let mut lines: Vec<String> = Vec::new();
    let mut done_ids: Vec<String> = Vec::new();
    let mut failed_ids: Vec<String> = Vec::new();
    let mut frees = 0u64;
    let mut mark = |id: &str, ok: bool, size: u64,
                    done_ids: &mut Vec<String>, failed_ids: &mut Vec<String>,
                    frees: &mut u64| {
        if ok { done_ids.push(id.to_string()); *frees += size; }
        else { failed_ids.push(id.to_string()); }
    };
    // Blocked items never run.
    let runnable: Vec<&core::CleanItem> = items.iter()
        .filter(|i| i.blocked.is_empty()).collect();
    for it in items.iter().filter(|i| !i.blocked.is_empty()) {
        lines.push(format!("차단 (시스템 핵심/자기 자신/제외): {} ({})",
            it.label, it.blocked.join(", ")));
        failed_ids.push(it.id.clone());
    }

    // Privileged commands: ONE pkexec for the whole run, old-kernel
    // groups scope-guarded inside the same script.
    let priv_items: Vec<&&core::CleanItem> =
        runnable.iter().filter(|i| i.privileged).collect();
    let mut password_prompts = 0usize;
    if !priv_items.is_empty() {
        if !which("pkexec") {
            for it in &priv_items {
                lines.push(format!("실패 (pkexec 없음): {}", it.command_text));
                mark(&it.id, false, 0, &mut done_ids, &mut failed_ids, &mut frees);
            }
        } else {
            password_prompts = 1;
            let commands: Vec<Vec<String>> =
                priv_items.iter().map(|i| {
                    // Batch script strips a leading pkexec; commands
                    // stored without it run as root inside the batch.
                    if core::command_needs_pkexec(&i.command) {
                        i.command.clone()
                    } else {
                        let mut c = vec!["pkexec".to_string()];
                        c.extend(i.command.iter().cloned());
                        c
                    }
                }).collect();
            let guards: Vec<Option<core::RemovalGuard>> = priv_items.iter()
                .map(|i| if i.category == "old-kernel" {
                    Some(core::RemovalGuard {
                        source: core::Source::Apt,
                        removes: i.removes.clone(), purge: true,
                    })
                } else { None }).collect();
            match run_cmd(&core::privileged_batch_command_guarded(
                    &commands, &guards)) {
                Ok(out) => {
                    let combined = format!("{}{}", out.stdout, out.stderr);
                    let segments = core::parse_batch_output(&combined, priv_items.len());
                    for (it, (code, text)) in priv_items.iter().zip(segments.iter()) {
                        let ok = *code == Some(0);
                        if ok {
                            lines.push(format!("완료: {}", it.label));
                            if it.category == "old-kernel" {
                                let removed: Vec<(core::Source, String)> =
                                    it.removes.iter()
                                        .map(|n| (core::Source::Apt, n.clone()))
                                        .collect();
                                cache_remove(&removed);
                            }
                        } else if *code == Some(99) {
                            lines.push(format!(
                                "차단 (미리보기 이후 범위가 바뀌었어요): {}\n{}",
                                it.label, text.trim()));
                        } else {
                            lines.push(format!("실패: {}\n{}", it.label, text.trim()));
                        }
                        mark(&it.id, ok, it.size_kb,
                             &mut done_ids, &mut failed_ids, &mut frees);
                    }
                }
                Err(e) => {
                    for it in &priv_items {
                        lines.push(format!("실패: {}: {e}", it.label));
                        mark(&it.id, false, 0, &mut done_ids, &mut failed_ids, &mut frees);
                    }
                }
            }
        }
    }

    for it in runnable.iter().filter(|i| !i.privileged) {
        let result: Result<(), String> = (|| {
            match it.action.as_str() {
                "trash" => trash_path(Path::new(&it.path)),
                "empty-trash" => {
                    // Only the exact entries from the preview.
                    let trash = home.join(".local/share/Trash");
                    for p in &it.paths {
                        let path = PathBuf::from(p);
                        if !path.starts_with(&trash) {
                            return Err(format!("outside trash: {p}"));
                        }
                        if path.is_dir() && !path.is_symlink() {
                            std::fs::remove_dir_all(&path)
                                .map_err(|e| e.to_string())?;
                        } else if path.exists() || path.is_symlink() {
                            std::fs::remove_file(&path)
                                .map_err(|e| e.to_string())?;
                        }
                    }
                    Ok(())
                }
                "temp-delete" => {
                    // Only the exact previewed entries, re-checked for
                    // owner/age at delete time.
                    let uid = current_uid();
                    let mut failed = 0usize;
                    for p in &it.paths {
                        let path = PathBuf::from(p);
                        if path.parent() != Some(Path::new("/tmp"))
                            || !temp_entry_deletable(&path, uid) {
                            failed += 1;
                            continue;
                        }
                        let r = if path.is_dir() && !path.is_symlink() {
                            std::fs::remove_dir_all(&path)
                        } else {
                            std::fs::remove_file(&path)
                        };
                        if r.is_err() { failed += 1; }
                    }
                    if failed > 0 {
                        Err(format!("임시 파일 {failed}개를 지우지 못했어요"))
                    } else {
                        Ok(())
                    }
                }
                "browser-data" => {
                    // Only the exact cookie/history files previewed.
                    for p in &it.paths {
                        let f = PathBuf::from(p);
                        if !f.starts_with(&home) {
                            return Err("outside home".into());
                        }
                        if f.is_file() { trash_path(&f)?; }
                    }
                    Ok(())
                }
                "command" => {
                    let out = run_cmd(&it.command)?;
                    if out.ok { Ok(()) }
                    else { Err(format!("{}{}", out.stdout, out.stderr)) }
                }
                other => Err(format!("unknown action {other}")),
            }
        })();
        match result {
            Ok(()) => {
                lines.push(format!("완료: {}", it.label));
                mark(&it.id, true, it.size_kb,
                     &mut done_ids, &mut failed_ids, &mut frees);
            }
            Err(e) => {
                lines.push(format!("실패: {}: {e}", it.label));
                mark(&it.id, false, 0, &mut done_ids, &mut failed_ids, &mut frees);
            }
        }
    }

    for id in &stale_ids {
        lines.push(format!("실패 (항목이 사라졌어요, 다시 검사하세요): {id}"));
        failed_ids.push(id.clone());
    }
    let (done, failed) = (done_ids.len(), failed_ids.len());
    let ok = failed == 0;
    let mut categories: Vec<String> =
        items.iter().map(|i| i.category.clone()).collect();
    categories.sort();
    categories.dedup();
    append_clean_record(core::CleanRecord {
        date: now_string(), items: items.len(), done, failed,
        frees_kb: frees, categories: categories.clone(),
    });
    append_history(core::HistoryRecord {
        id: format!("cleaner-{}", now_string()), date: now_string(),
        kind: "cleanup".into(), source: "cleaner".into(),
        names: items.iter().map(|i| i.label.clone()).collect(),
        display: format!("시스템 정리 {}개", items.len()),
        version: String::new(), command_text: lines.join("\n"), ok,
        verified_gone: ok, frees_kb: frees,
        output: truncate(&lines.join("\n"), 4000),
        reinstall_command: String::new(),
    });
    Ok(CleanResult { ok, output: lines.join("\n"), done, failed,
                     frees_kb: frees, done_ids, failed_ids, password_prompts })
}

#[tauri::command]
pub async fn preview_cleaner(ids: Vec<String>) -> Result<CleanPreview, String> {
    tauri::async_runtime::spawn_blocking(move || preview_cleaner_inner(&ids))
        .await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn execute_cleaner(ids: Vec<String>,
                             expected_fingerprint: Option<String>)
    -> Result<CleanResult, String> {
    let fp = expected_fingerprint.unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move ||
        execute_cleaner_inner(&ids, &fp))
        .await.map_err(|e| e.to_string())?
}

/// Headless safe cleanup for the systemd timer (--clean-safe):
/// app cache + thumbnails + temp only, no password, no browser data.
pub fn run_clean_safe() -> i32 {
    let scan = scan_cleaner_inner();
    let ids: Vec<String> = scan.items.iter()
        .filter(|i| core::is_safe_auto_category(&i.category) && !i.privileged)
        .map(|i| i.id.clone()).collect();
    if ids.is_empty() {
        println!("omauninstaller --clean-safe: nothing to clean");
        return 0;
    }
    let preview = preview_cleaner_inner(&ids);
    match execute_cleaner_inner(&ids, &preview.fingerprint) {
        Ok(res) => {
            println!("omauninstaller --clean-safe: done {} failed {} frees {} KB",
                     res.done, res.failed, res.frees_kb);
            if res.ok { 0 } else { 1 }
        }
        Err(e) => {
            eprintln!("omauninstaller --clean-safe failed: {e}");
            1
        }
    }
}

// ---------- duplicate files ----------

#[derive(Serialize)]
pub struct DupGroup {
    pub size_kb: u64,
    pub waste_kb: u64,
    pub paths: Vec<String>,
}

#[derive(Serialize)]
pub struct DupScan {
    pub dir: String,
    pub groups: Vec<DupGroup>,
    pub scanned: usize,
}

fn hash_file(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    // FNV-1a 64 over the WHOLE file (+length). Hashing only head+tail
    // samples (the old way) grouped files that differ in the middle as
    // "the same file" and pre-checked the extra copy for the trash.
    let len = f.metadata().ok()?.len();
    let mut h: u64 = 0xcbf29ce484222325;
    let mut mix = |buf: &[u8]| {
        for b in buf {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    mix(&len.to_le_bytes());
    let mut buf = vec![0u8; 65536];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 { break; }
        mix(&buf[..n]);
    }
    Some(format!("{h:016x}"))
}

/// Duplicate files of at least this size are reported.
const DUP_MIN_BYTES: u64 = 100 * 1024;

fn scan_duplicates_inner(dir: &Path) -> DupScan {
    // First pass: exact sizes only. Only same-size candidates are
    // hashed, so a folder of unique files costs no content reads.
    let mut by_size: std::collections::HashMap<u64, Vec<PathBuf>> =
        Default::default();
    let mut scanned = 0usize;
    fn walk(dir: &Path, depth: u32,
            by_size: &mut std::collections::HashMap<u64, Vec<PathBuf>>,
            scanned: &mut usize) {
        if depth > 6 || *scanned > 20000 { return; }
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_symlink() {
                    // A symlink to a file is not a copy of it; trashing
                    // the link frees nothing like the file size.
                    continue;
                }
                if p.is_dir() {
                    walk(&p, depth + 1, by_size, scanned);
                } else if p.is_file() {
                    *scanned += 1;
                    if let Ok(m) = std::fs::metadata(&p) {
                        if m.len() >= DUP_MIN_BYTES {
                            by_size.entry(m.len()).or_default().push(p);
                        }
                    }
                }
            }
        }
    }
    walk(dir, 0, &mut by_size, &mut scanned);
    let mut rows: Vec<(String, u64, String)> = Vec::new();
    for (bytes, paths) in by_size {
        if paths.len() < 2 { continue; }
        // Hardlinks to one inode are one file, not wasted copies:
        // deleting a link frees 0 bytes. Keep one path per inode.
        let mut seen_inodes: HashSet<(u64, u64)> = HashSet::new();
        for p in paths {
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if let Ok(m) = std::fs::metadata(&p) {
                    if !seen_inodes.insert((m.dev(), m.ino())) {
                        continue;
                    }
                }
            }
            if let Some(h) = hash_file(&p) {
                rows.push((p.display().to_string(),
                           bytes.div_ceil(1024), h));
            }
        }
    }
    let groups = core::duplicate_groups(&rows).into_iter()
        .map(|(_, size, paths)| DupGroup {
            waste_kb: size * (paths.len() as u64 - 1),
            size_kb: size,
            paths,
        })
        .collect();
    DupScan { dir: dir.display().to_string(), groups, scanned }
}

#[tauri::command]
pub async fn scan_duplicates(dir: Option<String>) -> Result<DupScan, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = home_dir();
        let target = match dir {
            Some(d) if !d.trim().is_empty() => PathBuf::from(d.trim()),
            _ => downloads_dir(),
        };
        let canon_home = home.canonicalize().unwrap_or_else(|_| home.clone());
        let canon_target = target.canonicalize().unwrap_or_default();
        if !target.starts_with(&home) || !canon_target.starts_with(&canon_home)
            || !target.is_dir() {
            return Err("홈 폴더 안의 폴더만 검사해요".into());
        }
        Ok(scan_duplicates_inner(&target))
    }).await.map_err(|e| e.to_string())?
}

/// Move explicit home paths to the trash (duplicate extra copies).
/// Every path must be inside $HOME and not $HOME itself.
#[tauri::command]
pub async fn trash_paths(paths: Vec<String>) -> Result<CleanResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let home = home_dir();
        let mut lines = Vec::new();
        let (mut done, mut failed, mut frees) = (0usize, 0usize, 0u64);
        let (mut done_ids, mut failed_ids) = (Vec::new(), Vec::new());
        for p in &paths {
            let path = PathBuf::from(p);
            if !path.starts_with(&home) || path == home {
                lines.push(format!("실패 (홈 밖): {p}"));
                failed += 1; failed_ids.push(p.clone());
                continue;
            }
            let kb = dir_size_kb(&path, 0);
            match trash_path(&path) {
                Ok(()) => {
                    lines.push(format!("휴지통으로: {p}"));
                    done += 1; frees += kb; done_ids.push(p.clone());
                }
                Err(e) => {
                    lines.push(format!("실패: {p}: {e}"));
                    failed += 1; failed_ids.push(p.clone());
                }
            }
        }
        append_clean_record(core::CleanRecord {
            date: now_string(), items: paths.len(), done, failed,
            frees_kb: frees, categories: vec!["duplicate".into()],
        });
        Ok(CleanResult { ok: failed == 0, output: lines.join("\n"),
                         done, failed, frees_kb: frees,
                         done_ids, failed_ids, password_prompts: 0 })
    }).await.map_err(|e| e.to_string())?
}

// ---------- startup programs + services ----------

#[derive(Serialize)]
pub struct StartupItem {
    pub kind: String, // autostart | service-user | service-system
    pub name: String,
    pub detail: String,
    pub path: String,
    pub enabled: bool,
    pub running: bool,
}

fn parse_autostart_dir(dir: &Path, user_dir: &Path) -> Vec<StartupItem> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let path = e.path();
            if path.extension().map(|x| x != "desktop").unwrap_or(true) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let entry = core::parse_desktop_entry(&text);
            let hidden = text.lines().any(|l| {
                let l = l.trim().to_lowercase();
                l == "hidden=true" || l == "x-gnome-autostart-enabled=false"
            });
            // A user copy overrides the system entry of the same name.
            let overridden = dir != user_dir
                && user_dir.join(e.file_name()).exists();
            if overridden { continue; }
            out.push(StartupItem {
                kind: "autostart".into(),
                name: if entry.name.is_empty() {
                    path.file_stem().unwrap_or_default().to_string_lossy().into()
                } else { entry.name.clone() },
                detail: core::exec_program(&entry.exec),
                path: path.display().to_string(),
                enabled: !hidden,
                running: false,
            });
        }
    }
    out
}

fn list_services(scope: &str) -> Vec<StartupItem> {
    let mut args: Vec<&str> = vec!["systemctl"];
    if scope == "user" { args.push("--user"); }
    args.extend(["list-unit-files", "--type=service", "--no-legend",
                 "--no-pager"]);
    let mut out = Vec::new();
    if let Ok(o) = run_args(args[0], &args[1..]) {
        for line in o.stdout.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 2 { continue; }
            let name = f[0].trim_end_matches(".service").to_string();
            let state = f[1];
            if state == "static" || state == "alias" { continue; }
            out.push(StartupItem {
                kind: format!("service-{scope}"),
                name,
                detail: state.to_string(),
                path: String::new(),
                enabled: state == "enabled" || state == "enabled-runtime",
                running: false,
            });
        }
    }
    out
}

#[tauri::command]
pub async fn list_startup_services() -> Result<Vec<StartupItem>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let home = home_dir();
        let user_dir = home.join(".config/autostart");
        let mut out = parse_autostart_dir(&user_dir, &user_dir);
        out.extend(parse_autostart_dir(Path::new("/etc/xdg/autostart"), &user_dir));
        if which("systemctl") {
            out.extend(list_services("user"));
            out.extend(list_services("system"));
        }
        out.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.name.cmp(&b.name)));
        out
    }).await.map_err(|e| e.to_string())
}

/// Enable/disable an autostart entry by writing a user override copy.
#[tauri::command]
pub fn toggle_startup(path: String, enable: bool) -> Result<String, String> {
    let home = home_dir();
    let src = PathBuf::from(&path);
    let file_name = src.file_name()
        .ok_or("bad path")?.to_string_lossy().to_string();
    if !file_name.ends_with(".desktop")
        || file_name.contains('/') || file_name.contains("..") {
        return Err("bad autostart file".into());
    }
    let user_dir = home.join(".config/autostart");
    std::fs::create_dir_all(&user_dir).map_err(|e| e.to_string())?;
    let dest = user_dir.join(&file_name);
    let mut text = std::fs::read_to_string(&src)
        .map_err(|e| format!("읽을 수 없어요: {e}"))?;
    // Strip old Hidden / X-GNOME-Autostart-Enabled lines, then set ours.
    text = text.lines()
        .filter(|l| {
            let low = l.trim().to_lowercase();
            !low.starts_with("hidden=") && !low.starts_with("x-gnome-autostart-enabled=")
        })
        .collect::<Vec<_>>().join("\n");
    if !text.ends_with('\n') { text.push('\n'); }
    if enable {
        text.push_str("X-GNOME-Autostart-enabled=true\n");
    } else {
        text.push_str("Hidden=true\nX-GNOME-Autostart-enabled=false\n");
    }
    write_atomic(&dest, &text)?;
    Ok(if enable { "켜짐으로 바꿨어요".into() } else { "꺼짐으로 바꿨어요".into() })
}

/// Enable/disable a systemd service. System scope = one pkexec.
#[tauri::command]
pub async fn toggle_service(name: String, scope: String, enable: bool)
    -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if name.is_empty() || name.len() > 200
            || !name.chars().all(|c| c.is_ascii_alphanumeric()
                || "-_@.:".contains(c)) || name.starts_with('-') {
            return Err("invalid service name".into());
        }
        if !enable && scope == "system" && core::is_critical_service(&name) {
            return Err(format!(
                "{name}은(는) 시스템 핵심 서비스라 여기서 끄지 않아요"));
        }
        let verb = if enable { "enable" } else { "disable" };
        let unit = format!("{name}.service");
        let cmd: Vec<String> = if scope == "user" {
            vec!["systemctl".into(), "--user".into(), verb.into(), unit]
        } else if scope == "system" {
            vec!["pkexec".into(), "systemctl".into(), verb.into(), unit]
        } else {
            return Err("unknown scope".into());
        };
        let out = run_cmd(&cmd)?;
        if out.ok {
            Ok(format!("{name} {} 완료", if enable { "켜기" } else { "끄기" }))
        } else {
            Err(format!("{}{}", out.stdout, out.stderr).trim().to_string())
        }
    }).await.map_err(|e| e.to_string())?
}

// ---------- restore points / force remove ----------

fn restore_dir() -> PathBuf { data_dir().join("restore-points") }

fn restore_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or(0);
    format!("{}-{:02}", now_string().replace([' ', ':'], "-").replace("-UTC", ""),
            secs % 60)
}

/// Snapshot before removal: settings, history, installed package list
/// and the data folders of the named programs (copied, originals
/// untouched). Manifest v2 records, per entry, the exact original path
/// and where its copy lives inside the point, so it can actually be
/// restored (v12 recorded only original folder names -- ~/.config/foo
/// and ~/.cache/foo collided into one merged copy and nothing knew
/// where anything belonged, and there was no restore function at all).
/// Any copy failure aborts and removes the partial point: a restore
/// point that silently misses pieces is worse than none.
fn make_restore_point_inner(label: &str, names: &[String])
    -> Result<String, String> {
    let safe_label: String = label.chars()
        .filter(|c| c.is_ascii_alphanumeric() || "-_".contains(*c))
        .take(40).collect();
    let base = restore_dir();
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    // Unique directory even within the same second/minute.
    let mut dir = base.join(format!("{}-{}", restore_stamp(), safe_label));
    let mut n = 1;
    while dir.exists() {
        n += 1;
        dir = base.join(format!("{}-{}-{n}", restore_stamp(), safe_label));
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result = (|| -> Result<Vec<serde_json::Value>, String> {
        let mut entries: Vec<serde_json::Value> = Vec::new();
        // Settings + history: write current state even if the files do
        // not exist yet, so restore always has something valid.
        let settings_text = serde_json::to_string_pretty(&load_settings())
            .map_err(|e| e.to_string())?;
        write_atomic(&dir.join("settings.json"), &settings_text)?;
        entries.push(serde_json::json!({
            "kind": "settings",
            "original": settings_path().display().to_string(),
            "stored": "settings.json",
        }));
        let history_text = serde_json::to_string_pretty(&load_history())
            .map_err(|e| e.to_string())?;
        write_atomic(&dir.join("history.json"), &history_text)?;
        entries.push(serde_json::json!({
            "kind": "history",
            "original": data_dir().join("history.json").display().to_string(),
            "stored": "history.json",
        }));
        let view = fresh_list();
        let mut list = String::new();
        for p in &view.packages {
            list.push_str(&format!("{}\t{}\t{}\n",
                p.source.as_str(), p.name, p.version));
        }
        write_atomic(&dir.join("packages.txt"), &list)?;
        // Data folders of the programs about to be removed. A named
        // program that is not in the fresh list means the point would
        // be incomplete: fail loudly instead of pretending.
        let mut idx = 0usize;
        for name in names {
            let matches: Vec<&core::Package> = view.packages.iter()
                .filter(|p| &p.name == name).collect();
            if matches.is_empty() {
                return Err(format!(
                    "복원 지점 실패: {name}을(를) 설치 목록에서 찾지 못했어요"));
            }
            for p in matches {
                for path in data_paths_for(p) {
                    idx += 1;
                    let stored = format!("data/{idx:03}-{}-{}",
                        p.name,
                        path.file_name().and_then(|b| b.to_str())
                            .unwrap_or("data"));
                    let dest = dir.join(&stored);
                    if let Some(parent) = dest.parent() {
                        std::fs::create_dir_all(parent)
                            .map_err(|e| e.to_string())?;
                    }
                    copy_recursive(&path, &dest).map_err(|e| format!(
                        "복원 지점 실패: {} 복사 실패: {e}", path.display()))?;
                    entries.push(serde_json::json!({
                        "kind": "data",
                        "package": p.name,
                        "source": p.source.as_str(),
                        "original": path.display().to_string(),
                        "stored": stored,
                    }));
                }
            }
        }
        Ok(entries)
    })();
    let entries = match result {
        Ok(e) => e,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(e);
        }
    };
    let manifest = serde_json::json!({
        "version": 2,
        "date": now_string(), "label": label, "names": names,
        "entries": entries,
        "data_folders_copied": entries.iter()
            .filter(|e| e["kind"] == "data")
            .filter_map(|e| e["original"].as_str().map(|s| s.to_string()))
            .collect::<Vec<_>>(),
    });
    if let Err(e) = write_atomic(&dir.join("manifest.json"),
            &serde_json::to_string_pretty(&manifest).unwrap_or_default()) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    Ok(dir.display().to_string())
}

#[tauri::command]
pub async fn make_restore_point(label: String, names: Vec<String>)
    -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move ||
        make_restore_point_inner(&label, &names))
        .await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn list_restore_points() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(restore_dir())
        .map(|rd| rd.flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.path().display().to_string())
            .collect())
        .unwrap_or_default();
    out.sort();
    out.reverse();
    out
}

/// Restore a restore point: settings, history and the copied data
/// folders go back to their exact original paths. An existing folder
/// at the destination is moved to the trash first (recoverable), never
/// merged or overwritten in place. Old v12 points have no entry map:
/// their settings/history restore, their data folders are reported as
/// skipped because their original locations cannot be known reliably.
fn restore_restore_point_inner(point: &str) -> Result<String, String> {
    let home = home_dir();
    let dir = PathBuf::from(point);
    let canon_base = restore_dir().canonicalize()
        .map_err(|_| "복원 지점 폴더가 없어요".to_string())?;
    let canon_dir = dir.canonicalize()
        .map_err(|_| format!("복원 지점을 찾지 못했어요: {point}"))?;
    if !canon_dir.starts_with(&canon_base) || canon_dir == canon_base {
        return Err("복원 지점 폴더 밖의 경로는 복원하지 않아요".into());
    }
    let manifest_text = std::fs::read_to_string(canon_dir.join("manifest.json"))
        .map_err(|e| format!("복원 지점 정보(manifest.json)를 읽지 못했어요: {e}"))?;
    let manifest: serde_json::Value = serde_json::from_str(&manifest_text)
        .map_err(|e| format!("복원 지점 정보가 깨졌어요: {e}"))?;
    let mut lines: Vec<String> = Vec::new();
    let mut failed = 0usize;

    let restore_file = |stored: &Path, original: &Path,
                        lines: &mut Vec<String>, failed: &mut usize| {
        match std::fs::read_to_string(stored) {
            Ok(text) => match write_atomic(original, &text) {
                Ok(()) => lines.push(format!("복원: {}", original.display())),
                Err(e) => {
                    *failed += 1;
                    lines.push(format!("실패: {}: {e}", original.display()));
                }
            },
            Err(e) => {
                *failed += 1;
                lines.push(format!("실패: {} 읽기: {e}", stored.display()));
            }
        }
    };

    let entries = manifest.get("entries").and_then(|e| e.as_array());
    match entries {
        Some(entries) => {
            for entry in entries {
                let kind = entry["kind"].as_str().unwrap_or("");
                let stored_rel = entry["stored"].as_str().unwrap_or("");
                let original = PathBuf::from(
                    entry["original"].as_str().unwrap_or(""));
                if stored_rel.is_empty() || stored_rel.contains("..")
                    || !original.starts_with(&home) {
                    failed += 1;
                    lines.push(format!("실패 (잘못된 항목): {entry}"));
                    continue;
                }
                let stored = canon_dir.join(stored_rel);
                match kind {
                    "settings" => {
                        // Validate before replacing live settings.
                        let ok = std::fs::read_to_string(&stored).ok()
                            .and_then(|t| core::parse_settings_resilient(&t))
                            .is_some();
                        if ok {
                            restore_file(&stored, &settings_path(),
                                         &mut lines, &mut failed);
                        } else {
                            failed += 1;
                            lines.push("실패: 백업 설정 파일이 깨졌어요".into());
                        }
                    }
                    "history" => {
                        restore_file(&stored,
                            &data_dir().join("history.json"),
                            &mut lines, &mut failed);
                    }
                    "data" => {
                        if is_protected_home_path(&original) {
                            failed += 1;
                            lines.push(format!(
                                "실패 (보호 경로): {}", original.display()));
                            continue;
                        }
                        if !stored.exists() {
                            failed += 1;
                            lines.push(format!(
                                "실패: 복사본이 없어요: {}", stored.display()));
                            continue;
                        }
                        if original.exists() || original.is_symlink() {
                            match trash_path(&original) {
                                Ok(()) => lines.push(format!(
                                    "기존 폴더를 휴지통으로: {}",
                                    original.display())),
                                Err(e) => {
                                    failed += 1;
                                    lines.push(format!(
                                        "실패: 기존 폴더 이동: {e}"));
                                    continue;
                                }
                            }
                        }
                        if let Some(parent) = original.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        match copy_recursive(&stored, &original) {
                            Ok(()) => lines.push(format!(
                                "복원: {}", original.display())),
                            Err(e) => {
                                failed += 1;
                                lines.push(format!(
                                    "실패: {}: {e}", original.display()));
                            }
                        }
                    }
                    _ => {
                        failed += 1;
                        lines.push(format!("실패 (모르는 항목 종류): {kind}"));
                    }
                }
            }
        }
        None => {
            // v12 point: settings/history only, data cannot be mapped.
            if canon_dir.join("settings.json").exists() {
                restore_file(&canon_dir.join("settings.json"),
                             &settings_path(), &mut lines, &mut failed);
            }
            if canon_dir.join("history.json").exists() {
                restore_file(&canon_dir.join("history.json"),
                             &data_dir().join("history.json"),
                             &mut lines, &mut failed);
            }
            lines.push("옛 복원 지점이라 데이터 폴더는 원래 위치를 알 수 없어 복원하지 않았어요. 폴더 안에 복사본이 남아 있으니 직접 확인하세요.".into());
        }
    }
    if failed > 0 {
        Err(format!("복원 일부 실패 ({failed}개):\n{}", lines.join("\n")))
    } else {
        Ok(format!("복원 완료:\n{}", lines.join("\n")))
    }
}

#[tauri::command]
pub async fn restore_restore_point(point: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move ||
        restore_restore_point_inner(&point))
        .await.map_err(|e| e.to_string())?
}

/// Force-remove a broken package. System-core stays blocked; the UI
/// shows a strong warning + confirmation before calling this.
#[tauri::command]
pub async fn force_remove(source: String, name: String)
    -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let src = core::Source::from_str(&source).ok_or("unknown source")?;
        core::validate_package_name(src, &name)?;
        // Block system-core by name first: if the package is missing
        // from the cached list (stale cache, broken dpkg state), the
        // list-based check below alone would let it through.
        if !core::protected_reason(src, &name, false, "").is_empty() {
            return Err("시스템 핵심 패키지는 강제 제거도 차단돼요".into());
        }
        let view = fresh_list();
        let settings = load_settings();
        if settings.excluded.contains(&format!("{}:{}", src.as_str(), name)) {
            return Err("제거 제외 목록에 있어요. 제외를 먼저 풀어주세요.".into());
        }
        if let Some(pkg) = view.packages.iter()
            .find(|p| p.source == src && p.name == name) {
            if !pkg.protected_reason.is_empty() || is_self_package(pkg) {
                return Err("시스템 핵심 패키지는 강제 제거도 차단돼요".into());
            }
        }
        let cmd = core::force_remove_command(src, &name);
        if cmd.is_empty() {
            return Err("이 출처는 강제 제거가 없어요".into());
        }
        let out = run_cmd(&cmd)?;
        // Verify it is actually gone; exit code alone is not proof.
        let verified = out.ok && match installed_names(src) {
            Some(set) => !set.contains(&name),
            None => out.ok,
        };
        let ok = verified;
        append_history(core::HistoryRecord {
            id: format!("force-{}-{name}", now_string()), date: now_string(),
            kind: "remove".into(), source: src.as_str().into(),
            names: vec![name.clone()],
            display: format!("강제 제거 {name}"), version: String::new(),
            command_text: core::shell_join(&cmd), ok,
            verified_gone: verified, frees_kb: 0,
            output: truncate(&format!("{}{}", out.stdout, out.stderr), 4000),
            reinstall_command: core::reinstall_command(src, &[name.clone()], ""),
        });
        if ok {
            cache_remove(&[(src, name.clone())]);
            Ok(format!("강제 제거 완료: {name}"))
        } else {
            Err(format!("강제 제거 실패:\n{}{}", out.stdout, out.stderr))
        }
    }).await.map_err(|e| e.to_string())?
}

// ---------- update check / error log / settings backup ----------

#[derive(Serialize)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub update_available: bool,
    pub message: String,
}

#[tauri::command]
pub async fn check_update() -> Result<UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let settings = load_settings();
        let url = settings.update_url.trim().to_string();
        if url.is_empty() {
            return Ok(UpdateInfo {
                current: APP_VERSION.into(), latest: String::new(),
                update_available: false,
                message: "업데이트 확인 주소가 설정에 없어요. 설정에서 주소를 넣으면 새 버전을 확인할 수 있어요.".into(),
            });
        }
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err("업데이트 주소는 http(s)여야 해요".into());
        }
        let out = run_args("curl", &["-fsSL", "--max-time", "15", "--", &url])?;
        if !out.ok {
            return Err(format!("업데이트 확인 실패: {}", out.stderr.trim()));
        }
        match core::parse_update_version(&out.stdout) {
            Some(latest) => {
                let newer = core::compare_versions(&latest, APP_VERSION) > 0;
                Ok(UpdateInfo {
                    current: APP_VERSION.into(),
                    message: if newer {
                        format!("새 버전 {latest}이 있어요 (지금 {APP_VERSION})")
                    } else {
                        format!("최신 버전이에요 ({APP_VERSION})")
                    },
                    latest,
                    update_available: newer,
                })
            }
            None => Err("업데이트 응답에서 버전을 찾지 못했어요".into()),
        }
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn export_error_log() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let history = load_history();
        let fails: Vec<&core::HistoryRecord> =
            history.iter().filter(|r| !r.ok).collect();
        let mut text = format!(
            "OMA-Uninstaller 오류 로그\n버전: {APP_VERSION}\n날짜: {}\n실패 기록: {}개 / 전체 {}개\n\n",
            now_string(), fails.len(), history.len());
        for r in fails.iter().rev().take(100) {
            text.push_str(&format!(
                "[{}] {} {} {}\n명령: {}\n출력:\n{}\n\n",
                r.date, r.kind, r.source, r.display, r.command_text, r.output));
        }
        let stamp = now_string().replace([' ', ':'], "-").replace("-UTC", "");
        write_unique(&downloads_dir(),
                     &format!("omauninstaller-error-log-{stamp}"), "txt", &text)
            
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn backup_settings() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let settings = load_settings();
        let text = serde_json::to_string_pretty(&settings)
            .map_err(|e| e.to_string())?;
        let stamp = now_string().replace([' ', ':'], "-").replace("-UTC", "");
        let dir = data_dir().join("settings-backups");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        write_atomic(&dir.join(format!("settings-{stamp}.json")), &text)?;
        write_unique(&downloads_dir(),
                     &format!("omauninstaller-settings-{stamp}"), "json", &text)
            
    }).await.map_err(|e| e.to_string())?
}

/// Restore the newest settings backup made by backup_settings.
#[tauri::command]
pub fn restore_settings() -> Result<String, String> {
    let dir = data_dir().join("settings-backups");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| rd.flatten().map(|e| e.path())
            .filter(|p| p.extension().map(|x| x == "json").unwrap_or(false))
            .collect())
        .unwrap_or_default();
    files.sort();
    let newest = files.last().ok_or("설정 백업이 없어요. 먼저 백업하세요")?;
    let text = std::fs::read_to_string(newest).map_err(|e| e.to_string())?;
    // Resilient-parse check: a backup with one bad field still
    // restores its valid fields instead of failing outright.
    if core::parse_settings_resilient(&text).is_none() {
        return Err("백업 파일이 깨졌어요 (JSON이 아니에요)".into());
    }
    write_atomic(&settings_path(), &text)?;
    Ok(format!("설정을 복원했어요: {}", newest.display()))
}

// ---------- schedule + disk alert ----------

/// Create/remove the systemd user timer for scheduled safe cleanup.
#[tauri::command]
pub async fn set_clean_schedule(days: u32, auto: bool) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut settings = load_settings();
        settings.clean_schedule_days = days;
        settings.clean_schedule_auto = auto;
        if days > 0 && settings.clean_last_run == 0 {
            settings.clean_last_run = now_secs();
        }
        write_atomic(&settings_path(),
            &serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?)?;

        let unit_dir = home_dir().join(".config/systemd/user");
        let service = unit_dir.join("omauninstaller-clean.service");
        let timer = unit_dir.join("omauninstaller-clean.timer");
        if days == 0 {
            let _ = run_args("systemctl",
                &["--user", "disable", "--now", "omauninstaller-clean.timer"]);
            let _ = std::fs::remove_file(&service);
            let _ = std::fs::remove_file(&timer);
            let _ = run_args("systemctl", &["--user", "daemon-reload"]);
            return Ok("예약 정리를 껐어요".into());
        }
        std::fs::create_dir_all(&unit_dir).map_err(|e| e.to_string())?;
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "omauninstaller".into());
        // Auto mode runs the headless safe cleanup; notify mode opens
        // nothing and just records that it is due (checked on next start).
        let exec = if auto {
            format!("{exe} --clean-safe")
        } else {
            format!("{exe} --clean-due-notify")
        };
        write_atomic(&service, &format!(
            "[Unit]\nDescription=OMA-Uninstaller scheduled safe cleanup\n\n\
             [Service]\nType=oneshot\nExecStart={exec}\n"))?;
        write_atomic(&timer, &format!(
            "[Unit]\nDescription=OMA-Uninstaller cleanup timer\n\n\
             [Timer]\nOnUnitActiveSec={}d\nPersistent=true\n\n\
             [Install]\nWantedBy=timers.target\n", days))?;
        let _ = run_args("systemctl", &["--user", "daemon-reload"]);
        let out = run_args("systemctl",
            &["--user", "enable", "--now", "omauninstaller-clean.timer"])?;
        if out.ok {
            Ok(format!("예약 정리를 켰어요: {days}일마다{}",
                       if auto { " (안전 항목 자동 정리)" } else { " (알림만)" }))
        } else {
            Err(format!("타이머 켜기 실패: {}", out.stderr.trim()))
        }
    }).await.map_err(|e| e.to_string())?
}

/// Mark the schedule as due (notify mode timer) + desktop notification.
pub fn run_clean_due_notify() -> i32 {
    let mut settings = load_settings();
    settings.clean_last_run = now_secs();
    if let Ok(text) = serde_json::to_string_pretty(&settings) {
        let _ = write_atomic(&settings_path(), &text);
    }
    let _ = run_args("notify-send",
        &["OMA-Uninstaller", "예약 정리 시간이 됐어요. 시스템 정리 탭에서 검사하세요."]);
    println!("omauninstaller: scheduled cleanup due (notify only)");
    0
}

#[derive(Serialize)]
pub struct CleanerAlerts {
    pub disk_free_kb: u64,
    pub disk_low: bool,
    pub schedule_due: bool,
    pub message: String,
}

#[tauri::command]
pub fn cleaner_alerts() -> CleanerAlerts {
    let settings = load_settings();
    let (free, _total) = disk_space_kb(&home_dir());
    let low = settings.disk_alert_gb > 0
        && free > 0
        && free < settings.disk_alert_gb * 1024 * 1024;
    let due = core::clean_schedule_due(
        settings.clean_schedule_days, settings.clean_last_run, now_secs());
    let mut msgs = Vec::new();
    if low {
        msgs.push(format!("디스크 여유 공간이 {}GB 아래예요. 시스템 정리 탭에서 검사하세요.",
                          settings.disk_alert_gb));
    }
    if due && !settings.clean_schedule_auto {
        msgs.push("예약 정리 시간이 됐어요. 시스템 정리 탭에서 검사하세요.".into());
    }
    CleanerAlerts {
        disk_free_kb: free,
        disk_low: low,
        schedule_due: due,
        message: msgs.join(" "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn v10_cleaner_scan_and_trash_in_temp_home() {
        let _guard = test_lock();
        let home = std::env::temp_dir()
            .join(format!("omauninstaller-v10-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let mk = |rel: &str, kb: usize| {
            let dir = home.join(rel);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("data.bin"), vec![7u8; kb * 1024]).unwrap();
        };
        mk(".cache/some-app", 2048);
        mk(".cache/thumbnails/normal", 512);
        mk(".cache/google-chrome/Default", 1024);
        mk(".config/google-chrome/Default", 64);
        std::fs::write(home.join(".config/google-chrome/Default/Cookies"),
                       vec![1u8; 4096]).unwrap();
        mk(".local/share/Trash/files/old-thing", 300);
        mk("Downloads", 0);
        std::fs::write(home.join("Downloads/dup-a.bin"), vec![9u8; 2 * 1024 * 1024]).unwrap();
        std::fs::write(home.join("Downloads/dup-b.bin"), vec![9u8; 2 * 1024 * 1024]).unwrap();
        let old_home = std::env::var("HOME").unwrap_or_default();
        let old_path = std::env::var("PATH").unwrap_or_default();
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
        std::env::set_var("PATH", "/usr/bin:/bin");

        let scan = scan_cleaner_inner();
        let cats: Vec<&str> = scan.items.iter().map(|i| i.category.as_str()).collect();
        for want in ["app-cache", "thumbnail", "browser-cache",
                     "browser-data", "trash"] {
            assert!(cats.contains(&want), "missing {want}: {cats:?}");
        }
        // Browser cache must not be double-counted as app cache.
        assert!(!scan.items.iter().any(|i| i.category == "app-cache"
            && i.path.ends_with("google-chrome")));
        // Cookies/history and trash-empty are never pre-checked.
        for it in scan.items.iter()
            .filter(|i| i.category == "browser-data" || i.category == "trash") {
            assert!(!it.default_checked, "{} pre-checked", it.category);
        }

        // Execute app-cache + thumbnail only: they go to the trash.
        let ids: Vec<String> = scan.items.iter()
            .filter(|i| i.category == "app-cache" || i.category == "thumbnail")
            .map(|i| i.id.clone()).collect();
        let pv = preview_cleaner_inner(&ids);
        assert!(execute_cleaner_inner(&ids, "").is_err(),
                "empty fingerprint must be rejected");
        let res = execute_cleaner_inner(&ids, &pv.fingerprint).unwrap();
        assert!(res.ok && res.done == ids.len(), "{}", res.output);
        assert!(!home.join(".cache/some-app").exists());
        assert!(home.join(".local/share/Trash/files/some-app/data.bin").exists());
        assert_eq!(res.password_prompts, 0);
        let stats = clean_stats();
        assert!(stats.runs >= 1 && stats.total_frees_kb > 0);

        // Duplicates: the two identical downloads form one group.
        let dup = scan_duplicates_inner(&home.join("Downloads"));
        assert_eq!(dup.groups.len(), 1, "{:?}", dup.groups.len());
        assert_eq!(dup.groups[0].paths.len(), 2);

        std::env::set_var("HOME", old_home);
        std::env::set_var("PATH", old_path);
        std::env::remove_var("XDG_DATA_HOME");
        let _ = std::fs::remove_dir_all(&home);
    }


    /// v11 deep test: exact scan sizes/counts in a temp home, preview ==
    /// executed result, no double-counted paths, duplicate accuracy,
    /// stale-id and symlink-escape handling. Never touches privileged
    /// or temp items.
    #[test]
    fn v11_cleaner_accuracy_in_temp_home() {
        let _guard = test_lock();
        let home = std::env::temp_dir()
            .join(format!("omauninstaller-v11-test-{}", std::process::id()));
        let outside = std::env::temp_dir()
            .join(format!("omauninstaller-v11-outside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&outside);
        let write = |rel: &str, bytes: usize, fill: u8| {
            let p = home.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, vec![fill; bytes]).unwrap();
            p
        };
        // app cache: 2MiB + 512KiB + 100x900B = 2,711,440 B = 2648 KiB
        write(".cache/zzz-app-cache/a.bin", 2 * 1024 * 1024, 1);
        write(".cache/zzz-app-cache/sub/b.bin", 512 * 1024, 2);
        for i in 0..100 {
            write(&format!(".cache/zzz-app-cache/small{i}.bin"), 900, 3);
        }
        // small-files-only cache: 2000x900B = 1,800,000 B = 1758 KiB
        for i in 0..2000 {
            write(&format!(".cache/zzz-small-cache/s{i}.bin"), 900, 4);
        }
        // thumbnails: 300KiB + 50x900B = 352,200 B = 344 KiB
        write(".cache/thumbnails/normal/t.bin", 300 * 1024, 5);
        for i in 0..50 {
            write(&format!(".cache/thumbnails/normal/s{i}.bin"), 900, 5);
        }
        // nested browser caches under .cache/mozilla
        write(".cache/mozilla/firefox/prof/c.bin", 1024 * 1024, 6);
        write(".cache/mozilla/seamonkey/prof/c.bin", 512 * 1024, 7);
        write(".cache/google-chrome/c.bin", 1024 * 1024, 8);
        write(".config/google-chrome/Default/Cookies", 4096, 9);
        write(".config/google-chrome/Default/History", 8192, 9);
        write(".config/google-chrome/Default/Network/Cookies", 2048, 9);
        // trash: 300KiB + 100x900B in files, 100B in info = 388 KiB
        write(".local/share/Trash/files/old.bin", 300 * 1024, 10);
        for i in 0..100 {
            write(&format!(".local/share/Trash/files/s{i}.bin"), 900, 10);
        }
        write(".local/share/Trash/info/old.bin.trashinfo", 100, 10);
        write(".config/zzz-orphan/data.bin", 2 * 1024 * 1024, 11);
        std::fs::create_dir_all(home.join(".config/zzz-empty")).unwrap();
        write(".local/share/applications/zzz-broken.desktop", 0, 0);
        std::fs::write(home.join(".local/share/applications/zzz-broken.desktop"),
            "[Desktop Entry]\nName=ZZZ Broken\nExec=/nonexistent/zzz-bin %u\n")
            .unwrap();
        // local app with data folder (preview frees check)
        write(".local/opt/zzzapp/zzzapp", 1024 * 1024, 15);
        write(".config/zzzapp/data.bin", 2 * 1024 * 1024, 16);
        std::fs::write(home.join(".local/share/applications/zzzapp.desktop"),
            format!("[Desktop Entry]\nName=ZZZApp\nExec={}/.local/opt/zzzapp/zzzapp %u\n",
                    home.display())).unwrap();
        // localized downloads dir via user-dirs.dirs
        let old_dl = write("다운로드/zzz-old.bin", 2 * 1024 * 1024, 12);
        write("다운로드/zzz-recent.bin", 2 * 1024 * 1024, 13);
        std::fs::write(home.join(".config/user-dirs.dirs"),
            "XDG_DOWNLOAD_DIR=\"$HOME/다운로드\"\n").unwrap();
        assert!(std::process::Command::new("/usr/bin/touch")
            .args(["-d", "100 days ago"]).arg(&old_dl)
            .status().unwrap().success());
        // duplicates
        let d = home.join("Downloads/dups");
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let ident = vec![42u8; 2 * 1024 * 1024];
        std::fs::write(d.join("a.bin"), &ident).unwrap();
        std::fs::write(d.join("b.bin"), &ident).unwrap();
        std::fs::write(d.join("sub/c.bin"), &ident).unwrap();
        // same size, differ only in the middle: NOT duplicates
        let mut m1 = vec![7u8; 300 * 1024];
        let mut m2 = m1.clone();
        m1[100 * 1024] = 1; m2[100 * 1024] = 2;
        std::fs::write(d.join("mid1.bin"), &m1).unwrap();
        std::fs::write(d.join("mid2.bin"), &m2).unwrap();
        let mut big1 = vec![7u8; 2 * 1024 * 1024];
        let mut big2 = big1.clone();
        big1[1024 * 1024] = 1; big2[1024 * 1024] = 2;
        std::fs::write(d.join("big1.bin"), &big1).unwrap();
        std::fs::write(d.join("big2.bin"), &big2).unwrap();
        // small identical pair (500KiB) IS a duplicate group
        std::fs::write(d.join("small1.bin"), vec![9u8; 500 * 1024]).unwrap();
        std::fs::write(d.join("small2.bin"), vec![9u8; 500 * 1024]).unwrap();
        // hardlinks: one inode, no waste
        std::fs::write(d.join("hard1.bin"), vec![10u8; 1536 * 1024]).unwrap();
        std::fs::hard_link(d.join("hard1.bin"), d.join("hard2.bin")).unwrap();
        std::fs::write(d.join("unique.bin"), vec![11u8; 3 * 1024 * 1024]).unwrap();

        let old_home = std::env::var("HOME").unwrap_or_default();
        let old_path = std::env::var("PATH").unwrap_or_default();
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
        std::env::set_var("PATH", "/usr/bin:/bin");
        std::env::remove_var("XDG_DOWNLOAD_DIR");
        std::env::remove_var("UID");

        let scan = scan_cleaner_inner();
        let find = |cat: &str, needle: &str| scan.items.iter()
            .find(|i| i.category == cat && i.path.contains(needle))
            .map(|i| i.size_kb);
        let sizes = (
            find("app-cache", "zzz-app-cache"),
            find("app-cache", "zzz-small-cache"),
            find("thumbnail", "thumbnails"),
            find("trash", "Trash"),
            find("browser-cache", "mozilla/firefox"),
            find("browser-cache", "mozilla/seamonkey"),
            find("browser-cache", "google-chrome"),
            find("browser-data", "google-chrome"),
            find("residual", "zzz-orphan"),
            find("old-downloads", "zzz-old.bin"),
        );
        // No path counted twice, no nested parent/child items.
        let mut overlap = Vec::new();
        for a in &scan.items {
            for b in &scan.items {
                if a.id < b.id && a.category != "temp" && b.category != "temp"
                    && !a.path.is_empty() && !b.path.is_empty()
                    && (Path::new(&a.path).starts_with(&b.path)
                        || Path::new(&b.path).starts_with(&a.path)) {
                    overlap.push(format!("{} {} <> {} {}",
                        a.category, a.path, b.category, b.path));
                }
            }
        }
        let mozilla_parent = scan.items.iter()
            .any(|i| i.path.ends_with(".cache/mozilla"));
        // cookies/history, trash, old downloads, residual: never pre-checked
        let prechecked_bad: Vec<String> = scan.items.iter()
            .filter(|i| i.default_checked && matches!(i.category.as_str(),
                "browser-data" | "trash" | "old-downloads" | "residual"
                | "old-kernel" | "journal" | "system-logs" | "pkg-cache"))
            .map(|i| i.category.clone()).collect();

        // local preview frees == sum of detail (data not double-counted)
        let preview = build_preview_multi(core::Source::Local,
            &["zzzapp".to_string()], false, true, true).unwrap();
        let detail_sum: u64 = preview.removes_detail.iter()
            .filter_map(|r| r.size_kb).sum();

        // duplicates
        let dup = scan_duplicates_inner(&d);
        let dup_summary: Vec<(u64, usize)> = dup.groups.iter()
            .map(|g| (g.size_kb, g.paths.len())).collect();

        // execute default-checked trash items: preview == result
        let sel: Vec<&core::CleanItem> = scan.items.iter()
            .filter(|i| i.default_checked && i.action == "trash").collect();
        let preview_kb: u64 = sel.iter().map(|i| i.size_kb).sum();
        let sel_count = sel.len();
        let ids: Vec<String> = sel.iter().map(|i| i.id.clone()).collect();
        let pv = preview_cleaner_inner(&ids);
        let res = execute_cleaner_inner(&ids, &pv.fingerprint).unwrap();
        let trashed: Vec<bool> = ["zzz-app-cache", "zzz-small-cache",
            "thumbnails", "google-chrome", "firefox", "seamonkey",
            "zzz-broken.desktop", "zzz-empty"].iter()
            .map(|n| home.join(".local/share/Trash/files").join(n).exists())
            .collect();
        // (.cache/mozilla itself remains as an empty parent folder)
        let gone: Vec<bool> = [".cache/zzz-app-cache", ".cache/thumbnails",
            ".cache/mozilla/firefox", ".cache/mozilla/seamonkey",
            ".cache/google-chrome"].iter()
            .map(|n| !home.join(n).exists()).collect();

        // stale id is a failure, not silently dropped
        let scan2 = scan_cleaner_inner();
        let valid = scan2.items.iter()
            .find(|i| i.category == "old-downloads").unwrap().id.clone();
        let stale_ids = vec![valid, "app-cache:/nonexistent/zzz".into()];
        let stale_pv = preview_cleaner_inner(&stale_ids);
        assert!(!stale_pv.can_execute && stale_pv.stale_ids.len() == 1);
        let stale_res = execute_cleaner_inner(
            &stale_ids, &stale_pv.fingerprint).unwrap();

        // symlink escape: ~/linkdir -> outside must not move outside files
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.bin"), vec![1u8; 2048]).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, home.join("linkdir")).unwrap();
        let symlink_res = trash_path(&home.join("linkdir/secret.bin"));
        let secret_still_there = outside.join("secret.bin").exists();

        // uid + temp age checks
        let uid = current_uid();
        #[cfg(unix)]
        let proc_uid = {
            use std::os::unix::fs::MetadataExt;
            std::fs::metadata("/proc/self").unwrap().uid()
        };
        let fresh_dir = home.join("tempdir-probe");
        std::fs::create_dir_all(&fresh_dir).unwrap();
        std::fs::write(fresh_dir.join("fresh.bin"), b"x").unwrap();
        assert!(std::process::Command::new("/usr/bin/touch")
            .args(["-d", "5 days ago"]).arg(&fresh_dir)
            .status().unwrap().success());
        let fresh_not_deletable = !temp_entry_deletable(&fresh_dir, uid);
        let other_uid_not_deletable = uid
            .map(|u| !temp_entry_deletable(&fresh_dir, Some(u + 1)))
            .unwrap_or(false);

        // force-remove of system core is blocked by name even with an
        // empty PATH (nothing can actually run if the block regresses)
        std::env::set_var("PATH", "/nonexistent-omauninstaller-test");
        let force_results: Vec<String> = ["dpkg", "linux-image-6.8.0-51-generic",
            "grub-efi-amd64-signed"].iter()
            .map(|name| tauri::async_runtime::block_on(
                force_remove("apt".into(), name.to_string()))
                .err().unwrap_or_default())
            .collect();

        std::env::set_var("HOME", old_home);
        std::env::set_var("PATH", old_path);
        std::env::remove_var("XDG_DATA_HOME");
        if let Ok(mut g) = crate::LIST_CACHE.lock() { *g = None; }
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&outside);

        assert_eq!(sizes, (Some(2648), Some(1758), Some(344), Some(388),
            Some(1024), Some(512), Some(1024), Some(14), Some(2048),
            Some(2048)), "scan sizes");
        assert!(overlap.is_empty(), "overlapping items: {overlap:?}");
        assert!(!mozilla_parent, ".cache/mozilla parent double-counted");
        assert!(prechecked_bad.is_empty(), "pre-checked: {prechecked_bad:?}");
        assert_eq!(preview.frees_kb, detail_sum, "local preview frees");
        assert_eq!(preview.data_size_kb, 2048);
        assert_eq!(dup.scanned, 12);
        assert_eq!(dup_summary, vec![(2048, 3), (500, 2)],
            "duplicate groups (mid/big/hardlink must not group)");
        assert_eq!(sel_count, 8);
        assert!(res.ok && res.done == 8 && res.failed == 0, "{}", res.output);
        assert_eq!(res.frees_kb, preview_kb, "preview vs executed frees");
        // 2648+1758+344+1024+1024+512 caches + 1 broken desktop file
        assert_eq!(preview_kb, 7311);
        assert!(trashed.iter().all(|b| *b), "trash contents {trashed:?}");
        assert!(gone.iter().all(|b| *b), "originals gone {gone:?}");
        assert!(!stale_res.ok && stale_res.done == 1 && stale_res.failed == 1,
            "stale: done={} failed={}", stale_res.done, stale_res.failed);
        assert!(symlink_res.is_err() && secret_still_there,
            "symlink escape: {symlink_res:?}");
        assert_eq!(uid, Some(proc_uid));
        assert!(fresh_not_deletable, "fresh file in old dir must be kept");
        assert!(other_uid_not_deletable);
        assert!(force_results.iter().all(|e| e.contains("차단")),
            "force-remove block: {force_results:?}");
    }


    /// v13: restore point round-trip. ~/.config/zzzapp and
    /// ~/.cache/zzzapp share a basename (v12 merged them into one copy
    /// and could not restore either); both must come back distinct,
    /// settings too, and an existing destination is trashed, not merged.
    #[test]
    fn v13_restore_point_roundtrip() {
        let _guard = test_lock();
        let home = std::env::temp_dir()
            .join(format!("omauninstaller-v13-restore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let write = |rel: &str, text: &str| {
            let p = home.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, text).unwrap();
        };
        write(".local/opt/zzzapp/zzzapp", "binary");
        write(".config/zzzapp/data.txt", "config-data");
        write(".cache/zzzapp/data.txt", "cache-data");
        write(".local/share/omauninstaller/settings.json",
              r#"{"theme":"mint","lang":"ko","lang_set":true}"#);
        std::fs::create_dir_all(home.join(".local/share/applications")).unwrap();
        std::fs::write(home.join(".local/share/applications/zzzapp.desktop"),
            format!("[Desktop Entry]\nName=ZZZApp\nExec={}/.local/opt/zzzapp/zzzapp %u\n",
                    home.display())).unwrap();
        let old_home = std::env::var("HOME").unwrap_or_default();
        let old_path = std::env::var("PATH").unwrap_or_default();
        let old_xdg = std::env::var("XDG_DATA_HOME").ok();
        std::env::set_var("HOME", &home);
        std::env::set_var("XDG_DATA_HOME", home.join(".local/share"));
        std::env::set_var("PATH", "/usr/bin:/bin");
        if let Ok(mut g) = crate::LIST_CACHE.lock() { *g = None; }

        let point = make_restore_point_inner("zzzapp",
            &["zzzapp".to_string()]).unwrap();
        // Same label again: a second, distinct point (no merge/overwrite).
        let point2 = make_restore_point_inner("zzzapp",
            &["zzzapp".to_string()]).unwrap();
        assert_ne!(point, point2);
        assert_eq!(list_restore_points().len(), 2);
        // Unknown program: fail loudly, no partial point left behind.
        assert!(make_restore_point_inner("nope",
            &["no-such-pkg-zzz".to_string()]).is_err());
        assert_eq!(list_restore_points().len(), 2);

        // Damage the originals, then restore.
        std::fs::remove_dir_all(home.join(".config/zzzapp")).unwrap();
        std::fs::write(home.join(".cache/zzzapp/data.txt"), "changed").unwrap();
        std::fs::write(home.join(".cache/zzzapp/extra.txt"), "extra").unwrap();
        std::fs::write(settings_path(), r#"{"theme":"caramel","lang":"en","lang_set":true}"#).unwrap();
        let msg = restore_restore_point_inner(&point).unwrap();
        assert!(msg.contains("복원 완료"), "{msg}");
        assert_eq!(std::fs::read_to_string(
            home.join(".config/zzzapp/data.txt")).unwrap(), "config-data");
        assert_eq!(std::fs::read_to_string(
            home.join(".cache/zzzapp/data.txt")).unwrap(), "cache-data");
        assert!(!home.join(".cache/zzzapp/extra.txt").exists(),
                "existing destination trashed, not merged");
        assert_eq!(load_settings().theme, "mint");
        // Outside the restore-points dir: refused.
        assert!(restore_restore_point_inner(
            &home.display().to_string()).is_err());

        std::env::set_var("HOME", old_home);
        std::env::set_var("PATH", old_path);
        match old_xdg {
            Some(v) => std::env::set_var("XDG_DATA_HOME", v),
            None => std::env::remove_var("XDG_DATA_HOME"),
        }
        if let Ok(mut g) = crate::LIST_CACHE.lock() { *g = None; }
        let _ = std::fs::remove_dir_all(&home);
    }
}
