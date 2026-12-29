use omauninstaller_core::*;
use std::collections::HashSet;

#[test]
fn dpkg_parse_and_protection() {
    let manual: HashSet<String> = ["firefox".to_string()].into_iter().collect();
    let text = "firefox\t128.0\t250000\t optional\tno\tweb\tMozilla Firefox\n\
                bash\t5.2\t7000\trequired\tyes\tshells\tGNU Bash\n\
                libc6:amd64\t2.39\t13000\trequired\tno\tlibs\tGNU C Library\n";
    let pkgs = parse_dpkg(text, &manual);
    assert_eq!(pkgs.len(), 3);
    assert!(pkgs[0].manual);
    assert_eq!(pkgs[0].size_kb, Some(250000));
    assert!(pkgs[0].protected_reason.is_empty());
    assert_eq!(pkgs[1].protected_reason, "essential");
    assert!(!pkgs[2].protected_reason.is_empty());
}

#[test]
fn pacman_qi_parse() {
    let text = "Name            : firefox\nVersion         : 128.0-1\n\
                Description     : Fast browser\nInstalled Size  : 250.50 MiB\n\
                Install Reason  : Explicitly installed\n\n\
                Name            : systemd\nVersion         : 256-1\n\
                Description     : System manager\nInstalled Size  : 40 MiB\n\
                Install Reason  : Installed as a dependency\n";
    let pkgs = parse_pacman_qi(text);
    assert_eq!(pkgs.len(), 2);
    assert!(pkgs[0].manual);
    assert_eq!(pkgs[0].size_kb, Some(256512));
    assert!(!pkgs[1].protected_reason.is_empty());
}

#[test]
fn flatpak_and_snap_parse() {
    let fp = parse_flatpak("org.mozilla.firefox\tFirefox\t128.0\t250 MB\tflathub\tsystem\n");
    assert_eq!(fp.len(), 1);
    assert_eq!(fp[0].scope, "system");
    assert_eq!(fp[0].display_name, "Firefox");

    let sn = parse_snap("Name    Version  Rev  Tracking       Publisher  Notes\n\
                         firefox 128.0    1    latest/stable  mozilla    -\n\
                         core22  2024     2    latest/stable  canonical  base\n");
    assert_eq!(sn.len(), 2);
    assert!(sn[0].protected_reason.is_empty());
    assert!(!sn[1].protected_reason.is_empty());
}

#[test]
fn commands_are_exact() {
    assert_eq!(
        shell_join(&removal_command(Source::Apt, "firefox", true, false, "")),
        "pkexec env DEBIAN_FRONTEND=noninteractive apt-get remove -y --auto-remove -- firefox"
    );
    assert_eq!(
        shell_join(&removal_command(Source::Pacman, "firefox", true, true, "")),
        "pkexec pacman -Rns --noconfirm -- firefox"
    );
    assert_eq!(
        shell_join(&removal_command(Source::Flatpak, "org.mozilla.firefox", false, true, "user")),
        "flatpak uninstall -y --user --delete-data org.mozilla.firefox"
    );
    assert_eq!(
        shell_join(&removal_command(Source::Snap, "firefox", false, false, "")),
        "pkexec snap remove firefox"
    );
    assert!(dry_run_command(Source::Snap, "firefox", false, false).is_none());
}

#[test]
fn simulation_parse_and_assess_blocks_core() {
    let removes = parse_apt_simulation(
        "Reading package lists...\nRemv firefox [128.0]\nRemv systemd [255]\nConf x\n",
    );
    assert_eq!(removes, vec!["firefox", "systemd"]);
    let manual = HashSet::new();
    let all = parse_dpkg(
        "firefox\t1\t1\toptional\tno\tweb\tF\nsystemd\t1\t1\timportant\tno\tadmin\tS\n",
        &manual,
    );
    let (blocked, _w) = assess(Source::Apt, &all[0], &removes, &all);
    assert_eq!(blocked, vec!["systemd"]);
}

#[test]
fn name_validation_rejects_injection() {
    assert!(validate_package_name(Source::Apt, "firefox").is_ok());
    assert!(validate_package_name(Source::Apt, "libc6:amd64").is_ok());
    assert!(validate_package_name(Source::Apt, "-y").is_err());
    assert!(validate_package_name(Source::Apt, "a;rm").is_err());
    assert!(validate_package_name(Source::Pacman, "a b").is_err());
    assert!(validate_package_name(Source::Flatpak, "org.mozilla.firefox").is_ok());
    assert!(validate_package_name(Source::Flatpak, "firefox").is_err());
}

