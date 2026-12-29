//! OMA-Uninstaller core: pure logic only (no process execution here).
//! Parsing of package-manager output, protected-package rules, and the exact
//! preview / removal commands. The Tauri shell runs the commands.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Apt,
    Pacman,
    Flatpak,
    Snap,
    /// Installed under the user's home (~/.local desktop entry + binary /
    /// AppImage), e.g. OMA- and Bufflo apps installed by BuffloStudio.
    /// These never appear in apt/pacman lists.
    Local,
}

impl Source {
    pub fn as_str(&self) -> &'static str {
        match self {
            Source::Apt => "apt",
            Source::Pacman => "pacman",
            Source::Flatpak => "flatpak",
            Source::Snap => "snap",
            Source::Local => "local",
        }
    }
    pub fn from_str(s: &str) -> Option<Source> {
        match s {
            "apt" => Some(Source::Apt),
            "pacman" => Some(Source::Pacman),
            "flatpak" => Some(Source::Flatpak),
            "snap" => Some(Source::Snap),
            "local" => Some(Source::Local),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    pub id: String, // "<source>:<name>"
    pub source: Source,
    pub name: String,
    pub display_name: String,
    pub version: String,
    pub size_kb: Option<u64>,
    pub description: String,
    /// Installed on purpose by the user (apt-mark manual / pacman explicit).
    pub manual: bool,
    pub essential: bool,
    pub priority: String,
    /// flatpak: "user" | "system"; others: ""
    pub scope: String,
    /// Non-empty => removal is blocked in this app, with this reason key.
    pub protected_reason: String,
    /// Non-empty => strong warning before removal (reason key).
    pub warn_reason: String,
    /// data: URL of the app icon (from its .desktop entry), "" if none.
    #[serde(default)]
    pub icon: String,
    /// Local source only: executable / AppImage path under $HOME.
    #[serde(default)]
    pub install_path: String,
    /// Local source only: ~/.local/share/applications/*.desktop path.
    #[serde(default)]
    pub desktop_path: String,
    #[serde(default)] pub install_date: String,
    #[serde(default)] pub arch: String,
    #[serde(default)] pub maintainer: String,
    #[serde(default)] pub homepage: String,
    #[serde(default)] pub section: String,
    #[serde(default)] pub running: bool,
    #[serde(default)] pub orphan: bool,
    /// dpkg "rc": removed, only config files remain.
    #[serde(default)] pub residual: bool,
    #[serde(default)] pub hold: bool,
    #[serde(default)] pub update_available: bool,
    /// Same program also installed from another source.
    #[serde(default)] pub duplicate: bool,
    #[serde(default)] pub data_paths: Vec<String>,
    #[serde(default)] pub data_size_kb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub theme: String,
    pub lang: String,
    pub include_deps: bool,
    pub purge: bool,
    pub manual_only: bool,
    /// True only when the user picked a language with the top button.
    /// Old settings files (auto-saved with the old English default) have
    /// no such field, so they fall back to Korean buttons.
    #[serde(default)]
    pub lang_set: bool,
    /// v6: "only programs I installed" became the default once.
    #[serde(default)] pub manual_default_applied: bool,
    /// v9: skip the preview screen and go straight to one confirmation
    /// (the safety dry-run still runs internally since v13).
    /// Old settings files have no such field -> preview stays the default.
    #[serde(default)] pub skip_preview: bool,
    #[serde(default)] pub favorites: Vec<String>,
    #[serde(default)] pub hidden: Vec<String>,
    #[serde(default)] pub excluded: Vec<String>,
    /// v10: make a restore point (settings + package list + the removed
    /// program's data folders) before removal. Default on.
    #[serde(default = "default_true")] pub backup_before_remove: bool,
    /// v10: scheduled safe cleanup interval in days (0 = off).
    #[serde(default)] pub clean_schedule_days: u32,
    /// v10: when the schedule fires, clean safe categories automatically
    /// (otherwise only notify). Default off: notify only.
    #[serde(default)] pub clean_schedule_auto: bool,
    /// v10: last scheduled-cleanup run, unix seconds (0 = never).
    #[serde(default)] pub clean_last_run: u64,
    /// v10: warn when free disk space drops below this many GB (0 = off).
    #[serde(default = "default_disk_alert_gb")] pub disk_alert_gb: u64,
    /// v10: check for a newer version on start (needs update_url).
    #[serde(default = "default_true")] pub update_check: bool,
    /// v10: URL returning JSON {"version":"0.11.0"} or plain version text.
    #[serde(default)] pub update_url: String,
}

fn default_true() -> bool { true }
fn default_disk_alert_gb() -> u64 { 10 }

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "caramel".into(),
            lang: "ko".into(),
            include_deps: true,
            purge: false,
            manual_only: true,
            lang_set: false,
            manual_default_applied: true,
            skip_preview: false,
            favorites: Vec::new(),
            hidden: Vec::new(),
            excluded: Vec::new(),
            backup_before_remove: true,
            clean_schedule_days: 0,
            clean_schedule_auto: false,
            clean_last_run: 0,
            disk_alert_gb: 10,
            update_check: true,
            update_url: String::new(),
        }
    }
}

/// Parse settings salvaging every field that is still valid. A settings
/// file with one bad field (hand-edited, half-written by an old version,
/// wrong type) must not silently reset EVERYTHING to defaults: valid
/// fields (excluded list, skip_preview, ...) survive, bad ones fall back
/// to their default individually. Returns None only when the text is not
/// a JSON object at all.
pub fn parse_settings_resilient(text: &str) -> Option<Settings> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let obj = v.as_object()?;
    let mut s = Settings::default();
    let get_str = |k: &str| obj.get(k).and_then(|x| x.as_str()).map(|x| x.to_string());
    let get_bool = |k: &str| obj.get(k).and_then(|x| x.as_bool());
    let get_u64 = |k: &str| obj.get(k).and_then(|x| x.as_u64());
    let get_list = |k: &str| obj.get(k).and_then(|x| x.as_array()).map(|a| {
        a.iter().filter_map(|x| x.as_str().map(|y| y.to_string())).collect::<Vec<_>>()
    });
    if let Some(x) = get_str("theme") { if !x.is_empty() && x.len() <= 64 { s.theme = x; } }
    if let Some(x) = get_str("lang") { if x == "ko" || x == "en" { s.lang = x; } }
    if let Some(x) = get_bool("include_deps") { s.include_deps = x; }
    if let Some(x) = get_bool("purge") { s.purge = x; }
    if let Some(x) = get_bool("manual_only") { s.manual_only = x; }
    if let Some(x) = get_bool("lang_set") { s.lang_set = x; }
    if let Some(x) = get_bool("manual_default_applied") { s.manual_default_applied = x; }
    if let Some(x) = get_bool("skip_preview") { s.skip_preview = x; }
    if let Some(x) = get_list("favorites") { s.favorites = x; }
    if let Some(x) = get_list("hidden") { s.hidden = x; }
    if let Some(x) = get_list("excluded") { s.excluded = x; }
    if let Some(x) = get_bool("backup_before_remove") { s.backup_before_remove = x; }
    if let Some(x) = get_u64("clean_schedule_days") { s.clean_schedule_days = x.min(3650) as u32; }
    if let Some(x) = get_bool("clean_schedule_auto") { s.clean_schedule_auto = x; }
    if let Some(x) = get_u64("clean_last_run") { s.clean_last_run = x; }
    if let Some(x) = get_u64("disk_alert_gb") { s.disk_alert_gb = x.min(1_000_000); }
    if let Some(x) = get_bool("update_check") { s.update_check = x; }
    if let Some(x) = get_str("update_url") {
        if x.is_empty() || x.starts_with("https://") || x.starts_with("http://") {
            s.update_url = x;
        }
    }
    Some(s)
}

