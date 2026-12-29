"use strict";
const invoke = window.__TAURI__?.core?.invoke;
const DEMO = !invoke;

const THEMES = ["black","dark-green","navy","dark-gray","caramel","light-gray","slate","beige-pink","lavender","clean-white"];
const I18N = {
  en:{menuFile:"File",menuEdit:"Edit",menuTools:"Tools",menuHelp:"Help",
    refresh:"Refresh list",quit:"Quit",focusSearch:"Search…",clearSel:"Clear selection",
    settings:"Settings",about:"About",close:"Close",cancel:"Cancel",
    installed:"Installed programs",selected:"Selected program",
    manualOnly:"Only programs I installed",sort:"Sort",sortName:"Name",sortSize:"Size (big first)",
    searchPh:"Search programs…",all:"All",
    listHint:"Click a program to see it on the right. Nothing is removed until you preview and confirm. 🔒 means this app will not remove it (system core).",
    pickOne:"Pick a program from the list.",
    optDeps:"Also remove dependencies that are no longer needed",
    purgeApt:"Also delete its data & settings files (system config purge + my data folders to trash)",
    purgePacman:"Also delete its data & settings files (no .pacsave + my data folders to trash)",
    purgeFlatpak:"Also delete its data & settings files (--delete-data)",
    purgeSnap:"Also delete its data & settings files (saved data snapshot --purge)",
    depsNa:"Flatpak/Snap have no dependency option here; shared runtimes/bases stay.",
    preview:"Preview removal",remove:"Remove…",
    previewHint:"Preview runs a dry-run only — nothing is removed. With \"remove without preview\" on, the preview screen is skipped but the safety dry-run still runs and one confirmation lists everything that will go. The password is asked at most once per batch.",
    previewTitle:"Removal preview",willRemove:"These will be removed:",
    exactCommand:"Exact command that will run:",dryOutput:"Dry-run output",
    lastResult:"Last removal result",output:"Output",
    confirmTitle:"Remove this program?",removeNow:"Remove now",
    understand:"I understand this may affect the system.",
    confirmHint:"Your system may ask for your password once for the whole batch (pkexec). This app never sees or stores it.",
    theme:"Theme",language:"Language",saveClose:"Save & Close",
    aboutText:"Uninstaller for Linux. Lists programs from apt/dpkg, pacman (Arch), Flatpak and Snap where available. Removal is always preview first: a dry-run shows exactly which packages go together and the exact command, system-core packages are blocked, and nothing runs until you confirm. Leftover cleanup includes profile/settings/cache folders of browsers that are no longer installed (Chrome, Chromium, Firefox, Brave, Edge, Opera, Vivaldi and more, including Flatpak and Snap data), moved to the trash so they can be restored.",
    loading:"Loading installed programs…",previewing:"Running dry-run preview…",
    removing:"Removing… (password prompt may appear)",
    programs:"programs",showingFirst:"showing first 500 — use search to narrow down",
    noMatch:"No matching programs.",noSource:"No package manager found (apt / pacman / flatpak / snap).",
    version:"Version",size:"Size",source:"Source",manual:"installed by me",dependency:"dependency",
    scope:"Scope",
    blockedEssential:"🔒 Blocked: this is an Essential system package. Removing it would break the system, so this app will not remove it.",
    blockedRequired:"🔒 Blocked: this is a Required system package. This app will not remove it.",
    blockedCore:"🔒 Blocked: this is a system-core package. This app will not remove it.",
    warnDesktop:"⚠ This is part of the desktop environment. Removing it may remove your desktop.",
    warnImportant:"⚠ This is an Important system package. Check the preview list carefully.",
    warnDriver:"⚠ This looks like a driver/firmware package. Removing it may break hardware support.",
    warnMany:"⚠ Many packages will be removed together. Check the whole list carefully.",
    warnRunning:"⚠ This program is running now. Close it first if possible.",
    warnInstalls:"⚠ Removal would also install/upgrade other packages. Check the list.",
    pvBlocked:"⛔ Blocked: the preview would also remove system-core packages, so removal is disabled:",
    pvDryFail:"⛔ The dry-run failed, so removal is disabled. Another program may still need this one. See the dry-run output below.",
    flatpakNote:"Flatpak has no dry-run; only this app is removed. Shared runtimes stay (clean them later with: flatpak uninstall --unused).",
    snapNote:"Snap has no dry-run; only this snap is removed. Without --purge, snapd keeps a data snapshot.",
    confirmText:(n,c)=>`"${n}" and ${c} package(s) in total will be removed. This cannot be undone here (you can reinstall later).`,
    loaded:(n)=>`${n} program(s) loaded`,previewReady:"Preview ready — check the list, then remove.",failed:"Failed",
    doneOk:(n)=>`Removed ${n} — verified it is gone from the list.`,
    doneStill:(n)=>`Command finished, but ${n} still appears in the list. Check the output.`,
    doneFail:"Removal failed. Check the output below.",
    doneCancelled:"Cancelled at the password prompt. Nothing was removed.",
    noPkexec:"pkexec is not installed, so this app cannot ask for permission. Install it (Ubuntu: sudo apt install pkexec / Arch: sudo pacman -S polkit), or run the command below yourself in a terminal.",
    settingsSaved:"Settings saved",dataFile:"Settings file: ",
    demoNote:"Demo preview (not connected to the desktop)",omaBufflo:"OMA · Bufflo",localSrc:"My installs",purgeLocal:"Also delete its data & settings files (data/settings/cache folders to trash)",localNote:"Local install (under your home folder). The exact files below are deleted; no password is needed. Data folders are kept unless you tick the option above."},
  ko:{menuFile:"파일",menuEdit:"편집",menuTools:"도구",menuHelp:"도움말",
    refresh:"목록 새로고침",quit:"종료",focusSearch:"검색…",clearSel:"선택 해제",
    settings:"설정",about:"정보",close:"닫기",cancel:"취소",
    installed:"설치된 프로그램",selected:"선택한 프로그램",
    manualOnly:"내가 설치한 프로그램만",sort:"정렬",sortName:"이름",sortSize:"크기 (큰 것 먼저)",
    searchPh:"프로그램 검색…",all:"전체",
    listHint:"프로그램을 누르면 오른쪽에 나와요. 미리보기하고 확인할 때까지 아무것도 지워지지 않아요. 🔒는 시스템 핵심이라 이 앱에서 지울 수 없어요.",
    pickOne:"목록에서 프로그램을 골라주세요.",
    optDeps:"더 이상 필요 없는 의존 패키지도 같이 제거",
    purgeApt:"데이터·설정 파일까지 같이 삭제 (시스템 설정 purge + 내 데이터 폴더 휴지통)",
    purgePacman:"데이터·설정 파일까지 같이 삭제 (.pacsave 안 남김 + 내 데이터 폴더 휴지통)",
    purgeFlatpak:"데이터·설정 파일까지 같이 삭제 (--delete-data)",
    purgeSnap:"데이터·설정 파일까지 같이 삭제 (저장된 데이터 스냅샷 --purge)",
    depsNa:"Flatpak/Snap은 의존 패키지 옵션이 없어요. 공용 런타임/베이스는 남아요.",
    preview:"제거 미리보기",remove:"제거…",
    previewHint:"미리보기는 드라이런만 해요 — 아무것도 지워지지 않아요. \"미리보기 없이 바로 제거\"를 켜면 드라이런 없이 확인 창 1번(개수·이름·확보 용량)만 거쳐요. 비밀번호는 여러 출처를 골라도 한 번만 물어봐요.",
    previewTitle:"제거 미리보기",willRemove:"같이 지워지는 것:",
    exactCommand:"실제로 실행될 명령 그대로:",dryOutput:"드라이런 출력",
    lastResult:"마지막 제거 결과",output:"출력",
    confirmTitle:"이 프로그램을 제거할까요?",removeNow:"지금 제거",
    understand:"시스템에 영향을 줄 수 있음을 이해했어요.",
    confirmHint:"시스템이 비밀번호를 한 번만 물어봐요 (여러 출처를 골라도 pkexec 1회). 이 앱은 비밀번호를 보거나 저장하지 않아요.",
    theme:"테마",language:"언어",saveClose:"저장하고 닫기",
    aboutText:"리눅스 제거 프로그램이에요. apt/dpkg, pacman(Arch), Flatpak, Snap 중 있는 곳에서 프로그램 목록을 가져와요. 제거는 항상 미리보기 먼저예요: 드라이런으로 같이 지워지는 패키지와 정확한 명령을 보여주고, 시스템 핵심 패키지는 차단하며, 확인할 때까지 실행하지 않아요. 잔여 설정 청소에는 지운 브라우저(Chrome·Chromium·Firefox·Brave·Edge·Opera·Vivaldi 등, Flatpak·Snap 데이터 포함)의 남은 프로필·설정·캐시 폴더도 나와요. 휴지통으로 보내서 되돌릴 수 있어요.",
    loading:"설치된 프로그램 불러오는 중…",previewing:"드라이런 미리보기 중…",
    removing:"제거 중… (비밀번호 창이 뜰 수 있어요)",
    programs:"개 프로그램",showingFirst:"처음 500개만 표시 — 검색으로 좁혀주세요",
    noMatch:"맞는 프로그램이 없어요.",noSource:"패키지 관리자를 찾지 못했어요 (apt / pacman / flatpak / snap).",
    version:"버전",size:"크기",source:"출처",manual:"내가 설치함",dependency:"의존 패키지",
    scope:"범위",
    blockedEssential:"🔒 차단: Essential 시스템 패키지예요. 지우면 시스템이 깨져서 이 앱에서는 제거하지 않아요.",
    blockedRequired:"🔒 차단: Required 시스템 패키지예요. 이 앱에서는 제거하지 않아요.",
    blockedCore:"🔒 차단: 시스템 핵심 패키지예요. 이 앱에서는 제거하지 않아요.",
    warnDesktop:"⚠ 데스크톱 환경의 일부예요. 지우면 데스크톱이 사라질 수 있어요.",
    warnImportant:"⚠ Important 시스템 패키지예요. 미리보기 목록을 꼭 확인하세요.",
    warnDriver:"⚠ 드라이버/펌웨어 패키지로 보여요. 지우면 하드웨어가 안 될 수 있어요.",
    warnMany:"⚠ 많은 패키지가 같이 지워져요. 목록 전체를 꼭 확인하세요.",
    warnRunning:"⚠ 지금 실행 중인 프로그램이에요. 가능하면 먼저 종료하세요.",
    warnInstalls:"⚠ 제거하면서 다른 패키지가 새로 설치/업그레이드돼요. 목록을 확인하세요.",
    pvBlocked:"⛔ 차단: 미리보기에서 시스템 핵심 패키지까지 같이 지워져서 제거를 막았어요:",
    pvDryFail:"⛔ 드라이런이 실패해서 제거를 막았어요. 다른 프로그램이 아직 필요로 할 수 있어요. 아래 드라이런 출력을 보세요.",
    flatpakNote:"Flatpak은 드라이런이 없어요. 이 앱만 지워지고 공용 런타임은 남아요 (나중에 flatpak uninstall --unused 로 청소 가능).",
    snapNote:"Snap은 드라이런이 없어요. 이 snap만 지워지고, --purge가 없으면 snapd가 데이터 스냅샷을 남겨요.",
    confirmText:(n,c)=>`"${n}" 포함 총 ${c}개 패키지가 지워져요. 여기서 되돌릴 수는 없어요 (나중에 다시 설치는 가능해요).`,
    loaded:(n)=>`프로그램 ${n}개 불러왔어요`,previewReady:"미리보기 완료 — 목록을 확인하고 제거하세요.",failed:"실패했어요",
    doneOk:(n)=>`${n} 제거 완료 — 목록에서 사라진 것까지 확인했어요.`,
    doneStill:(n)=>`명령은 끝났는데 ${n}이(가) 목록에 아직 있어요. 출력을 확인하세요.`,
    doneFail:"제거에 실패했어요. 아래 출력을 확인하세요.",
    doneCancelled:"비밀번호 창에서 취소했어요. 아무것도 지워지지 않았어요.",
    noPkexec:"pkexec가 없어서 권한을 물어볼 수 없어요. 설치하거나(우분투: sudo apt install pkexec / Arch: sudo pacman -S polkit), 아래 명령을 터미널에서 직접 실행하세요.",
    settingsSaved:"설정을 저장했어요",dataFile:"설정 파일: ",
    demoNote:"데모 미리보기 (데스크톱과 연결 안 됨)",omaBufflo:"OMA · Bufflo",localSrc:"내 설치",purgeLocal:"데이터·설정 파일까지 같이 삭제 (데이터/설정/캐시 폴더 휴지통)",localNote:"내 폴더에 설치된 프로그램이에요. 아래 파일 그대로 삭제되고 비밀번호는 필요 없어요. 데이터 폴더는 위 옵션을 켜야 같이 지워져요."}
};