#[test]
fn size_parse() {
    assert_eq!(parse_size_to_kb("1.5 MiB"), Some(1536));
    assert_eq!(parse_size_to_kb("250 MB"), Some(256000));
    assert_eq!(parse_size_to_kb(""), None);
}

#[test]
fn oma_bufflo_and_desktop_entry() {
    assert!(is_oma_bufflo("omazip", "OMA-Zip"));
    assert!(is_oma_bufflo("bufflostudio", "BuffloStudio"));
    assert!(is_oma_bufflo("x", "OMA-Explorer"));
    assert!(!is_oma_bufflo("firefox", "Firefox"));
    let e = parse_desktop_entry(
        "[Desktop Entry]\nName=OMA-Zip\nExec=env FOO=1 \"/home/z/.local/opt/omazip/omazip\" %u\nIcon=omazip\nComment=Zip tool\n[Desktop Action x]\nName=Other\n",
    );
    assert_eq!(e.name, "OMA-Zip");
    assert_eq!(e.icon, "omazip");
    assert_eq!(exec_program(&e.exec), "/home/z/.local/opt/omazip/omazip");
    assert_eq!(exec_program("/usr/bin/firefox %u"), "/usr/bin/firefox");
    assert!(validate_package_name(Source::Local, "omazip").is_ok());
    assert!(validate_package_name(Source::Local, "../etc").is_err());
    assert_eq!(Settings::default().lang, "ko");
}

#[test]
fn v6_dpkg_residual_and_multi() {
    let manual: HashSet<String> = ["firefox".to_string()].into_iter().collect();
    let holds: HashSet<String> = ["firefox".to_string()].into_iter().collect();
    let text = "firefox\t128\t250000\toptional\tno\tweb\tFirefox\tamd64\tMozilla\thttps://mozilla.org\tii \n\
                gone\t1\t12\toptional\tno\tmisc\tGone\tamd64\tX\t\trc \n";
    let pkgs = parse_dpkg_v6(text, &manual, &holds);
    assert_eq!(pkgs.len(), 2);
    assert!(pkgs[0].manual && pkgs[0].hold);
    assert_eq!(pkgs[0].arch, "amd64");
    assert!(pkgs[1].residual && !pkgs[1].manual);
    assert_eq!(
        shell_join(&removal_command_multi(Source::Apt,
            &["a".into(), "b".into()], true, false, "")),
        "pkexec env DEBIAN_FRONTEND=noninteractive apt-get remove -y --auto-remove -- a b");
    assert_eq!(parse_apt_installs("Inst newpkg (1.0)\nRemv old [1]\n"), vec!["newpkg"]);
    assert!(Settings::default().manual_only);
}

#[test]
fn v6_snap_flatpak_export_history() {
    let dis = parse_snap_disabled(
        "Name Version Rev Tracking Publisher Notes\nfirefox 1 10 latest/stable moz disabled\nfirefox 2 11 latest/stable moz -\n");
    assert_eq!(dis, vec![("firefox".to_string(), "1".to_string(), "10".to_string())]);
    let referenced: HashSet<String> = ["org.freedesktop.Platform/x86_64/23.08".to_string()].into_iter().collect();
    let unused = unused_flatpak_runtimes(
        &["org.freedesktop.Platform/x86_64/23.08".into(), "org.gnome.Platform".into()],
        &referenced);
    assert_eq!(unused, vec!["org.gnome.Platform"]);
    let rec = HistoryRecord {
        id: "1".into(), date: "2026-12-28".into(), kind: "remove".into(),
        source: "apt".into(), names: vec!["a,b".into()], display: "a".into(),
        version: "1".into(), command_text: "cmd".into(), ok: true,
        verified_gone: true, frees_kb: 10, output: String::new(),
        reinstall_command: "sudo apt install a".into(),
    };
    assert!(export_history(&[rec.clone()], "csv").contains("\"a,b\""));
    assert!(export_history(&[rec], "html").contains("sudo apt install a"));
    assert_ne!(preview_fingerprint(&["a".into()], "x"),
               preview_fingerprint(&["b".into()], "x"));
    assert_eq!(reinstall_command(Source::Pacman, &["firefox".into()], ""),
               "sudo pacman -S firefox");
}

