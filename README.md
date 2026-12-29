# OMA-Uninstaller

Uninstaller for Linux (OneMoreApp). Core only: list installed programs,
search, preview the removal, then remove after one confirmation.
Rust + Tauri. Pastel caramel icon and theme by default, 10 themes,
Korean buttons by default, English with the top 한국어/English button.

## Build

```sh
./build-appimage.sh --install-deps --install
```

Runtime needs: `pkexec` for the password prompt (Ubuntu:
`sudo apt install pkexec`, Arch: `sudo pacman -S polkit` — usually already
installed). The app never asks for or stores a password itself.

## How it works

- **List** from every package manager that exists on the machine:
  apt/dpkg (Ubuntu/Xubuntu/Kubuntu), pacman (Arch), Flatpak apps, Snap —
  plus **local home installs** (`~/.local` desktop entry + binary/AppImage,
  e.g. OMA- and Bufflo apps installed by BuffloStudio, which never appear
  in apt). The **OMA · Bufflo** chip shows just those, they sort first,
  and every row shows the app icon from its desktop entry. Local removal
  previews the exact files under your home folder and deletes only those
  after confirmation (no password needed; data folders only with the
  delete-data option).
  Search by name/description, filter by source, "only programs I installed"
  (apt-mark manual / pacman explicit), sort by name or size.
- **Preview first by default.** Pick a program, choose options, press
  "Preview removal". For apt (`apt-get -s …`) and pacman
  (`pacman -Rs --print …`) this is a real dry-run: it shows exactly which
  packages are removed together and the exact command that will run.
  Flatpak/Snap have no dry-run, so the preview shows the app itself and the
  exact command, with a note that shared runtimes/bases stay. Or tick
  **"미리보기 없이 바로 제거" (remove without preview)**: the preview
  screen is skipped and one confirmation is shown instead, but the
  safety dry-run still runs internally, so the confirmation lists every
  package that will go (companions included) and a system-core
  companion blocks execution.
- **Options** (both saved): also remove dependencies that are no longer
  needed (apt `--auto-remove` / pacman `-s`, on by default), and also delete
  config/app data (apt `purge` / pacman `-n` / flatpak `--delete-data` /
  snap `--purge`, off by default).
- **System core is blocked.** Essential/Required dpkg packages, kernel,
  systemd, dpkg/apt/pacman themselves, desktop-manager core and snap
  core/base snaps cannot be removed here (🔒). If a preview would take a
  system-core package with it, removal is disabled. Desktop-environment,
  driver/firmware and very large removals get a strong warning and an
  "I understand" checkbox in the confirmation.
- **Confirm, then run.** The Remove button opens a confirmation with the
  full package list and exact command. All privileged groups of a batch
  (apt/pacman/snap/system Flatpak) run inside **one** `pkexec` call, so
  the password is asked at most once; local installs and user Flatpak
  need no password. Progress, success (verified gone from the list) or
  failure with the full output are shown, per group. Cancelling the
  password prompt removes nothing. The preview is re-checked right before
  running, so a stale preview cannot slip through.
- Nothing runs automatically. Leftover cleanup (including browser profile/cache leftovers) is in the 🧹 tab.
- Settings live in `~/.local/share/omauninstaller/settings.json`.

Version: omauninstaller-v13 · v0.13.0

---

# OMA-Uninstaller (한국어)

리눅스 제거 프로그램 (OneMoreApp). 핵심만: 설치된 프로그램 목록, 검색,
제거 미리보기, 확인 후 제거. Rust + Tauri. 파스텔 카라멜 아이콘·테마 기본,
테마 10종, 영어 기본 / 설정에서 한국어.

## 빌드

```sh
./build-appimage.sh --install-deps --install
```

실행에 필요한 것: 비밀번호 창용 `pkexec` (우분투: `sudo apt install pkexec`,
Arch: `sudo pacman -S polkit` — 보통 이미 있음). 이 앱은 비밀번호를 직접
묻거나 저장하지 않아요.