/// Reject settings that must never be written to disk (the shell calls
/// this before saving, so a bad value can never corrupt the file).
pub fn validate_settings(s: &Settings) -> Result<(), String> {
    if s.lang != "ko" && s.lang != "en" {
        return Err(format!("invalid lang: {}", s.lang));
    }
    if s.theme.is_empty() || s.theme.len() > 64
        || !s.theme.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) {
        return Err(format!("invalid theme: {}", s.theme));
    }
    if !s.update_url.is_empty()
        && !(s.update_url.starts_with("https://") || s.update_url.starts_with("http://")) {
        return Err("update_url must be http(s)".into());
    }
    if s.clean_schedule_days > 3650 {
        return Err("clean_schedule_days too large".into());
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preview {
    pub source: Source,
    pub name: String,
    pub command: Vec<String>,
    pub command_text: String,
    pub removes: Vec<String>,
    pub blocked: Vec<String>,
    pub warnings: Vec<String>,
    pub can_execute: bool,
    pub dry_run_ok: bool,
    pub dry_run_output: String,
    pub note_key: String,
    #[serde(default)] pub names: Vec<String>,
    #[serde(default)] pub removes_detail: Vec<RemoveItem>,
    #[serde(default)] pub frees_kb: u64,
    #[serde(default)] pub data_paths: Vec<String>,
    #[serde(default)] pub data_size_kb: u64,
    /// apt simulation Inst lines (new installs/upgrades during removal).
    #[serde(default)] pub installs: Vec<String>,
    #[serde(default)] pub fingerprint: String,
    /// True when the user chose "remove without preview": the preview
    /// screen was skipped. The safety dry-run still ran (v13), so
    /// `removes` lists companions too.
    #[serde(default)] pub dry_run_skipped: bool,
    /// flatpak scope ("user"/"system"), "" for other sources.
    #[serde(default)] pub scope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoveItem { pub name: String, pub size_kb: Option<u64> }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub id: String,
    pub date: String,
    pub kind: String, // remove | multi | cleanup
    pub source: String,
    pub names: Vec<String>,
    pub display: String,
    pub version: String,
    pub command_text: String,
    pub ok: bool,
    pub verified_gone: bool,
    pub frees_kb: u64,
    pub output: String,
    pub reinstall_command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeftoverItem {
    pub id: String,
    pub kind: String, // residual-config|autoremove|orphan|flatpak-runtime|snap-revision|browser-profile|browser-cache|data-folder|broken-desktop|broken-autostart|broken-service|empty-folder
    pub name: String,
    pub path: String,
    pub size_kb: u64,
    pub reason: String,
    pub action: String, // trash | purge | autoremove | flatpak-unused | snap-revision
    pub source: String,
    /// Exact packages this item would remove (filled by the cleanup
    /// preview simulation; empty for trash items).
    #[serde(default)] pub removes: Vec<String>,
    /// Non-empty => this item must not run (system core / self / excluded).
    #[serde(default)] pub blocked: Vec<String>,
    /// Exact command that will run for this item (preview text).
    #[serde(default)] pub command_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DetailInfo {
    pub fields: Vec<(String, String)>,
    pub depends: Vec<String>,
    pub required_by: Vec<String>,
    pub files: Vec<String>,
    pub data_paths: Vec<String>,
    pub data_size_kb: u64,
    pub raw: String,
}

// ---------- name validation (names go into a pkexec command: be strict) ----------

pub fn validate_package_name(source: Source, name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 200 {
        return Err("invalid package name".into());
    }
    if name.starts_with('-') || name.starts_with('.') {
        return Err("invalid package name".into());
    }
    let ok = match source {
        // dpkg names: lowercase letters, digits, + - . and optional :arch
        Source::Apt => name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.:".contains(c)),
        // pacman names: lowercase, digits, @ . _ + -
        Source::Pacman => name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "@._+-".contains(c)),
        // flatpak app ids: reverse-DNS, dots, dashes, underscores
        Source::Flatpak => {
            name.contains('.')
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        }
        Source::Snap => name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
        // local id = desktop-file stem / app folder name
        Source::Local => name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)),
    };
    if ok {
        Ok(())
    } else {
        Err(format!("invalid package name: {name}"))
    }
}

// ---------- protected / warning rules ----------

const APT_PROTECTED: &[&str] = &[
    "dpkg", "apt", "apt-utils", "bash", "dash", "coreutils", "libc6", "systemd",
    "systemd-sysv", "init", "util-linux", "mount", "login", "passwd", "sudo",
    "base-files", "base-passwd", "debianutils", "findutils", "grep", "sed", "tar",
    "gzip", "hostname", "ncurses-base", "ncurses-bin", "perl-base", "mawk", "gawk",
    "initramfs-tools", "udev", "dbus", "polkitd", "policykit-1", "kmod", "procps",
    "e2fsprogs", "grub-common", "grub-pc", "grub-efi-amd64", "shim-signed",
    "network-manager", "xserver-xorg-core", "sddm", "lightdm", "gdm3",
    "grub-efi-amd64-signed", "grub-efi-ia32-signed", "grub-efi-arm64-signed",
    "grub-efi-amd64-bin", "grub-pc-bin", "mokutil",
    "systemd-journald", "systemd-logind", "systemd-udevd", "systemd-timesyncd",
    "systemd-resolved", "systemd-networkd", "dbus-daemon", "dbus-x11",
    "libsystemd0", "libudev1", "libdbus-1-3", "libpam0g", "libpam-runtime",
    "libcap2", "libaudit1", "libselinux1", "libsemanage2", "libapparmor1",
    "apparmor", "kmod", "module-init-tools", "firmware-linux-free",
    "linux-base", "init-system-helpers", "sysvinit-utils", "lsb-base",
    "adduser", "debconf", "ucf", "tzdata", "locales", "console-setup",
    "keyboard-configuration", "cryptsetup", "cryptsetup-initramfs",
    "plymouth", "dmsetup", "lvm2", "mdadm", "busybox", "busybox-initramfs",
    "squashfs-tools", "snapd", "flatpak", "packagekit", "accountsservice",
    "upower", "udisks2", "polkit", "rtkit", "power-profiles-daemon",
    "xserver-xorg", "xserver-common", "x11-common", "mesa-utils",
    "libgl1", "libegl1", "libgbm1", "libdrm2", "libwayland-client0",
    "python3-minimal", "libpython3-stdlib", "perl", "libperl5.38",
    "gcc-13-base", "gcc-14-base", "libgcc-s1", "libstdc++6",
];

const PACMAN_PROTECTED: &[&str] = &[
    "base", "pacman", "systemd", "systemd-libs", "bash", "coreutils", "glibc",
    "filesystem", "linux", "linux-firmware", "mkinitcpio", "util-linux", "dbus",
    "polkit", "sudo", "shadow", "findutils", "grep", "sed", "tar", "gzip",
    "e2fsprogs", "kmod", "procps-ng", "grub", "networkmanager", "sddm", "gdm",
    "lightdm", "xorg-server", "pacman-mirrorlist", "archlinux-keyring", "keyring",
    "iana-etc", "tzdata", "readline", "ncurses", "attr", "acl", "libcap", "pam",
    "systemd-sysvcompat", "dbus-broker", "dbus-daemon-units", "libsystemd",
    "cryptsetup", "lvm2", "mdadm", "plymouth", "snapd", "flatpak",
    "packagekit", "accountsservice", "upower", "udisks2", "rtkit",
    "power-profiles-daemon", "xorg-server-common", "xorg-xinit",
    "mesa", "libglvnd", "wayland", "python", "perl", "gcc-libs",
    "linux-api-headers", "glib2", "libffi", "openssl", "ca-certificates",
];

const SNAP_PROTECTED: &[&str] = &["snapd", "bare", "core", "core18", "core20", "core22", "core24"];

fn is_kernel_name(source: Source, name: &str) -> bool {
    match source {
        Source::Apt => {
            name.starts_with("linux-image")
                || name.starts_with("linux-signed-image")
                || name.starts_with("linux-headers")
                || name.starts_with("linux-modules")
        }
        Source::Pacman => {
            name == "linux"
                || name.starts_with("linux-lts")
                || name.starts_with("linux-zen")
                || name.starts_with("linux-hardened")
        }
        _ => false,
    }
}

fn is_desktop_meta(name: &str) -> bool {
    const META: &[&str] = &[
        "ubuntu-desktop", "kubuntu-desktop", "xubuntu-desktop", "lubuntu-desktop",
        "plasma-desktop", "plasma-meta", "kde-applications-meta", "xfce4", "xfce4-goodies",
        "gnome", "gnome-shell", "task-xfce-desktop", "task-kde-desktop", "task-gnome-desktop",
    ];
    META.contains(&name)
}

/// True when this name/id/display-name is OMA-Uninstaller itself, in any
/// source's spelling: "omauninstaller", "OMA-Uninstaller",
/// "com.onemoreapp.omauninstaller", "omauninstaller.desktop" stem, ...
/// The app must never remove itself (its settings and restore points
/// live in its data folder, which a purge would take with it).
pub fn is_self_name(name: &str) -> bool {
    let bare = name.split(':').next().unwrap_or(name);
    let norm: String = bare.to_lowercase().chars()
        .filter(|c| c.is_ascii_alphanumeric()).collect();
    norm == "omauninstaller" || norm.ends_with("omauninstaller")
}

/// Critical systemd services that must not be disabled from this app.
pub fn is_critical_service(name: &str) -> bool {
    let bare = name.trim().trim_end_matches(".service");
    const CRITICAL: &[&str] = &[
        "systemd-journald", "systemd-logind", "systemd-udevd",
        "systemd-timesyncd", "systemd-resolved", "systemd-networkd",
        "dbus", "dbus-broker", "polkit", "NetworkManager", "sddm",
        "gdm", "lightdm", "snapd", "accounts-daemon", "udisks2",
        "upower", "wpa_supplicant", "systemd-hostnamed",
        "systemd-localed", "systemd-timedated", "getty@tty1",
    ];
    CRITICAL.contains(&bare)
        || bare.starts_with("systemd-") && bare != "systemd-user-sessions"
}