let settings = {theme:"caramel",lang:"ko",include_deps:true,purge:false,manual_only:true,lang_set:false,manual_default_applied:true,skip_preview:false,favorites:[],hidden:[],excluded:[],backup_before_remove:true,clean_schedule_days:0,clean_schedule_auto:false,clean_last_run:0,disk_alert_gb:10,update_check:true,update_url:""};
let packages = [];
let sources = [];
let sourceFilter = "all";
let selected = null;
let preview = null;
let busy = false;
let dataPathStr = "";
let checked = new Set();
let lastCheckIndex = -1;
let filteredCache = [];
let sysWarnings = [];
let leftovers = [];
let leftoverChecked = new Set();
let historyRecords = [];
let failedRetry = [];
const $ = (id) => document.getElementById(id);
const t = () => I18N[settings.lang === "ko" ? "ko" : "en"];

function demoData() {
  const mk = (source,name,display,version,size,desc,manual,prot,warn,scope="") =>
    ({id:source+":"+name,source,name,display_name:display,version,size_kb:size,description:desc,
      manual,essential:prot==="essential",priority:"",scope,protected_reason:prot,warn_reason:warn,icon:"",install_path:"",desktop_path:"",install_date:"2026-12-20",arch:"amd64",maintainer:"",homepage:"",section:"",running:name==="firefox",orphan:name==="old-lib",residual:name==="gone-app",hold:false,update_available:false,duplicate:display==="Firefox"||name==="firefox",data_paths:[],data_size_kb:0});
  return {
    packages:[
      Object.assign(mk("apt","firefox","firefox","128.0",250000,"Mozilla Firefox web browser",true,"",""),
        {data_paths:["/home/user/.config/firefox","/home/user/.cache/firefox"],data_size_kb:184320}),
      mk("apt","bash","bash","5.2",7000,"GNU Bash shell",false,"essential",""),
      mk("apt","kubuntu-desktop","kubuntu-desktop","1.0",100,"Kubuntu desktop system",true,"","desktop"),
      mk("flatpak","org.mozilla.firefox","Firefox","128.0",256000,"flathub",true,"","","system"),
      mk("apt","old-lib","old-lib","1.0",8000,"No longer needed library",false,"",""),
      mk("apt","gone-app","gone-app","1.0",120,"Removed, config remains",false,"",""),
      mk("snap","core22","core22","2024",null,"canonical",true,"system-core",""),
      {...mk("local","omazip","OMA-Zip","0.30.0",42000,"OMA zip tool",true,"","","oma-bufflo"),
       icon:"data:image/svg+xml;base64,"+btoa('<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><rect width="48" height="48" rx="10" fill="#e8b07d"/><text x="24" y="31" font-size="20" text-anchor="middle" fill="#5b3a1e">Z</text></svg>')},
    ],
    sources:[{source:"apt",available:true,count:5,error:""},
             {source:"pacman",available:false,count:0,error:""},
             {source:"flatpak",available:true,count:1,error:""},
             {source:"snap",available:true,count:1,error:""},
             {source:"local",available:true,count:1,error:""}]
  };
}

async function call(cmd, args) {
  if (DEMO) return null;
  return invoke(cmd, args);
}

function toast(msg) {
  const el = $("toast");
  el.textContent = msg;
  el.classList.remove("hidden");
  clearTimeout(toast._timer);
  toast._timer = setTimeout(() => el.classList.add("hidden"), 2200);
}

// --- common progress status window: task name, current item, real % or indeterminate ---
function progEnsure() {
  if (document.getElementById("progOverlay")) return;
  const d = document.createElement("div");
  d.id = "progOverlay"; d.hidden = true;
  d.innerHTML = '<div class="prog-card" role="status" aria-live="polite">' +
    '<div class="prog-title" id="progTitle"></div>' +
    '<div class="prog-item" id="progItem"></div>' +
    '<div class="prog-track"><div class="prog-fill indet" id="progFill"></div></div>' +
    '<div class="prog-meta"><span id="progPct"></span><span id="progCount"></span></div></div>';
  document.body.appendChild(d);
}
function progShow(title, item, total) {
  progEnsure();
  document.getElementById("progTitle").textContent = title || "";
  const it = document.getElementById("progItem");
  it.textContent = item || ""; it.title = item || "";
  const fill = document.getElementById("progFill");
  fill.className = "prog-fill indet"; fill.style.width = "";
  document.getElementById("progPct").textContent = "";
  document.getElementById("progCount").textContent = total ? `0 / ${total}` : "";
  document.getElementById("progOverlay").hidden = false;
}
function progUpdate(done, total, item) {
  progEnsure();
  if (item !== undefined) {
    const it = document.getElementById("progItem");
    it.textContent = item || ""; it.title = item || "";
  }
  const fill = document.getElementById("progFill");
  if (total > 0) {
    const pct = Math.min(100, Math.round(done * 100 / total));
    fill.className = "prog-fill"; fill.style.width = pct + "%";
    document.getElementById("progPct").textContent = pct + "%";
    document.getElementById("progCount").textContent = `${done} / ${total}`;
  } else {
    fill.className = "prog-fill indet"; fill.style.width = "";
    document.getElementById("progPct").textContent = "";
    document.getElementById("progCount").textContent = "";
  }
}
function progHide() {
  const d = document.getElementById("progOverlay");
  if (d) d.hidden = true;
}


function showResult(kind, text) {
  const bar = $("resultBar");
  bar.className = "result " + kind;
  bar.innerHTML = "";
  if (kind === "busy") {
    const sp = document.createElement("span");
    sp.className = "spinner";
    bar.appendChild(sp);
  }
  bar.appendChild(document.createTextNode(text));
  bar.classList.remove("hidden");
}

// v9: the old "last removal result" card used to stay on screen forever,
// stretching the right pane under every new preview (the reported
// "screen goes weird after one removal"). Any new selection/preview
// clears it; after a removal it shows only a compact summary with the
// full output collapsed.
function hideOutput() {
  const card = $("outputCard");
  if (card) card.classList.add("hidden");
}

function fmtSize(kb) {
  if (kb == null) return "—";
  if (kb >= 1024*1024) return (kb/1024/1024).toFixed(1) + " GB";
  if (kb >= 1024) return (kb/1024).toFixed(1) + " MB";
  return kb + " KB";
}

function blockedText(reason) {
  if (reason === "self") return settings.lang==="ko" ? "🔒 차단: OMA-Uninstaller 자기 자신은 여기서 지울 수 없어요." : "🔒 Blocked: OMA-Uninstaller cannot remove itself here.";
  if (reason === "essential") return t().blockedEssential;
  if (reason === "required") return t().blockedRequired;
  return t().blockedCore;
}
function warnText(reason) {
  if (reason === "desktop") return t().warnDesktop;
  if (reason === "important") return t().warnImportant;
  if (reason === "driver") return t().warnDriver;
  if (reason === "many") return t().warnMany;
  if (reason === "running") return t().warnRunning;
  if (reason === "installs") return t().warnInstalls;
  return "";
}

function applyLangTheme() {
  document.documentElement.dataset.theme = settings.theme || "caramel";
  document.documentElement.lang = settings.lang || "en";
  document.querySelectorAll("[data-i18n]").forEach(el => {
    const v = t()[el.dataset.i18n];
    if (typeof v === "string") el.textContent = v;
  });
  $("search").placeholder = t().searchPh;
  $("langKo").classList.toggle("on", settings.lang === "ko");
  $("langEn").classList.toggle("on", settings.lang !== "ko");
  if (dataPathStr) $("dataPath").textContent = t().dataFile + dataPathStr;
  renderChips();
  renderList();
  renderDetail();
  if (preview) renderPreview();
}

const isOmaBufflo = (p) => {
  const n = (x) => (x||"").toLowerCase().replace(/[^a-z0-9]/g,"");
  return n(p.name).startsWith("oma") || n(p.name).startsWith("bufflo") ||
         n(p.display_name).startsWith("oma") || n(p.display_name).startsWith("bufflo") ||
         p.scope === "oma-bufflo";
};
function iconEl(p) {
  if (p.icon) {
    const img = document.createElement("img");
    img.className = "pkg-icon"; img.src = p.icon; img.alt = "";
    img.onerror = () => img.replaceWith(iconEl({...p, icon:""}));
    return img;
  }
  const d = document.createElement("span");
  d.className = "pkg-icon-fallback";
  d.textContent = (p.display_name || p.name || "?").trim().charAt(0).toUpperCase();
  return d;
}
function srcLabel(src) { return src === "local" ? t().localSrc : src; }

function renderChips() {
  const wrap = $("sourceChips");
  wrap.innerHTML = "";
  const avail = sources.filter(s => s.available);
  const mkChip = (key, label, count, disabled) => {
    const b = document.createElement("button");
    b.className = "chip" + (sourceFilter === key ? " on" : "");
    b.textContent = `${label} (${count})`;
    b.disabled = !!disabled;
    b.onclick = () => { sourceFilter = key; renderChips(); renderList(); };
    wrap.appendChild(b);
  };
  mkChip("all", t().all, packages.length, false);
  mkChip("omabufflo", t().omaBufflo, packages.filter(p=>p._oma).length, false);
  for (const s of sources) mkChip(s.source, srcLabel(s.source), s.count, !s.available);
  $("sourceBadge").textContent = avail.length
    ? avail.map(s => s.source).join(" · ")
    : t().noSource;
}

function fuzzyMatch(q, text) {
  if (!q) return true;
  text = text.toLowerCase();
  if (text.includes(q)) return true;
  let i = 0;
  for (const c of text) { if (c === q[i]) i++; if (i === q.length) return true; }
  return false;
}
// Settings lists as Sets + per-package precomputed search keys (v9 speed:
// filtering 4500 packages used to redo regex/includes work per row).
let favSet = new Set(), hiddenSet = new Set(), excludedSet = new Set();
function refreshSettingSets() {
  favSet = new Set(settings.favorites||[]);
  hiddenSet = new Set(settings.hidden||[]);
  excludedSet = new Set(settings.excluded||[]);
}
function annotatePackages() {
  for (const p of packages) {
    p._oma = isOmaBufflo(p);
    p._search = (p.name + " " + p.display_name + " " + (p.description||"")).toLowerCase();
  }
}
function isFav(p){ return favSet.has(p.id); }
function isHiddenP(p){ return hiddenSet.has(p.id); }
function isExcluded(p){ return excludedSet.has(p.id); }

function filtered() {
  const q = $("search").value.trim().toLowerCase();
  const f = $("filterSel") ? $("filterSel").value : "all";
  let list = packages.filter(p => {
    if (f === "hidden") { if (!isHiddenP(p)) return false; }
    else if (isHiddenP(p)) return false;
    if (f === "running" && !p.running) return false;
    if (f === "orphan" && !p.orphan) return false;
    if (f === "residual" && !p.residual) return false;
    if (f === "warn" && !p.warn_reason && !p.protected_reason) return false;
    if (f === "duplicate" && !p.duplicate) return false;
    if (f === "favorite" && !isFav(p)) return false;
    if (f === "excluded" && !isExcluded(p)) return false;
    return (sourceFilter === "all" || p.source === sourceFilter ||
     (sourceFilter === "omabufflo" && p._oma)) &&
    (!$("manualOnly").checked || p.manual || f === "residual") &&
    (!q || p._search.includes(q) || fuzzyMatch(q, p.name) ||
           fuzzyMatch(q, p.display_name));
  });
  const sort = $("sortSel").value;
  if (sort === "size") list = [...list].sort((a,b) => (b.size_kb||0) - (a.size_kb||0));
  else if (sort === "date") list = [...list].sort((a,b) => (b.install_date||"").localeCompare(a.install_date||""));
  else list = [...list].sort((a,b) =>
      (b._oma?1:0) - (a._oma?1:0) ||
      a.display_name.localeCompare(b.display_name));
  return list;
}

