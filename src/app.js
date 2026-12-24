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
    purgeApt:"Also delete its system config files (purge)",
    purgePacman:"Also delete its config files (no .pacsave)",
    purgeFlatpak:"Also delete its app data (--delete-data)",
    purgeSnap:"Also delete its saved data snapshot (--purge)",
    depsNa:"Flatpak/Snap have no dependency option here; shared runtimes/bases stay.",
    preview:"Preview removal",remove:"Remove…",
    previewHint:"Preview runs a dry-run only — nothing is removed. The Remove button opens one more confirmation with the exact command.",
    previewTitle:"Removal preview",willRemove:"These will be removed:",
    exactCommand:"Exact command that will run:",dryOutput:"Dry-run output",
    lastResult:"Last removal result",output:"Output",
    confirmTitle:"Remove this program?",removeNow:"Remove now",
    understand:"I understand this may affect the system.",
    confirmHint:"Your system may ask for your password (pkexec / polkit). This app never sees or stores it.",
    theme:"Theme",language:"Language",saveClose:"Save & Close",
    aboutText:"Uninstaller for Linux. Lists programs from apt/dpkg, pacman (Arch), Flatpak and Snap where available. Removal is always preview first: a dry-run shows exactly which packages go together and the exact command, system-core packages are blocked, and nothing runs until you confirm. Leftover settings cleanup is not in v1.",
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
    demoNote:"Demo preview (not connected to the desktop)",omaBufflo:"OMA · Bufflo",localSrc:"My installs",purgeLocal:"Also delete its data/settings folders",localNote:"Local install (under your home folder). The exact files below are deleted; no password is needed. Data folders are kept unless you tick the option above."},
  ko:{menuFile:"파일",menuEdit:"편집",menuTools:"도구",menuHelp:"도움말",
    refresh:"목록 새로고침",quit:"종료",focusSearch:"검색…",clearSel:"선택 해제",
    settings:"설정",about:"정보",close:"닫기",cancel:"취소",
    installed:"설치된 프로그램",selected:"선택한 프로그램",
    manualOnly:"내가 설치한 프로그램만",sort:"정렬",sortName:"이름",sortSize:"크기 (큰 것 먼저)",
    searchPh:"프로그램 검색…",all:"전체",
    listHint:"프로그램을 누르면 오른쪽에 나와요. 미리보기하고 확인할 때까지 아무것도 지워지지 않아요. 🔒는 시스템 핵심이라 이 앱에서 지울 수 없어요.",
    pickOne:"목록에서 프로그램을 골라주세요.",
    optDeps:"더 이상 필요 없는 의존 패키지도 같이 제거",
    purgeApt:"시스템 설정 파일까지 삭제 (purge)",
    purgePacman:"설정 파일까지 삭제 (.pacsave 안 남김)",
    purgeFlatpak:"앱 데이터까지 삭제 (--delete-data)",
    purgeSnap:"저장된 데이터 스냅샷까지 삭제 (--purge)",
    depsNa:"Flatpak/Snap은 의존 패키지 옵션이 없어요. 공용 런타임/베이스는 남아요.",
    preview:"제거 미리보기",remove:"제거…",
    previewHint:"미리보기는 드라이런만 해요 — 아무것도 지워지지 않아요. 제거 버튼을 누르면 정확한 명령과 함께 한 번 더 확인해요.",
    previewTitle:"제거 미리보기",willRemove:"같이 지워지는 것:",
    exactCommand:"실제로 실행될 명령 그대로:",dryOutput:"드라이런 출력",
    lastResult:"마지막 제거 결과",output:"출력",
    confirmTitle:"이 프로그램을 제거할까요?",removeNow:"지금 제거",
    understand:"시스템에 영향을 줄 수 있음을 이해했어요.",
    confirmHint:"시스템이 비밀번호를 물어볼 수 있어요 (pkexec / polkit). 이 앱은 비밀번호를 보거나 저장하지 않아요.",
    theme:"테마",language:"언어",saveClose:"저장하고 닫기",
    aboutText:"리눅스 제거 프로그램이에요. apt/dpkg, pacman(Arch), Flatpak, Snap 중 있는 곳에서 프로그램 목록을 가져와요. 제거는 항상 미리보기 먼저예요: 드라이런으로 같이 지워지는 패키지와 정확한 명령을 보여주고, 시스템 핵심 패키지는 차단하며, 확인할 때까지 실행하지 않아요. 남은 설정 청소는 v1에 없어요.",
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
    demoNote:"데모 미리보기 (데스크톱과 연결 안 됨)",omaBufflo:"OMA · Bufflo",localSrc:"내 설치",purgeLocal:"데이터/설정 폴더까지 삭제",localNote:"내 폴더에 설치된 프로그램이에요. 아래 파일 그대로 삭제되고 비밀번호는 필요 없어요. 데이터 폴더는 위 옵션을 켜야 같이 지워져요."}
};