/// Returns a reason key when removal must be blocked outright. This is
/// name-based on purpose: it must hold even when the package is missing
/// from the (possibly stale) cached list, e.g. a companion removal the
/// dry-run reports but the listing never contained.
pub fn protected_reason(
    source: Source,
    name: &str,
    essential: bool,
    priority: &str,
) -> String {
    let bare = name.split(':').next().unwrap_or(name);
    if is_self_name(name) {
        return "self".into();
    }
    match source {
        Source::Apt => {
            if essential {
                return "essential".into();
            }
            if priority == "required" {
                return "required".into();
            }
            if APT_PROTECTED.contains(&bare) || is_kernel_name(source, bare)
                || bare.starts_with("systemd")
                || bare.starts_with("grub-") || bare.starts_with("shim")
                || bare.starts_with("linux-")
                || bare.starts_with("initramfs")
                || bare.starts_with("polkit") || bare.starts_with("policykit")
                || bare.starts_with("dbus")
                || bare.starts_with("udev")
                || bare.starts_with("xserver-xorg")
                || bare.starts_with("libc6") || bare.starts_with("libgcc")
                || bare.starts_with("gcc-") && bare.ends_with("-base")
            {
                return "system-core".into();
            }
        }
        Source::Pacman => {
            if PACMAN_PROTECTED.contains(&bare) || is_kernel_name(source, bare)
                || bare.starts_with("systemd")
                || bare.starts_with("grub") || bare.starts_with("linux-")
                || bare.starts_with("mkinitcpio")
                || bare.starts_with("polkit") || bare.starts_with("dbus")
            {
                return "system-core".into();
            }
        }
        Source::Snap => {
            if SNAP_PROTECTED.contains(&bare) || bare.starts_with("core") && bare.len() <= 6 {
                return "system-core".into();
            }
        }
        Source::Flatpak | Source::Local => {}
    }
    String::new()
}

/// Returns a reason key when removal needs a strong warning (not a block).
pub fn warn_reason(source: Source, name: &str, priority: &str) -> String {
    let bare = name.split(':').next().unwrap_or(name);
    if is_desktop_meta(bare) {
        return "desktop".into();
    }
    if source == Source::Apt && priority == "important" {
        return "important".into();
    }
    if bare.contains("nvidia-driver") || bare.starts_with("mesa") || bare.contains("firmware") {
        return "driver".into();
    }
    String::new()
}

// ---------- size parsing ----------

pub fn parse_size_to_kb(s: &str) -> Option<u64> {
    let s = s.trim().replace(',', "");
    if s.is_empty() {
        return None;
    }
    let mut num = String::new();
    let mut unit = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' {
            if unit.is_empty() {
                num.push(c);
            }
        } else if !c.is_whitespace() {
            unit.push(c);
        }
    }
    let v: f64 = num.parse().ok()?;
    let mult = match unit.to_lowercase().as_str() {
        "" | "b" => 1.0 / 1024.0,
        "kib" | "kb" | "k" => 1.0,
        "mib" | "mb" | "m" => 1024.0,
        "gib" | "gb" | "g" => 1024.0 * 1024.0,
        _ => return None,
    };
    Some((v * mult).round() as u64)
}

// ---------- list parsing ----------

fn make_package(
    source: Source,
    name: &str,
    display_name: &str,
    version: &str,
    size_kb: Option<u64>,
    description: &str,
    manual: bool,
    essential: bool,
    priority: &str,
    scope: &str,
) -> Package {
    Package {
        id: format!("{}:{}", source.as_str(), name),
        source,
        name: name.to_string(),
        display_name: if display_name.is_empty() {
            name.to_string()
        } else {
            display_name.to_string()
        },
        version: version.to_string(),
        size_kb,
        description: description.to_string(),
        manual,
        essential,
        priority: priority.to_string(),
        scope: scope.to_string(),
        protected_reason: protected_reason(source, name, essential, priority),
        warn_reason: warn_reason(source, name, priority),
        icon: String::new(),
        install_path: String::new(),
        desktop_path: String::new(),
        install_date: String::new(), arch: String::new(), maintainer: String::new(),
        homepage: String::new(), section: String::new(), running: false, orphan: false,
        residual: false, hold: false, update_available: false, duplicate: false,
        data_paths: Vec::new(), data_size_kb: 0,
    }
}

/// dpkg-query -W -f='${Package}\t${Version}\t${Installed-Size}\t${Priority}\t${Essential}\t${Section}\t${binary:Summary}\n'
pub fn parse_dpkg(text: &str, manual: &HashSet<String>) -> Vec<Package> {
    let mut out = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 7 || f[0].is_empty() {
            continue;
        }
        let name = f[0].trim();
        let size_kb = f[2].trim().parse::<u64>().ok();
        let essential = f[4].trim() == "yes";
        let bare = name.split(':').next().unwrap_or(name);
        out.push(make_package(
            Source::Apt,
            name,
            name,
            f[1].trim(),
            size_kb,
            f[6].trim(),
            manual.contains(name) || manual.contains(bare),
            essential,
            f[3].trim(),
            "",
        ));
    }
    out
}

pub fn parse_name_set(text: &str) -> HashSet<String> {
    text.lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// pacman -Qi blocks (LC_ALL=C): Name / Version / Description /
/// Installed Size / Install Reason fields.
pub fn parse_pacman_qi(text: &str) -> Vec<Package> {
    let mut out = Vec::new();
    let (mut name, mut version, mut desc, mut size, mut reason) =
        (String::new(), String::new(), String::new(), String::new(), String::new());
    let mut flush = |name: &str, version: &str, desc: &str, size: &str, reason: &str,
                     out: &mut Vec<Package>| {
        if !name.is_empty() {
            out.push(make_package(
                Source::Pacman,
                name,
                name,
                version,
                parse_size_to_kb(size),
                desc,
                reason.contains("Explicitly installed"),
                false,
                "",
                "",
            ));
        }
    };
    for line in text.lines() {
        if line.trim().is_empty() {
            flush(&name, &version, &desc, &size, &reason, &mut out);
            name.clear(); version.clear(); desc.clear(); size.clear(); reason.clear();
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let v = v.trim();
            match k.trim() {
                "Name" => name = v.to_string(),
                "Version" => version = v.to_string(),
                "Description" => desc = v.to_string(),
                "Installed Size" => size = v.to_string(),
                "Install Reason" => reason = v.to_string(),
                _ => {}
            }
        }
    }
    flush(&name, &version, &desc, &size, &reason, &mut out);
    out
}

/// flatpak list --app --columns=application,name,version,size,origin,installation
pub fn parse_flatpak(text: &str) -> Vec<Package> {
    let mut out = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 6 || f[0].trim().is_empty() {
            continue;
        }
        let scope = f[5].trim().to_lowercase();
        let scope = if scope.contains("user") { "user" } else { "system" };
        out.push(make_package(
            Source::Flatpak,
            f[0].trim(),
            f[1].trim(),
            f[2].trim(),
            parse_size_to_kb(f[3].trim()),
            f[4].trim(),
            true,
            false,
            "",
            scope,
        ));
    }
    out
}

/// snap list output (header line first).
pub fn parse_snap(text: &str) -> Vec<Package> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if i == 0 && line.starts_with("Name") {
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 2 {
            continue;
        }
        out.push(make_package(
            Source::Snap,
            f[0],
            f[0],
            f[1],
            None,
            if f.len() >= 5 { f[4] } else { "" },
            true,
            false,
            "",
            "",
        ));
    }
    out
}

// ---------- commands ----------