const ROW_H = 42;
function badgesFor(p) {
  const b = [];
  if (p.manual) b.push("★ 내가 설치");
  if (p.running) b.push("실행 중");
  if (p.orphan) b.push("고아");
  if (p.residual) b.push("잔여 설정");
  if (p.duplicate) b.push("중복");
  if (isFav(p)) b.push("★");
  if (isExcluded(p)) b.push("제외");
  if (p.hold) b.push("고정");
  return b;
}
function renderList() {
  filteredCache = filtered();
  const list = filteredCache;
  const totalKb = list.reduce((a,p)=>a+(p.size_kb||0),0);
  $("countLine").textContent = `${list.length} ${t().programs} · 합계 ${fmtSize(totalKb)}` +
    ($("manualOnly").checked ? " · 내가 설치한 것만" : "");
  updateSelCount();
  const wrap = $("pkgList");
  if (!list.length) {
    wrap.innerHTML = "";
    const d = document.createElement("div");
    d.className = "list-note";
    d.textContent = packages.length ? t().noMatch : t().noSource;
    wrap.appendChild(d);
    return;
  }
  // Virtual list: only visible rows in DOM.
  let spacer = wrap.querySelector(".virt-spacer");
  if (!spacer) {
    wrap.innerHTML = "";
    spacer = document.createElement("div");
    spacer.className = "virt-spacer";
    spacer.style.position = "relative";
    wrap.appendChild(spacer);
    wrap.onscroll = () => renderVisibleRows();
  }
  spacer.style.height = (list.length * ROW_H) + "px";
  // After a removal the list shrinks: clamp the scroll position so the
  // virtual rows never start past the end (blank/weird list in v8).
  const maxScroll = Math.max(0, list.length * ROW_H - wrap.clientHeight);
  if (wrap.scrollTop > maxScroll) wrap.scrollTop = maxScroll;
  renderVisibleRows();
}
function renderVisibleRows() {
  const wrap = $("pkgList");
  const spacer = wrap.querySelector(".virt-spacer");
  if (!spacer) return;
  const list = filteredCache;
  const start = Math.min(Math.max(0, list.length - 1),
    Math.max(0, Math.floor(wrap.scrollTop / ROW_H) - 4));
  const count = Math.ceil(wrap.clientHeight / ROW_H) + 10;
  const end = Math.min(list.length, start + count);
  spacer.innerHTML = "";
  for (let i = start; i < end; i++) {
    const p = list[i];
    const row = document.createElement("div");
    row.className = "pkg" + (selected && selected.id === p.id ? " sel" : "") +
      (checked.has(p.id) ? " checked" : "");
    row.style.position = "absolute";
    row.style.top = (i * ROW_H) + "px";
    row.style.left = "0"; row.style.right = "0";
    const chk = document.createElement("input");
    chk.type = "checkbox"; chk.className = "chk";
    chk.checked = checked.has(p.id);
    chk.disabled = !!p.protected_reason || isExcluded(p) || p.residual;
    chk.title = chk.disabled ? "지울 수 없어요 (시스템 핵심/제외/잔여 설정)" : "다중 선택";
    chk.onclick = (ev) => {
      ev.stopPropagation();
      toggleCheck(p, i, ev.shiftKey);
    };
    const src = document.createElement("span");
    src.className = "src" + (p.source === "local" ? " local" : "");
    src.textContent = srcLabel(p.source);
    const nm = document.createElement("span");
    nm.className = "nm";
    nm.textContent = (p.protected_reason ? "🔒 " : "") + p.display_name +
      (p.display_name !== p.name ? ` (${p.name})` : "");
    nm.title = p.description || p.name;
    const badges = document.createElement("span");
    badges.className = "badges";
    for (const btxt of badgesFor(p)) {
      const s = document.createElement("span");
      s.className = "bdg" + ((btxt==="실행 중"||btxt==="고아"||btxt==="잔여 설정") ? " warn" : "");
      s.textContent = btxt;
      badges.appendChild(s);
    }
    const meta = document.createElement("span");
    meta.className = "meta";
    meta.textContent = `${p.version || ""} · ${fmtSize(p.size_kb)}${p.install_date ? " · " + p.install_date : ""}`;
    row.append(chk, iconEl(p), src, nm, badges, meta);
    row.onclick = (ev) => {
      if (ev.ctrlKey || ev.metaKey) { toggleCheck(p, i, ev.shiftKey); select(p, true); }
      else select(p);
    };
    row.oncontextmenu = (ev) => { ev.preventDefault(); select(p, true); showCtxMenu(ev, p); };
    spacer.appendChild(row);
  }
}
function toggleCheck(p, index, shift) {
  if (p.protected_reason || isExcluded(p) || p.residual) return;
  if (shift && lastCheckIndex >= 0) {
    const [a,b] = [Math.min(lastCheckIndex,index), Math.max(lastCheckIndex,index)];
    const target = !checked.has(p.id);
    for (let i=a;i<=b;i++) {
      const q = filteredCache[i];
      if (q && !q.protected_reason && !isExcluded(q) && !q.residual) {
        if (target) checked.add(q.id); else checked.delete(q.id);
      }
    }
  } else {
    if (checked.has(p.id)) checked.delete(p.id); else checked.add(p.id);
  }
  lastCheckIndex = index;
  preview = null; $("previewCard").classList.add("hidden"); hideOutput();
  renderVisibleRows(); updateSelCount(); renderDetail();
}
function checkedPackages() {
  return packages.filter(p => checked.has(p.id));
}
function updateSelCount() {
  const sel = checkedPackages();
  const kb = sel.reduce((a,p)=>a+(p.size_kb||0),0);
  const el = $("selCount");
  if (el) el.textContent = sel.length ? `선택 ${sel.length}개 · ${fmtSize(kb)}` : "";
  const btn = $("multiPreviewBtn");
  if (btn) {
    btn.disabled = !sel.length || busy;
    btn.textContent = settings.skip_preview
      ? `선택한 ${sel.length || ""}개 바로 제거…`.replace("  "," ")
      : "선택한 것 제거 미리보기";
  }
}

function select(p, keepPreview) {
  selected = p;
  if (!keepPreview) {
    preview = null;
    $("previewCard").classList.add("hidden");
    hideOutput();
  }
  const det = $("dDetail");
  if (det) { det.classList.add("hidden"); det.innerHTML = ""; }
  renderVisibleRows();
  renderDetail();
}

function purgeLabel(source) {
  return {apt:t().purgeApt, pacman:t().purgePacman,
          flatpak:t().purgeFlatpak, snap:t().purgeSnap,
          local:t().purgeLocal}[source] || t().purgeApt;
}

function renderDetail() {
  const has = !!selected;
  $("detailEmpty").classList.toggle("hidden", has);
  $("detailCard").classList.toggle("hidden", !has);
  updateSelCount();
  const skipBox0 = $("skipPreview");
  if (skipBox0) { skipBox0.checked = !!settings.skip_preview; skipBox0.disabled = busy; }
  if (!has) return;
  const p = selected;
  $("dName").textContent = p.display_name;
  $("dIcon").replaceChildren(iconEl(p));
  $("dDesc").textContent = (p.display_name !== p.name ? p.name + " — " : "") + (p.description || "");
  $("dKv").innerHTML = "";
  const kv = [[t().source, srcLabel(p.source)], [t().version, p.version || "—"],
              [t().size, fmtSize(p.size_kb)],
              ["", p.manual ? "★ " + t().manual : t().dependency]];
  if (p.scope) kv.push([t().scope, p.scope]);
  if (p.install_date) kv.push(["설치 날짜", p.install_date]);
  if (p.arch) kv.push(["아키텍처", p.arch]);
  if (p.maintainer) kv.push(["유지보수", p.maintainer]);
  if (p.homepage) kv.push(["홈페이지", p.homepage]);
  if (p.section) kv.push(["분류", p.section]);
  if (p.running) kv.push(["상태", "실행 중"]);
  if (p.orphan) kv.push(["상태", "고아/자동제거 후보"]);
  if (p.residual) kv.push(["상태", "잔여 설정만 남음 (청소 탭)"]);
  if (p.duplicate) kv.push(["중복", "다른 출처에도 설치됨"]);
  if (p.data_size_kb) kv.push(["데이터", fmtSize(p.data_size_kb)]);
  if (p.install_path) kv.push(["경로", p.install_path]);
  for (const [k,v] of kv) {
    const s = document.createElement("span");
    if (k) { const b = document.createElement("b"); b.textContent = k + ": "; s.appendChild(b); }
    s.appendChild(document.createTextNode(v));
    $("dKv").appendChild(s);
  }
  const blocked = $("dBlocked");
  blocked.classList.toggle("hidden", !p.protected_reason);
  if (p.protected_reason) blocked.textContent = blockedText(p.protected_reason);
  const warn = $("dWarn");
  const warns = [];
  if (p.warn_reason) warns.push(warnText(p.warn_reason));
  if (p.running) warns.push(t().warnRunning);
  if (isExcluded(p)) warns.push("제거 제외 목록에 있어요. 지우려면 제외를 먼저 풀어주세요.");
  warn.classList.toggle("hidden", !warns.length || !!p.protected_reason);
  warn.textContent = warns.join(" ");
  $("dFavBtn").textContent = isFav(p) ? "★ 즐겨찾기 해제" : "★ 즐겨찾기";
  $("dHideBtn").textContent = isHiddenP(p) ? "숨기기 해제" : "숨기기";
  $("dExcludeBtn").textContent = isExcluded(p) ? "제거 제외 해제" : "제거 제외";

  const depsNa = p.source === "flatpak" || p.source === "snap" || p.source === "local";
  $("optDeps").disabled = depsNa || busy;
  $("optDeps").checked = !!settings.include_deps;
  if ($("optBackup")) $("optBackup").checked = !!settings.backup_before_remove;
  $("optPurge").disabled = busy;
  $("optPurge").checked = !!settings.purge;
  $("optPurgeLabel").textContent = purgeLabel(p.source);
  $("optHint").textContent = depsNa ? t().depsNa : "";
  const purgePkgs = checked.size > 0 ? checkedPackages() : [p];
  const purgePaths = [...new Set(purgePkgs.flatMap(x => x.data_paths || []))];
  const purgeKb = purgePkgs.reduce((a,x) => a + (x.data_size_kb || 0), 0);
  $("optPurgeHint").textContent = purgePaths.length
    ? (settings.lang === "ko"
        ? `켜면 미리보기에 아래 데이터 폴더 ${purgePaths.length}개(${fmtSize(purgeKb)})가 같이 지워지는 것으로 나와요: ${purgePaths.join(", ")}`
        : `When on, the preview lists these ${purgePaths.length} data folder(s) (${fmtSize(purgeKb)}) for deletion too: ${purgePaths.join(", ")}`)
    : (settings.lang === "ko"
        ? "켜면 시스템 설정/앱 데이터까지 지워요. 이름이 맞는 내 데이터 폴더는 찾지 못했어요 (미리보기에서 다시 확인해요)."
        : "When on, system config / app data is deleted too. No matching data folder was found in your home (the preview checks again).");
  const skipBox = $("optSkipPreview");
  if (skipBox) { skipBox.checked = !!settings.skip_preview; skipBox.disabled = busy; }
  const skipBox2 = $("skipPreview");
  if (skipBox2) { skipBox2.checked = !!settings.skip_preview; skipBox2.disabled = busy; }
  $("previewBtn").disabled = busy || !!p.protected_reason || isExcluded(p) || p.residual;
  const checkedCount = checked.size;
  $("previewBtn").textContent = settings.skip_preview
    ? (checkedCount > 1 ? `선택한 ${checkedCount}개 바로 제거…` : "미리보기 없이 바로 제거…")
    : (checkedCount > 1 ? `선택한 ${checkedCount}개 제거 미리보기` : t().preview);
  $("removeBtn").disabled = busy || !preview || !preview.can_execute;
}

function invalidatePreview() {
  preview = null;
  $("previewCard").classList.add("hidden");
  renderDetail();
}

async function loadList(showDone, force) {
  if (busy) return;
  busy = true;
  showResult("busy", t().loading);
  progShow(t().loading, "");
  try {
    const view = DEMO ? demoData() : await call("list_packages", {force: !!force});
    packages = view.packages;
    annotatePackages();
    sources = view.sources;
    sysWarnings = view.warnings || [];
    renderSysWarn();
    // Prune stale selection state against the fresh list (v8 kept checked
    // ids of removed programs, so counts and rows disagreed).
    const ids = new Set(packages.map(p => p.id));
    checked = new Set([...checked].filter(id => ids.has(id)));
    if (selected && !ids.has(selected.id)) {
      selected = null; preview = null;
      $("previewCard").classList.add("hidden");
    } else if (selected) {
      selected = packages.find(p => p.id === selected.id);
    }
    $("resultBar").classList.add("hidden");
    if (view.elapsed_ms != null && !DEMO)
      $("status").textContent = `${packages.length}개 · ${(view.elapsed_ms/1000).toFixed(1)}초`;
    renderChips(); renderList(); renderDetail();
    if (showDone) toast(t().loaded(packages.length));
  } catch (e) {
    showResult("fail", String(e));
    toast(`${t().failed}: ${e}`);
  } finally {
    progHide();
    busy = false;
    renderDetail();
  }
}

