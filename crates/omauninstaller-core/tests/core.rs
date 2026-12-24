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