pub fn shell_join(cmd: &[String]) -> String {
    cmd.iter()
        .map(|a| {
            if a.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=+@".contains(c)) && !a.is_empty() {
                a.clone()
            } else {
                format!("'{}'", a.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The exact command that will run after the user confirms.
pub fn removal_command(
    source: Source,
    name: &str,
    include_deps: bool,
    purge: bool,
    scope: &str,
) -> Vec<String> {
    let v: Vec<&str> = match source {
        Source::Apt => {
            let mut c = vec![
                "pkexec", "env", "DEBIAN_FRONTEND=noninteractive", "apt-get",
                if purge { "purge" } else { "remove" }, "-y",
            ];
            if include_deps {
                c.push("--auto-remove");
            }
            c.push("--");
            c.push(name);
            c
        }
        Source::Pacman => {
            let flag = match (include_deps, purge) {
                (true, true) => "-Rns",
                (true, false) => "-Rs",
                (false, true) => "-Rn",
                (false, false) => "-R",
            };
            vec!["pkexec", "pacman", flag, "--noconfirm", "--", name]
        }
        Source::Flatpak => {
            let mut c = vec!["flatpak", "uninstall", "-y"];
            c.push(if scope == "user" { "--user" } else { "--system" });
            if purge {
                c.push("--delete-data");
            }
            c.push(name);
            c
        }
        Source::Snap => {
            let mut c = vec!["pkexec", "snap", "remove"];
            if purge {
                c.push("--purge");
            }
            c.push(name);
            c
        }
        // Local removal deletes the exact previewed files under $HOME;
        // the shell builds that list, this is only a display placeholder.
        Source::Local => vec!["(delete local files listed in preview)", name],
    };
    v.into_iter().map(|s| s.to_string()).collect()
}

/// Dry-run command for the preview (no root needed). None when the tool has
/// no dry-run (flatpak / snap): the preview then lists just the app itself.
pub fn dry_run_command(
    source: Source,
    name: &str,
    include_deps: bool,
    purge: bool,
) -> Option<Vec<String>> {
    match source {
        Source::Apt => {
            let mut c = vec![
                "apt-get", "-s",
                if purge { "purge" } else { "remove" },
            ];
            if include_deps {
                c.push("--auto-remove");
            }
            c.push("--");
            c.push(name);
            Some(c.into_iter().map(|s| s.to_string()).collect())
        }
        Source::Pacman => {
            let flag = match (include_deps, purge) {
                (true, true) => "-Rns",
                (true, false) => "-Rs",
                (false, true) => "-Rn",
                (false, false) => "-R",
            };
            Some(
                vec!["pacman", flag, "--print", "--print-format", "%n", "--", name]
                    .into_iter()
                    .map(|s| s.to_string())
                    .collect(),
            )
        }
        Source::Flatpak | Source::Snap | Source::Local => None,
    }
}

/// Parse `apt-get -s remove ...` output: "Remv name [ver]" / "Purg name [ver]".
pub fn parse_apt_simulation(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match (it.next(), it.next()) {
            (Some("Remv"), Some(name)) | (Some("Purg"), Some(name)) => {
                out.push(name.to_string())
            }
            _ => {}
        }
    }
    out
}

/// Parse `pacman -Rs --print --print-format %n` output: one name per line.
pub fn parse_pacman_print(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.contains(char::is_whitespace))
        .collect()
}

/// Judge a preview: blocked packages and warning keys.
pub fn assess(
    source: Source,
    selected: &Package,
    removes: &[String],
    all: &[Package],
) -> (Vec<String>, Vec<String>) {
    let protected: HashSet<&str> = all
        .iter()
        .filter(|p| p.source == source && !p.protected_reason.is_empty())
        .map(|p| p.name.as_str())
        .collect();
    let mut blocked: Vec<String> = removes
        .iter()
        .filter(|n| {
            protected.contains(n.as_str())
                || !protected_reason(source, n, false, "").is_empty()
        })
        .cloned()
        .collect();
    if !selected.protected_reason.is_empty() && !blocked.contains(&selected.name) {
        blocked.push(selected.name.clone());
    }
    let mut warnings = Vec::new();
    if !selected.warn_reason.is_empty() {
        warnings.push(selected.warn_reason.clone());
    }
    if removes.len() > 20 {
        warnings.push("many".into());
    }
    if removes.iter().any(|n| warn_reason(source, n, "") == "driver") {
        if !warnings.contains(&"driver".to_string()) { warnings.push("driver".into()); }
    }
    if removes.iter().any(|n| all.iter().any(|p| p.source == source && &p.name == n && p.priority == "important")) {
        if !warnings.contains(&"important".to_string()) { warnings.push("important".into()); }
    }
    if selected.running && !warnings.contains(&"running".to_string()) {
        warnings.push("running".into());
    }
    if removes.iter().any(|n| is_desktop_meta(n.split(':').next().unwrap_or(n))) {
        if !warnings.contains(&"desktop".to_string()) {
            warnings.push("desktop".into());
        }
    }
    (blocked, warnings)
}


// ---------- OMA / Bufflo + .desktop entries ----------

/// True for OMA- / Bufflo apps however the name is written
/// ("OMA-Zip", "omazip", "BuffloStudio", "bufflo-studio", ...).
pub fn is_oma_bufflo(name: &str, display_name: &str) -> bool {
    let norm = |s: &str| -> String {
        s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
    };
    [norm(name), norm(display_name)]
        .iter()
        .any(|n| n.starts_with("oma") || n.starts_with("bufflo"))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopEntry {
    pub name: String,
    pub exec: String,
    pub icon: String,
    pub comment: String,
}

/// Parse the [Desktop Entry] group of a .desktop file (first Name/Exec/Icon).
pub fn parse_desktop_entry(text: &str) -> DesktopEntry {
    let mut out = DesktopEntry::default();
    let mut in_entry = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim().to_string();
            match k.trim() {
                "Name" if out.name.is_empty() => out.name = v,
                "Exec" if out.exec.is_empty() => out.exec = v,
                "Icon" if out.icon.is_empty() => out.icon = v,
                "Comment" if out.comment.is_empty() => out.comment = v,
                _ => {}
            }
        }
    }
    out
}

/// Program path from a desktop Exec line: strips env assignments, quotes
/// and field codes (%u, %F, ...). "env FOO=1 \"/home/z/.local/opt/x\" %u"
/// -> "/home/z/.local/opt/x".
pub fn exec_program(exec: &str) -> String {
    let mut rest = exec.trim();
    loop {
        let first = rest.split_whitespace().next().unwrap_or("");
        if first == "env" || (first.contains('=') && !first.starts_with('/')) {
            rest = rest[first.len()..].trim_start();
            if rest.is_empty() {
                return String::new();
            }
            continue;
        }
        break;
    }
    if let Some(stripped) = rest.strip_prefix('"') {
        if let Some(end) = stripped.find('"') {
            return stripped[..end].to_string();
        }
    }
    rest.split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches('"')
        .to_string()
}

// ---------- v6: multi removal, residual, history, export ----------

pub fn removal_command_multi(source: Source, names: &[String], include_deps: bool, purge: bool, scope: &str) -> Vec<String> {
    if names.len() == 1 {
        return removal_command(source, &names[0], include_deps, purge, scope);
    }
    let mut cmd = removal_command(source, &names[0], include_deps, purge, scope);
    cmd.extend(names[1..].iter().cloned());
    cmd
}

pub fn dry_run_command_multi(source: Source, names: &[String], include_deps: bool, purge: bool) -> Option<Vec<String>> {
    if names.is_empty() { return None; }
    let mut cmd = dry_run_command(source, &names[0], include_deps, purge)?;
    cmd.extend(names[1..].iter().cloned());
    Some(cmd)
}

/// The command that executes EXACTLY the previewed removal list and
/// nothing else. Unlike `removal_command` it never passes
/// --auto-remove / pacman -s: the preview simulation already resolved
/// every companion package into `removes`, so the executor names them
/// all explicitly. If the system changed since the preview, apt/pacman
/// would want to take MORE than this list; the guard below (re-run
/// simulation inside the same privileged script, abort on any
/// difference) stops that before anything is removed.
pub fn removal_command_exact(
    source: Source,
    removes: &[String],
    purge: bool,
    scope: &str,
) -> Vec<String> {
    let mut cmd: Vec<String> = match source {
        Source::Apt => vec![
            "pkexec".into(), "env".into(),
            "DEBIAN_FRONTEND=noninteractive".into(), "apt-get".into(),
            if purge { "purge".into() } else { "remove".into() },
            "-y".into(), "--".into(),
        ],
        Source::Pacman => vec![
            "pkexec".into(), "pacman".into(),
            if purge { "-Rn".into() } else { "-R".into() },
            "--noconfirm".into(), "--".into(),
        ],
        Source::Flatpak => {
            let mut c = vec!["flatpak".into(), "uninstall".into(), "-y".into(),
                if scope == "user" { "--user".into() } else { "--system".into() }];
            if purge { c.push("--delete-data".into()); }
            c
        }
        Source::Snap => {
            let mut c = vec!["pkexec".into(), "snap".into(), "remove".into()];
            if purge { c.push("--purge".into()); }
            c
        }
        Source::Local => vec!["(delete local files listed in preview)".into()],
    };
    cmd.extend(removes.iter().cloned());
    cmd
}

/// Dry-run of the EXACT command (explicit list, no --auto-remove):
/// what apt/pacman would remove if the exact command ran right now.
pub fn dry_run_command_exact(
    source: Source,
    removes: &[String],
    purge: bool,
) -> Option<Vec<String>> {
    match source {
        Source::Apt => {
            let mut c: Vec<String> = vec![
                "apt-get".into(), "-s".into(),
                if purge { "purge".into() } else { "remove".into() },
                "--".into(),
            ];
            c.extend(removes.iter().cloned());
            Some(c)
        }
        Source::Pacman => {
            let mut c: Vec<String> = vec![
                "pacman".into(),
                if purge { "-Rn".into() } else { "-R".into() },
                "--print".into(), "--print-format".into(), "%n".into(),
                "--".into(),
            ];
            c.extend(removes.iter().cloned());
            Some(c)
        }
        _ => None,
    }
}

/// One privileged group's scope guard: before the real command runs
/// (inside the same pkexec script, so the password wait cannot widen
/// the scope), re-run the simulation of the exact command and abort
/// the group unless it would remove precisely the previewed list.
#[derive(Debug, Clone)]
pub struct RemovalGuard {
    pub source: Source,
    pub removes: Vec<String>,
    pub purge: bool,
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn guard_check_script(guard: &RemovalGuard) -> Option<String> {
    let dry = dry_run_command_exact(guard.source, &guard.removes, guard.purge)?;
    let mut expected = guard.removes.clone();
    expected.sort();
    expected.dedup();
    let parse = match guard.source {
        Source::Apt => "awk '$1==\"Remv\" || $1==\"Purg\" {print $2}'",
        Source::Pacman => "cat",
        _ => return None,
    };
    Some(format!(
        "oma_expected={}; oma_actual=$({} 2>/dev/null | {} | LC_ALL=C sort -u); \
         if [ \"$oma_actual\" != \"$oma_expected\" ]; then \
         echo 'OMA-GUARD: removal scope changed since preview; nothing removed. Preview again.' >&2; \
         echo \"previewed: $oma_expected\" >&2; echo \"now: $oma_actual\" >&2; exit 99; fi",
        shell_quote(&expected.join("\n")),
        shell_join(&dry),
        parse,
    ))
}

/// Batch script with per-group scope guards. `guards[i]` applies to
/// `commands[i]`; a failed guard exits that group with code 99 before
/// its command runs, other groups still run (failure isolation), and
/// the whole batch still needs only ONE pkexec password prompt.
pub fn batch_script_guarded(
    commands: &[Vec<String>],
    guards: &[Option<RemovalGuard>],
) -> String {
    let mut lines: Vec<String> = Vec::new();
    for (i, cmd) in commands.iter().enumerate() {
        let inner: &[String] = if command_needs_pkexec(cmd) { &cmd[1..] } else { cmd };
        lines.push(format!("printf '%s\\n' '===OMA-GROUP-START:{i}==='"));
        let check = guards.get(i).and_then(|g| g.as_ref())
            .and_then(guard_check_script);
        match check {
            Some(check) => lines.push(format!("( {check}; {} )", shell_join(inner))),
            None => lines.push(shell_join(inner)),
        }
        lines.push(format!(
            "printf '===OMA-GROUP-END:{i}:%s===\\n' \"$?\""));
    }
    lines.join("\n")
}

/// The single privileged command for a guarded batch: one pkexec.
pub fn privileged_batch_command_guarded(
    commands: &[Vec<String>],
    guards: &[Option<RemovalGuard>],
) -> Vec<String> {
    vec!["pkexec".into(), "/bin/sh".into(), "-c".into(),
         batch_script_guarded(commands, guards)]
}

/// apt simulation: packages that would be newly installed / upgraded.

// ---------- v9: one password prompt for a whole batch ----------

/// True when this command would ask for a password through pkexec.
pub fn command_needs_pkexec(cmd: &[String]) -> bool {
    cmd.first().map(|s| s == "pkexec").unwrap_or(false)
}

/// Shell script that runs every command in order, continuing after a
/// failure, and prints a marker line before/after each one with its exit
/// code. A leading `pkexec` is stripped: the whole script runs under ONE
/// pkexec call, so the password is asked at most once for the batch.
/// Commands are argv arrays built from validated package names and are
/// quoted with shell_join, never interpolated raw.
pub fn batch_script(commands: &[Vec<String>]) -> String {
    let mut lines: Vec<String> = Vec::new();
    for (i, cmd) in commands.iter().enumerate() {
        let inner: &[String] = if command_needs_pkexec(cmd) { &cmd[1..] } else { cmd };
        lines.push(format!("printf '%s\\n' '===OMA-GROUP-START:{i}==='"));
        lines.push(shell_join(inner));
        lines.push(format!(
            "printf '===OMA-GROUP-END:{i}:%s===\\n' \"$?\""));
    }
    lines.join("\n")
}

/// The single privileged command for a batch: one pkexec, one password.
pub fn privileged_batch_command(commands: &[Vec<String>]) -> Vec<String> {
    vec!["pkexec".into(), "/bin/sh".into(), "-c".into(), batch_script(commands)]
}

/// Split batch output into (exit code, output) per command, in order.
/// A command whose markers never appeared (e.g. pkexec was cancelled
/// before the script started) gets exit code None.
pub fn parse_batch_output(text: &str, count: usize) -> Vec<(Option<i32>, String)> {
    let mut out: Vec<(Option<i32>, String)> = vec![(None, String::new()); count];
    let mut current: Option<usize> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("===OMA-GROUP-START:") {
            if let Some(idx) = rest.strip_suffix("===").and_then(|n| n.parse::<usize>().ok()) {
                if idx < count { current = Some(idx); }
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("===OMA-GROUP-END:") {
            if let Some(body) = rest.strip_suffix("===") {
                if let Some((idx, code)) = body.split_once(':') {
                    if let (Ok(idx), Ok(code)) = (idx.parse::<usize>(), code.parse::<i32>()) {
                        if idx < count { out[idx].0 = Some(code); }
                        current = None;
                        continue;
                    }
                }
            }
        }
        if let Some(idx) = current {
            if !out[idx].1.is_empty() { out[idx].1.push('\n'); }
            out[idx].1.push_str(line);
        }
    }
    out
}

pub fn parse_apt_installs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        if let (Some("Inst"), Some(name)) = (it.next(), it.next()) {
            out.push(name.to_string());
        }
    }
    out
}

/// dpkg-query extra format (v6):
/// Package \t Version \t Installed-Size \t Priority \t Essential \t Section \t Summary
/// \t Architecture \t Maintainer \t Homepage \t db:Status-Abbrev
/// Status abbrev "rc " = removed, config remains.
pub fn parse_dpkg_v6(text: &str, manual: &HashSet<String>, holds: &HashSet<String>) -> Vec<Package> {
    let mut out = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 7 || f[0].is_empty() { continue; }
        let status = if f.len() > 10 { f[10].trim() } else { "ii" };
        if status.starts_with('u') || status.starts_with('n') { continue; }
        let name = f[0].trim();
        let bare = name.split(':').next().unwrap_or(name);
        let mut pkg = make_package(
            Source::Apt, name, name, f[1].trim(),
            f[2].trim().parse::<u64>().ok(), f[6].trim(),
            manual.contains(name) || manual.contains(bare),
            f[4].trim() == "yes", f[3].trim(), "",
        );
        pkg.section = f[5].trim().to_string();
        if f.len() > 7 { pkg.arch = f[7].trim().to_string(); }
        if f.len() > 8 { pkg.maintainer = f[8].trim().to_string(); }
        if f.len() > 9 { pkg.homepage = f[9].trim().to_string(); }
        pkg.residual = status.starts_with("rc");
        pkg.hold = holds.contains(name) || holds.contains(bare);
        if pkg.residual {
            // Already removed: not a program, residual config cleanup handles it.
            pkg.manual = false;
        }
        out.push(pkg);
    }
    out
}