## 사용법

- **목록**은 그 컴퓨터에 있는 패키지 관리자 전부에서 가져와요:
  apt/dpkg(우분투/Xubuntu/Kubuntu), pacman(Arch), Flatpak 앱, Snap.
  이름·설명 검색, 출처별 필터, "내가 설치한 프로그램만"
  (apt-mark manual / pacman explicit), 이름·크기 정렬이 돼요.
- **항상 미리보기 먼저.** 프로그램을 고르고 옵션을 정한 뒤 "제거 미리보기"를
  누르세요. apt(`apt-get -s …`)와 pacman(`pacman -Rs --print …`)은 실제
  드라이런이라 같이 지워지는 패키지와 실행될 명령 그대로를 보여줘요.
  Flatpak/Snap은 드라이런이 없어서 앱 자체와 정확한 명령을 보여주고,
  공용 런타임/베이스는 남는다고 알려줘요.
- **옵션** (둘 다 저장됨): 더 이상 필요 없는 의존 패키지도 같이 제거
  (apt `--auto-remove` / pacman `-s`, 기본 켜짐), 설정/앱 데이터까지 삭제
  (apt `purge` / pacman `-n` / flatpak `--delete-data` / snap `--purge`,
  기본 꺼짐).
- **시스템 핵심은 차단.** Essential/Required dpkg 패키지, 커널, systemd,
  dpkg/apt/pacman 자체, 데스크톱 관리자 핵심, snap core/base는 여기서
  지울 수 없어요 (🔒). 미리보기에서 시스템 핵심이 같이 지워지면 제거가
  막혀요. 데스크톱 환경·드라이버/펌웨어·아주 큰 제거는 강한 경고와
  확인 창의 "이해했어요" 체크가 필요해요.
- **확인 후 실행.** 제거 버튼을 누르면 전체 패키지 목록과 정확한 명령으로
  한 번 더 확인해요. 제거는 `pkexec`로 실행되고(flatpak은 자체 polkit 창),
  진행·성공(목록에서 사라진 것까지 확인)·실패(전체 출력)를 보여줘요.
  비밀번호 창에서 취소하면 아무것도 지워지지 않아요. 실행 직전에 미리보기를
  다시 확인해서 오래된 미리보기로는 실행되지 않아요.
- 자동으로 실행되는 건 없어요. 잔여 설정 청소는 🧹 탭에 있어요.
- 설정은 `~/.local/share/omauninstaller/settings.json`에 저장돼요.

버전: omauninstaller-v13 · v0.13.0

## v2 (2026-12-23)

Progress status window for long work (task name, current item, real % with bar and done/total where known, indeterminate bar where not — never a fake %), plus completion and failure notifications. Existing preview/confirm flows, design, menus and features unchanged; nothing runs automatically. Previous version v1 should not be built.


## v6 additions

- **Only programs I installed** is on by default (apt-mark manual /
  pacman explicit; Flatpak, Snap and local installs count as mine).
  Untick it to see every package.
- **Multi-select removal**: checkboxes, Ctrl+click, Shift range,
  select-all/invert. Preview groups by source, shows per-package sizes
  and total freed space, then removes group by group; failed items can
  be retried alone.
- **Leftover cleanup tab**: dpkg residual config (`rc`), apt autoremove
  candidates, pacman orphans, unused Flatpak runtimes, disabled Snap
  revisions, orphan config/data/cache folders, broken
  desktop/autostart/service entries and empty folders. Files and folders
  go to the trash, so they can be restored.
- **History**: every removal/cleanup is saved with date, command, result
  and freed space; reinstall commands can be copied. Package list and
  history export to CSV/JSON/HTML in Downloads; a backup file lists the
  programs I installed with reinstall-all commands.
- **Detail info** per program: install date, architecture, maintainer,
  homepage, depends / required-by, files, data paths and size, running /
  orphan / residual / duplicate / hold badges.