#[test]
fn v7_data_folder_candidates_and_purge_command() {
    let c = data_folder_candidates("google-chrome", "Google Chrome");
    assert!(c.contains(&"google-chrome".to_string()));
    assert!(c.contains(&"google_chrome".to_string()));
    let c = data_folder_candidates("code", "Visual Studio Code");
    assert!(c.contains(&"Code".to_string()));
    // Generic folders are never claimed as a program's data.
    assert!(data_folder_candidates("gtk", "gtk").is_empty()
        || !data_folder_candidates("gtk", "gtk").contains(&"gtk".to_string()));
    assert!(!data_folder_candidates("x", "Trash").contains(&"Trash".to_string()));
    // Path traversal / separators never become candidates.
    assert!(data_folder_candidates("../etc", "a/b").iter()
        .all(|c| !c.contains('/') && !c.contains("..")));
    assert_eq!(
        shell_join(&removal_command(Source::Apt, "firefox", true, true, "")),
        "pkexec env DEBIAN_FRONTEND=noninteractive apt-get purge -y --auto-remove -- firefox");
    assert_eq!(
        shell_join(&removal_command(Source::Snap, "firefox", false, true, "")),
        "pkexec snap remove --purge firefox");
}

#[test]
fn v8_browser_leftovers() {
    let chrome = browser_for_package("google-chrome-stable", "Google Chrome").unwrap();
    let firefox = browser_for_package("firefox", "Firefox").unwrap();
    assert_eq!(chrome.display, "Google Chrome");
    assert!(browser_for_package("some-app", "Some App").is_none());

    // Nothing installed: every known profile/cache is a leftover.
    let none: HashSet<String> = Default::default();
    assert!(chrome.paths.iter().all(|p| browser_path_is_leftover(chrome, p, &none)));
    assert!(firefox.paths.iter().any(|p| p.rel == ".mozilla/firefox" && p.what == "profile"));
    assert!(firefox.paths.iter().any(|p| p.rel == ".cache/mozilla/firefox" && p.what == "cache"));

    // Chrome still installed: its normal folders are NOT leftovers,
    // but the removed Beta profile and Flatpak data still are.
    let installed: HashSet<String> =
        ["aptgooglechromestable", "googlechrome"].into_iter().map(String::from).collect();
    let by_rel = |rel: &str| chrome.paths.iter().find(|p| p.rel == rel).unwrap();
    assert!(!browser_path_is_leftover(chrome, by_rel(".config/google-chrome"), &installed));
    assert!(!browser_path_is_leftover(chrome, by_rel(".cache/google-chrome"), &installed));
    assert!(browser_path_is_leftover(chrome, by_rel(".config/google-chrome-beta"), &installed));
    assert!(browser_path_is_leftover(chrome, by_rel(".var/app/com.google.Chrome"), &installed));

    // apt Firefox installed, Snap Firefox removed: snap data is a leftover,
    // the normal profile is not.
    let installed: HashSet<String> = ["aptfirefox"].into_iter().map(String::from).collect();
    let by_rel = |rel: &str| firefox.paths.iter().find(|p| p.rel == rel).unwrap();
    assert!(!browser_path_is_leftover(firefox, by_rel(".mozilla/firefox"), &installed));
    assert!(browser_path_is_leftover(firefox, by_rel("snap/firefox"), &installed));
    assert!(browser_path_is_leftover(firefox, by_rel(".var/app/org.mozilla.firefox"), &installed));

    // Snap-only Firefox: normal profile is still a leftover, snap data is not.
    let installed: HashSet<String> = ["snapfirefox"].into_iter().map(String::from).collect();
    assert!(browser_path_is_leftover(firefox, by_rel(".mozilla/firefox"), &installed));
    assert!(!browser_path_is_leftover(firefox, by_rel("snap/firefox"), &installed));

    // Purge paths: stable removal never takes the beta profile and back.
    let stable = browser_purge_paths(chrome, "google-chrome-stable");
    assert!(stable.contains(&".config/google-chrome"));
    assert!(stable.contains(&".cache/google-chrome"));
    assert!(!stable.iter().any(|p| p.contains("beta") || p.contains("unstable")));
    assert!(!stable.iter().any(|p| p.starts_with(".var/")));
    let beta = browser_purge_paths(chrome, "google-chrome-beta");
    assert_eq!(beta, vec![".config/google-chrome-beta", ".cache/google-chrome-beta"]);
    let ff = browser_purge_paths(firefox, "firefox");
    assert!(ff.contains(&".mozilla/firefox"));
    assert!(ff.contains(&".cache/mozilla/firefox"));

    // Catalog sanity: unique display names, relative paths only.
    let mut names: Vec<&str> = BROWSERS.iter().map(|b| b.display).collect();
    names.sort(); names.dedup();
    assert_eq!(names.len(), BROWSERS.len());
    assert!(BROWSERS.len() >= 15);
    for spec in BROWSERS {
        for p in spec.paths {
            assert!(!p.rel.starts_with('/') && !p.rel.contains(".."), "{}", p.rel);
            assert!(p.what == "profile" || p.what == "cache");
        }
    }
}

