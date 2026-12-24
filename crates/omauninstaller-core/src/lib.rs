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
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "caramel".into(),
            lang: "ko".into(),
            include_deps: true,
            purge: false,
            manual_only: false,
            lang_set: false,
        }
    }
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
];

const PACMAN_PROTECTED: &[&str] = &[
    "base", "pacman", "systemd", "systemd-libs", "bash", "coreutils", "glibc",
    "filesystem", "linux", "linux-firmware", "mkinitcpio", "util-linux", "dbus",
    "polkit", "sudo", "shadow", "findutils", "grep", "sed", "tar", "gzip",
    "e2fsprogs", "kmod", "procps-ng", "grub", "networkmanager", "sddm", "gdm",
    "lightdm", "xorg-server", "pacman-mirrorlist", "archlinux-keyring", "keyring",
    "iana-etc", "tzdata", "readline", "ncurses", "attr", "acl", "libcap", "pam",
];

const SNAP_PROTECTED: &[&str] = &["snapd", "bare", "core", "core18", "core20", "core22", "core24"];

fn is_kernel_name(source: Source, name: &str) -> bool {
    match source {
        Source::Apt => {
            name.starts_with("linux-image")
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

/// Returns a reason key when removal must be blocked outright.
pub fn protected_reason(
    source: Source,
    name: &str,
    essential: bool,
    priority: &str,
) -> String {
    let bare = name.split(':').next().unwrap_or(name);
    match source {
        Source::Apt => {
            if essential {
                return "essential".into();
            }
            if priority == "required" {
                return "required".into();
            }
            if APT_PROTECTED.contains(&bare) || is_kernel_name(source, bare) {
                return "system-core".into();
            }
        }
        Source::Pacman => {
            if PACMAN_PROTECTED.contains(&bare) || is_kernel_name(source, bare) {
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