- **Safety**: the preview fingerprint is re-checked before executing
  (changed preview = no run), driver/important/running warnings,
  apt install/upgrade lines in the preview, system warnings (reboot
  required, broken dpkg, package manager busy, missing pkexec),
  self-removal block, and an exclude list.
- Virtual list (only visible rows are drawn), fuzzy search, filters,
  favorites / hide / exclude, right-click menu, keyboard navigation.

## v7 (2026-12-28)

- Fixed the "delete data & settings too" checkbox: clicking it used to
  revert instantly, because the change handler re-rendered the detail pane
  (rewriting the checkbox from the old saved setting) before saving.
  The setting is now updated first, then re-rendered and saved. The
  dependency checkbox had the same bug and is fixed too.
- The option is now a large, clearly clickable row, labelled
  "데이터·설정 파일까지 같이 삭제" for every source, with the found data
  folders and their size shown under it before previewing.
- apt/pacman: purge also moves the program's own data/settings/cache
  folders in your home (~/.config, ~/.local/share, ~/.cache,
  ~/.local/state, matched by package/display name) to the trash after the
  program is verified gone. The preview lists every folder first, and the
  preview fingerprint covers them, so a changed folder set forces a new
  preview. Local installs use the same folder set.

## v8 (2026-12-28)

- **Browser leftovers in the cleanup tab**: profile/settings and cache
  folders of a browser that is no longer installed are now found and can
  be moved to the trash (recoverable). Covers Chrome, Chromium, Firefox,
  Brave, Edge, Opera, Vivaldi, LibreWolf, Waterfox, Floorp, Zen, Tor
  Browser, GNOME Web, Falkon, qutebrowser, Pale Moon, SeaMonkey,
  Ungoogled Chromium, Thorium, Yandex and OMA-Browser, including nested
  profiles (`~/.mozilla/firefox`, `~/.config/BraveSoftware/Brave-Browser`),
  Flatpak data (`~/.var/app/...`) and Snap data (`~/snap/...`) that the
  generic orphan-folder scan missed. A still-installed browser's folders
  are never listed; a removed Beta/Dev profile or a removed Flatpak/Snap
  install is listed even if the stable/other install remains. Browser
  profiles (bookmarks/passwords may be inside) are never pre-checked;
  cache is. No size threshold, and the generic scan no longer duplicates
  a browser folder.
- Removing a browser with "delete data & settings too" now also includes
  its real profile/cache folders in the preview (stable and beta profiles
  are kept apart).

## v9 (2026-12-28)

- **Screen fixed after a removal**: the old "last removal result" card
  (command + full output, always expanded) used to stay under every new
  preview and stretch the right pane, and checked ids of removed
  programs lingered so counts and rows disagreed. Now a new
  selection/preview clears the old result, after a removal the selection
  and preview reset, removed programs leave the list immediately, the
  virtual-list scroll is clamped, and the result is a compact summary
  line with the full output collapsed (close button included). Cleanup
  results are compact the same way.
- **Password asked once**: every privileged group of a multi-source
  removal (apt/pacman/snap/system Flatpak) now runs inside a single
  `pkexec /bin/sh -c` batch with per-group markers, so success/failure
  and output are still recorded per group and one group failing does
  not stop the others. Local installs and user Flatpak need no
  password. Leftover cleanup (apt purge/autoremove, pacman orphans, old
  Snap revisions, system Flatpak runtimes) is batched the same way
  instead of one prompt per group/revision.
- **Remove without preview** (v9; safety check restored in v13): the
  "미리보기 없이 바로 제거" checkbox (saved, off by default) skips the
  preview screen and goes straight to one confirmation. Since v13 the
  safety dry-run still runs internally, so the confirmation lists
  companion removals and a system-core companion blocks.