#[test]
fn v9_one_pkexec_for_batch() {
    let cmds = vec![
        removal_command_multi(Source::Apt, &["firefox".into()], true, false, ""),
        removal_command_multi(Source::Snap, &["vlc".into()], false, true, ""),
        removal_command_multi(Source::Flatpak, &["org.mozilla.firefox".into()],
                              false, true, "system"),
    ];
    let batch = privileged_batch_command(&cmds);
    // Exactly one pkexec, at the front; inner pkexec prefixes stripped.
    assert_eq!(batch[0], "pkexec");
    assert_eq!(batch.iter().filter(|a| *a == "pkexec").count(), 1);
    let script = &batch[3];
    assert_eq!(script.matches("pkexec").count(), 0, "{script}");
    assert!(script.contains("apt-get remove -y --auto-remove -- firefox"));
    assert!(script.contains("snap remove --purge vlc"));
    assert!(script.contains("flatpak uninstall -y --system --delete-data org.mozilla.firefox"));
    for i in 0..3 {
        assert!(script.contains(&format!("===OMA-GROUP-START:{i}===")));
        assert!(script.contains(&format!("===OMA-GROUP-END:{i}:")));
    }
    assert!(command_needs_pkexec(&cmds[0]));
    assert!(!command_needs_pkexec(&cmds[2]));
}

#[test]
fn v9_batch_output_parse_isolates_failures() {
    let text = "noise before\n\
                ===OMA-GROUP-START:0===\nremoving firefox\n===OMA-GROUP-END:0:0===\n\
                ===OMA-GROUP-START:1===\nsnap error\n===OMA-GROUP-END:1:1===\n\
                ===OMA-GROUP-START:2===\ndone\n===OMA-GROUP-END:2:0===\n";
    let segs = parse_batch_output(text, 3);
    assert_eq!(segs[0], (Some(0), "removing firefox".to_string()));
    assert_eq!(segs[1], (Some(1), "snap error".to_string()));
    assert_eq!(segs[2].0, Some(0));
    // Cancelled pkexec: no markers at all -> every group unknown.
    let segs = parse_batch_output("", 2);
    assert_eq!(segs, vec![(None, String::new()), (None, String::new())]);
    // A command that prints a fake marker for another index cannot
    // forge a success for a group that never ran.
    let segs = parse_batch_output(
        "===OMA-GROUP-START:0===\n===OMA-GROUP-END:9:0===\n===OMA-GROUP-END:0:3===\n", 2);
    assert_eq!(segs[0].0, Some(3));
    assert_eq!(segs[1].0, None);
}

#[test]
fn v9_skip_preview_default_and_old_settings() {
    assert!(!Settings::default().skip_preview);
    // v8 settings file (no skip_preview field) still loads, preview on.
    let old = r#"{"theme":"caramel","lang":"ko","include_deps":true,
                  "purge":true,"manual_only":true,"lang_set":true,
                  "manual_default_applied":true,"favorites":["apt:firefox"],
                  "hidden":[],"excluded":[]}"#;
    let s: Settings = serde_json::from_str(old).unwrap();
    assert!(!s.skip_preview && s.purge && s.favorites.len() == 1);
    // v9 settings round-trip.
    let mut s = Settings::default();
    s.skip_preview = true;
    let back: Settings =
        serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert!(back.skip_preview);
}