/// pacman -Qi extra fields: Architecture, Packager, URL, Install Date, Groups.
pub fn parse_pacman_qi_v6(text: &str) -> Vec<Package> {
    let mut out = Vec::new();
    let mut cur: std::collections::HashMap<String, String> = Default::default();
    let mut flush = |cur: &std::collections::HashMap<String, String>, out: &mut Vec<Package>| {
        if let Some(name) = cur.get("Name") {
            if name.is_empty() { return; }
            let mut pkg = make_package(
                Source::Pacman, name, name,
                cur.get("Version").map(|s| s.as_str()).unwrap_or(""),
                parse_size_to_kb(cur.get("Installed Size").map(|s| s.as_str()).unwrap_or("")),
                cur.get("Description").map(|s| s.as_str()).unwrap_or(""),
                cur.get("Install Reason").map(|s| s.contains("Explicitly installed")).unwrap_or(false),
                false, "", "",
            );
            pkg.arch = cur.get("Architecture").cloned().unwrap_or_default();
            pkg.maintainer = cur.get("Packager").cloned().unwrap_or_default();
            pkg.homepage = cur.get("URL").cloned().unwrap_or_default();
            pkg.install_date = cur.get("Install Date").cloned().unwrap_or_default();
            pkg.section = cur.get("Groups").cloned().unwrap_or_default();
            out.push(pkg);
        }
    };
    for line in text.lines() {
        if line.trim().is_empty() {
            flush(&cur, &mut out);
            cur.clear();
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            // Only top-level "Key : value" lines (key has no leading space in -Qi).
            if !line.starts_with(char::is_whitespace) {
                cur.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    flush(&cur, &mut out);
    out
}

/// snap list --all: disabled revisions.
pub fn parse_snap_disabled(text: &str) -> Vec<(String, String, String)> {
    // (name, version, revision)
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if i == 0 && line.starts_with("Name") { continue; }
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() >= 6 && f[5].contains("disabled") {
            out.push((f[0].to_string(), f[1].to_string(), f[2].to_string()));
        }
    }
    out
}

/// flatpak runtimes installed vs referenced by apps -> unused runtime ids.
pub fn unused_flatpak_runtimes(installed: &[String], referenced: &HashSet<String>) -> Vec<String> {
    installed.iter()
        .filter(|r| {
            let base = r.split('/').next().unwrap_or(r);
            !referenced.contains(r.as_str()) && !referenced.contains(base)
                && !referenced.iter().any(|x| x.split('/').next() == Some(base))
        })
        .cloned().collect()
}

/// Folder names that may hold a program's own data/settings under
/// ~/.config, ~/.local/share, ~/.cache or ~/.local/state.
/// Conservative: the package name / display name and simple case or
/// separator variants only. Generic folder names are never returned,
/// so a package can never claim e.g. ~/.config/gtk as its data.
pub fn data_folder_candidates(name: &str, display_name: &str) -> Vec<String> {
    if is_self_name(name) || is_self_name(display_name) {
        return Vec::new();
    }
    const GENERIC: &[&str] = &[
        "gtk", "kde", "plasma", "systemd", "dbus", "fontconfig", "icons",
        "themes", "applications", "autostart", "mime", "Trash", "trash",
        "config", "share", "cache", "state", "local", "bin", "lib",
        // OMA-Uninstaller's own data (settings + restore points) must
        // never be claimed as another program's data folder.
        "omauninstaller", "OMA-Uninstaller", "OMAUninstaller",
        "flatpak", "snap",
    ];
    let bare = name.split(':').next().unwrap_or(name);
    let mut out: Vec<String> = Vec::new();
    let mut push = |s: &str, out: &mut Vec<String>| {
        let s = s.trim();
        if s.len() < 2 || s.contains('/') || s.contains("..")
            || GENERIC.contains(&s) || out.iter().any(|x| x == s) {
            return;
        }
        out.push(s.to_string());
    };
    for raw in [bare, display_name] {
        if raw.trim().is_empty() { continue; }
        push(raw, &mut out);
        push(&raw.to_lowercase(), &mut out);
        // Capitalized variant: code -> Code, firefox -> Firefox
        let mut chars = raw.chars();
        if let Some(first) = chars.next() {
            let cap: String = first.to_uppercase().collect::<String>() + chars.as_str();
            push(&cap, &mut out);
        }
        // Separator variants: google-chrome <-> google_chrome, "My App" -> my-app
        push(&raw.to_lowercase().replace([' ', '_'], "-"), &mut out);
        push(&raw.to_lowercase().replace([' ', '-'], "_"), &mut out);
        // Squashed variant: oma-explorer -> omaexplorer
        let squashed: String = raw.to_lowercase().chars()
            .filter(|c| c.is_ascii_alphanumeric()).collect();
        push(&squashed, &mut out);
    }
    out
}

pub fn preview_fingerprint(removes: &[String], command_text: &str) -> String {
    let mut sorted = removes.to_vec();
    sorted.sort();
    // Simple stable hash (FNV-1a) - only for change detection.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in sorted.join("\n").bytes().chain(command_text.bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

/// A preview fingerprint only authorizes execution when it is present
/// AND matches the freshly rebuilt preview. An empty fingerprint (old
/// UI, missing field, direct call) must never bypass the check.
pub fn fingerprint_matches(expected: &str, actual: &str) -> bool {
    !expected.trim().is_empty() && expected == actual
}

/// Fingerprint for a cleanup/cleaner selection: item ids plus, per item,
/// its action, exact removes, exact paths and exact command. Sizes are
/// deliberately excluded (a cache folder grows between scan and run;
/// its identity and scope do not change).
pub fn items_fingerprint(parts: &[String]) -> String {
    let mut sorted = parts.to_vec();
    sorted.sort();
    preview_fingerprint(&sorted, "oma-items-v13")
}

pub fn reinstall_command(source: Source, names: &[String], scope: &str) -> String {
    match source {
        Source::Apt => format!("sudo apt install {}", names.join(" ")),
        Source::Pacman => format!("sudo pacman -S {}", names.join(" ")),
        Source::Flatpak => format!("flatpak install {} {}", if scope == "user" { "--user" } else { "--system" }, names.join(" ")),
        Source::Snap => format!("sudo snap install {}", names.join(" ")),
        Source::Local => String::new(),
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else { s.to_string() }
}
fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn export_packages(packages: &[Package], format: &str) -> String {
    match format {
        "json" => serde_json::to_string_pretty(packages).unwrap_or_default(),
        "html" => {
            let mut s = String::from("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>OMA-Uninstaller</title></head><body><table border=\"1\" cellspacing=\"0\" cellpadding=\"4\"><tr><th>이름</th><th>출처</th><th>버전</th><th>크기(KB)</th><th>내가 설치</th><th>설명</th></tr>");
            for p in packages {
                s.push_str(&format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    html_escape(&p.display_name), p.source.as_str(), html_escape(&p.version),
                    p.size_kb.map(|v| v.to_string()).unwrap_or_default(),
                    if p.manual { "예" } else { "" }, html_escape(&p.description)));
            }
            s.push_str("</table></body></html>");
            s
        }
        _ => {
            let mut s = String::from("name,display_name,source,version,size_kb,manual,description\n");
            for p in packages {
                s.push_str(&format!("{},{},{},{},{},{},{}\n",
                    csv_escape(&p.name), csv_escape(&p.display_name), p.source.as_str(),
                    csv_escape(&p.version), p.size_kb.map(|v| v.to_string()).unwrap_or_default(),
                    p.manual, csv_escape(&p.description)));
            }
            s
        }
    }
}

pub fn export_history(records: &[HistoryRecord], format: &str) -> String {
    match format {
        "json" => serde_json::to_string_pretty(records).unwrap_or_default(),
        "html" => {
            let mut s = String::from("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>OMA-Uninstaller 기록</title></head><body><table border=\"1\" cellspacing=\"0\" cellpadding=\"4\"><tr><th>날짜</th><th>종류</th><th>출처</th><th>이름</th><th>결과</th><th>확보(KB)</th><th>다시 설치</th></tr>");
            for r in records {
                s.push_str(&format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    html_escape(&r.date), html_escape(&r.kind), html_escape(&r.source),
                    html_escape(&r.names.join(", ")), if r.ok { "성공" } else { "실패" },
                    r.frees_kb, html_escape(&r.reinstall_command)));
            }
            s.push_str("</table></body></html>");
            s
        }
        _ => {
            let mut s = String::from("date,kind,source,names,version,ok,frees_kb,command,reinstall\n");
            for r in records {
                s.push_str(&format!("{},{},{},{},{},{},{},{},{}\n",
                    csv_escape(&r.date), csv_escape(&r.kind), csv_escape(&r.source),
                    csv_escape(&r.names.join(" ")), csv_escape(&r.version), r.ok, r.frees_kb,
                    csv_escape(&r.command_text), csv_escape(&r.reinstall_command)));
            }
            s
        }
    }
}

// ---------- browser leftovers (profile / cache after the browser is gone) ----------
//
// The generic orphan-folder scan only sees top-level folders in
// ~/.config, ~/.local/share and ~/.cache, so it misses nested browser
// profiles (~/.mozilla/firefox, ~/.config/BraveSoftware/Brave-Browser),
// Flatpak data (~/.var/app/...) and Snap data (~/snap/...). This catalog
// knows each browser's real profile/cache locations. A path is only a
// leftover when that browser is no longer installed; Flatpak/Snap paths
// only need that Flatpak/Snap install to be gone, so e.g. a removed
// Flatpak Firefox profile is still found while apt Firefox remains.

/// One known browser data location, relative to $HOME.
/// `what`: "profile" (settings/bookmarks/passwords) or "cache".
/// `scope`: "" = normal install, "flatpak" / "snap" = that install's data,
/// and `scope_id` is the Flatpak app id / Snap name that must be absent.
pub struct BrowserPath {
    pub rel: &'static str,
    pub what: &'static str,
    pub scope: &'static str,
    pub scope_id: &'static str,
}

pub struct BrowserSpec {
    pub display: &'static str,
    /// Package names, Flatpak ids, Snap names and desktop-file stems.
    pub ids: &'static [&'static str],
    /// Executable names; present in PATH means still installed.
    pub binaries: &'static [&'static str],
    pub paths: &'static [BrowserPath],
}