- **Faster**: sources are listed in parallel; the full listing is cached
  (preview/execute/cleanup/detail no longer re-list thousands of
  packages per group — v8 ran the full listing about 5-6 times per
  removed group plus once more after); removal verification is one
  light name-set query per affected source and the list updates
  incrementally; icons and folder sizes are cached; home data-folder
  matching uses one directory pass instead of ~10 stat() calls per
  package; preview groups run in parallel. The status bar shows the
  listing time. Measured on the build VM (965 packages): full listing
  710-862 ms (v8) -> 502-605 ms (v9), and preview/execute/after-removal
  re-listings drop from ~5-6 full listings per group to zero.

## v10 (2026-12-28)

- **🧽 시스템 정리 탭 (CCleaner식)**: 앱 캐시·썸네일·임시 파일, 브라우저
  캐시·쿠키·방문기록(브라우저별, 쿠키·기록은 기본 꺼짐), 휴지통 비우기,
  오래된 다운로드(90일+, 기본 꺼짐), systemd 저널 줄이기·오래된 시스템
  로그, apt/pacman/dnf 패키지 캐시, 안 쓰는 Flatpak 런타임·옛 Snap
  리비전, 오래된 커널(현재+가장 새 커널 보호), 깨진 바로가기·자동시작·
  빈 폴더·주인 없는 폴더. 한 화면에서 검사→항목별 용량→선택→미리보기
  확인→정리. 홈 파일은 휴지통으로, 권한 명령은 pkexec 1회로 묶음.
- **중복 파일 찾기**: 크기+내용 전체 해시 그룹, 여분만 휴지통으로.
- **예약 자동 정리**: systemd 사용자 타이머. 안전 항목(캐시·썸네일·임시)
  자동 정리 또는 알림만. 디스크 부족 알림(기본 10GB).
- **정리 통계·기록**: 전후 확보 용량 누적 기록(clean-history.json).
- **제거 전 복원 지점**: 설정·기록·패키지 목록·데이터 폴더 복사
  (~/.local/share/omauninstaller/restore-points), 기본 켜짐.
- **강제 제거**: 깨진 패키지 전용(dpkg --force-remove-reinstreq /
  pacman -Rdd / flatpak --force-remove / snap --purge), 시스템 핵심은
  여전히 차단, 이중 확인.
- **🚀 시작·서비스 탭**: 자동시작 + systemd 서비스(사용자·시스템) 켜기/끄기.
- **공통**: 업데이트 확인(주소 설정 시), 오류 로그 내보내기, 설정
  백업/복원, deb/rpm/AppImage/Flatpak 패키지(build-packages.sh,
  flatpak/ 매니페스트).
- Headless: `omauninstaller --clean-safe` (예약 타이머용 안전 정리).

## v12 (2026-12-28)

Real-file verification fixes (scan/preview only, nothing deleted):
actual dpkg/apt output, a temp home built from real cache-like files.

- **Preview freed-space accuracy**: folder sizes double-counted
  hardlinks (a local app previewed 516KB, actually 322KB) and counted
  sparse files at apparent size (a 50MB sparse cache file previewed
  as 51200KB freed, actually ~0). Sizes now count each hardlinked
  inode once per tree and sparse files by allocated blocks; small
  files keep apparent size so tiny-file folders are not inflated.
- Verified against ground truth: big/small-file caches, browser
  cache + cookies/history, trash (files+info), residual folder, old
  downloads, broken shortcut, empty folder, symlink-to-outside not
  counted, local purge preview (frees includes data once), apt
  preview for curl (524KB, exact) and dpkg (blocked, cannot execute).

## v11 (2026-12-28)

Deep-test fixes (temp-home scan/delete/protection/duplicate tests).
v10 did not compile at all; v10 and below must not be built.

- **Build fixed**: struct-literal `pub(crate)` fields and
  `String::display()` calls in the error-log/settings-backup paths
  were compile errors.
- **Old-kernel protection**: kernel build numbers now compare
  numerically (6.8.0-51 > 6.8.0-9). Before, text comparison made the
  newest kernel look oldest, so it was offered for removal while an
  old kernel was protected. `linux-modules-extra-*` and
  `linux-signed-image-*` kernels are now recognised too, and signed
  GRUB packages (`grub-efi-amd64-signed` etc.) are system-core.