#[test]
fn v10_kernel_protection() {
    let installed = vec![
        ("linux-image-6.8.0-40-generic".to_string(), 1000),
        ("linux-image-6.8.0-49-generic".to_string(), 1000),
        ("linux-image-6.8.0-51-generic".to_string(), 1000),
        ("linux-image-generic".to_string(), 10),
        ("linux-headers-6.8.0-40-generic".to_string(), 500),
        ("firefox".to_string(), 900),
    ];
    // Running 49, newest 51: only 40 image+headers may go.
    let old = omauninstaller_core::old_kernel_packages(&installed, "6.8.0-49-generic");
    let names: Vec<&str> = old.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, vec!["linux-image-6.8.0-40-generic",
                           "linux-headers-6.8.0-40-generic"]);
    // Running the newest: still keep the previous one as fallback? No:
    // newest==running, so 40 and 49 are removable except newest kept.
    let old2 = omauninstaller_core::old_kernel_packages(&installed, "6.8.0-51-generic");
    assert!(old2.iter().all(|(n, _)| !n.contains("6.8.0-51")));
}

#[test]
fn v10_versions_and_schedule() {
    use omauninstaller_core::*;
    assert_eq!(compare_versions("0.10.0", "0.9.0"), 1);
    assert_eq!(compare_versions("v0.10.0", "0.10.0"), 0);
    assert_eq!(compare_versions("0.9.1", "0.10.0"), -1);
    assert_eq!(parse_update_version("{\"version\":\"0.11.0\"}").unwrap(), "0.11.0");
    assert_eq!(parse_update_version("v0.11.0\n").unwrap(), "0.11.0");
    assert!(parse_update_version("<html>no</html>").is_none());
    assert!(clean_schedule_due(7, 0, 100));
    assert!(!clean_schedule_due(7, 1000, 1000 + 6 * 86400));
    assert!(clean_schedule_due(7, 1000, 1000 + 7 * 86400));
    assert!(!clean_schedule_due(0, 0, 999999));
    assert!(is_safe_auto_category("app-cache"));
    assert!(!is_safe_auto_category("browser-data"));
    assert!(!is_safe_auto_category("old-kernel"));
}

#[test]
fn v10_duplicates_and_force_and_settings() {
    use omauninstaller_core::*;
    let rows = vec![
        ("/home/u/Downloads/a.bin".to_string(), 2048, "h1".to_string()),
        ("/home/u/Downloads/copy of a.bin".to_string(), 2048, "h1".to_string()),
        ("/home/u/Downloads/b.bin".to_string(), 1024, "h2".to_string()),
    ];
    let groups = duplicate_groups(&rows);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].2[0], "/home/u/Downloads/a.bin");
    assert_eq!(force_remove_command(Source::Apt, "broken-pkg")[2], "--remove");
    assert!(force_remove_command(Source::Local, "x").is_empty());
    // Old settings JSON (no v10 fields) still loads with safe defaults.
    let old = r#"{"theme":"caramel","lang":"ko","include_deps":true,
                  "purge":false,"manual_only":true}"#;
    let s: Settings = serde_json::from_str(old).unwrap();
    assert!(s.backup_before_remove);
    assert_eq!(s.clean_schedule_days, 0);
    assert_eq!(s.disk_alert_gb, 10);
}