const fn bp(rel: &'static str, what: &'static str) -> BrowserPath {
    BrowserPath { rel, what, scope: "", scope_id: "" }
}
const fn bpf(rel: &'static str, id: &'static str) -> BrowserPath {
    BrowserPath { rel, what: "profile", scope: "flatpak", scope_id: id }
}
const fn bps(rel: &'static str, id: &'static str) -> BrowserPath {
    BrowserPath { rel, what: "profile", scope: "snap", scope_id: id }
}

pub const BROWSERS: &[BrowserSpec] = &[
    BrowserSpec {
        display: "Google Chrome",
        ids: &["google-chrome", "google-chrome-stable", "google-chrome-beta",
               "google-chrome-unstable", "com.google.Chrome", "Google Chrome"],
        binaries: &["google-chrome", "google-chrome-stable"],
        paths: &[
            bp(".config/google-chrome", "profile"),
            bp(".config/google-chrome-beta", "profile"),
            bp(".config/google-chrome-unstable", "profile"),
            bp(".cache/google-chrome", "cache"),
            bp(".cache/google-chrome-beta", "cache"),
            bpf(".var/app/com.google.Chrome", "com.google.Chrome"),
        ],
    },
    BrowserSpec {
        display: "Chromium",
        ids: &["chromium", "chromium-browser", "org.chromium.Chromium", "Chromium"],
        binaries: &["chromium", "chromium-browser"],
        paths: &[
            bp(".config/chromium", "profile"),
            bp(".cache/chromium", "cache"),
            bpf(".var/app/org.chromium.Chromium", "org.chromium.Chromium"),
            bps("snap/chromium", "chromium"),
        ],
    },
    BrowserSpec {
        display: "Mozilla Firefox",
        ids: &["firefox", "firefox-esr", "firefox-beta", "firefox-nightly",
               "org.mozilla.firefox", "Firefox", "Mozilla Firefox"],
        binaries: &["firefox", "firefox-esr"],
        paths: &[
            bp(".mozilla/firefox", "profile"),
            bp(".config/mozilla/firefox", "profile"),
            bp(".cache/mozilla/firefox", "cache"),
            bpf(".var/app/org.mozilla.firefox", "org.mozilla.firefox"),
            bps("snap/firefox", "firefox"),
        ],
    },
    BrowserSpec {
        display: "Brave",
        ids: &["brave-browser", "brave", "brave-browser-beta",
               "brave-browser-nightly", "com.brave.Browser", "Brave"],
        binaries: &["brave-browser", "brave"],
        paths: &[
            bp(".config/BraveSoftware/Brave-Browser", "profile"),
            bp(".config/BraveSoftware/Brave-Browser-Beta", "profile"),
            bp(".config/BraveSoftware/Brave-Browser-Nightly", "profile"),
            bp(".cache/BraveSoftware", "cache"),
            bpf(".var/app/com.brave.Browser", "com.brave.Browser"),
            bps("snap/brave", "brave"),
        ],
    },
    BrowserSpec {
        display: "Microsoft Edge",
        ids: &["microsoft-edge", "microsoft-edge-stable", "microsoft-edge-beta",
               "microsoft-edge-dev", "com.microsoft.Edge", "Microsoft Edge"],
        binaries: &["microsoft-edge", "microsoft-edge-stable"],
        paths: &[
            bp(".config/microsoft-edge", "profile"),
            bp(".config/microsoft-edge-beta", "profile"),
            bp(".config/microsoft-edge-dev", "profile"),
            bp(".cache/microsoft-edge", "cache"),
            bpf(".var/app/com.microsoft.Edge", "com.microsoft.Edge"),
        ],
    },
    BrowserSpec {
        display: "Opera",
        ids: &["opera", "opera-stable", "opera-beta", "com.opera.Opera", "Opera"],
        binaries: &["opera"],
        paths: &[
            bp(".config/opera", "profile"),
            bp(".config/opera-beta", "profile"),
            bp(".cache/opera", "cache"),
            bpf(".var/app/com.opera.Opera", "com.opera.Opera"),
            bps("snap/opera", "opera"),
        ],
    },
    BrowserSpec {
        display: "Vivaldi",
        ids: &["vivaldi", "vivaldi-stable", "vivaldi-snapshot",
               "com.vivaldi.Vivaldi", "Vivaldi"],
        binaries: &["vivaldi", "vivaldi-stable"],
        paths: &[
            bp(".config/vivaldi", "profile"),
            bp(".config/vivaldi-snapshot", "profile"),
            bp(".cache/vivaldi", "cache"),
            bpf(".var/app/com.vivaldi.Vivaldi", "com.vivaldi.Vivaldi"),
        ],
    },
    BrowserSpec {
        display: "LibreWolf",
        ids: &["librewolf", "io.gitlab.librewolf-community", "LibreWolf"],
        binaries: &["librewolf"],
        paths: &[
            bp(".librewolf", "profile"),
            bp(".cache/librewolf", "cache"),
            bpf(".var/app/io.gitlab.librewolf-community",
                "io.gitlab.librewolf-community"),
        ],
    },
    BrowserSpec {
        display: "Waterfox",
        ids: &["waterfox", "org.waterfoxproject.waterfox", "Waterfox"],
        binaries: &["waterfox"],
        paths: &[
            bp(".waterfox", "profile"),
            bp(".cache/waterfox", "cache"),
            bpf(".var/app/org.waterfoxproject.waterfox",
                "org.waterfoxproject.waterfox"),
        ],
    },
    BrowserSpec {
        display: "Floorp",
        ids: &["floorp", "one.ablaze.floorp", "Floorp"],
        binaries: &["floorp"],
        paths: &[
            bp(".floorp", "profile"),
            bp(".cache/floorp", "cache"),
            bpf(".var/app/one.ablaze.floorp", "one.ablaze.floorp"),
        ],
    },
    BrowserSpec {
        display: "Zen Browser",
        ids: &["zen-browser", "app.zen_browser.zen", "Zen Browser"],
        binaries: &["zen-browser"],
        paths: &[
            bp(".zen", "profile"),
            bp(".cache/zen", "cache"),
            bpf(".var/app/app.zen_browser.zen", "app.zen_browser.zen"),
        ],
    },
    BrowserSpec {
        display: "Tor Browser",
        ids: &["torbrowser-launcher", "tor-browser", "Tor Browser"],
        binaries: &["torbrowser-launcher", "tor-browser"],
        paths: &[
            bp(".local/share/torbrowser", "profile"),
            bp(".local/share/tor-browser", "profile"),
            bp(".cache/torbrowser", "cache"),
            bp(".cache/tor-browser", "cache"),
        ],
    },
    BrowserSpec {
        display: "GNOME Web (Epiphany)",
        ids: &["epiphany-browser", "epiphany", "org.gnome.Epiphany", "Epiphany"],
        binaries: &["epiphany"],
        paths: &[
            bp(".local/share/epiphany", "profile"),
            bp(".config/epiphany", "profile"),
            bp(".cache/epiphany", "cache"),
            bpf(".var/app/org.gnome.Epiphany", "org.gnome.Epiphany"),
        ],
    },
    BrowserSpec {
        display: "Falkon",
        ids: &["falkon", "org.kde.falkon", "Falkon"],
        binaries: &["falkon"],
        paths: &[
            bp(".config/falkon", "profile"),
            bp(".local/share/falkon", "profile"),
            bp(".cache/falkon", "cache"),
            bpf(".var/app/org.kde.falkon", "org.kde.falkon"),
        ],
    },
    BrowserSpec {
        display: "qutebrowser",
        ids: &["qutebrowser", "org.qutebrowser.qutebrowser"],
        binaries: &["qutebrowser"],
        paths: &[
            bp(".config/qutebrowser", "profile"),
            bp(".local/share/qutebrowser", "profile"),
            bp(".cache/qutebrowser", "cache"),
            bpf(".var/app/org.qutebrowser.qutebrowser",
                "org.qutebrowser.qutebrowser"),
        ],
    },
    BrowserSpec {
        display: "Pale Moon",
        ids: &["palemoon", "Pale Moon"],
        binaries: &["palemoon"],
        paths: &[
            bp(".moonchild productions/pale moon", "profile"),
            bp(".cache/moonchild productions", "cache"),
        ],
    },
    BrowserSpec {
        display: "SeaMonkey",
        ids: &["seamonkey", "SeaMonkey"],
        binaries: &["seamonkey"],
        paths: &[
            bp(".mozilla/seamonkey", "profile"),
            bp(".cache/mozilla/seamonkey", "cache"),
        ],
    },
    BrowserSpec {
        display: "Ungoogled Chromium",
        ids: &["ungoogled-chromium", "io.github.ungoogled_software.ungoogled_chromium"],
        binaries: &["ungoogled-chromium"],
        paths: &[
            bp(".config/ungoogled-chromium", "profile"),
            bp(".cache/ungoogled-chromium", "cache"),
            bpf(".var/app/io.github.ungoogled_software.ungoogled_chromium",
                "io.github.ungoogled_software.ungoogled_chromium"),
        ],
    },
    BrowserSpec {
        display: "Thorium",
        ids: &["thorium-browser", "thorium", "Thorium"],
        binaries: &["thorium-browser", "thorium"],
        paths: &[
            bp(".config/thorium", "profile"),
            bp(".cache/thorium", "cache"),
        ],
    },
    BrowserSpec {
        display: "Yandex Browser",
        ids: &["yandex-browser", "yandex-browser-beta", "Yandex Browser"],
        binaries: &["yandex-browser"],
        paths: &[
            bp(".config/yandex", "profile"),
            bp(".config/yandex-beta", "profile"),
            bp(".cache/yandex", "cache"),
        ],
    },
    BrowserSpec {
        display: "OMA-Browser",
        ids: &["oma-browser", "omabrowser", "bufflobrowser", "OMA-Browser"],
        binaries: &["oma-browser", "bufflobrowser"],
        paths: &[
            bp(".config/OMA-Browser", "profile"),
            bp(".config/bufflobrowser", "profile"),
            bp(".cache/OMA-Browser", "cache"),
            bp(".cache/bufflobrowser", "cache"),
            bp(".local/state/oma-browser", "cache"),
        ],
    },
];