- **Cleaner accuracy**: folder sizes are exact bytes rounded up
  (per-file flooring hid a 1.8MB small-file cache as 0KB); the same
  folder is never listed twice (app-cache + residual, and
  `~/.cache/mozilla` containing the Firefox/SeaMonkey caches), which
  double-counted the preview and failed the second delete; trash
  size includes `Trash/info`; system-log size is exactly the old
  `*.gz` files the command deletes; stale item ids are reported as
  failures instead of silently succeeding; the downloads folder
  follows `~/.config/user-dirs.dirs` (localized names).
- **Temp files**: the owner check reads the real uid from
  `/proc/self/status` (the `UID` env var is not exported, so the
  check was silently off and other users' /tmp files were counted);
  a directory counts as old only when everything inside it is old;
  delete failures are reported.
- **Duplicates**: whole-file hash (head+tail sampling grouped files
  that differ in the middle), same-size candidates only, hardlinks
  and symlinks are not wasted copies, 100KB minimum.
- **Safety**: trashing through a symlinked folder can no longer move
  files outside $HOME; duplicate scan rejects symlinked dirs that
  escape $HOME; force-remove blocks system-core by name even when
  the package is missing from the cached list.

## v13 (2026-12-28)

Full-audit safety fixes. v12 and below must not be built.

- **Skip-preview no longer skips the safety check**: the dry-run always
  runs internally, companion removals are listed in the one
  confirmation, and a system-core companion (e.g. systemd) blocks.
- **Execution scope is pinned to the preview**: apt/pacman execute the
  exact previewed package list (no `--auto-remove`/`-s`), and a scope
  guard re-simulates inside the same pkexec script and aborts the
  group if the scope changed during the password wait.
- **Empty preview fingerprint is rejected** everywhere (removal,
  leftover cleanup, system cleaner); it used to bypass the check.
- **Leftover cleanup and system cleaner get a real preview**: fresh
  listing, simulation of autoremove/orphan/residual-purge/old-kernel
  groups, exact companion list + command in the confirmation,
  system-core/self/excluded blocking, fingerprint required to execute.
  Temp files, browser cookie/history and trash-empty act on the exact
  previewed paths only; old system logs are an exact file list.
- **Self-removal blocked in every source**, including local installs
  (v12 could remove the running app and purge its settings/restore
  points). The app's data folder is never a leftover, never another
  program's data folder, and cannot be trashed.
- **Package-list cache expires** (30 s) and every destructive path
  re-lists fresh, so a just-installed browser's live profile is not
  offered as a leftover.
- **Restore points actually restore**: manifest v2 maps every copied
  folder to its exact original path (same-basename config/cache no
  longer merge), points are unique per creation, copy failures abort
  with no partial point, a failed restore point aborts the removal,
  and the restore-point list has a restore button (existing folders
  go to the trash first). Old v12 points restore settings/history;
  their data folders are reported as unmappable instead of guessed.
- **Settings cannot be silently corrupted**: atomic writes everywhere,
  per-field salvage on load, corrupt file preserved aside, invalid
  settings rejected on save, save errors shown in the UI.
- **Flatpak manifest fixed**: host filesystem + `flatpak-spawn --host`
  for package managers/pkexec (they do not exist in the sandbox),
  metainfo added. **deb/rpm dependencies** now include WebKitGTK,
  GTK, appindicator, librsvg, xdg-utils. CSP is set instead of null.
- Force-remove verifies the package is gone and respects the exclude
  list; critical systemd services cannot be disabled from the app.

## 라이선스

MIT License. 자세한 내용은 [LICENSE](LICENSE) 파일을 보세요. 복사·포함된
외부 코드와 외부 도구 연동에 대한 고지는 [NOTICE](NOTICE)를 보세요.