#[test]
fn v11_kernel_and_protection_regressions() {
    // Kernel build numbers compare numerically: 51 > 49 > 9. Text
    // comparison made the newest kernel (51) look older than 9, so it
    // was offered for removal while the old one was protected.
    assert_eq!(compare_versions("6.8.0-49", "6.8.0-9"), 1);
    assert_eq!(compare_versions("6.8.0-9", "6.8.0-51"), -1);
    assert_eq!(compare_versions("0.11.0", "0.10.0"), 1);
    let installed = vec![
        ("linux-image-6.8.0-9-generic".to_string(), 1000),
        ("linux-image-6.8.0-49-generic".to_string(), 1000),
        ("linux-image-6.8.0-51-generic".to_string(), 1000),
        ("linux-modules-extra-6.8.0-9-generic".to_string(), 500),
        ("linux-modules-6.8.0-9-generic".to_string(), 500),
        ("linux-headers-6.8.0-9-generic".to_string(), 500),
        ("linux-signed-image-6.8.0-9-generic".to_string(), 500),
        ("linux-image-generic".to_string(), 10),
    ];
    // Running 49, newest 51: only the 9 packages may go, all of them.
    let old = old_kernel_packages(&installed, "6.8.0-49-generic");
    let names: Vec<&str> = old.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names.len(), 5, "{names:?}");
    assert!(names.iter().all(|n| n.contains("6.8.0-9")), "{names:?}");
    assert!(names.contains(&"linux-modules-extra-6.8.0-9-generic"));
    // Running the newest: 51 still protected, 49 and 9 removable.
    let old2 = old_kernel_packages(&installed, "6.8.0-51-generic");
    assert!(old2.iter().all(|(n, _)| !n.contains("6.8.0-51")));
    assert!(old2.iter().any(|(n, _)| n.contains("6.8.0-49")));
    // System-core names that must stay blocked (incl. signed variants).
    for (src, name) in [
        (Source::Apt, "dpkg"), (Source::Apt, "apt"),
        (Source::Apt, "systemd"), (Source::Apt, "libc6:amd64"),
        (Source::Apt, "linux-image-6.8.0-51-generic"),
        (Source::Apt, "linux-signed-image-6.8.0-51-generic"),
        (Source::Apt, "linux-modules-extra-6.8.0-51-generic"),
        (Source::Apt, "grub-efi-amd64-signed"),
        (Source::Apt, "shim-signed"),
        (Source::Pacman, "pacman"), (Source::Pacman, "linux"),
        (Source::Pacman, "linux-lts"), (Source::Pacman, "glibc"),
        (Source::Snap, "core22"), (Source::Snap, "snapd"),
        (Source::Snap, "bare"),
        (Source::Apt, "omauninstaller"),
        (Source::Local, "omauninstaller"),
    ] {
        assert!(!protected_reason(src, name, false, "").is_empty(),
            "not protected: {name}");
    }
    assert_eq!(protected_reason(Source::Apt, "whatever", true, "optional"),
               "essential");
    assert_eq!(protected_reason(Source::Apt, "whatever", false, "required"),
               "required");
    for (src, name) in [(Source::Apt, "firefox"), (Source::Pacman, "firefox"),
                        (Source::Snap, "firefox"),
                        (Source::Flatpak, "org.mozilla.firefox")] {
        assert!(protected_reason(src, name, false, "optional").is_empty(),
            "wrongly protected: {name}");
    }
}

#[test]
fn v13_self_and_core_protection_all_paths() {
    use omauninstaller_core::*;
    for (src, name) in [
        (Source::Apt, "omauninstaller"),
        (Source::Pacman, "omauninstaller"),
        (Source::Snap, "omauninstaller"),
        (Source::Flatpak, "com.onemoreapp.omauninstaller"),
        (Source::Local, "OMA-Uninstaller"),
        (Source::Apt, "systemd-journald"),
        (Source::Apt, "systemd-resolved"),
        (Source::Apt, "grub-common"),
        (Source::Apt, "linux-firmware"),
        (Source::Apt, "libc6-dev"),
        (Source::Pacman, "systemd-libs"),
        (Source::Snap, "core24"),
    ] {
        assert!(!protected_reason(src, name, false, "").is_empty(),
            "not protected: {name}");
    }
    assert_eq!(protected_reason(Source::Flatpak,
        "com.onemoreapp.omauninstaller", false, ""), "self");
    assert!(is_self_name("OMA-Uninstaller"));
    assert!(!is_self_name("omazip"));
    assert!(is_critical_service("systemd-journald"));
    assert!(is_critical_service("NetworkManager.service"));
    assert!(!is_critical_service("cups"));
    // Own data folder is never another program's data candidate.
    assert!(data_folder_candidates("omauninstaller", "OMA-Uninstaller").is_empty());
    assert!(!data_folder_candidates("firefox", "Firefox")
        .iter().any(|c| c.to_lowercase().contains("omauninstaller")));
}