/// Normalize an id for comparison: lowercase, alphanumerics only
/// ("google-chrome" / "Google Chrome" / "com.google.Chrome" stay distinct
/// where they should, separators and case never matter).
pub fn norm_browser_id(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// Is this browser still installed as a normal (apt/pacman/local) install?
/// `installed` holds normalized ids: untagged for working desktop entries
/// and executables in PATH, source-tagged ("apt:firefox", "snap:firefox",
/// "flatpak:org.mozilla.firefox") for packages. A Snap/Flatpak install
/// alone does not make the normal profile folder "in use".
fn browser_id_installed(id: &str, installed: &HashSet<String>) -> bool {
    installed.contains(&norm_browser_id(id))
        || ["apt", "pacman", "local"].iter().any(|src| {
            installed.contains(&norm_browser_id(&format!("{src}:{id}")))
        })
}

pub fn browser_is_installed(spec: &BrowserSpec, installed: &HashSet<String>) -> bool {
    spec.ids.iter().chain(spec.binaries.iter())
        .any(|id| browser_id_installed(id, installed))
}

/// Should this path be offered as a leftover? Normal paths need the whole
/// browser gone; Flatpak/Snap paths only need that install gone.
fn browser_variant(text: &str) -> Option<&'static str> {
    let t = text.to_lowercase();
    ["beta", "unstable", "nightly", "snapshot", "dev"]
        .into_iter().find(|v| t.contains(&format!("-{v}")))
}