function groupChecked() {
  const sel = checkedPackages();
  const groups = new Map();
  for (const p of sel) {
    const key = p.source + "|" + (p.scope || "");
    if (!groups.has(key)) groups.set(key, {source:p.source, scope:p.scope||"", names:[], pkgs:[]});
    groups.get(key).names.push(p.name);
    groups.get(key).pkgs.push(p);
  }
  return [...groups.values()];
}
async function fetchPreviewGroup(source, names, skipDryRun) {
  if (DEMO) {
    const pkgs = packages.filter(p=>p.source===source && names.includes(p.name));
    const purge = $("optPurge").checked;
    const dataPaths = purge ? [...new Set(pkgs.flatMap(p=>p.data_paths||[]))] : [];
    const dataKb = purge ? pkgs.reduce((a,p)=>a+(p.data_size_kb||0),0) : 0;
    const demoCmd = {
      apt: "pkexec env DEBIAN_FRONTEND=noninteractive apt-get " + (purge ? "purge" : "remove") + " -y --auto-remove -- " + names.join(" "),
      pacman: "pkexec pacman -Rns --noconfirm -- " + names.join(" "),
      flatpak: "flatpak uninstall -y --system" + (purge ? " --delete-data" : "") + " " + names.join(" "),
      snap: "pkexec snap remove" + (purge ? " --purge" : "") + " " + names.join(" "),
      local: "delete files:\n" + names.map(n=>"/home/user/.local/opt/" + n).join("\n"),
    }[source] || names.join(" ");
    return {source, name:names[0], names,
      command_text:demoCmd,
      removes:names, removes_detail:pkgs.map(p=>({name:p.name,size_kb:p.size_kb})),
      frees_kb:pkgs.reduce((a,p)=>a+(p.size_kb||0),0)+dataKb,
      blocked:[], warnings:pkgs.some(p=>p.running)?["running"]:[],
      can_execute:true, dry_run_ok:true,
      dry_run_output: skipDryRun ? "" : "Remv " + names.join("\nRemv "),
      dry_run_skipped: !!skipDryRun, scope: pkgs[0] ? (pkgs[0].scope||"") : "",
      note_key:"", data_paths:dataPaths, data_size_kb:dataKb, installs:[],
      fingerprint:"demo"+names.join(",")+(purge?"-purge":"")+(skipDryRun?"-skip":"")};
  }
  return call("preview_remove_multi", {
    source, names, skipDryRun: !!skipDryRun,
    includeDeps: settings.include_deps, purge: settings.purge});
}
async function doPreview() {
  if (busy) return;
  const groups = checked.size > 0 ? groupChecked()
    : (selected ? [{source:selected.source, scope:selected.scope||"", names:[selected.name], pkgs:[selected]}] : []);
  if (!groups.length) return;
  const skip = !!settings.skip_preview;
  busy = true;
  hideOutput();
  renderDetail();
  showResult("busy", skip ? "바로 제거 준비 중…" : t().previewing);
  progShow(skip ? "바로 제거 준비 중…" : t().previewing,
           groups.map(g=>g.names.join(", ")).join(" · "), groups.length);
  try {
    // Groups in parallel (v8 waited for each source one after another).
    // With skip on, the preview screen is skipped but the backend
    // safety dry-run still runs: companion removals are listed in the
    // confirmation and system-core companions block execution.
    const previews = await Promise.all(groups.map((g, i) => {
      progUpdate(i, groups.length, g.names.join(", "));
      return fetchPreviewGroup(g.source, g.names, skip);
    }));
    progUpdate(groups.length, groups.length, "");
    preview = {
      groups: previews,
      removes: previews.flatMap(p=>p.removes),
      frees_kb: previews.reduce((a,p)=>a+(p.frees_kb||0),0),
      blocked: previews.flatMap(p=>p.blocked||[]),
      warnings: [...new Set(previews.flatMap(p=>p.warnings||[]))],
      installs: previews.flatMap(p=>p.installs||[]),
      can_execute: previews.every(p=>p.can_execute),
      dry_run_ok: previews.every(p=>p.dry_run_ok),
      dry_run_skipped: skip,
      command_text: previews.map(p=>p.command_text).join("\n"),
      names: previews.flatMap(p=>p.names||[p.name]),
    };
    $("resultBar").classList.add("hidden");
    progHide();
    busy = false;
    if (skip && preview.can_execute) {
      // Straight to the one confirmation (count/names/freed space).
      renderDetail();
      openConfirm();
    } else {
      renderPreview();
      toast(skip ? "차단된 항목이 있어 바로 제거할 수 없어요." : t().previewReady);
    }
  } catch (e) {
    showResult("fail", String(e));
    toast(`${t().failed}: ${e}`);
  } finally {
    progHide();
    busy = false;
    renderDetail();
  }
}

function renderPreview() {
  if (!preview) return;
  $("previewCard").classList.remove("hidden");
  const blocked = $("pvBlocked");
  if (preview.blocked.length) {
    blocked.textContent = t().pvBlocked + " " + preview.blocked.join(", ");
    blocked.classList.remove("hidden");
  } else if (!preview.dry_run_ok) {
    blocked.textContent = t().pvDryFail;
    blocked.classList.remove("hidden");
  } else blocked.classList.add("hidden");
  const warn = $("pvWarn");
  const warns = preview.warnings.map(warnText).filter(Boolean);
  warn.classList.toggle("hidden", !warns.length);
  warn.textContent = warns.join(" ");
  $("pvFrees").textContent = `확보 예상 용량: ${fmtSize(preview.frees_kb)} · 총 ${preview.removes.length}개 제거`;
  const rem = $("pvRemoves");
  rem.innerHTML = "";
  for (const g of preview.groups) {
    for (const d of (g.removes_detail || g.removes.map(n=>({name:n,size_kb:null})))) {
      const s = document.createElement("span");
      s.textContent = d.name;
      if (d.size_kb != null) {
        const sz = document.createElement("span");
        sz.className = "sz"; sz.textContent = " " + fmtSize(d.size_kb);
        s.appendChild(sz);
      }
      rem.appendChild(s);
    }
  }
  $("pvCommand").textContent = preview.command_text;
  const notes = preview.groups.map(g =>
    g.note_key === "flatpak-note" ? t().flatpakNote :
    g.note_key === "snap-note" ? t().snapNote :
    g.note_key === "local-note" ? t().localNote : "").filter(Boolean);
  $("pvNote").textContent = [...new Set(notes)].join(" ");
  const inst = $("pvInstalls");
  if (preview.installs && preview.installs.length) {
    inst.textContent = "⚠ 같이 설치/업그레이드되는 것: " + preview.installs.join(", ");
    inst.classList.remove("hidden");
  } else inst.classList.add("hidden");
  const dataPaths = preview.groups.flatMap(g=>g.data_paths||[]);
  const dataKb = preview.groups.reduce((a,g)=>a+(g.data_size_kb||0),0);
  $("pvData").textContent = dataPaths.length
    ? `데이터·설정 폴더 ${dataPaths.length}개 (${fmtSize(dataKb)})도 같이 지워져요 (내 폴더는 휴지통으로 보내 되돌릴 수 있어요): ${dataPaths.join(", ")}` : "";
  const dry = preview.groups.map(g=>g.dry_run_output).filter(Boolean).join("\n---\n");
  $("pvDryWrap").classList.toggle("hidden", !dry);
  $("pvDry").textContent = dry;
  renderDetail();
}

function openConfirm() {
  if (!preview || !preview.can_execute) return;
  const names = preview.names;
  const confirmDataPaths = preview.groups.flatMap(g=>g.data_paths||[]);
  const confirmDataKb = preview.groups.reduce((a,g)=>a+(g.data_size_kb||0),0);
  $("confirmText").textContent =
    `"${names.join(", ")}" 포함 총 ${preview.removes.length}개가 지워져요. 확보 예상 용량 ${fmtSize(preview.frees_kb)}.` +
    (confirmDataPaths.length
      ? ` 데이터·설정 폴더 ${confirmDataPaths.length}개(${fmtSize(confirmDataKb)})도 같이 지워져요: ${confirmDataPaths.join(", ")}.`
      : "") +
    ` 여기서 되돌릴 수는 없어요 (내 데이터 폴더는 휴지통에서 되돌릴 수 있고, 기록에서 다시 설치 명령을 복사할 수 있어요).`;
  const rem = $("confirmRemoves");
  rem.innerHTML = "";
  for (const n of preview.removes) {
    const s = document.createElement("span");
    s.textContent = n;
    rem.appendChild(s);
  }
  $("confirmCommand").textContent = preview.command_text;
  const warns = preview.warnings.map(warnText).filter(Boolean);
  if (preview.dry_run_skipped)
    warns.push("미리보기 화면은 건너뛰었지만 안전 검사는 실행했어요. 위에 나온 목록 그대로만 지워지고, 시스템 핵심이 같이 지워지는 경우엔 차단돼요.");
  const privGroups = preview.groups.filter(g =>
    g.command_text.startsWith("pkexec") || (g.source === "flatpak" && g.scope === "system"));
  if (privGroups.length)
    warns.push("비밀번호는 한 번만 물어봐요 (권한이 필요한 제거를 한 번에 묶어서 실행).");
  const w = $("confirmWarn");
  w.classList.toggle("hidden", !warns.length);
  w.textContent = warns.join(" ");
  const needUnderstand = preview.warnings.length > 0;
  $("confirmUnderstandRow").classList.toggle("hidden", !needUnderstand);
  $("confirmUnderstand").checked = false;
  $("confirmYes").disabled = needUnderstand;
  $("confirmPanel").classList.remove("hidden");
}

async function doRemove() {
  $("confirmPanel").classList.add("hidden");
  if (!preview || busy) return;
  const groups = preview.groups;
  const skip = !!preview.dry_run_skipped;
  busy = true;
  renderDetail();
  showResult("busy", t().removing);
  progShow(t().removing, groups.map(g=>(g.names||[g.name]).join(", ")).join(" · "),
           groups.length);
  failedRetry = [];
  try {
    let batch;
    if (DEMO) {
      const removed = [];
      const results = groups.map(g => {
        for (const n of (g.names||[g.name])) {
          packages = packages.filter(p => !(p.source===g.source && p.name===n));
          removed.push({source:g.source, name:n});
        }
        return {ok:true, source:g.source, names:g.names||[g.name],
                command_text:g.command_text, output:"(demo) removed",
                verified_gone:true, note_key:"", frees_kb:g.frees_kb,
                failed_names:[]};
      });
      batch = {results, removed, password_prompts:
        groups.some(g=>g.command_text.startsWith("pkexec")) ? 1 : 0};
    } else {
      // v10: restore point (settings + package list + data folders)
      // before anything is removed, when the option is on.
      if (settings.backup_before_remove) {
        try {
          const names = groups.flatMap(g => g.names || [g.name]);
          const rp = await call("make_restore_point",
            {label: names[0] || "remove", names});
          toast("복원 지점 만들었어요: " + rp);
        } catch (e) {
          // Backup was asked for and failed: do not remove anything.
          throw new Error("복원 지점을 만들지 못해서 제거를 중단했어요: " + e);
        }
      }
      // ONE backend call for every group; privileged groups share a
      // single pkexec password prompt (v8 asked once per group).
      batch = await call("execute_remove_batch", {
        groups: groups.map(g => ({
          source: g.source, names: g.names || [g.name],
          expectedFingerprint: g.fingerprint || ""})),
        includeDeps: settings.include_deps, purge: settings.purge,
        skipDryRun: skip});
    }
    progUpdate(groups.length, groups.length, "");
    const outputs = [];
    let allOk = true, totalFrees = 0, removedCount = 0;
    for (const res of batch.results) {
      outputs.push(`[${res.source}] ${res.command_text}\n${res.output||""}`);
      if (res.ok && res.verified_gone) {
        totalFrees += res.frees_kb || 0;
        removedCount += (res.names||[]).length;
      } else {
        allOk = false;
        const failed = (res.failed_names && res.failed_names.length)
          ? res.failed_names : (res.names||[]);
        if (failed.length) failedRetry.push({source:res.source, names:failed});
        if (res.note_key === "cancelled") outputs.push(t().doneCancelled);
        if (res.note_key === "no-pkexec") outputs.push(t().noPkexec);
        if (res.note_key === "changed") outputs.push("미리보기 이후 목록이 바뀌어서 실행하지 않았어요. 다시 미리보기하세요.");
        if (res.note_key === "data-trash-failed") outputs.push("프로그램은 지워졌지만 데이터 폴더 일부를 휴지통으로 보내지 못했어요. 아래 출력의 경로를 확인하세요.");
      }
    }
    // Incremental list update: drop everything verified gone (selected +
    // dependencies) right away, no full re-query (v8 re-listed all).
    const removedKeys = new Set((batch.removed||[])
      .map(r => r.source + ":" + r.name));
    if (removedKeys.size) {
      packages = packages.filter(p => !removedKeys.has(p.source + ":" + p.name));
      for (const info of sources)
        info.count = packages.filter(p => p.source === info.source).length;
    }
    // Reset selection/preview state so the screen is clean afterwards:
    // checked keeps only what failed (for retry), a removed selection
    // is cleared, and the old preview card disappears.
    const failedIds = new Set();
    for (const g of failedRetry)
      for (const n of g.names) {
        const p = packages.find(x => x.source===g.source && x.name===n);
        if (p) failedIds.add(p.id);
      }
    checked = failedIds;
    if (selected && removedKeys.has(selected.source + ":" + selected.name))
      selected = null;
    preview = null;
    $("previewCard").classList.add("hidden");
    const msg = allOk
      ? `제거 완료 ${removedCount}개 — 확보 ${fmtSize(totalFrees)}, 목록에서 사라진 것까지 확인했어요.` +
        (batch.password_prompts ? " (비밀번호 1회)" : "")
      : "일부 제거에 실패했어요. 아래 출력과 다시 시도 버튼을 확인하세요.";
    // Compact result: summary line only, full output collapsed.
    $("outputCard").classList.remove("hidden");
    $("outSummary").textContent = msg;
    $("outDetails").open = !allOk;
    $("outCommand").textContent = groups.map(g=>g.command_text).join("\n");
    $("outText").textContent = outputs.join("\n---\n");
    renderRetryButton();
    showResult(allOk ? "ok" : "fail", msg);
    toast(msg);
    progHide();
    busy = false;
    renderChips(); renderList(); renderDetail();
    // Keep the compact summary in view without stretching the pane.
    $("detailPane").scrollTop = 0;
  } catch (e) {
    progHide();
    showResult("fail", String(e));
    toast(`${t().failed}: ${e}`);
    busy = false;
    renderDetail();
  }
}
function renderRetryButton() {
  let btn = $("retryFailedBtn");
  if (!failedRetry.length) { if (btn) btn.remove(); return; }
  if (!btn) {
    btn = document.createElement("button");
    btn.id = "retryFailedBtn";
    btn.className = "primary";
    $("outputCard").appendChild(btn);
  }
  const names = failedRetry.flatMap(g=>g.names);
  btn.textContent = `실패한 것만 다시 시도 (${names.join(", ")})`;
  btn.onclick = async () => {
    checked.clear();
    for (const g of failedRetry) {
      for (const n of g.names) {
        const p = packages.find(x=>x.source===g.source && x.name===n);
        if (p) checked.add(p.id);
      }
    }
    renderList();
    await doPreview();
    if (!settings.skip_preview && preview && preview.can_execute) openConfirm();
  };
}