#[test]
fn v13_fingerprint_and_exact_scope() {
    use omauninstaller_core::*;
    // Empty fingerprint never authorizes.
    assert!(!fingerprint_matches("", "abc"));
    assert!(!fingerprint_matches("  ", "abc"));
    assert!(!fingerprint_matches("abc", "abd"));
    assert!(fingerprint_matches("abc", "abc"));
    // Exact command names the previewed list, no scope-growing flags.
    let removes = vec!["fakeapp2".to_string(), "libfake".to_string()];
    let cmd = removal_command_exact(Source::Apt, &removes, false, "");
    assert_eq!(cmd, vec!["pkexec", "env", "DEBIAN_FRONTEND=noninteractive",
        "apt-get", "remove", "-y", "--", "fakeapp2", "libfake"]);
    assert!(!cmd.iter().any(|a| a == "--auto-remove"));
    let cmd = removal_command_exact(Source::Pacman, &removes, true, "");
    assert!(cmd.contains(&"-Rn".to_string()));
    assert!(!cmd.iter().any(|a| a == "-Rns"));
    // Guard script re-simulates and aborts on scope change, one pkexec.
    let guards = vec![Some(RemovalGuard {
        source: Source::Apt, removes: removes.clone(), purge: false })];
    let batch = privileged_batch_command_guarded(
        &[removal_command_exact(Source::Apt, &removes, false, "")], &guards);
    assert_eq!(batch[0], "pkexec");
    let script = &batch[3];
    assert!(script.contains("apt-get -s remove -- fakeapp2 libfake"), "{script}");
    assert!(script.contains("OMA-GUARD"), "{script}");
    assert!(script.contains("exit 99"), "{script}");
    assert_eq!(script.matches("pkexec").count(), 0, "{script}");
}

#[test]
fn v13_settings_salvage_and_validation() {
    use omauninstaller_core::*;
    let s = parse_settings_resilient(
        r#"{"theme":"mint","lang":"xx","skip_preview":true,
            "excluded":["apt:firefox",42],"disk_alert_gb":"oops",
            "update_url":"javascript:alert(1)"}"#).unwrap();
    assert_eq!(s.theme, "mint");
    assert_eq!(s.lang, "ko", "bad lang falls back alone");
    assert!(s.skip_preview);
    assert_eq!(s.excluded, vec!["apt:firefox"]);
    assert_eq!(s.disk_alert_gb, 10);
    assert!(s.update_url.is_empty(), "non-http update url dropped");
    assert!(parse_settings_resilient("{not json").is_none());
    assert!(parse_settings_resilient("[1,2]").is_none());
    let mut bad = Settings::default();
    bad.lang = "xx".into();
    assert!(validate_settings(&bad).is_err());
    assert!(validate_settings(&Settings::default()).is_ok());
    // Old CleanItem/LeftoverItem JSON without v13 fields still loads.
    let ci: CleanItem = serde_json::from_str(
        r#"{"id":"x","category":"app-cache","label":"l","path":"/p",
            "size_kb":1,"action":"trash"}"#).unwrap();
    assert!(ci.removes.is_empty() && ci.blocked.is_empty() && ci.paths.is_empty());
    let li: LeftoverItem = serde_json::from_str(
        r#"{"id":"x","kind":"autoremove","name":"n","path":"",
            "size_kb":1,"reason":"r","action":"autoremove","source":"apt"}"#).unwrap();
    assert!(li.removes.is_empty() && li.blocked.is_empty());
}

#[test]
fn v13_guard_script_aborts_on_scope_growth() {
    use omauninstaller_core::*;
    // Fake apt-get: simulation now wants to take systemd too (scope
    // grew since preview). The guard must abort before the real remove.
    let dir = std::env::temp_dir()
        .join(format!("omauninstaller-v13-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let fake = dir.join("apt-get");
    std::fs::write(&fake, format!(
        "#!/bin/sh\necho \"$*\" >> {}/calls\n\
         if [ \"$1\" = -s ]; then printf 'Remv fakeapp [1]\\nRemv systemd [1]\\n'; exit 0; fi\n\
         echo SHOULD-NOT-RUN\n", dir.display())).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake,
            std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let removes = vec!["fakeapp".to_string()];
    let guards = vec![Some(RemovalGuard {
        source: Source::Apt, removes: removes.clone(), purge: false })];
    let script = batch_script_guarded(
        &[removal_command_exact(Source::Apt, &removes, false, "")], &guards);
    let out = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("PATH={}:$PATH; {script}", dir.display()))
        .output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout),
                       String::from_utf8_lossy(&out.stderr));
    let segs = parse_batch_output(&text, 1);
    assert_eq!(segs[0].0, Some(99), "{text}");
    assert!(text.contains("OMA-GUARD"), "{text}");
    let calls = std::fs::read_to_string(dir.join("calls")).unwrap_or_default();
    assert_eq!(calls.lines().count(), 1, "only the simulation ran: {calls}");
    assert!(calls.contains("-s remove"), "{calls}");
    let _ = std::fs::remove_dir_all(&dir);
}