pub fn browser_path_is_leftover(
    spec: &BrowserSpec, path: &BrowserPath, installed: &HashSet<String>,
) -> bool {
    if !path.scope.is_empty() {
        return !installed.contains(
            &norm_browser_id(&format!("{}:{}", path.scope, path.scope_id)));
    }
    // A beta/dev profile is a leftover when that variant is gone, even if
    // the stable browser is still installed (and vice versa below).
    if let Some(variant) = browser_variant(path.rel) {
        return !spec.ids.iter().chain(spec.binaries.iter())
            .filter(|id| id.to_lowercase().contains(variant))
            .any(|id| browser_id_installed(id, installed));
    }
    !browser_is_installed(spec, installed)
}

/// Normal-install profile/cache paths to include when purging this exact
/// package: removing Chrome Beta must not take the stable profile, and
/// removing stable must not take the beta profile.
pub fn browser_purge_paths(spec: &BrowserSpec, package_name: &str) -> Vec<&'static str> {
    let variant = browser_variant(package_name);
    spec.paths.iter()
        .filter(|p| p.scope.is_empty())
        .filter(|p| match variant {
            Some(v) => p.rel.to_lowercase().contains(v),
            None => browser_variant(p.rel).is_none(),
        })
        .map(|p| p.rel)
        .collect()
}

/// The browser a package belongs to, if any (for purge data folders).
pub fn browser_for_package(name: &str, display_name: &str) -> Option<&'static BrowserSpec> {
    let keys = [norm_browser_id(name), norm_browser_id(display_name)];
    BROWSERS.iter().find(|spec| {
        spec.ids.iter().any(|id| keys.contains(&norm_browser_id(id)))
    })
}

// ---------- v10: CCleaner-style system cleanup (pure logic) ----------

/// One cleanable item shown in the 🧽 시스템 정리 tab.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanItem {
    pub id: String,
    /// app-cache|thumbnail|temp|browser-cache|browser-data|trash|
    /// old-downloads|journal|system-logs|pkg-cache|flatpak-unused|
    /// snap-revision|old-kernel|broken|empty-folder|residual
    pub category: String,
    pub label: String,
    pub path: String,
    pub size_kb: u64,
    /// trash|empty-trash|command|priv-command
    pub action: String,
    /// Exact command for command/priv-command actions (preview text).
    #[serde(default)] pub command: Vec<String>,
    #[serde(default)] pub command_text: String,
    /// Pre-checked in the UI. Browser cookies/history and old downloads
    /// are never pre-checked.
    #[serde(default)] pub default_checked: bool,
    /// Non-empty => warning shown next to the item.
    #[serde(default)] pub warn: String,
    /// Privileged items share ONE pkexec call per cleanup run.
    #[serde(default)] pub privileged: bool,
    /// Exact packages this item would remove (old kernel / runtime /
    /// snap revision), from the preview simulation.
    #[serde(default)] pub removes: Vec<String>,
    /// Non-empty => this item must not run (system core / self / excluded).
    #[serde(default)] pub blocked: Vec<String>,
    /// Exact home paths this item acts on (temp entries, cookie/history
    /// files, trash entries). Execution touches only these paths, never
    /// whatever happens to be there when it runs.
    #[serde(default)] pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CleanRecord {
    pub date: String,
    pub items: usize,
    pub done: usize,
    pub failed: usize,
    pub frees_kb: u64,
    pub categories: Vec<String>,
}

/// Compare dotted versions: -1 / 0 / 1. Non-numeric parts compare as text.
pub fn compare_versions(a: &str, b: &str) -> i32 {
    // Split on '.' AND '-': kernel versions like "6.8.0-49" must compare
    // the build number numerically (49 > 9), not as text ("0-49" < "0-9"),
    // or the newest kernel looks older than an old one.
    let pa: Vec<&str> = a.trim().trim_start_matches('v')
        .split(['.', '-']).collect();
    let pb: Vec<&str> = b.trim().trim_start_matches('v')
        .split(['.', '-']).collect();
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or("0");
        let y = pb.get(i).copied().unwrap_or("0");
        let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(n), Ok(m)) => n.cmp(&m),
            _ => x.cmp(y),
        };
        if ord != std::cmp::Ordering::Equal {
            return if ord == std::cmp::Ordering::Less { -1 } else { 1 };
        }
    }
    0
}

/// Extract a version string from an update-check response body:
/// JSON {"version":"0.11.0"} or a plain "0.11.0" / "v0.11.0" text.
pub fn parse_update_version(body: &str) -> Option<String> {
    let t = body.trim();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(t) {
        for key in ["version", "latest", "tag_name"] {
            if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
                let s = s.trim().trim_start_matches('v');
                if s.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                    return Some(s.to_string());
                }
            }
        }
        return None;
    }
    let first = t.lines().next().unwrap_or("").trim().trim_start_matches('v');
    if first.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
        && first.chars().all(|c| c.is_ascii_digit() || c == '.') {
        Some(first.to_string())
    } else {
        None
    }
}

/// Scheduled cleanup is due when enabled and the interval has passed.
pub fn clean_schedule_due(days: u32, last_run: u64, now: u64) -> bool {
    days > 0 && (last_run == 0 || now >= last_run + days as u64 * 86400)
}

/// Kernel package version from a name like linux-image-6.8.0-49-generic.
/// Returns None for metapackages (linux-image-generic) and non-kernels.
pub fn kernel_version_of(name: &str) -> Option<String> {
    // Longest prefix first: "linux-modules-" would otherwise strip
    // "linux-modules-extra-6.8..." down to "extra-6.8..." and miss it.
    for prefix in ["linux-modules-extra-", "linux-signed-image-",
                   "linux-image-unsigned-", "linux-image-",
                   "linux-headers-", "linux-modules-"] {
        if let Some(rest) = name.strip_prefix(prefix) {
            let ver: String = rest.chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                .collect();
            let ver = ver.trim_end_matches('-');
            // A real version starts with a digit and has a dot.
            if ver.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
                && ver.contains('.') {
                return Some(ver.to_string());
            }
            return None;
        }
    }
    None
}

/// Old kernels that may be removed: every installed kernel version except
/// the running one and the newest installed one (fallback boot safety).
/// Input: (package name, size_kb). Output: removable (name, size_kb).
pub fn old_kernel_packages(
    installed: &[(String, u64)],
    running: &str,
) -> Vec<(String, u64)> {
    let mut versions: Vec<String> = installed.iter()
        .filter_map(|(n, _)| kernel_version_of(n)).collect();
    versions.sort_by(|a, b| compare_versions(a, b).cmp(&0));
    versions.dedup();
    let newest = versions.last().cloned().unwrap_or_default();
    // osrelease is "6.8.0-49-generic"; package version is "6.8.0-49".
    let running_ver: String = running.chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    let running = running_ver.trim_end_matches('-');
    installed.iter()
        .filter(|(n, _)| match kernel_version_of(n) {
            Some(v) => v != running && v != newest,
            None => false,
        })
        .cloned()
        .collect()
}

/// Group duplicate files: same size and same content hash. Input rows are
/// (path, size_kb, hash). Returns groups (hash, paths) with 2+ files,
/// biggest waste first. The first path of each group is the keeper
/// candidate (shortest path), the rest are extra copies.
pub fn duplicate_groups(
    rows: &[(String, u64, String)],
) -> Vec<(String, u64, Vec<String>)> {
    use std::collections::HashMap;
    let mut map: HashMap<(u64, String), Vec<String>> = HashMap::new();
    for (path, size, hash) in rows {
        if *size == 0 || hash.is_empty() { continue; }
        map.entry((*size, hash.clone())).or_default().push(path.clone());
    }
    let mut groups: Vec<(String, u64, Vec<String>)> = map.into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|((size, hash), mut paths)| {
            paths.sort_by_key(|p| (p.len(), p.clone()));
            (hash, size, paths)
        })
        .collect();
    groups.sort_by_key(|(_, size, paths)| {
        std::cmp::Reverse(size * (paths.len() as u64 - 1))
    });
    groups
}

/// Force-remove command for a broken package (v10). Still validated by
/// the caller; system-core packages stay blocked before this is built.
pub fn force_remove_command(source: Source, name: &str) -> Vec<String> {
    match source {
        // dpkg directly: apt refuses half-installed packages.
        Source::Apt => vec!["pkexec".into(), "dpkg".into(), "--remove".into(),
                            "--force-remove-reinstreq".into(), name.into()],
        Source::Pacman => vec!["pkexec".into(), "pacman".into(), "-Rdd".into(),
                               "--noconfirm".into(), "--".into(), name.into()],
        Source::Flatpak => vec!["flatpak".into(), "uninstall".into(), "-y".into(),
                                "--force-remove".into(), name.into()],
        Source::Snap => vec!["pkexec".into(), "snap".into(), "remove".into(),
                             "--purge".into(), name.into()],
        Source::Local => Vec::new(),
    }
}

/// Categories that scheduled auto-cleanup may touch without asking:
/// caches and thumbnails only — never browser data, downloads, kernels.
pub fn is_safe_auto_category(category: &str) -> bool {
    matches!(category, "app-cache" | "thumbnail" | "temp")
}