async function saveSettings() {
  // include_deps/purge live in `settings` and are updated by their onchange
  // handlers BEFORE any re-render. Reading the checkboxes here would undo
  // the click, because renderDetail() rewrites them from settings.
  settings.manual_only = $("manualOnly").checked;
  if (!DEMO) {
    try { await call("save_settings", {settings}); }
    catch (e) { toast("설정 저장 실패: " + e); showResult("fail", "설정 저장 실패: " + e); }
  }
}

function closeMenus() {
  document.querySelectorAll(".menu-list").forEach(m => m.classList.add("hidden"));
  document.querySelectorAll(".menu-btn").forEach(b => b.classList.remove("open"));
}

async function init() {
  const themeSel = $("setTheme");
  for (const th of THEMES) {
    const o = document.createElement("option");
    o.value = th; o.textContent = th;
    themeSel.appendChild(o);
  }
  if (!DEMO) {
    try {
      const state = await call("get_state");
      settings = Object.assign(settings, state.settings);
      dataPathStr = state.data_path;
    } catch (e) { /* defaults */ }
  } else {
    $("status").textContent = t().demoNote;
  }
  $("manualOnly").checked = !!settings.manual_only;
  refreshSettingSets();
  applyLangTheme();
  bindV6();
  bindV10();
  await loadList();
  v10Alerts();

  document.querySelectorAll(".menu-btn").forEach(btn => {
    btn.onclick = (ev) => {
      ev.stopPropagation();
      const list = $("menu-" + btn.dataset.menu);
      const was = list.classList.contains("hidden");
      closeMenus();
      if (was) { list.classList.remove("hidden"); btn.classList.add("open"); }
    };
  });
  document.addEventListener("click", closeMenus);
  const menuAction = (id, fn) => { $(id).onclick = () => { closeMenus(); fn(); }; };
  menuAction("mRefresh", () => loadList(true, true));
  menuAction("mQuit", () => { if (!DEMO) call("quit"); });
  menuAction("mSearch", () => $("search").focus());
  menuAction("mClearSel", () => { selected = null; checked.clear(); hideOutput(); invalidatePreview(); renderList(); });
  menuAction("mSettings", () => {
    $("setTheme").value = settings.theme;
    $("setLang").value = settings.lang;
    $("setBackup").checked = !!settings.backup_before_remove;
    $("setCleanDays").value = settings.clean_schedule_days || 0;
    $("setCleanAuto").checked = !!settings.clean_schedule_auto;
    $("setDiskAlert").value = settings.disk_alert_gb ?? 10;
    $("setUpdateCheck").checked = !!settings.update_check;
    $("setUpdateUrl").value = settings.update_url || "";
    $("settingsPanel").classList.remove("hidden");
  });
  menuAction("mAbout", () => $("aboutPanel").classList.remove("hidden"));

  $("refreshBtn").onclick = () => loadList(true, true);
  const setLang = async (lang) => { settings.lang = lang; settings.lang_set = true; applyLangTheme(); await saveSettings(); };
  $("langKo").onclick = () => setLang("ko");
  $("langEn").onclick = () => setLang("en");
  $("search").oninput = renderList;
  $("sortSel").onchange = renderList;
  $("manualOnly").onchange = () => { renderList(); saveSettings(); };
  $("optDeps").onchange = (e) => {
    settings.include_deps = e.target.checked;
    invalidatePreview(); saveSettings();
  };
  $("optPurge").onchange = (e) => {
    settings.purge = e.target.checked;
    invalidatePreview(); saveSettings();
  };
  const setSkipPreview = (checkedNow) => {
    // Update the setting BEFORE re-rendering (same v7 checkbox bug class:
    // renderDetail rewrites checkboxes from settings).
    settings.skip_preview = checkedNow;
    saveSettings();
    renderDetail(); updateSelCount();
  };
  $("optSkipPreview").onchange = (e) => setSkipPreview(e.target.checked);
  $("skipPreview").onchange = (e) => setSkipPreview(e.target.checked);
  $("outputCloseBtn").onclick = hideOutput;
  $("cleanupResultCloseBtn").onclick = () =>
    $("cleanupResult").classList.add("hidden");
  $("previewBtn").onclick = doPreview;
  $("removeBtn").onclick = openConfirm;
  $("confirmCancel").onclick = () => $("confirmPanel").classList.add("hidden");
  $("confirmUnderstand").onchange = (e) => { $("confirmYes").disabled = !e.target.checked; };
  $("confirmYes").onclick = doRemove;
  $("aboutClose").onclick = () => $("aboutPanel").classList.add("hidden");
  $("settingsClose").onclick = async () => {
    settings.theme = $("setTheme").value;
    settings.lang = $("setLang").value;
    settings.lang_set = true;
    settings.backup_before_remove = $("setBackup").checked;
    settings.clean_schedule_days = Math.max(0, parseInt($("setCleanDays").value) || 0);
    settings.clean_schedule_auto = $("setCleanAuto").checked;
    settings.disk_alert_gb = Math.max(0, parseInt($("setDiskAlert").value) || 0);
    settings.update_check = $("setUpdateCheck").checked;
    settings.update_url = $("setUpdateUrl").value.trim();
    if (!DEMO) {
      try {
        const msg = await call("set_clean_schedule",
          {days: settings.clean_schedule_days, auto: settings.clean_schedule_auto});
        if (settings.clean_schedule_days) toast(msg);
      } catch (e) { toast(String(e)); }
    }
    $("settingsPanel").classList.add("hidden");
    applyLangTheme();
    await saveSettings();
    toast(t().settingsSaved);
  };
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
      e.preventDefault(); $("search").focus();
    }
    if (e.key === "Escape") {
      closeMenus();
      $("confirmPanel").classList.add("hidden");
      $("settingsPanel").classList.add("hidden");
      $("aboutPanel").classList.add("hidden");
    }
  });
}

