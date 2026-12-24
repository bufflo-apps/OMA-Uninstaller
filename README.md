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
- **Preview first, always.** Pick a program, choose options, press
  "Preview removal". For apt (`apt-get -s …`) and pacman
  (`pacman -Rs --print …`) this is a real dry-run: it shows exactly which
  packages are removed together and the exact command that will run.
  Flatpak/Snap have no dry-run, so the preview shows the app itself and the
  exact command, with a note that shared runtimes/bases stay.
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
  full package list and exact command. Removal runs through `pkexec`
  (flatpak uses its own polkit prompt). Progress, success (verified gone
  from the list) or failure with the full output are shown. Cancelling the
  password prompt removes nothing. The preview is re-checked right before
  running, so a stale preview cannot slip through.
- Nothing runs automatically. Leftover settings cleanup is **not** in v1.
- Settings live in `~/.local/share/omauninstaller/settings.json`.

Version: omauninstaller-v1 · v0.1.0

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
- 자동으로 실행되는 건 없어요. 남은 설정 청소는 v1에 없어요.
- 설정은 `~/.local/share/omauninstaller/settings.json`에 저장돼요.

버전: omauninstaller-v1 · v0.1.0

## v2 (2026-12-23)

Progress status window for long work (task name, current item, real % with bar and done/total where known, indeterminate bar where not — never a fake %), plus completion and failure notifications. Existing preview/confirm flows, design, menus and features unchanged; nothing runs automatically. Previous version v1 should not be built.