let settings = {theme:"caramel",lang:"ko",include_deps:true,purge:false,manual_only:false,lang_set:false};
let packages = [];
let sources = [];
let sourceFilter = "all";
let selected = null;
let preview = null;
let busy = false;
let dataPathStr = "";
const $ = (id) => document.getElementById(id);
const t = () => I18N[settings.lang === "ko" ? "ko" : "en"];

function demoData() {
  const mk = (source,name,display,version,size,desc,manual,prot,warn,scope="") =>
    ({id:source+":"+name,source,name,display_name:display,version,size_kb:size,description:desc,
      manual,essential:prot==="essential",priority:"",scope,protected_reason:prot,warn_reason:warn});
  return {
    packages:[
      mk("apt","firefox","firefox","128.0",250000,"Mozilla Firefox web browser",true,"",""),
      mk("apt","bash","bash","5.2",7000,"GNU Bash shell",false,"essential",""),
      mk("apt","kubuntu-desktop","kubuntu-desktop","1.0",100,"Kubuntu desktop system",true,"","desktop"),
      mk("flatpak","org.mozilla.firefox","Firefox","128.0",256000,"flathub",true,"","","system"),
      mk("snap","core22","core22","2024",null,"canonical",true,"system-core",""),
      {...mk("local","omazip","OMA-Zip","0.30.0",42000,"OMA zip tool",true,"","","oma-bufflo"),
       icon:"data:image/svg+xml;base64,"+btoa('<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><rect width="48" height="48" rx="10" fill="#e8b07d"/><text x="24" y="31" font-size="20" text-anchor="middle" fill="#5b3a1e">Z</text></svg>')},
    ],
    sources:[{source:"apt",available:true,count:3,error:""},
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

function fmtSize(kb) {
  if (kb == null) return "—";
  if (kb >= 1024*1024) return (kb/1024/1024).toFixed(1) + " GB";
  if (kb >= 1024) return (kb/1024).toFixed(1) + " MB";
  return kb + " KB";
}

function blockedText(reason) {
  if (reason === "essential") return t().blockedEssential;
  if (reason === "required") return t().blockedRequired;
  return t().blockedCore;
}
function warnText(reason) {
  if (reason === "desktop") return t().warnDesktop;
  if (reason === "important") return t().warnImportant;
  if (reason === "driver") return t().warnDriver;
  if (reason === "many") return t().warnMany;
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
  mkChip("omabufflo", t().omaBufflo, packages.filter(isOmaBufflo).length, false);
  for (const s of sources) mkChip(s.source, srcLabel(s.source), s.count, !s.available);
  $("sourceBadge").textContent = avail.length
    ? avail.map(s => s.source).join(" · ")
    : t().noSource;
}

function filtered() {
  const q = $("search").value.trim().toLowerCase();
  let list = packages.filter(p =>
    (sourceFilter === "all" || p.source === sourceFilter ||
     (sourceFilter === "omabufflo" && isOmaBufflo(p))) &&
    (!$("manualOnly").checked || p.manual) &&
    (!q || p.name.toLowerCase().includes(q) ||
           p.display_name.toLowerCase().includes(q) ||
           (p.description || "").toLowerCase().includes(q)));
  if ($("sortSel").value === "size") {
    list = [...list].sort((a,b) => (b.size_kb||0) - (a.size_kb||0));
  } else {
    // OMA / Bufflo apps first so they are easy to find and remove.
    list = [...list].sort((a,b) =>
      (isOmaBufflo(b)?1:0) - (isOmaBufflo(a)?1:0) ||
      a.display_name.localeCompare(b.display_name));
  }
  return list;
}

function renderList() {
  const list = filtered();
  $("countLine").textContent = `${list.length} ${t().programs}` +
    (list.length > 500 ? " · " + t().showingFirst : "");
  const wrap = $("pkgList");
  wrap.innerHTML = "";
  if (!list.length) {
    const d = document.createElement("div");
    d.className = "list-note";
    d.textContent = packages.length ? t().noMatch : t().noSource;
    wrap.appendChild(d);
    return;
  }
  for (const p of list.slice(0, 500)) {
    const row = document.createElement("div");
    row.className = "pkg" + (selected && selected.id === p.id ? " sel" : "");
    const src = document.createElement("span");
    src.className = "src" + (p.source === "local" ? " local" : "");
    src.textContent = srcLabel(p.source);
    const nm = document.createElement("span");
    nm.className = "nm";
    nm.textContent = (p.protected_reason ? "🔒 " : "") + p.display_name +
      (p.display_name !== p.name ? ` (${p.name})` : "");
    nm.title = p.description || p.name;
    const meta = document.createElement("span");
    meta.className = "meta";
    meta.textContent = `${p.version || ""} · ${fmtSize(p.size_kb)}${p.manual ? " · ★" : ""}`;
    row.append(iconEl(p), src, nm, meta);
    row.onclick = () => select(p);
    wrap.appendChild(row);
  }
}

function select(p) {
  selected = p;
  preview = null;
  $("previewCard").classList.add("hidden");
  renderList();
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
  warn.classList.toggle("hidden", !p.warn_reason || !!p.protected_reason);
  if (p.warn_reason) warn.textContent = warnText(p.warn_reason);

  const depsNa = p.source === "flatpak" || p.source === "snap" || p.source === "local";
  $("optDeps").disabled = depsNa || busy;
  $("optDeps").checked = settings.include_deps;
  $("optPurge").checked = settings.purge;
  $("optPurgeLabel").textContent = purgeLabel(p.source);
  $("optHint").textContent = depsNa ? t().depsNa : "";
  $("previewBtn").disabled = busy || !!p.protected_reason;
  $("removeBtn").disabled = busy || !preview || !preview.can_execute ||
    preview.name !== p.name || preview.source !== p.source;
}

function invalidatePreview() {
  preview = null;
  $("previewCard").classList.add("hidden");
  renderDetail();
}

async function loadList(showDone) {
  if (busy) return;
  busy = true;
  showResult("busy", t().loading);
  progShow(t().loading, "");
  try {
    const view = DEMO ? demoData() : await call("list_packages");
    packages = view.packages;
    sources = view.sources;
    if (selected && !packages.some(p => p.id === selected.id)) {
      selected = null; preview = null;
      $("previewCard").classList.add("hidden");
    } else if (selected) {
      selected = packages.find(p => p.id === selected.id);
    }
    $("resultBar").classList.add("hidden");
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

async function doPreview() {
  if (!selected || busy) return;
  busy = true;
  renderDetail();
  showResult("busy", t().previewing);
  progShow(t().previewing, selected.display_name);
  try {
    if (DEMO) {
      preview = {source:selected.source, name:selected.name,
        command_text:"pkexec apt-get remove -y --auto-remove -- " + selected.name,
        removes:[selected.name], blocked:[], warnings:selected.warn_reason?[selected.warn_reason]:[],
        can_execute:!selected.protected_reason, dry_run_ok:true,
        dry_run_output:"Remv " + selected.name, note_key:""};
    } else {
      preview = await call("preview_remove", {
        source: selected.source, name: selected.name,
        includeDeps: $("optDeps").checked, purge: $("optPurge").checked});
    }
    $("resultBar").classList.add("hidden");
    renderPreview();
    toast(t().previewReady);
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
  } else {
    blocked.classList.add("hidden");
  }
  const warn = $("pvWarn");
  const warns = preview.warnings.map(warnText).filter(Boolean);
  warn.classList.toggle("hidden", !warns.length);
  warn.textContent = warns.join(" ");
  const rem = $("pvRemoves");
  rem.innerHTML = "";
  for (const n of preview.removes) {
    const s = document.createElement("span");
    s.textContent = n;
    rem.appendChild(s);
  }
  $("pvCommand").textContent = preview.command_text;
  $("pvNote").textContent =
    preview.note_key === "flatpak-note" ? t().flatpakNote :
    preview.note_key === "snap-note" ? t().snapNote :
    preview.note_key === "local-note" ? t().localNote : "";
  $("pvDryWrap").classList.toggle("hidden", !preview.dry_run_output);
  $("pvDry").textContent = preview.dry_run_output || "";
  renderDetail();
}

function openConfirm() {
  if (!preview || !preview.can_execute || !selected) return;
  $("confirmText").textContent = t().confirmText(selected.display_name, preview.removes.length);
  const rem = $("confirmRemoves");
  rem.innerHTML = "";
  for (const n of preview.removes) {
    const s = document.createElement("span");
    s.textContent = n;
    rem.appendChild(s);
  }
  $("confirmCommand").textContent = preview.command_text;
  const warns = preview.warnings.map(warnText).filter(Boolean);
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
  if (!selected || busy) return;
  const target = selected;
  busy = true;
  renderDetail();
  showResult("busy", t().removing);
  progShow(t().removing, target.display_name, preview?.removes?.length || 0);
  try {
    let res;
    if (DEMO) {
      res = {ok:true, command_text:preview.command_text, output:"(demo)",
             verified_gone:true, note_key:""};
      packages = packages.filter(p => p.id !== target.id);
    } else {
      res = await call("execute_remove", {
        source: target.source, name: target.name,
        includeDeps: $("optDeps").checked, purge: $("optPurge").checked});
    }
    $("outputCard").classList.remove("hidden");
    $("outCommand").textContent = res.command_text;
    $("outText").textContent = res.output || "";
    let doneMsg, doneOk = false;
    if (res.ok && res.verified_gone) { doneMsg = t().doneOk(target.display_name); doneOk = true; }
    else if (res.ok) doneMsg = t().doneStill(target.display_name);
    else if (res.note_key === "cancelled") doneMsg = t().doneCancelled;
    else if (res.note_key === "no-pkexec") doneMsg = t().noPkexec;
    else doneMsg = t().doneFail;
    showResult(doneOk ? "ok" : "fail", doneMsg);
    toast(doneMsg);
    preview = null;
    $("previewCard").classList.add("hidden");
    progHide();
    busy = false;
    await loadList();
  } catch (e) {
    progHide();
    showResult("fail", String(e));
    toast(`${t().failed}: ${e}`);
    busy = false;
    renderDetail();
  }
}

async function saveSettings() {
  settings.include_deps = $("optDeps").checked;
  settings.purge = $("optPurge").checked;
  settings.manual_only = $("manualOnly").checked;
  if (!DEMO) {
    try { await call("save_settings", {settings}); } catch (e) { /* keep UI */ }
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
  applyLangTheme();
  await loadList();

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
  menuAction("mRefresh", () => loadList(true));
  menuAction("mQuit", () => { if (!DEMO) call("quit"); });
  menuAction("mSearch", () => $("search").focus());
  menuAction("mClearSel", () => { selected = null; invalidatePreview(); renderList(); });
  menuAction("mSettings", () => {
    $("setTheme").value = settings.theme;
    $("setLang").value = settings.lang;
    $("settingsPanel").classList.remove("hidden");
  });
  menuAction("mAbout", () => $("aboutPanel").classList.remove("hidden"));

  $("refreshBtn").onclick = () => loadList(true);
  const setLang = async (lang) => { settings.lang = lang; settings.lang_set = true; applyLangTheme(); await saveSettings(); };
  $("langKo").onclick = () => setLang("ko");
  $("langEn").onclick = () => setLang("en");
  $("search").oninput = renderList;
  $("sortSel").onchange = renderList;
  $("manualOnly").onchange = () => { renderList(); saveSettings(); };
  $("optDeps").onchange = () => { invalidatePreview(); saveSettings(); };
  $("optPurge").onchange = () => { invalidatePreview(); saveSettings(); };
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

init();