// ---------- v6 UI ----------
function renderSysWarn() {
  const el = $("sysWarn");
  if (!el) return;
  const msgs = {
    "reboot-required":"⚠ 재부팅이 필요한 상태예요.",
    "dpkg-broken":"⚠ dpkg에 깨진 패키지가 있어요 (dpkg --audit). 먼저 고치는 게 좋아요.",
    "pm-busy":"⚠ 다른 패키지 관리자가 실행 중이에요. 끝나고 제거하세요.",
    "no-pkexec":"⚠ pkexec가 없어서 시스템 패키지 제거 시 비밀번호를 물어볼 수 없어요.",
  };
  const list = (sysWarnings||[]).map(w=>msgs[w]).filter(Boolean);
  el.classList.toggle("hidden", !list.length);
  el.textContent = list.join(" ");
}
function switchTab(tab) {
  document.querySelectorAll("#mainTabs .tab").forEach(b =>
    b.classList.toggle("on", b.dataset.tab === tab));
  document.querySelector("main").classList.toggle("hidden", tab !== "programs");
  $("cleanupPane").classList.toggle("hidden", tab !== "cleanup");
  $("cleanerPane").classList.toggle("hidden", tab !== "cleaner");
  $("startupPane").classList.toggle("hidden", tab !== "startup");
  $("historyPane").classList.toggle("hidden", tab !== "history");
  if (tab === "cleanup" && !leftovers.length) scanCleanup();
  if (tab === "cleaner" && !cleanItems.length) scanCleaner();
  if (tab === "startup" && !startupItems.length) loadStartup();
  if (tab === "history") loadHistory();
  if (tab === "programs") renderList();
}
const KIND_LABEL = {
  "residual-config":"잔여 설정(rc)", "autoremove":"자동제거 후보", "orphan":"고아 패키지",
  "flatpak-runtime":"안 쓰는 런타임", "snap-revision":"옛 Snap 리비전",
  "browser-profile":"브라우저 남은 프로필·설정", "browser-cache":"브라우저 남은 캐시",
  "data-folder":"주인 없는 폴더", "broken-desktop":"깨진 바로가기",
  "broken-autostart":"깨진 자동시작", "broken-service":"깨진 서비스", "empty-folder":"빈 폴더",
};
function demoLeftovers() {
  return [
    {id:"residual-config:gone-app:",kind:"residual-config",name:"gone-app",path:"",size_kb:120,reason:"removed, config remains",action:"purge",source:"apt"},
    {id:"autoremove:old-lib:",kind:"autoremove",name:"old-lib",path:"",size_kb:8000,reason:"no longer needed dependency",action:"autoremove",source:"apt"},
    {id:"browser-profile:Google Chrome 프로필·설정:/home/user/.config/google-chrome",kind:"browser-profile",name:"Google Chrome 프로필·설정",path:"/home/user/.config/google-chrome",size_kb:184320,reason:"브라우저를 지운 뒤 남은 프로필·설정 (북마크·비밀번호 포함 가능, 확인 후 선택)",action:"trash",source:"local"},
    {id:"browser-cache:Mozilla Firefox 캐시:/home/user/.cache/mozilla/firefox",kind:"browser-cache",name:"Mozilla Firefox 캐시",path:"/home/user/.cache/mozilla/firefox",size_kb:96256,reason:"브라우저를 지운 뒤 남은 캐시",action:"trash",source:"local"},
    {id:"browser-profile:Mozilla Firefox Snap 프로필·설정:/home/user/snap/firefox",kind:"browser-profile",name:"Mozilla Firefox Snap 프로필·설정",path:"/home/user/snap/firefox",size_kb:51200,reason:"브라우저를 지운 뒤 남은 데이터 (북마크·비밀번호 포함 가능, 확인 후 선택)",action:"trash",source:"local"},
    {id:"data-folder:oldapp:/home/user/.config/oldapp",kind:"data-folder",name:"oldapp",path:"/home/user/.config/oldapp",size_kb:51200,reason:"no matching installed program (check before deleting)",action:"trash",source:"local"},
    {id:"broken-desktop:Old:/home/user/.local/share/applications/old.desktop",kind:"broken-desktop",name:"Old",path:"/home/user/.local/share/applications/old.desktop",size_kb:1,reason:"program file is gone",action:"trash",source:"local"},
    {id:"empty-folder:empty:/home/user/.cache/empty",kind:"empty-folder",name:"empty",path:"/home/user/.cache/empty",size_kb:0,reason:"empty folder",action:"trash",source:"local"},
  ];
}
async function scanCleanup(force) {
  if (busy) return;
  busy = true;
  progShow("잔여 설정 찾는 중…", "");
  try {
    leftovers = DEMO ? demoLeftovers()
      : await call("scan_leftovers", {force: !!force});
    leftoverChecked = new Set(leftovers.filter(i=>i.kind!=="data-folder"&&i.kind!=="browser-profile"&&!(i.blocked&&i.blocked.length)).map(i=>i.id));
    renderCleanup();
  } catch (e) { toast(`${t().failed}: ${e}`); }
  finally { progHide(); busy = false; renderCleanup(); }
}
function renderCleanup() {
  const wrap = $("cleanupList");
  wrap.innerHTML = "";
  const sel = leftovers.filter(i=>leftoverChecked.has(i.id));
  $("cleanupCount").textContent =
    `찾은 것 ${leftovers.length}개 · 선택 ${sel.length}개 · 확보 예상 ${fmtSize(sel.reduce((a,i)=>a+i.size_kb,0))}`;
  $("cleanupRunBtn").disabled = !sel.length || busy;
  if (!leftovers.length) {
    wrap.innerHTML = '<div class="list-note">청소할 잔여 항목이 없어요.</div>';
    return;
  }
  for (const it of leftovers) {
    const row = document.createElement("label");
    row.className = "clean-item";
    const chk = document.createElement("input");
    chk.type = "checkbox"; chk.checked = leftoverChecked.has(it.id);
    chk.disabled = !!(it.blocked && it.blocked.length);
    chk.onchange = () => {
      if (chk.checked) leftoverChecked.add(it.id); else leftoverChecked.delete(it.id);
      renderCleanup();
    };
    const kind = document.createElement("span");
    kind.className = "kind"; kind.textContent = KIND_LABEL[it.kind] || it.kind;
    const grow = document.createElement("span");
    grow.className = "grow";
    const title = document.createElement("div");
    title.textContent = it.name + (it.action==="trash" ? " (휴지통으로)" : "");
    const sub = document.createElement("div");
    sub.className = "path";
    sub.textContent = [it.path, it.reason,
      (it.blocked && it.blocked.length) ? "⛔ 차단: " + it.blocked.join(", ") : "",
      (it.removes && it.removes.length) ? "같이 제거: " + it.removes.join(", ") : "",
      it.command_text || ""].filter(Boolean).join(" · ");
    grow.append(title, sub);
    const size = document.createElement("span");
    size.textContent = fmtSize(it.size_kb);
    row.append(chk, kind, grow, size);
    wrap.appendChild(row);
  }
}
async function runCleanup() {
  const sel = leftovers.filter(i=>leftoverChecked.has(i.id));
  if (!sel.length || busy) return;
  const priv = sel.some(i => ["purge","autoremove","orphan","snap-revision"].includes(i.action)
    || (i.action === "flatpak-unused" && !String(i.path).toLowerCase().includes("user")));
  busy = true;
  progShow("청소 미리보기 검사 중…", sel.map(i=>i.name).join(", "), sel.length);
  try {
    // Preview first (fresh list + simulation): exact companion
    // removals and protection blocks are shown before confirming.
    let preview;
    if (DEMO) {
      preview = {items: sel, fingerprint: "demo", blocked: [],
                 stale_ids: [], can_execute: true};
    } else {
      preview = await call("preview_cleanup", {ids: sel.map(i=>i.id)});
    }
    progHide(); busy = false;
    if (preview.blocked && preview.blocked.length) {
      const msg = "⛔ 시스템 핵심/자기 자신/제외 항목이 같이 지워져서 차단했어요: " +
        preview.blocked.join(", ");
      toast(msg); showResult("fail", msg);
      return;
    }
    if (preview.stale_ids && preview.stale_ids.length) {
      const msg = "목록이 바뀌었어요. 다시 검사하세요: " + preview.stale_ids.join(", ");
      toast(msg); showResult("fail", msg);
      return;
    }
    const pvItems = preview.items || sel;
    const removesAll = [...new Set(pvItems.flatMap(i=>i.removes||[]))];
    const commands = [...new Set(pvItems.map(i=>i.command_text).filter(Boolean))];
    if (!confirm(`선택한 ${sel.length}개를 청소할까요?\n확보 예상 ${fmtSize(sel.reduce((a,i)=>a+i.size_kb,0))}\n폴더·파일은 휴지통으로 보내요.` +
        (removesAll.length ? `\n같이 제거되는 패키지: ${removesAll.join(", ")}` : "") +
        (commands.length ? `\n실행 명령:\n${commands.join("\n")}` : "") +
        (priv ? "\n비밀번호는 한 번만 물어봐요." : ""))) return;
    busy = true;
    progShow("청소 중…", sel.map(i=>i.name).join(", "), sel.length);
    let res;
    if (DEMO) {
      res = {ok:true, output:sel.map(i=>"trashed/removed: "+i.name).join("\n"),
             done:sel.length, failed:0, frees_kb:sel.reduce((a,i)=>a+i.size_kb,0),
             done_ids:sel.map(i=>i.id), failed_ids:[], password_prompts: priv ? 1 : 0};
    } else {
      res = await call("execute_cleanup",
        {ids: sel.map(i=>i.id), expectedFingerprint: preview.fingerprint});
    }
    progUpdate(sel.length, sel.length, "");
    // Update in place from done_ids: no full rescan + full list reload
    // (v8 did both after every cleanup).
    const doneIds = new Set(res.done_ids || sel.map(i=>i.id));
    const doneItems = sel.filter(i => doneIds.has(i.id));
    leftovers = leftovers.filter(i => !doneIds.has(i.id));
    leftoverChecked = new Set([...leftoverChecked].filter(id => !doneIds.has(id)));
    const gonePkgs = new Set();
    for (const i of doneItems
        .filter(i => ["purge","autoremove","orphan"].includes(i.action))) {
      gonePkgs.add(i.source + ":" + i.name);
      const pv = pvItems.find(x => x.id === i.id);
      for (const n of (pv && pv.removes) || [])
        gonePkgs.add(i.source + ":" + n);
    }
    if (gonePkgs.size) {
      packages = packages.filter(p => !gonePkgs.has(p.source + ":" + p.name));
      for (const info of sources)
        info.count = packages.filter(p => p.source === info.source).length;
      checked = new Set([...checked]
        .filter(id => packages.some(p => p.id === id)));
      if (selected && gonePkgs.has(selected.source + ":" + selected.name))
        selected = null;
    }
    const msg = res.ok ? `청소 완료 ${res.done}개 · 확보 ${fmtSize(res.frees_kb)}` +
                         (res.password_prompts ? " (비밀번호 1회)" : "")
                       : `청소 일부 실패: 성공 ${res.done}개, 실패 ${res.failed}개`;
    $("cleanupResult").classList.remove("hidden");
    $("cleanupSummary").textContent = msg;
    $("cleanupDetails").open = !res.ok;
    $("cleanupOut").textContent = res.output || "";
    showResult(res.ok ? "ok" : "fail", msg);
    toast(msg);
    busy = false;
    progHide();
    renderCleanup();
    renderChips(); renderList(); renderDetail();
  } catch (e) {
    progHide(); busy = false;
    toast(`${t().failed}: ${e}`);
  }
}
function demoHistory() {
  return [{id:"1",date:"2026-12-28 08:00 UTC",kind:"remove",source:"apt",names:["old-app"],
    display:"old-app",version:"1.0",command_text:"pkexec apt-get remove -y -- old-app",
    ok:true,verified_gone:true,frees_kb:51200,output:"",reinstall_command:"sudo apt install old-app"}];
}
async function loadHistory() {
  try {
    historyRecords = DEMO ? demoHistory() : await call("list_history");
  } catch (e) { historyRecords = []; toast("기록 불러오기 실패: " + e); }
  renderHistory();
}
function renderHistory() {
  const wrap = $("historyList");
  wrap.innerHTML = "";
  $("historyCount").textContent = `기록 ${historyRecords.length}개`;
  if (!historyRecords.length) {
    wrap.innerHTML = '<div class="list-note">아직 제거 기록이 없어요.</div>';
    return;
  }
  for (const r of historyRecords) {
    const row = document.createElement("div");
    row.className = "hist-item";
    const kind = document.createElement("span");
    kind.className = "kind";
    kind.textContent = r.kind === "cleanup" ? "청소" : r.kind === "multi" ? "다중 제거" : "제거";
    const grow = document.createElement("span");
    grow.className = "grow";
    const title = document.createElement("div");
    title.textContent = `${r.display || r.names.join(", ")} ${r.version||""} — ${r.ok ? "성공" : "실패"} · 확보 ${fmtSize(r.frees_kb)}`;
    const sub = document.createElement("div");
    sub.className = "sub";
    sub.textContent = `${r.date} · ${r.source} · ${r.command_text}`;
    grow.append(title, sub);
    row.append(kind, grow);
    if (r.reinstall_command) {
      const btn = document.createElement("button");
      btn.textContent = "다시 설치 명령 복사";
      btn.onclick = async () => {
        try { await navigator.clipboard.writeText(r.reinstall_command); toast("복사했어요: " + r.reinstall_command); }
        catch (e) { toast(r.reinstall_command); }
      };
      row.appendChild(btn);
    }
    wrap.appendChild(row);
  }
}
async function exportData(kind, format) {
  if (DEMO) { toast("데모에서는 내보내기를 하지 않아요."); return; }
  try {
    const path = await call("export_data", {kind, format});
    toast("저장했어요: " + path);
    showResult("ok", "저장했어요: " + path);
  } catch (e) { toast(`${t().failed}: ${e}`); }
}
async function backupList() {
  if (DEMO) { toast("데모에서는 백업을 하지 않아요."); return; }
  try {
    const path = await call("backup_list");
    toast("백업 저장했어요: " + path);
    showResult("ok", "백업 저장했어요: " + path);
  } catch (e) { toast(`${t().failed}: ${e}`); }
}
async function showDetailInfo() {
  if (!selected) return;
  const box = $("dDetail");
  box.classList.remove("hidden");
  box.textContent = "불러오는 중…";
  try {
    let d;
    if (DEMO) {
      d = {fields:[["name",selected.name],["version",selected.version],["install_date",selected.install_date]],
           depends:["libc6"], required_by:[], files:["/usr/bin/"+selected.name],
           data_paths:selected.data_paths||[], data_size_kb:selected.data_size_kb||0, raw:""};
    } else {
      d = await call("detail_info", {source:selected.source, name:selected.name});
    }
    box.innerHTML = "";
    const add = (label, value) => {
      if (!value || (Array.isArray(value) && !value.length)) return;
      const div = document.createElement("div");
      const b = document.createElement("b");
      b.textContent = label + ": ";
      div.appendChild(b);
      div.appendChild(document.createTextNode(Array.isArray(value) ? value.join(", ") : value));
      box.appendChild(div);
    };
    for (const [k,v] of d.fields) add(k, v);
    add("의존 패키지", d.depends);
    add("이것을 필요로 하는 패키지", d.required_by);
    add("데이터 경로", d.data_paths);
    if (d.data_size_kb) add("데이터 크기", fmtSize(d.data_size_kb));
    add("포함 파일 (앞부분)", d.files);
    if (d.raw) {
      const pre = document.createElement("pre");
      pre.textContent = d.raw;
      box.appendChild(pre);
    }
  } catch (e) { box.textContent = String(e); }
}
async function toggleSettingList(key, p) {
  settings[key] = settings[key] || [];
  const i = settings[key].indexOf(p.id);
  if (i >= 0) settings[key].splice(i,1); else settings[key].push(p.id);
  if (key === "excluded" && i < 0) checked.delete(p.id);
  refreshSettingSets();
  await saveSettings();
  renderList(); renderDetail();
}
function showCtxMenu(ev, p) {
  const menu = $("ctxMenu");
  menu.innerHTML = "";
  const items = [
    ["제거 미리보기", () => { checked.clear(); if(!p.protected_reason) checked.add(p.id); renderList(); doPreview(); }],
    [checked.has(p.id) ? "선택 해제" : "다중 선택에 추가", () => {
      const idx = filteredCache.findIndex(x=>x.id===p.id);
      toggleCheck(p, idx, false);
    }],
    ["상세 정보", showDetailInfo],
    [isFav(p) ? "즐겨찾기 해제" : "즐겨찾기", () => toggleSettingList("favorites", p)],
    [isHiddenP(p) ? "숨기기 해제" : "숨기기", () => toggleSettingList("hidden", p)],
    [isExcluded(p) ? "제거 제외 해제" : "제거 제외", () => toggleSettingList("excluded", p)],
    ["이름·명령·경로 복사", copySelected],
    ["포함 폴더 열기", openSelectedFolder],
  ];
  for (const [label, fn] of items) {
    const b = document.createElement("button");
    b.textContent = label;
    b.onclick = () => { menu.classList.add("hidden"); fn(); };
    menu.appendChild(b);
  }
  menu.style.left = Math.min(ev.clientX, innerWidth - 230) + "px";
  menu.style.top = Math.min(ev.clientY, innerHeight - 320) + "px";
  menu.classList.remove("hidden");
}
async function copySelected() {
  if (!selected) return;
  const p = selected;
  const text = [p.name, p.display_name, p.version, p.install_path, p.desktop_path,
    ...(p.data_paths||[])].filter(Boolean).join("\n");
  try { await navigator.clipboard.writeText(text); toast("복사했어요."); }
  catch (e) { toast(text); }
}
async function openSelectedFolder() {
  if (!selected) return;
  const path = selected.install_path || (selected.data_paths||[])[0] || selected.desktop_path;
  if (!path) { toast("열 폴더가 없어요."); return; }
  if (DEMO) { toast(path); return; }
  try { await call("open_path", {path}); } catch (e) { toast(String(e)); }
}
function bindV6() {
  document.querySelectorAll("#mainTabs .tab").forEach(b =>
    b.onclick = () => switchTab(b.dataset.tab));
  $("filterSel").onchange = renderList;
  $("selAllBtn").onclick = () => {
    for (const p of filteredCache)
      if (!p.protected_reason && !isExcluded(p) && !p.residual) checked.add(p.id);
    preview = null; $("previewCard").classList.add("hidden"); hideOutput();
    renderList(); renderDetail();
  };
  $("selNoneBtn").onclick = () => {
    checked.clear(); preview = null; $("previewCard").classList.add("hidden"); hideOutput();
    renderList(); renderDetail();
  };
  $("selInvertBtn").onclick = () => {
    for (const p of filteredCache) {
      if (p.protected_reason || isExcluded(p) || p.residual) continue;
      if (checked.has(p.id)) checked.delete(p.id); else checked.add(p.id);
    }
    preview = null; $("previewCard").classList.add("hidden"); hideOutput();
    renderList(); renderDetail();
  };
  $("multiPreviewBtn").onclick = doPreview;
  $("cleanupScanBtn").onclick = () => scanCleanup(true);
  $("cleanupAllBtn").onclick = () => {
    leftoverChecked = new Set(leftovers.map(i=>i.id)); renderCleanup();
  };
  $("cleanupNoneBtn").onclick = () => { leftoverChecked.clear(); renderCleanup(); };
  $("cleanupRunBtn").onclick = runCleanup;
  $("historyRefreshBtn").onclick = loadHistory;
  $("historyCsvBtn").onclick = () => exportData("history","csv");
  $("historyJsonBtn").onclick = () => exportData("history","json");
  $("historyHtmlBtn").onclick = () => exportData("history","html");
  $("backupBtn").onclick = backupList;
  $("dDetailBtn").onclick = showDetailInfo;
  $("dFavBtn").onclick = () => selected && toggleSettingList("favorites", selected);
  $("dHideBtn").onclick = () => selected && toggleSettingList("hidden", selected);
  $("dExcludeBtn").onclick = () => selected && toggleSettingList("excluded", selected);
  $("dCopyBtn").onclick = copySelected;
  $("dOpenBtn").onclick = openSelectedFolder;
  const menuAction2 = (id, fn) => { const el=$(id); if (el) el.onclick = () => { closeMenus(); fn(); }; };
  menuAction2("mExportCsv", () => exportData("packages","csv"));
  menuAction2("mExportJson", () => exportData("packages","json"));
  menuAction2("mExportHtml", () => exportData("packages","html"));
  menuAction2("mBackup", backupList);
  menuAction2("mCleanup", () => switchTab("cleanup"));
  menuAction2("mCleaner", () => switchTab("cleaner"));
  menuAction2("mStartup", () => switchTab("startup"));
  menuAction2("mUpdate", checkUpdateNow);
  menuAction2("mErrorLog", exportErrorLog);
  menuAction2("mSettingsBackup", backupSettingsNow);
  menuAction2("mSettingsRestore", restoreSettingsNow);
  menuAction2("mHistory", () => switchTab("history"));
  document.addEventListener("click", (e) => {
    if (!$("ctxMenu").contains(e.target)) $("ctxMenu").classList.add("hidden");
  });
  $("pkgList").addEventListener("keydown", (e) => {
    const idx = selected ? filteredCache.findIndex(p=>p.id===selected.id) : -1;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const next = filteredCache[Math.min(filteredCache.length-1,
        Math.max(0, idx + (e.key==="ArrowDown" ? 1 : -1)))];
      if (next) {
        select(next, true);
        const wrap = $("pkgList");
        const ni = filteredCache.indexOf(next);
        if (ni * ROW_H < wrap.scrollTop) wrap.scrollTop = ni * ROW_H;
        if ((ni+1) * ROW_H > wrap.scrollTop + wrap.clientHeight)
          wrap.scrollTop = (ni+1) * ROW_H - wrap.clientHeight;
        renderVisibleRows();
      }
    } else if (e.key === "Enter" && selected) {
      checked.clear();
      if (!selected.protected_reason) checked.add(selected.id);
      renderList(); doPreview();
    } else if (e.key === "Delete" && selected && !selected.protected_reason) {
      checked.clear(); checked.add(selected.id);
      renderList();
      doPreview().then(() => {
        if (!settings.skip_preview && preview && preview.can_execute) openConfirm();
      });
    } else if (e.key === " " && selected) {
      e.preventDefault();
      toggleCheck(selected, idx, e.shiftKey);
    }
  });
  window.addEventListener("resize", renderVisibleRows);
}


// ---------- v10: system cleaner / startup / restore / update ----------
let cleanItems = [], cleanChecked = new Set(), cleanDisk = null;
let dupGroups = [], dupChecked = new Set();
let startupItems = [];
const CLEAN_LABEL = {
  "app-cache":"앱 캐시", "thumbnail":"썸네일", "temp":"임시 파일",
  "browser-cache":"브라우저 캐시", "browser-data":"브라우저 쿠키·기록",
  "trash":"휴지통", "old-downloads":"오래된 다운로드",
  "journal":"저널", "system-logs":"시스템 로그", "pkg-cache":"패키지 캐시",
  "flatpak-unused":"Flatpak 런타임", "snap-revision":"Snap 옛 리비전",
  "old-kernel":"오래된 커널", "broken":"깨진 항목",
  "empty-folder":"빈 폴더", "residual":"주인 없는 폴더",
};
function demoCleanItems() {
  return [
    {id:"app-cache:/home/user/.cache/some-app",category:"app-cache",label:"앱 캐시: some-app",path:"/home/user/.cache/some-app",size_kb:524288,action:"trash",command_text:"",default_checked:true,warn:"",privileged:false},
    {id:"thumbnail:/home/user/.cache/thumbnails",category:"thumbnail",label:"썸네일 캐시",path:"/home/user/.cache/thumbnails",size_kb:131072,action:"trash",command_text:"",default_checked:true,warn:"",privileged:false},
    {id:"browser-cache:/home/user/.cache/google-chrome",category:"browser-cache",label:"Google Chrome 캐시",path:"/home/user/.cache/google-chrome",size_kb:262144,action:"trash",command_text:"",default_checked:true,warn:"",privileged:false},
    {id:"browser-data:/home/user/.config/google-chrome",category:"browser-data",label:"Google Chrome 쿠키·방문기록 (2개 파일)",path:"/home/user/.config/google-chrome",size_kb:8192,action:"browser-data",command_text:"",default_checked:false,warn:"로그인 상태와 방문기록이 사라져요. 브라우저를 닫고 실행하세요",privileged:false},
    {id:"trash:/home/user/.local/share/Trash/files",category:"trash",label:"휴지통 비우기",path:"/home/user/.local/share/Trash/files",size_kb:1048576,action:"empty-trash",command_text:"",default_checked:false,warn:"휴지통 안 파일이 영구 삭제돼요",privileged:false},
    {id:"pkg-cache:apt-get clean",category:"pkg-cache",label:"apt 패키지 캐시",path:"",size_kb:3145728,action:"priv-command",command_text:"apt-get clean",default_checked:false,warn:"다시 설치할 때 패키지를 다시 받아야 해요",privileged:true},
    {id:"old-kernel:apt-get purge linux-image-6.8.0-40-generic",category:"old-kernel",label:"오래된 커널: linux-image-6.8.0-40-generic",path:"",size_kb:122880,action:"priv-command",command_text:"apt-get purge -y -- linux-image-6.8.0-40-generic",default_checked:false,warn:"현재 커널과 가장 새 커널은 보호돼요",privileged:true},
  ];
}
async function scanCleaner() {
  if (busy) return;
  busy = true;
  progShow("시스템 정리 검사 중…", "");
  try {
    let scan;
    if (DEMO) {
      scan = {items: demoCleanItems(), disk_free_kb: 52*1024*1024,
              disk_total_kb: 256*1024*1024, elapsed_ms: 12};
    } else {
      scan = await call("scan_cleaner");
    }
    cleanItems = scan.items || [];
    cleanDisk = scan;
    cleanChecked = new Set(cleanItems.filter(i=>i.default_checked&&!(i.blocked&&i.blocked.length)).map(i=>i.id));
    renderCleaner();
    loadCleanStats();
  } catch (e) { toast(`${t().failed}: ${e}`); }
  finally { progHide(); busy = false; renderCleaner(); }
}
function renderCleaner() {
  const wrap = $("cleanerList");
  if (!wrap) return;
  wrap.innerHTML = "";
  const sel = cleanItems.filter(i=>cleanChecked.has(i.id));
  $("cleanerCount").textContent =
    `찾은 것 ${cleanItems.length}개 · 선택 ${sel.length}개 · 확보 예상 ${fmtSize(sel.reduce((a,i)=>a+i.size_kb,0))}`;
  $("cleanerRunBtn").disabled = !sel.length || busy;
  if (cleanDisk && cleanDisk.disk_total_kb) {
    $("cleanerDisk").textContent =
      `디스크 여유 ${fmtSize(cleanDisk.disk_free_kb)} / 전체 ${fmtSize(cleanDisk.disk_total_kb)}` +
      (cleanDisk.elapsed_ms ? ` · 검사 ${cleanDisk.elapsed_ms}ms` : "");
  }
  if (!cleanItems.length) {
    wrap.innerHTML = '<div class="list-note">정리할 항목이 없어요. 검사를 눌러보세요.</div>';
    return;
  }
  for (const it of cleanItems) {
    const row = document.createElement("label");
    row.className = "clean-item";
    const chk = document.createElement("input");
    chk.type = "checkbox"; chk.checked = cleanChecked.has(it.id);
    chk.disabled = !!(it.blocked && it.blocked.length);
    chk.onchange = () => {
      if (chk.checked) cleanChecked.add(it.id); else cleanChecked.delete(it.id);
      renderCleaner();
    };
    const kind = document.createElement("span");
    kind.className = "kind"; kind.textContent = CLEAN_LABEL[it.category] || it.category;
    const grow = document.createElement("span");
    grow.className = "grow";
    const title = document.createElement("div");
    title.textContent = it.label + (it.action==="trash" ? " (휴지통으로)" : "");
    const sub = document.createElement("div");
    sub.className = "path";
    sub.textContent = [it.path, it.command_text, it.warn,
      (it.blocked && it.blocked.length) ? "⛔ 차단: " + it.blocked.join(", ") : "",
      (it.removes && it.removes.length) ? "같이 제거: " + it.removes.join(", ") : ""
      ].filter(Boolean).join(" · ");
    grow.append(title, sub);
    const size = document.createElement("span");
    size.textContent = fmtSize(it.size_kb);
    row.append(chk, kind, grow, size);
    wrap.appendChild(row);
  }
}
async function runCleaner() {
  const sel = cleanItems.filter(i=>cleanChecked.has(i.id));
  if (!sel.length || busy) return;
  const priv = sel.some(i=>i.privileged);
  busy = true;
  progShow("정리 미리보기 검사 중…", sel.map(i=>i.label).join(", "), sel.length);
  try {
    // Preview first (fresh scan + old-kernel simulation): exact
    // companion removals and protection blocks before confirming.
    let pv;
    if (DEMO) {
      pv = {items: sel, fingerprint: "demo", blocked: [],
            stale_ids: [], can_execute: true};
    } else {
      pv = await call("preview_cleaner", {ids: sel.map(i=>i.id)});
    }
    progHide(); busy = false;
    if (pv.blocked && pv.blocked.length) {
      const msg = "⛔ 시스템 핵심/자기 자신/제외 항목이 같이 지워져서 차단했어요: " +
        pv.blocked.join(", ");
      toast(msg); showResult("fail", msg);
      return;
    }
    if (pv.stale_ids && pv.stale_ids.length) {
      const msg = "목록이 바뀌었어요. 다시 검사하세요: " + pv.stale_ids.join(", ");
      toast(msg); showResult("fail", msg);
      return;
    }
    const pvItems = pv.items || sel;
    const preview = pvItems.map(i=>`· ${i.label} (${fmtSize(i.size_kb)})` +
      ((i.removes && i.removes.length) ? ` — 같이 제거: ${i.removes.join(", ")}` : "") +
      (i.command_text ? `\n  ${i.command_text}` : "")).join("\n");
    if (!confirm(`선택한 ${sel.length}개를 정리할까요?\n확보 예상 ${fmtSize(sel.reduce((a,i)=>a+i.size_kb,0))}\n\n${preview}\n\n홈 파일은 휴지통으로 보내요.` +
        (priv ? "\n비밀번호는 한 번만 물어봐요." : ""))) return;
    busy = true;
    progShow("정리 중…", sel.map(i=>i.label).join(", "), sel.length);
    let res;
    if (DEMO) {
      res = {ok:true, output:sel.map(i=>"완료: "+i.label).join("\n"),
             done:sel.length, failed:0,
             frees_kb:sel.reduce((a,i)=>a+i.size_kb,0),
             done_ids:sel.map(i=>i.id), failed_ids:[],
             password_prompts: priv ? 1 : 0};
    } else {
      res = await call("execute_cleaner",
        {ids: sel.map(i=>i.id), expectedFingerprint: pv.fingerprint});
    }
    const doneIds = new Set(res.done_ids || []);
    cleanItems = cleanItems.filter(i=>!doneIds.has(i.id));
    cleanChecked = new Set([...cleanChecked].filter(id=>!doneIds.has(id)));
    const msg = res.ok
      ? `정리 완료 ${res.done}개 · 확보 ${fmtSize(res.frees_kb)}` +
        (res.password_prompts ? " (비밀번호 1회)" : "")
      : `정리 일부 실패: 성공 ${res.done}개, 실패 ${res.failed}개 · 확보 ${fmtSize(res.frees_kb)}`;
    $("cleanerResult").classList.remove("hidden");
    $("cleanerSummary").textContent = msg;
    $("cleanerDetails").open = !res.ok;
    $("cleanerOut").textContent = res.output || "";
    showResult(res.ok ? "ok" : "fail", msg);
    toast(msg);
    busy = false; progHide(); renderCleaner(); loadCleanStats();
  } catch (e) {
    progHide(); busy = false; toast(`${t().failed}: ${e}`); renderCleaner();
  }
}
async function loadCleanStats() {
  const box = $("cleanerStats");
  if (!box) return;
  try {
    const st = DEMO
      ? {total_frees_kb: 5242880, runs: 3, records: []}
      : await call("clean_stats");
    box.classList.remove("hidden");
    box.textContent = `지금까지 정리 기록: ${st.runs}회 · 총 확보 ${fmtSize(st.total_frees_kb)}`;
  } catch (e) { box.classList.add("hidden"); }
}
async function scanDuplicates() {
  if (busy) return;
  busy = true;
  progShow("중복 파일 검사 중…", $("dupDir").value || "다운로드 폴더");
  try {
    let scan;
    if (DEMO) {
      scan = {dir:"/home/user/Downloads", scanned: 128, groups:[
        {size_kb:2048, waste_kb:2048,
         paths:["/home/user/Downloads/a.bin","/home/user/Downloads/copy of a.bin"]}]};
    } else {
      scan = await call("scan_duplicates", {dir: $("dupDir").value.trim() || null});
    }
    dupGroups = scan.groups || [];
    dupChecked = new Set(dupGroups.flatMap(g=>g.paths.slice(1)));
    renderDuplicates(scan);
  } catch (e) { toast(`${t().failed}: ${e}`); }
  finally { progHide(); busy = false; }
}
function renderDuplicates(scan) {
  const wrap = $("dupList");
  wrap.innerHTML = "";
  const waste = dupGroups.reduce((a,g)=>a+g.waste_kb,0);
  $("dupCount").textContent = dupGroups.length
    ? `중복 그룹 ${dupGroups.length}개 · 낭비 ${fmtSize(waste)}` +
      (scan ? ` · 검사 ${scan.scanned}개 파일 (${scan.dir})` : "")
    : "중복 파일이 없어요.";
  $("dupRunBtn").disabled = !dupChecked.size || busy;
  for (const g of dupGroups) {
    const head = document.createElement("div");
    head.className = "list-note";
    head.textContent = `같은 파일 ${g.paths.length}개 · 각 ${fmtSize(g.size_kb)} · 낭비 ${fmtSize(g.waste_kb)}`;
    wrap.appendChild(head);
    g.paths.forEach((path, idx) => {
      const row = document.createElement("label");
      row.className = "clean-item";
      const chk = document.createElement("input");
      chk.type = "checkbox"; chk.checked = dupChecked.has(path);
      chk.onchange = () => {
        if (chk.checked) dupChecked.add(path); else dupChecked.delete(path);
        renderDuplicates(null);
      };
      const kind = document.createElement("span");
      kind.className = "kind"; kind.textContent = idx === 0 ? "남김" : "여분";
      const grow = document.createElement("span");
      grow.className = "grow"; grow.textContent = path;
      const size = document.createElement("span");
      size.textContent = fmtSize(g.size_kb);
      row.append(chk, kind, grow, size);
      wrap.appendChild(row);
    });
  }
}
async function runDuplicates() {
  const paths = [...dupChecked];
  if (!paths.length || busy) return;
  if (!confirm(`여분 ${paths.length}개를 휴지통으로 보낼까요?\n\n${paths.join("\n")}`)) return;
  busy = true;
  progShow("중복 파일 정리 중…", "", paths.length);
  try {
    const res = DEMO
      ? {ok:true, done:paths.length, failed:0, frees_kb:2048,
         done_ids:paths, failed_ids:[], output:"", password_prompts:0}
      : await call("trash_paths", {paths});
    const done = new Set(res.done_ids || []);
    dupGroups = dupGroups
      .map(g => ({...g, paths: g.paths.filter(p=>!done.has(p))}))
      .filter(g => g.paths.length > 1);
    dupChecked = new Set([...dupChecked].filter(p=>!done.has(p)));
    toast(`중복 정리 완료 ${res.done}개 · 확보 ${fmtSize(res.frees_kb)}`);
    busy = false; progHide(); renderDuplicates(null); loadCleanStats();
  } catch (e) {
    progHide(); busy = false; toast(`${t().failed}: ${e}`);
  }
}
function demoStartup() {
  return [
    {kind:"autostart",name:"OMA-Browser",detail:"/home/user/.local/opt/omabrowser/oma-browser",path:"/home/user/.config/autostart/omabrowser.desktop",enabled:true,running:false},
    {kind:"autostart",name:"Old Helper",detail:"/usr/bin/old-helper",path:"/home/user/.config/autostart/old-helper.desktop",enabled:false,running:false},
    {kind:"service-user",name:"omauninstaller-clean",detail:"enabled",path:"",enabled:true,running:false},
    {kind:"service-system",name:"cups",detail:"enabled",path:"",enabled:true,running:false},
    {kind:"service-system",name:"bluetooth",detail:"disabled",path:"",enabled:false,running:false},
  ];
}
async function loadStartup() {
  if (busy) return;
  busy = true;
  progShow("시작 프로그램·서비스 불러오는 중…", "");
  try {
    startupItems = DEMO ? demoStartup() : await call("list_startup_services");
    renderStartup();
  } catch (e) { toast(`${t().failed}: ${e}`); }
  finally { progHide(); busy = false; renderStartup(); }
}
function renderStartup() {
  const wrap = $("startupList");
  if (!wrap) return;
  const q = ($("startupSearch").value || "").toLowerCase();
  const list = startupItems.filter(i =>
    !q || i.name.toLowerCase().includes(q) || i.detail.toLowerCase().includes(q));
  $("startupCount").textContent = `${list.length}개 / 전체 ${startupItems.length}개`;
  wrap.innerHTML = "";
  if (!list.length) {
    wrap.innerHTML = '<div class="list-note">항목이 없어요.</div>';
    return;
  }
  const LABEL = {autostart:"자동시작", "service-user":"서비스(사용자)",
                 "service-system":"서비스(시스템)"};
  for (const it of list) {
    const row = document.createElement("div");
    row.className = "clean-item";
    const kind = document.createElement("span");
    kind.className = "kind"; kind.textContent = LABEL[it.kind] || it.kind;
    const grow = document.createElement("span");
    grow.className = "grow";
    const title = document.createElement("div");
    title.textContent = it.name + (it.enabled ? " · 켜짐" : " · 꺼짐");
    const sub = document.createElement("div");
    sub.className = "path";
    sub.textContent = [it.detail, it.path].filter(Boolean).join(" · ");
    grow.append(title, sub);
    const btn = document.createElement("button");
    btn.textContent = it.enabled ? "끄기" : "켜기";
    btn.onclick = async () => {
      if (busy) return;
      busy = true;
      try {
        let msg;
        if (DEMO) {
          it.enabled = !it.enabled;
          msg = `${it.name} ${it.enabled ? "켜짐" : "꺼짐"} (데모)`;
        } else if (it.kind === "autostart") {
          msg = await call("toggle_startup", {path: it.path, enable: !it.enabled});
          it.enabled = !it.enabled;
        } else {
          msg = await call("toggle_service", {
            name: it.name,
            scope: it.kind === "service-user" ? "user" : "system",
            enable: !it.enabled});
          it.enabled = !it.enabled;
        }
        toast(msg);
      } catch (e) { toast(`${t().failed}: ${e}`); }
      finally { busy = false; renderStartup(); }
    };
    row.append(kind, grow, btn);
    wrap.appendChild(row);
  }
}
async function checkUpdateNow() {
  if (DEMO) { toast("데모에서는 업데이트 확인을 하지 않아요."); return; }
  try {
    const info = await call("check_update");
    toast(info.message);
    showResult(info.update_available ? "ok" : "ok", info.message);
  } catch (e) { toast(`${t().failed}: ${e}`); }
}
async function exportErrorLog() {
  if (DEMO) { toast("데모에서는 내보내기를 하지 않아요."); return; }
  try {
    const path = await call("export_error_log");
    toast("오류 로그 저장했어요: " + path);
  } catch (e) { toast(`${t().failed}: ${e}`); }
}
async function backupSettingsNow() {
  if (DEMO) { toast("데모에서는 백업을 하지 않아요."); return; }
  try {
    const path = await call("backup_settings");
    toast("설정 백업 저장했어요: " + path);
  } catch (e) { toast(`${t().failed}: ${e}`); }
}
async function restoreSettingsNow() {
  if (DEMO) { toast("데모에서는 복원을 하지 않아요."); return; }
  if (!confirm("가장 최근 설정 백업으로 되돌릴까요? 지금 설정은 덮어써져요.")) return;
  try {
    const msg = await call("restore_settings");
    toast(msg + " 앱을 다시 시작하면 적용돼요.");
  } catch (e) { toast(`${t().failed}: ${e}`); }
}
async function forceRemoveSelected() {
  if (!selected || busy) return;
  const p = selected;
  if (p.protected_reason) {
    toast("시스템 핵심 패키지는 강제 제거도 차단돼요.");
    return;
  }
  if (!confirm(`⚠ 강제 제거: ${p.name} (${p.source})\n\n깨진 패키지 전용이에요. 의존 관계를 무시하고 지우므로 다른 프로그램이 깨질 수 있어요.\n정말 강제 제거할까요?`)) return;
  if (!confirm(`한 번 더 확인해요. ${p.name} 강제 제거를 실행할까요?`)) return;
  busy = true;
  progShow("강제 제거 중…", p.name);
  try {
    if (settings.backup_before_remove && !DEMO) {
      try { await call("make_restore_point", {label: p.name, names: [p.name]}); }
      catch (e) {
        throw new Error("복원 지점을 만들지 못해서 강제 제거를 중단했어요: " + e);
      }
    }
    const msg = DEMO ? `강제 제거 완료: ${p.name} (데모)`
      : await call("force_remove", {source: p.source, name: p.name});
    packages = packages.filter(x => x.id !== p.id);
    selected = null; checked.delete(p.id);
    toast(msg);
    showResult("ok", msg);
  } catch (e) {
    toast(`${t().failed}: ${e}`);
    showResult("fail", String(e));
  } finally {
    progHide(); busy = false;
    renderChips(); renderList(); renderDetail();
  }
}
async function showRestorePoints() {
  const box = $("restoreList");
  box.classList.remove("hidden");
  try {
    const list = DEMO
      ? ["/home/user/.local/share/omauninstaller/restore-points/2026-12-28-firefox"]
      : await call("list_restore_points");
    box.innerHTML = "";
    if (!list.length) {
      box.textContent = "아직 복원 지점이 없어요. 제거할 때 자동으로 만들어져요.";
      return;
    }
    const head = document.createElement("div");
    head.textContent = "복원 지점 (복원하면 설정·기록·데이터 폴더가 원래 자리로 돌아가요. 지금 있는 폴더는 휴지통으로 보내요):";
    box.appendChild(head);
    for (const point of list) {
      const row = document.createElement("div");
      row.className = "row";
      const name = document.createElement("span");
      name.className = "grow";
      name.textContent = point.split("/").pop();
      name.title = point;
      const btn = document.createElement("button");
      btn.className = "small-btn";
      btn.textContent = "이 지점으로 복원";
      btn.onclick = async () => {
        if (!confirm(`복원 지점으로 되돌릴까요?\n${point}\n\n설정·기록·데이터 폴더가 그때 상태로 돌아가고, 지금 폴더는 휴지통으로 보내요.`)) return;
        if (DEMO) { toast("데모에서는 복원하지 않아요."); return; }
        busy = true;
        progShow("복원 중…", point);
        try {
          const msg = await call("restore_restore_point", {point});
          toast(msg.split("\n")[0]);
          showResult("ok", msg);
          const state = await call("get_state");
          if (state && state.settings) {
            settings = state.settings;
            applyLangTheme(); renderDetail();
          }
        } catch (e) {
          toast("복원 실패: " + e);
          showResult("fail", String(e));
        } finally {
          progHide(); busy = false; renderDetail();
        }
      };
      row.append(name, btn);
      box.appendChild(row);
    }
  } catch (e) { box.textContent = String(e); }
}
function bindV10() {
  $("cleanerScanBtn").onclick = scanCleaner;
  $("cleanerAllBtn").onclick = () => {
    cleanChecked = new Set(cleanItems.filter(i=>!(i.blocked&&i.blocked.length)).map(i=>i.id)); renderCleaner();
  };
  $("cleanerNoneBtn").onclick = () => { cleanChecked.clear(); renderCleaner(); };
  $("cleanerSafeBtn").onclick = () => {
    cleanChecked = new Set(cleanItems
      .filter(i=>["app-cache","thumbnail","temp"].includes(i.category))
      .map(i=>i.id));
    renderCleaner();
  };
  $("cleanerRunBtn").onclick = runCleaner;
  $("cleanerResultCloseBtn").onclick = () =>
    $("cleanerResult").classList.add("hidden");
  $("dupScanBtn").onclick = scanDuplicates;
  $("dupRunBtn").onclick = runDuplicates;
  $("startupScanBtn").onclick = () => { startupItems = []; loadStartup(); };
  $("startupSearch").oninput = renderStartup;
  $("dForceBtn").onclick = forceRemoveSelected;
  $("dRestoreBtn").onclick = showRestorePoints;
  const backupBox = $("optBackup");
  if (backupBox) backupBox.onchange = (e) => {
    settings.backup_before_remove = e.target.checked;
    saveSettings();
  };
  $("setUpdateNowBtn").onclick = checkUpdateNow;
  $("setErrorLogBtn").onclick = exportErrorLog;
  $("setBackupBtn").onclick = backupSettingsNow;
  $("setRestoreBtn").onclick = restoreSettingsNow;
}
async function v10Alerts() {
  if (DEMO) return;
  try {
    const a = await call("cleaner_alerts");
    if (a && a.message) showResult("fail", "⚠ " + a.message);
    if (settings.update_check && settings.update_url) {
      const info = await call("check_update");
      if (info && info.update_available) toast(info.message);
    }
  } catch (e) { /* alerts are best-effort */ }
}


init();
