const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;
const getCurrentWindow = window.__TAURI__.window.getCurrentWindow;

const STAR_LEVELS = [20, 40, 50, 60, 70, 80];
let currentPage = 'hub';
let hub = null;
let charsData = null;
let charTab = 'owned';
let selCharGuid = null;
let charQuery = '';
let charElem = 'all';
let charWeapon = 'all';

const WEAPON_FILTERS = [
  {
    key: 'sword',
    label: 'Меч',
    names: ['Меч', 'Sword'],
    // Minimalist Genshin Sword: slender diagonal blade, crossguard, pommel
    svg: '<svg viewBox="0 0 24 24"><path d="M19.5 4.5 17 5l-8.5 8.5 2 2L19 7l.5-2.5Z"/><path d="M7.5 12.5 11.5 16.5"/><path d="M8.5 15.5 5 19"/><circle cx="4.5" cy="19.5" r="1"/></svg>',
  },
  {
    key: 'claymore',
    label: 'Двуручный меч',
    names: ['Двуручный меч', 'Claymore'],
    // Minimalist Genshin Claymore: broad heavy blade with fuller, wide guard, long hilt
    svg: '<svg viewBox="0 0 24 24"><path d="M20 4 16 4.8 8.2 12.6l3.2 3.2L19.2 8 20 4Z"/><path d="M13 11l3.5-3.5"/><path d="M6.8 11.2 12.8 17.2"/><path d="M8.8 15.2 4.5 19.5"/></svg>',
  },
  {
    key: 'polearm',
    label: 'Копьё',
    names: ['Копьё', 'Polearm'],
    // Minimalist Genshin Polearm: long diagonal shaft with diamond spearhead & collar
    svg: '<svg viewBox="0 0 24 24"><path d="M4 20 15.5 8.5"/><path d="M14.5 9.5 16 5.5 20.5 3.5 18.5 8 14.5 9.5Z"/><path d="M12.5 8.5 15.5 11.5"/></svg>',
  },
  {
    key: 'bow',
    label: 'Лук',
    names: ['Лук', 'Bow'],
    // Minimalist Genshin Bow: recurve bow arc, string, and diagonal arrow
    svg: '<svg viewBox="0 0 24 24"><path d="M5 6c5.5 0 13 7.5 13 13"/><path d="M5 6 18 19"/><path d="M5 19 19 5"/><path d="M15.5 5H19v3.5"/></svg>',
  },
  {
    key: 'catalyst',
    label: 'Катализатор',
    names: ['Катализатор', 'Catalyst'],
    // Minimalist Genshin Catalyst: open grimoire with a 4-point star emblem above
    svg: '<svg viewBox="0 0 24 24"><path d="M3.5 10.5c2.8-.9 6-.6 8.5 1.2 2.5-1.8 5.7-2.1 8.5-1.2v8.2c-2.8-.9-6-.6-8.5 1.2-2.5-1.8-5.7-2.1-8.5-1.2v-8.2Z"/><path d="M12 11.7v8.2"/><path d="M12 3.2v3.6M10.2 5h3.6"/></svg>',
  },
];

const ELEM_FILTERS = [
  {
    key: 'Ice',
    label: 'Крио',
    color: 'var(--cryo)',
    // Minimalist Cryo snowflake
    svg: '<svg viewBox="0 0 24 24"><path d="M12 3v18M4.2 7.5l15.6 9M19.8 7.5 4.2 16.5"/><path d="m10 5 2 2 2-2M10 19l2-2 2 2"/></svg>',
  },
  {
    key: 'Fire',
    label: 'Пиро',
    color: 'var(--pyro)',
    // Minimalist Pyro flame
    svg: '<svg viewBox="0 0 24 24"><path d="M12 3.2c3.5 3.6 6.2 6.6 6.2 10.6a6.2 6.2 0 1 1-12.4 0c0-2.5 1.1-4.8 2.8-6.6.1 1.7 1.1 2.7 2.2 2.9-.5-2.5.1-5 1.2-6.9Z"/></svg>',
  },
  {
    key: 'Water',
    label: 'Гидро',
    color: 'var(--hydro)',
    // Minimalist Hydro droplet
    svg: '<svg viewBox="0 0 24 24"><path d="M12 3.2C8.8 7.6 6 11 6 14.4a6 6 0 1 0 12 0C18 11 15.2 7.6 12 3.2Z"/><path d="M9.5 15.2a2.5 2.5 0 0 0 2.5 2.3"/></svg>',
  },
  {
    key: 'Electric',
    label: 'Электро',
    color: 'var(--electro)',
    // Minimalist Electro bolt
    svg: '<svg viewBox="0 0 24 24"><path d="M13.5 3 6.5 13h5l-1 8 7-10h-5l1-8Z"/></svg>',
  },
  {
    key: 'Wind',
    label: 'Анемо',
    color: 'var(--anemo)',
    // Minimalist Anemo swirl
    svg: '<svg viewBox="0 0 24 24"><path d="M4 9.5h9.5a2.5 2.5 0 1 0-2.5-2.5"/><path d="M3 13.5h14a2.8 2.8 0 1 1-2.8 2.8"/><path d="M6 17.5h5.5a2 2 0 1 1-2 2"/></svg>',
  },
  {
    key: 'Grass',
    label: 'Дендро',
    color: 'var(--dendro)',
    // Minimalist Dendro leaf
    svg: '<svg viewBox="0 0 24 24"><path d="M19.5 4.5C12 4.5 6 9 5.5 17.5 14 17 19.5 12 19.5 4.5Z"/><path d="M5.5 17.5 13 10"/><path d="M4.5 19.5c.4-1 1-1.7 1.7-2.2"/></svg>',
  },
  {
    key: 'Rock',
    label: 'Гео',
    color: 'var(--geo)',
    // Minimalist Geo diamond crystal
    svg: '<svg viewBox="0 0 24 24"><polygon points="12 3 19.5 12 12 21 4.5 12"/><path d="M12 7.5 15.5 12 12 16.5 8.5 12Z"/></svg>',
  },
];

const weaponPassiveCache = {};
const weaponRefPreview = {};
const weaponLvlPreview = {};

function normSearch(s) {
  return String(s || '').toLowerCase().replace(/ё/g, 'е');
}

function hashData(obj) {
  const s = JSON.stringify(obj) || '';
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

function formatPassiveHtml(curText, ref1Text, ref5Text) {
  if (!curText) return '';
  const otherText = curText === ref5Text ? ref1Text : ref5Text;
  if (!otherText || curText === otherText) return esc(curText);

  // Tokenize into numbers, words, and punctuation/spaces, then run LCS against the other refinement
  // so changing numbers are highlighted accurately even when R1 and R5 have different token counts.
  const tokRe = /\d+(?:[.,]\d+)?%?|\s+|[^\s\d]+/g;
  const a = curText.match(tokRe) || [];
  const b = otherText.match(tokRe) || [];
  const n = a.length, m = b.length;
  const dp = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1));
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }
  const numRe = /^\d+(?:[.,]\d+)?%?$/;
  let i = 0, j = 0, out = '';
  while (i < n) {
    if (j < m && a[i] === b[j]) {
      out += esc(a[i]);
      i++; j++;
    } else if (j < m && dp[i][j + 1] >= dp[i + 1][j]) {
      j++;
    } else {
      out += numRe.test(a[i]) ? `<span class="passive-hl">${esc(a[i])}</span>` : esc(a[i]);
      i++;
    }
  }
  return out;
}

async function fetchWeaponPassiveBundle(id) {
  const key = `${id}:${hub?.language || 'ru'}`;
  if (weaponPassiveCache[key]) return weaponPassiveCache[key];
  const res = await invoke('get_weapon_passive', { id, refinement: 1 });
  const bundle = {
    name: res.name || '',
    upgrades: (res.upgrades && res.upgrades.length) ? res.upgrades : (res.description ? [res.description] : []),
  };
  if (bundle.name || bundle.upgrades.length) {
    weaponPassiveCache[key] = bundle;
  }
  return bundle;
}

function stepWeaponRef(guid, id, ownedRef, delta, targetPrefix = 'ow-') {
  const cur = weaponRefPreview[guid] ?? ownedRef;
  const next = Math.min(5, Math.max(1, cur + delta));
  if (next === cur) return;
  weaponRefPreview[guid] = next;
  updateWeaponPassiveBox(guid, id, ownedRef, next, targetPrefix);
}

function resetWeaponRef(guid, id, ownedRef, targetPrefix = 'ow-') {
  weaponRefPreview[guid] = ownedRef;
  updateWeaponPassiveBox(guid, id, ownedRef, ownedRef, targetPrefix);
}

function renderPassiveBoxHtml(guid, id, ownedRef, viewRef, bundle, targetPrefix = 'ow-') {
  const isPreview = viewRef !== ownedRef;
  const ups = bundle?.upgrades || [];
  const curText = ups[viewRef - 1] ?? ups[0] ?? '';
  const ref1Text = ups[0] ?? '';
  const ref5Text = ups[ups.length - 1] ?? '';
  const body = bundle
    ? (bundle.name || curText
        ? `${bundle.name ? `<div class="passive-title">${esc(bundle.name)}</div>` : ''}<div class="passive-desc">${formatPassiveHtml(curText, ref1Text, ref5Text)}</div>`
        : `<div class="sub">Описание пассивной способности недоступно</div>`)
    : `<div class="sub">Загрузка описания...</div>`;
  return `
    <div class="kicker">
      <span>Пассивная способность</span>
      <div class="ref-stepper" title="${isPreview ? `Просмотр R${viewRef} (базовое R${ownedRef} — нажмите на R${viewRef} для сброса)` : `Пробуждение R${viewRef}`}">
        <button class="ref-btn" ${viewRef <= 1 ? 'disabled' : ''} onclick="stepWeaponRef('${guid}',${id},${ownedRef},-1,'${targetPrefix}')" title="Предыдущее пробуждение">
          <svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="15 18 9 12 15 6"/></svg>
        </button>
        <span class="ref-val ${isPreview ? 'preview' : ''}" onclick="resetWeaponRef('${guid}',${id},${ownedRef},'${targetPrefix}')">R${viewRef}</span>
        <button class="ref-btn" ${viewRef >= 5 ? 'disabled' : ''} onclick="stepWeaponRef('${guid}',${id},${ownedRef},1,'${targetPrefix}')" title="Следующее пробуждение">
          <svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="9 18 15 12 9 6"/></svg>
        </button>
      </div>
    </div>
    ${body}`;
}

function updateWeaponPassiveBox(guid, id, ownedRef, viewRef, targetPrefix = 'ow-') {
  const key = `${id}:${hub?.language || 'ru'}`;
  const cached = weaponPassiveCache[key];
  const box = document.getElementById('wpPassiveBox');
  if (box) box.innerHTML = renderPassiveBoxHtml(guid, id, ownedRef, viewRef, cached, targetPrefix);
  if (cached) return;

  const targetGuid = targetPrefix + guid;
  fetchWeaponPassiveBundle(id).then(bundle => {
    if (selCharGuid !== targetGuid) return;
    const curRef = weaponRefPreview[guid] ?? ownedRef;
    const b = document.getElementById('wpPassiveBox');
    if (b) b.innerHTML = renderPassiveBoxHtml(guid, id, ownedRef, curRef, bundle, targetPrefix);
  }).catch(() => {});
}

function syncWeaponPreviewDom(guid, id, ownedLvl, ownedAsc) {
  const st = weaponLvlPreview[guid] || { level: ownedLvl, asc: ownedAsc };
  const sl = document.getElementById('wp-lvl-sl');
  if (sl) { sl.value = st.level; sl.style.background = rangeBg(st.level, 1, 90); }
  const rd = document.getElementById('wp-lvl-read');
  const isMod = st.level !== ownedLvl || st.asc !== ownedAsc;
  if (rd) {
    rd.innerHTML = `Уровень <strong>${st.level}</strong>  ·  возвышение <strong>${st.asc}/6</strong>` +
      (isMod ? ` <button class="btn btn-ghost btn-sm" style="height:22px;padding:0 7px;margin-left:6px;font-size:11px;color:var(--gold);" onclick="resetWeaponLevel('${guid}',${id},${ownedLvl},${ownedAsc})">Сброс (ур. ${ownedLvl})</button>` : '');
  }
  STAR_LEVELS.forEach((_, sIdx) => {
    const lit = sIdx < st.asc;
    document.getElementById(`wp-star-${sIdx}`)?.classList.toggle('lit', lit);
    document.getElementById(`wp-tick-${sIdx}`)?.classList.toggle('lit', lit);
  });
  invoke('preview_weapon_stats', { id, level: st.level, ascension: st.asc }).then(res => {
    if (!res || selCharGuid !== 'ow-' + guid) return;
    const statsEl = document.getElementById('wpStatsGrid');
    if (!statsEl) return;
    const arr = [['Базовая атака', String(res.attack)]];
    if (res.sub_stat) arr.push([res.sub_stat[0], res.sub_stat[1]]);
    statsEl.innerHTML = renderStatsGrid(arr);
  }).catch(() => {});
}

function onWeaponLvlInput(guid, id, ownedLvl, ownedAsc, val) {
  const cur = weaponLvlPreview[guid] || { level: ownedLvl, asc: ownedAsc };
  const level = Math.max(1, Math.min(90, parseInt(val, 10) || 1));
  const asc = ascensionFor(level, cur.asc);
  weaponLvlPreview[guid] = { level, asc };
  syncWeaponPreviewDom(guid, id, ownedLvl, ownedAsc);
}

function onWeaponStarClick(guid, id, ownedLvl, ownedAsc, sIdx) {
  const cur = weaponLvlPreview[guid] || { level: ownedLvl, asc: ownedAsc };
  const num = sIdx + 1;
  let level = cur.level, asc = cur.asc;
  if (level === STAR_LEVELS[sIdx] && asc === num) asc = num - 1;
  else { level = STAR_LEVELS[sIdx]; asc = num; }
  weaponLvlPreview[guid] = { level, asc };
  syncWeaponPreviewDom(guid, id, ownedLvl, ownedAsc);
}

function resetWeaponLevel(guid, id, ownedLvl, ownedAsc) {
  delete weaponLvlPreview[guid];
  syncWeaponPreviewDom(guid, id, ownedLvl, ownedAsc);
}

function toggleElemFilter(key) {
  charElem = charElem === key ? 'all' : key;
  document.querySelectorAll('.ef-btn').forEach(b => b.classList.toggle('active', b.dataset.ef === charElem));
  renderCharsListOnly();
}

function matchesWeaponFilter(wtype) {
  if (charWeapon === 'all') return true;
  const f = WEAPON_FILTERS.find(x => x.key === charWeapon);
  return !f || f.names.includes(wtype);
}

function toggleWeaponFilter(key) {
  charWeapon = charWeapon === key ? 'all' : key;
  document.querySelectorAll('.wf-btn[data-wf]').forEach(b => b.classList.toggle('active', b.dataset.wf === charWeapon));
  renderCharsListOnly();
}
let matsData = null;
let selMatId = null;
let matQuery = '';
let matOnlyPlan = false;
let plannerData = null;
let achData = null;
let selAchCat = 0;
let achOnlyUnfinished = true;
let achQuery = '';
let achVer = 'all';
let wishesData = null;
let wishBucket = '301';
let wishStars = new Set([5]);
let wishSort = 'newest';
let wishView = 'grid';
let wishQuery = '';
let wishPage = 1;
let wishFetching = false;
let wishProgressText = '';
let wishTimerId = null;
let eventsData = null;
let simpleEvents = localStorage.getItem('aaru_simple_events') === '1';
let mapData = null;
let settingsCache = null;

const PRIMO_SVG = '<svg class="primo-ico" viewBox="0 0 24 24"><path d="M12 1.8 14.9 9.1 22.2 12 14.9 14.9 12 22.2 9.1 14.9 1.8 12 9.1 9.1 12 1.8Z" fill="url(#primoGrad)" stroke="#d6ecff" stroke-width="1.1"/><defs><linearGradient id="primoGrad" x1="3" y1="3" x2="21" y2="21" gradientUnits="userSpaceOnUse"><stop stop-color="#e3f3ff"/><stop offset="0.55" stop-color="#9bd4ff"/><stop offset="1" stop-color="#76a8ff"/></linearGradient></defs></svg>';
function primoHtml(val, prefix = '+') {
  return `<span class="primo-badge">${PRIMO_SVG}<span>${prefix}${grouped(val)}</span></span>`;
}
const lastJson = {};
let refreshTimer = null;

function isTypingInPage(pageId) {
  const el = document.activeElement;
  if (!el) return false;
  const tag = el.tagName;
  return (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') && !!el.closest('#page-' + pageId);
}

function renderStatsGrid(stats) {
  if (!stats || !stats.length) return `<div class="sub">Нет данных</div>`;
  return `<div class="stat-grid">${stats.map(([k, v]) => `
    <div class="stat-cell" title="${esc(k)}: ${esc(v)}">
      <span class="stat-label">${esc(k)}</span>
      <span class="stat-val">${esc(v)}</span>
    </div>`).join('')}</div>`;
}

function iconUrl(name) {
  return name ? `http://aaru-icon.localhost/${encodeURIComponent(name)}.png` : '';
}

function compact(n) {
  if (n >= 1_000_000) return +(n / 1_000_000).toFixed(1) + 'M';
  if (n >= 1_000) return +(n / 1_000).toFixed(1) + 'k';
  return String(n);
}

function grouped(n) {
  return String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ' ');
}

function elemColor(key) {
  const m = { Ice: 'var(--cryo)', Electric: 'var(--electro)', Water: 'var(--hydro)', Fire: 'var(--pyro)', Wind: 'var(--anemo)', Grass: 'var(--dendro)', Rock: 'var(--geo)' };
  return m[key] || 'var(--text-2)';
}

function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

function showToast(msg, kind = 'info') {
  const stack = document.getElementById('toastStack');
  const el = document.createElement('div');
  el.className = 'toast';
  const col = kind === 'ok' ? 'var(--ok)' : (kind === 'bad' ? 'var(--bad)' : 'var(--text-2)');
  el.innerHTML = `<span style="width:7px;height:7px;border-radius:50%;background:${col};flex-shrink:0;"></span><span>${esc(msg)}</span>`;
  stack.appendChild(el);
  setTimeout(() => el.remove(), 3500);
}

async function winMinimize() { await getCurrentWindow().minimize(); }
async function winMax() { await getCurrentWindow().toggleMaximize(); }
async function winClose() { await getCurrentWindow().close(); }

function toggleDD(id) {
  event?.stopPropagation();
  const el = document.getElementById(id);
  if (!el) return;
  const open = el.classList.contains('open');
  closeDD();
  if (!open) el.classList.add('open');
}
function closeDD() { document.querySelectorAll('.dropdown').forEach(d => d.classList.remove('open')); }
function openModal(id) {
  closeModals();
  document.getElementById(id)?.classList.add('open');
  if (id === 'modal-cmd') {
    document.getElementById('cmdInput').value = '';
    cmdSelIdx = 0;
    ensureCmdSearchData();
    renderCmdList();
    setTimeout(() => document.getElementById('cmdInput').focus(), 20);
  }
}
function closeModals() { document.querySelectorAll('.modal-bg').forEach(m => m.classList.remove('open')); }

async function toggleSidebar() {
  const sb = document.getElementById('sidebar');
  sb.classList.toggle('collapsed');
  await invoke('set_sidebar_collapsed', { collapsed: sb.classList.contains('collapsed') });
}

async function toggleCapture() {
  await invoke('toggle_capture');
  await refreshAll();
}

async function toggleLang() {
  const next = hub?.language === 'ru' ? 'en' : 'ru';
  await invoke('set_language', { lang: next });
  await refreshAll();
}

async function selectProfile(uid) {
  closeDD();
  await invoke('select_profile', { uid });
  await refreshAll();
}

async function exportGood(saveFile) {
  try {
    const res = await invoke('export_good_json', { saveFile });
    if (!saveFile) {
      await navigator.clipboard.writeText(res);
      showToast('GOOD JSON скопирован в буфер', 'ok');
    } else if (res) {
      showToast('Сохранено: ' + res, 'ok');
    }
  } catch (e) { showToast('Ошибка экспорта: ' + e, 'bad'); }
}

async function copyWishUrl() {
  const url = await invoke('get_wish_url');
  if (!url) { showToast('URL молитв ещё не найден', 'bad'); return; }
  await navigator.clipboard.writeText(url);
  showToast('URL истории молитв скопирован', 'ok');
}

async function startLaunchGame(forceClose) {
  const res = await invoke('launch_game', { forceClose });
  if (res.error) { showToast(res.error, 'bad'); return; }
  if (res.running && res.running.length > 0) {
    document.getElementById('launchModalBody').innerHTML = `
      <div class="modal-hd"><strong>Перезапуск Genshin Impact</strong><button class="btn btn-ghost btn-sm btn-icon" onclick="closeModals()">✕</button></div>
      <div class="modal-bd">
        <div style="color:var(--text-2);font-size:13px;">Эти процессы будут закрыты перед перезапуском:</div>
        ${res.running.map(p => `<div class="list-row"><span>${esc(p.name)}</span><span style="font-family:var(--font-mono);color:var(--text-3);">PID ${p.pid}</span></div>`).join('')}
        <div class="sub">Несохранённый прогресс в игре может быть потерян.</div>
      </div>
      <div class="modal-ft">
        <button class="btn" onclick="closeModals()">Отмена</button>
        <button class="btn btn-primary" onclick="closeModals();startLaunchGame(true)">Закрыть и запустить</button>
      </div>`;
    openModal('modal-launch');
    return;
  }
  showToast('Запуск Genshin Impact через HoYoPlay...', 'info');
}

async function setPage(id) {
  currentPage = id;
  if (id !== 'events' && evClockTimer) {
    clearInterval(evClockTimer);
    evClockTimer = null;
  }
  if (id !== 'wishes' && wishTimerId) {
    clearInterval(wishTimerId);
    wishTimerId = null;
  }
  const vp = document.querySelector('.viewport');
  vp?.classList.toggle('split-mode', id === 'characters' || id === 'achievements' || id === 'materials' || id === 'map');
  vp?.classList.toggle('map-mode', id === 'map');
  document.querySelectorAll('.page').forEach(p => p.classList.remove('active'));
  document.getElementById('page-' + id)?.classList.add('active');
  document.querySelectorAll('.nav-item[data-page]').forEach(b => b.classList.toggle('active', b.getAttribute('data-page') === id));
  updateWishScrollTopBtn();
  await loadPageData(id, true);
}

async function loadPageData(id, force = false) {
  if (id === 'hub') {
    hub = await invoke('get_hub_snapshot');
    updateChrome();
    const h = hashData(hub);
    if (force || h !== lastJson.hub) { lastJson.hub = h; renderHub(); }
  } else if (id === 'characters') {
    const fresh = await invoke('get_characters_data');
    const h = hashData(fresh);
    if (!force && h === lastJson.characters) return;
    lastJson.characters = h;
    charsData = fresh;
    if (!force && isTypingInPage('characters') && document.getElementById('charListInner')) {
      renderCharsListOnly();
    } else {
      renderChars();
    }
  } else if (id === 'materials') {
    const fresh = await invoke('get_materials_data');
    const h = hashData(fresh);
    if (!force && h === lastJson.materials) return;
    lastJson.materials = h;
    matsData = fresh;
    if (!force && isTypingInPage('materials') && document.getElementById('matGridInner')) {
      renderMatsGrid();
    } else {
      renderMats();
    }
  } else if (id === 'planner') {
    const fresh = await invoke('get_planner_data');
    const h = hashData(fresh);
    if (!force && h === lastJson.planner) return;
    lastJson.planner = h;
    plannerData = fresh;
    renderPlanner();
  } else if (id === 'achievements') {
    const fresh = await invoke('get_achievements_data');
    const h = hashData(fresh);
    if (!force && h === lastJson.achievements) return;
    lastJson.achievements = h;
    achData = fresh;
    if (!force && isTypingInPage('achievements')) return;
    renderAch();
  } else if (id === 'wishes') {
    const fresh = await invoke('get_wishes_data');
    const h = hashData(fresh);
    if (!force && h === lastJson.wishes) return;
    lastJson.wishes = h;
    wishesData = fresh;
    if (!force && isTypingInPage('wishes') && document.getElementById('wishListWrap')) {
      renderWishesListOnly();
    } else {
      renderWishes();
    }
  } else if (id === 'map') {
    const fresh = await invoke('get_map_data', { mapId: mapState.activeMap });
    const h = hashData(fresh);
    if (!force && h === lastJson.map) return;
    lastJson.map = h;
    const mounted = !!document.getElementById('mapCanvas') && mapData && mapData.active_map === fresh.active_map;
    mapData = fresh;
    if (mounted) {
      updateMapLiveStatus();
      scheduleMapDraw();
    } else {
      renderMap();
    }
  } else if (id === 'events') {
    const fresh = await invoke('get_events_data');
    const h = hashData(fresh);
    if (!force && h === lastJson.events) return;
    lastJson.events = h;
    eventsData = fresh;
    renderEvents();
  }
}

async function refreshAll(force = false) {
  hub = await invoke('get_hub_snapshot');
  updateChrome();
  await loadPageData(currentPage, force);
}

function updateChrome() {
  if (!hub) return;
  const appVerEl = document.getElementById('appVer');
  const upd = hub.update;
  if (appVerEl) {
    const hasUpd = upd && ['available', 'downloading', 'installing', 'ready'].includes(upd.status);
    appVerEl.classList.toggle('has-update', !!hasUpd);
    if (upd?.status === 'ready') {
      appVerEl.textContent = `v${hub.app_version} · ↻`;
      appVerEl.title = `Обновление v${upd.latest_version || ''} готово — нажмите для перезапуска`;
    } else if (upd?.status === 'downloading' || upd?.status === 'installing') {
      const pct = upd.total_bytes > 0 ? Math.round((upd.downloaded_bytes * 100) / upd.total_bytes) : 0;
      appVerEl.textContent = upd.status === 'installing' ? 'Установка...' : `↓ ${pct}%`;
      appVerEl.title = `Загрузка обновления v${upd.latest_version || ''}`;
    } else if (upd?.status === 'available') {
      appVerEl.textContent = `v${hub.app_version} · ↑`;
      appVerEl.title = `Доступна новая версия v${upd.latest_version || ''} — нажмите для обновления`;
    } else {
      appVerEl.textContent = 'v' + hub.app_version;
      appVerEl.title = 'Проверить обновления Aaru';
    }
  }
  if (document.getElementById('sp-updates-live')) {
    renderSettingsUpdateLive();
  }
  document.getElementById('langBtn').textContent = hub.language.toUpperCase();
  document.getElementById('sidebar').classList.toggle('collapsed', hub.sidebar_collapsed);
  document.getElementById('launchBtnText').textContent = hub.game_running ? 'Перезапустить Genshin' : 'Запустить Genshin';

  const dot = document.getElementById('capDot');
  const txt = document.getElementById('capText');
  const sub = document.getElementById('capSub');
  if (hub.capture_progress.failed || hub.capture_error) {
    dot.className = 'live-dot paused';
    txt.textContent = 'Ошибка захвата';
    sub.textContent = 'нужен перезапуск';
  } else if (hub.capturing) {
    dot.className = 'live-dot';
    txt.textContent = 'Захват активен';
    sub.textContent = 'синхронизация';
  } else {
    dot.className = 'live-dot paused';
    txt.textContent = 'Захват на паузе';
    sub.textContent = 'остановлен';
  }

  if (hub.active_profile) {
    document.getElementById('accName').textContent = hub.active_profile.nickname || 'Профиль';
    document.getElementById('accUid').textContent = `${hub.active_profile.uid} · ${hub.active_profile.region || ''}`;
  } else {
    document.getElementById('accName').textContent = 'Нет аккаунта';
    document.getElementById('accUid').textContent = '';
  }

  const ddKeyPresent = !!(hub.capture_progress?.key_found || hub.saved_key);
  const ddKeyUid = ddKeyPresent ? (hub.saved_key_uid || null) : null;
  const keySvg = `<svg class="key-badge-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="7.5" cy="15.5" r="4.5"/><path d="m21 2-9.6 9.6"/><path d="m15.5 7.5 3 3L22 7l-3-3"/></svg>`;

  document.getElementById('dd-acc').innerHTML = `
    <div style="padding:6px 10px;font-size:10.5px;letter-spacing:0.12em;text-transform:uppercase;color:var(--text-3);">Аккаунты</div>
    ${hub.profiles.map(p => {
      const hasKey = ddKeyUid !== null && ddKeyUid === p.uid;
      return `
      <button class="dd-item ${hub.active_profile?.uid === p.uid ? 'active' : ''} ${hasKey ? 'has-key' : ''}" onclick="selectProfile(${p.uid})" ${hasKey ? 'title="Активный ключ данных принадлежит этому аккаунту"' : ''}>
        <span style="display:flex;align-items:center;gap:6px;min-width:0;overflow:hidden;">
          <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(p.nickname || 'UID')} (${p.uid})</span>
          <span class="region-tag">${esc(p.region || 'EU')}</span>
          ${hasKey ? `<span class="key-badge">${keySvg}Ключ</span>` : ''}
        </span>
        <span style="color:var(--text-3);flex-shrink:0;">${p.characters} перс.</span>
      </button>`;
    }).join('') || `<div class="sub" style="padding:8px 10px;">Войдите в игру при включённом захвате</div>`}
    <div style="height:1px;background:var(--border-subtle);margin:6px 0;"></div>
    ${hub.active_profile ? `<button class="dd-item" onclick="navigator.clipboard.writeText('${hub.active_profile.uid}');closeDD();showToast('UID скопирован','ok')"><span>Скопировать UID</span></button>` : ''}
    <button class="dd-item" onclick="closeDD();openSettings('accounts')"><span>Управление профилями...</span></button>
  `;
}

// ==================== HUB ====================
let hubTimerId = null;

function fmtDurationRu(sec) {
  const s = Math.max(0, Math.floor(sec));
  const d = Math.floor(s / 86400);
  const h = Math.floor((s % 86400) / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  if (d > 0) return `${d}д ${h}ч`;
  if (h > 0) return `${h}ч ${String(m).padStart(2, '0')}м`;
  return `${String(m).padStart(2, '0')}:${String(r).padStart(2, '0')}`;
}

function hoyoStatusMeta(status) {
  switch (status) {
    case 'active':
      return { dot: '', pill: 'Выполнен вход в HoYoLAB', acc: 'Токен активен и работает' };
    case 'linked':
      return { dot: '', pill: 'Выполнен вход в HoYoLAB', acc: 'Подключён (проверка...)' };
    case 'notes_disabled':
      return { dot: 'warn', pill: 'HoYoLAB: включите заметки', acc: 'Включите «Заметки в реальном времени» в HoYoLAB' };
    case 'expired':
      return { dot: 'bad', pill: 'HoYoLAB: токен истёк', acc: 'Токен устарел — войдите заново' };
    case 'error':
      return { dot: 'warn', pill: 'HoYoLAB: ошибка сети', acc: 'Не удалось проверить токен' };
    default:
      return { dot: 'paused', pill: 'HoYoLAB: не выполнен вход', acc: 'Не привязан' };
  }
}

function computeLiveResin(note, fetchedAt) {
  if (!note) return null;
  const maxR = note.max_resin || 200;
  const elapsed = Math.max(0, Math.floor(Date.now() / 1000) - (fetchedAt || 0));
  const remFull = Math.max(0, (note.resin_recovery_secs || 0) - elapsed);
  if (remFull <= 0) {
    return { cur: maxR, max: maxR, nextSecs: 0, fullSecs: 0 };
  }
  const missing = Math.ceil(remFull / 480);
  const cur = Math.max(0, maxR - missing);
  const nextSecs = remFull % 480 === 0 ? 480 : remFull % 480;
  return { cur, max: maxR, nextSecs, fullSecs: remFull };
}

function updateHubLiveTimers() {
  if (currentPage !== 'hub' || !hub?.hoyolab?.daily_note) return;
  const r = computeLiveResin(hub.hoyolab.daily_note, hub.hoyolab.fetched_at);
  if (!r) return;
  const curEl = document.getElementById('hubResinCur');
  const barEl = document.getElementById('hubResinBar');
  const nextEl = document.getElementById('hubResinNext');
  const fullEl = document.getElementById('hubResinFull');
  if (curEl) curEl.textContent = String(r.cur);
  if (barEl) barEl.style.width = `${Math.min(100, (r.cur / r.max) * 100).toFixed(1)}%`;
  if (nextEl) nextEl.textContent = r.fullSecs > 0 ? `+1 через ${fmtDurationRu(r.nextSecs)}` : 'Восстановлена полностью';
  if (fullEl) fullEl.textContent = r.fullSecs > 0 ? `${r.max}/${r.max} через ${fmtDurationRu(r.fullSecs)}` : '';
}

async function doOpenHoYoLogin(uid = null, openCheckin = false) {
  try {
    await invoke('open_hoyolab_login', { uid, openCheckin });
    showToast(openCheckin ? 'Открыта страница отметок HoYoLAB' : 'Войдите в HoYoLAB — окно закроется автоматически', 'info');
  } catch (e) {
    showToast(String(e), 'bad');
  }
}

async function doLogoutHoYo(uid) {
  await invoke('logout_hoyolab', { uid });
  showToast('Выход из HoYoLAB выполнен', 'info');
  await refreshAll(true);
  if (document.getElementById('modal-settings')?.classList.contains('open')) openSettings('accounts');
}

async function doRefreshHoYo(uid = null) {
  showToast('Обновление данных HoYoLAB...', 'info');
  const snap = await invoke('refresh_hoyolab', { uid });
  await refreshAll(true);
  if (document.getElementById('modal-settings')?.classList.contains('open')) openSettings('accounts');
  if (snap.status === 'active') showToast('Данные HoYoLAB обновлены', 'ok');
  else if (snap.error) showToast(snap.error, 'bad');
}

async function doSaveHoYoCookie(uid) {
  const inp = document.getElementById(`hoyoCkInp_${uid}`);
  const raw = inp?.value?.trim() || '';
  if (!raw) return;
  try {
    const snap = await invoke('save_hoyolab_cookies', { uid, rawCookie: raw });
    await refreshAll(true);
    if (document.getElementById('modal-settings')?.classList.contains('open')) openSettings('accounts');
    if (snap.status === 'active') showToast('HoYoLAB подключён', 'ok');
    else showToast(snap.error || 'Cookie сохранены', 'info');
  } catch (e) {
    showToast(String(e), 'bad');
  }
}

async function toggleAutoCheckin(el) {
  const next = !hub.auto_checkin;
  hub.auto_checkin = next;
  el?.classList.toggle('on', next);
  await invoke('set_auto_checkin', { enabled: next });
  showToast(next ? 'Автоотметка включена (сброс в 00:00 UTC+8)' : 'Автоотметка выключена', 'info');
}

async function doHoYoCheckin() {
  try {
    const res = await invoke('hoyolab_checkin', { uid: null });
    if (res === 'ok') showToast('Ежедневная награда HoYoLAB получена!', 'ok');
    else if (res === 'already') showToast('Сегодня вы уже отметились', 'info');
    else if (res === 'captcha') {
      showToast('HoYoLAB запросил капчу — открываю страницу отметок', 'info');
      await doOpenHoYoLogin(null, true);
    }
    await refreshAll(true);
  } catch (e) {
    showToast(String(e), 'bad');
  }
}

function openHubEventDetail(idx) {
  const e = hub?.active_events?.[idx];
  if (!e) return;
  document.getElementById('launchModalBody').innerHTML = `
    <div class="modal-hd"><strong style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(e.title)}</strong><button class="btn btn-ghost btn-sm btn-icon" onclick="closeModals()">✕</button></div>
    <div class="modal-bd">
      ${e.banner ? `<img class="ev-detail-cover" src="${esc(e.banner)}" onerror="this.remove()" />` : ''}
      <div style="display:flex;gap:8px;flex-wrap:wrap;">
        <span class="pill">${fmtFullDate(e.start)} — ${fmtFullDate(e.end)}</span>
      </div>
      ${e.description ? `<div class="passive-desc" style="max-height:240px;overflow-y:auto;">${esc(e.description)}</div>` : `<div class="sub">Подробное описание отсутствует</div>`}
    </div>
    <div class="modal-ft">
      <button class="btn btn-sm" onclick="closeModals();setPage('events')">Показать на ленте событий</button>
      <button class="btn btn-primary btn-sm" onclick="closeModals()">Закрыть</button>
    </div>`;
  openModal('modal-launch');
}

function openExternalCheckin() {
  const lang = hub?.language === 'en' ? 'en-us' : 'ru-ru';
  invoke('open_external_url', {
    url: `https://act.hoyolab.com/ys/event/signin-sea-v3/index.html?act_id=e202102251931481&lang=${lang}`,
  }).catch(e => showToast(String(e), 'bad'));
}

function renderHub() {
  if (!hub) return;
  const achPct = hub.ach_total ? ((hub.ach_done * 100) / hub.ach_total).toFixed(1) : 0;
  const keyPresent = !!(hub.capture_progress.key_found || hub.saved_key);
  const activeUid = hub.active_profile?.uid || null;
  const keyUid = keyPresent ? (hub.saved_key_uid || null) : null;
  const keyMismatch = !!(keyPresent && keyUid && activeUid && keyUid !== activeUid);
  const keyOwnerProf = keyUid ? (hub.profiles || []).find(p => p.uid === keyUid) : null;
  const keyOwnerLabel = keyOwnerProf ? `${keyOwnerProf.nickname || 'UID'} (${keyUid})` : (keyUid ? `UID ${keyUid}` : '');
  const keyDotCls = keyMismatch ? 'warn' : (keyPresent ? '' : 'paused');
  const keyLabel = keyMismatch
    ? 'Ключ не подходит к аккаунту'
    : (hub.capture_progress.key_found
      ? 'Ключ данных: активен'
      : (hub.saved_key ? 'Ключ данных: сохранён' : 'Ключ данных: отсутствует'));
  const keyTitle = keyMismatch
    ? `Сохранённый ключ данных относится к ${keyOwnerLabel}. Нажмите, чтобы переключиться на этот аккаунт.`
    : (keyPresent && keyOwnerLabel ? `Ключ данных привязан к ${keyOwnerLabel}` : '');

  const hl = hub.hoyolab || { status: 'not_linked' };
  const hlMeta = hoyoStatusMeta(hl.status);
  const hlOk = hl.status === 'active';
  const lockedCls = hlOk ? '' : 'locked';
  const lockClick = hlOk ? '' : `onclick="doOpenHoYoLogin()" title="Нажмите, чтобы войти в HoYoLAB"`;

  const nowSec = Math.floor(Date.now() / 1000);
  const note = hl.daily_note;
  const resinLive = computeLiveResin(note, hl.fetched_at);
  const resinPct = resinLive ? Math.min(100, (resinLive.cur / resinLive.max) * 100).toFixed(1) : 0;

  // Abyss
  const ab = hl.abyss;
  const abEnd = (ab?.end_time > nowSec ? ab.end_time : hub.abyss_end_fallback) || 0;
  const abLeft = abEnd > nowSec ? fmtDurationRu(abEnd - nowSec) : '—';

  // Theater
  const th = hl.theater;
  const thEnd = (th?.end_time > nowSec ? th.end_time : hub.theater_end_fallback) || 0;
  const thLeft = thEnd > nowSec ? fmtDurationRu(thEnd - nowSec) : '—';

  // Stygian Onslaught
  const on = hl.onslaught;
  const onActive = !!(on && on.active && on.end_time > nowSec);
  const onNextStart = (on && !onActive && on.start_time > nowSec ? on.start_time : hub.onslaught_next_start) || 0;

  // Expeditions
  const exps = note?.expeditions || [];
  const elapsed = Math.max(0, nowSec - (hl.fetched_at || nowSec));
  const finishedExps = exps.filter(e => e.status === 'Finished' || (e.remained_secs - elapsed) <= 0);
  const ongoingExps = exps.filter(e => e.status !== 'Finished' && (e.remained_secs - elapsed) > 0);
  const minExpRem = ongoingExps.length ? Math.min(...ongoingExps.map(e => Math.max(0, e.remained_secs - elapsed))) : 0;

  // Check-in
  const ci = hl.checkin;
  const ciOk = !!ci && hl.status !== 'not_linked' && hl.status !== 'expired';

  // Realm coin & Transformer
  const hcRem = note ? Math.max(0, (note.home_coin_recovery_secs || 0) - elapsed) : 0;
  const trRem = note ? Math.max(0, (note.transformer_secs || 0) - elapsed) : 0;

  const upd = hub.update;
  const showUpdBanner = upd && (
    (upd.status === 'available' && window._dismissedUpdateVer !== upd.latest_version) ||
    upd.status === 'downloading' ||
    upd.status === 'installing' ||
    upd.status === 'ready'
  );
  const updPct = upd && upd.total_bytes > 0 ? Math.min(100, Math.round((upd.downloaded_bytes * 100) / upd.total_bytes)) : 0;
  const updBannerHtml = showUpdBanner ? `
    <div class="upd-banner ${upd.status === 'ready' ? 'ready' : ''}">
      <div style="min-width:0;flex:1;">
        <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
          <span class="live-dot ${upd.status === 'ready' ? '' : 'warn'}"></span>
          <strong>${upd.status === 'ready'
            ? `Обновление Aaru v${esc(upd.latest_version || '')} установлено`
            : upd.status === 'installing'
              ? `Установка Aaru v${esc(upd.latest_version || '')}...`
              : upd.status === 'downloading'
                ? `Загрузка Aaru v${esc(upd.latest_version || '')}... ${updPct}%`
                : `Доступна новая версия Aaru v${esc(upd.latest_version || '')}`}</strong>
          <span class="sub" style="margin:0;font-family:var(--font-mono);">v${esc(upd.current_version)} → v${esc(upd.latest_version || '')}</span>
        </div>
        ${upd.status === 'downloading' || upd.status === 'installing' ? `
          <div class="progress" style="margin-top:8px;height:5px;"><div style="width:${upd.status === 'installing' ? 100 : updPct}%;"></div></div>
          <div class="sub" style="margin-top:4px;font-family:var(--font-mono);font-size:11px;">${upd.status === 'installing' ? 'Замена исполняемого файла...' : `${fmtBytesMb(upd.downloaded_bytes)} / ${fmtBytesMb(upd.total_bytes)}`}</div>
        ` : `<div class="sub" style="margin-top:3px;">${upd.status === 'ready' ? 'Перезапустите приложение, чтобы применить новую версию.' : 'Нажмите «Обновить», чтобы скачать и установить новую версию автоматически.'}</div>`}
      </div>
      <div style="display:flex;align-items:center;gap:6px;flex-shrink:0;">
        ${upd.status === 'ready' ? `
          <button class="btn btn-primary btn-sm" onclick="doRestartForUpdate()">Перезапустить</button>
        ` : upd.status === 'available' ? `
          <button class="btn btn-primary btn-sm" onclick="doInstallUpdate()">Обновить</button>
          <button class="btn btn-sm" onclick="openSettings('updates')">Подробнее</button>
          <button class="btn btn-ghost btn-sm btn-icon" onclick="window._dismissedUpdateVer='${esc(upd.latest_version || '')}';renderHub()" title="Скрыть">✕</button>
        ` : `
          <button class="btn btn-sm" onclick="openSettings('updates')">Статус</button>
        `}
      </div>
    </div>` : '';

  const wishKeyDot = hub.wish_url_fresh ? '' : (hub.wish_url_ready ? 'warn' : 'paused');
  const wishKeyLabel = hub.wish_url_fresh
    ? 'Ключ молитв: свежий'
    : (hub.wish_url_ready ? 'Ключ молитв: устарел' : 'Ключ молитв: не получен');
  const wishKeyTitle = hub.wish_url_fresh
    ? `Ключ молитв актуален${hub.wish_url_age_secs != null ? ` (осталось ~${Math.max(1, 24 - Math.floor(hub.wish_url_age_secs / 3600))} ч)` : ''} — обновлять в игре не нужно. Нажмите, чтобы открыть «Молитвы».`
    : 'Откройте «Историю молитв» в Genshin Impact, чтобы Aaru подхватила свежий ключ.';

  document.getElementById('page-hub').innerHTML = `
    ${updBannerHtml}
    ${(hub.capture_progress.failed || hub.capture_error) ? `
      <div class="banner-err">
        <div><strong>${esc(hub.capture_error || 'Ключ сессии не получен')}</strong><div class="sub">Перезапустите Genshin Impact через Aaru для возобновления синхронизации.</div></div>
        <button class="btn btn-danger btn-sm" onclick="startLaunchGame(false)">Перезапустить</button>
      </div>` : ''}

    <div class="g-hero">
      <div class="card hero-card">
        <div class="hero-top">
          <div style="min-width:0;">
            <div class="kicker" style="margin-bottom:8px;">Версия Genshin Impact</div>
            <div class="hero-num">${esc(hub.live_version || '—')}</div>
          </div>
          <div class="hero-status">
            <span class="pill ${keyMismatch ? 'key-mismatch clickable' : ''}" ${keyMismatch ? `onclick="selectProfile(${keyUid})"` : ''} ${keyTitle ? `title="${esc(keyTitle)}"` : ''}><span class="live-dot ${keyDotCls}"></span> ${keyLabel}</span>
            <span class="pill"><span class="live-dot ${hub.capturing ? '' : 'paused'}"></span> ${hub.capturing ? 'Захват активен' : 'Захват на паузе'}</span>
            <span class="pill clickable" onclick="openSettings('accounts')" title="Настройки связки с HoYoLAB"><span class="live-dot ${hlMeta.dot}"></span> ${hlMeta.pill}</span>
            <span class="pill clickable" onclick="setPage('wishes')" title="${esc(wishKeyTitle)}"><span class="live-dot ${wishKeyDot}"></span> ${wishKeyLabel}</span>
          </div>
        </div>
        <div class="hero-bottom">
          <div class="hero-pills">
            <span class="pill"><strong>${hub.character_count}</strong> персонажей</span>
            <span class="pill"><strong>${hub.upcoming_count}</strong> в Beta</span>
            ${hub.beta_version && hub.beta_version !== hub.live_version ? `<span class="pill">Beta <strong>${esc(hub.beta_version)}</strong></span>` : ''}
          </div>
          <div class="hero-btns">
            <button class="btn btn-primary btn-sm" ${hub.can_export_good ? '' : 'disabled'} onclick="exportGood(false)">Копировать GOOD</button>
            <button class="btn btn-sm" ${hub.can_export_good ? '' : 'disabled'} onclick="exportGood(true)">Файл GOOD</button>
            <button class="btn btn-sm" ${hub.wish_url_ready ? '' : 'disabled'} onclick="copyWishUrl()">URL молитв</button>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="kicker"><span>Активные события</span><button class="btn btn-ghost btn-sm" onclick="setPage('events')">Все</button></div>
        ${hub.active_events.slice(0, 4).map((e, idx) => `
          <div class="list-row" style="cursor:pointer;" onclick="openHubEventDetail(${idx})" title="${esc(e.title)} — нажмите для подробностей">
            <span style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(e.title)}</span>
            <span style="font-family:var(--font-mono);font-size:12px;color:var(--text-3);flex-shrink:0;">${e.days_left} дн.</span>
          </div>`).join('') || `<div class="sub">События загружаются...</div>`}
      </div>
    </div>

    <div class="hoyo-grid-2">
      <!-- RESIN CARD -->
      <div class="card hoyo-card ${lockedCls}" ${lockClick}>
        <div class="kicker">
          <span>Смола</span>
          ${hlOk
            ? `<button class="btn btn-ghost btn-sm" style="height:22px;padding:0 7px;font-size:11px;" onclick="event.stopPropagation();doRefreshHoYo()">↻ Обновить</button>`
            : `<span class="hoyo-lock-tag">Войти в HoYoLAB</span>`}
        </div>
        <div class="resin-hero">
          <div class="resin-ico-lg"><img src="${iconUrl('UI_ItemIcon_106')}" onerror="this.style.display='none'" /></div>
          <div style="min-width:0;flex:1;">
            <div style="display:flex;align-items:baseline;gap:6px;">
              <strong id="hubResinCur" style="font-size:24px;font-family:var(--font-mono);line-height:1;">${resinLive ? resinLive.cur : '—'}</strong>
              <span style="font-size:13px;color:var(--text-3);font-family:var(--font-mono);">/ ${resinLive ? resinLive.max : 200}</span>
              <span style="font-size:11.5px;color:var(--text-3);margin-left:auto;">Первородная</span>
            </div>
            <div class="progress" style="margin-top:6px;"><div id="hubResinBar" style="width:${resinPct}%"></div></div>
            <div class="resin-timers">
              <span id="hubResinNext">${resinLive ? (resinLive.fullSecs > 0 ? `+1 через ${fmtDurationRu(resinLive.nextSecs)}` : 'Восстановлена полностью') : 'Требуется вход в HoYoLAB'}</span>
              <span id="hubResinFull" style="color:var(--text-3);">${resinLive && resinLive.fullSecs > 0 ? `${resinLive.max}/${resinLive.max} через ${fmtDurationRu(resinLive.fullSecs)}` : ''}</span>
            </div>
          </div>
        </div>
        <div class="resin-sub-grid">
          <div class="resin-sub-tile" title="Густая смола (из инвентаря игры)">
            <img src="${iconUrl('UI_ItemIcon_211')}" onerror="this.style.display='none'" />
            <div style="min-width:0;"><div class="rs-lbl">Густая</div><div class="rs-val">${hub.resin_condensed} / 5</div></div>
          </div>
          <div class="resin-sub-tile" title="Слабая смола (из инвентаря игры)">
            <img src="${iconUrl('UI_ItemIcon_210')}" onerror="this.style.display='none'" />
            <div style="min-width:0;"><div class="rs-lbl">Слабая</div><div class="rs-val">${hub.resin_fragile}</div></div>
          </div>
          <div class="resin-sub-tile" title="Переходная смола из Чайника (из инвентаря игры)">
            <img src="${iconUrl('UI_ItemIcon_107012')}" onerror="this.style.display='none'" />
            <div style="min-width:0;"><div class="rs-lbl">Переходная</div><div class="rs-val">${hub.resin_transient}</div></div>
          </div>
        </div>
      </div>

      <!-- ENDGAME CARD (Abyss + Theater + Stygian Onslaught) -->
      <div class="card hoyo-card ${lockedCls}" ${lockClick}>
        <div class="kicker">
          <span>Испытания</span>
          ${hlOk ? `<span style="font-size:11px;color:var(--text-3);">HoYoLAB</span>` : `<span class="hoyo-lock-tag">Войти в HoYoLAB</span>`}
        </div>
        <div class="eg-row">
          <div style="min-width:0;">
            <strong style="font-size:13px;">Витая Бездна</strong>
            <div class="sub">${ab ? (ab.unlocked ? `Этаж ${esc(ab.max_floor || '—')} · конец через ${abLeft}` : `Закрыта · конец через ${abLeft}`) : `Конец через ${abLeft}`}</div>
          </div>
          <div class="eg-meta">
            <span class="eg-star">★ ${ab ? ab.total_star : '—'}/36</span>
          </div>
        </div>
        <div class="eg-row">
          <div style="min-width:0;">
            <strong style="font-size:13px;">Театр Воображариум</strong>
            <div class="sub">${th ? (th.cleared ? `Пройден (Акт ${th.max_act}) · конец через ${thLeft}` : `Не пройден · конец через ${thLeft}`) : `Конец через ${thLeft}`}</div>
          </div>
          <div class="eg-meta">
            <span class="eg-star">★ ${th ? th.stars : '—'}</span>
          </div>
        </div>
        <div class="eg-row">
          <div style="min-width:0;">
            <strong style="font-size:13px;">Мрачное нашествие</strong>
            <div class="sub">${onActive
              ? `${on.cleared ? `Сложность ${on.difficulty}${on.best_seconds ? ` · ${on.best_seconds}с` : ''}` : 'Не пройдено'} · конец через ${fmtDurationRu(on.end_time - nowSec)}`
              : (onNextStart > nowSec ? `Активируется через ${fmtDurationRu(onNextStart - nowSec)}` : 'Сейчас не активно')}</div>
          </div>
          <div class="eg-meta">
            <span style="color:${onActive ? 'var(--ok)' : 'var(--text-3)'};font-size:11.5px;">${onActive ? 'Активно' : 'Ожидание'}</span>
          </div>
        </div>
      </div>
    </div>

    <div class="hoyo-grid-2">
      <!-- EXPEDITIONS & DAILY NOTES CARD -->
      <div class="card hoyo-card ${lockedCls}" ${lockClick}>
        <div class="kicker">
          <span>Экспедиции и активности</span>
          ${finishedExps.length > 0
            ? `<span class="dom-today-tag">Собрать: ${finishedExps.length}</span>`
            : (hlOk ? `<span style="font-size:11px;color:var(--text-3);font-family:var(--font-mono);">${exps.length}/${note?.max_expeditions || 5}</span>` : `<span class="hoyo-lock-tag">Войти в HoYoLAB</span>`)}
        </div>
        ${exps.length ? `
          <div class="exp-avatars">
            ${exps.map(e => {
              const done = e.status === 'Finished' || (e.remained_secs - elapsed) <= 0;
              return `<div class="exp-ava ${done ? 'done' : ''}" title="${done ? 'Экспедиция завершена — можно забрать!' : 'Осталось ' + fmtDurationRu(e.remained_secs - elapsed)}"><img src="${esc(e.avatar_icon)}" onerror="this.style.display='none'" /></div>`;
            }).join('')}
            <span style="font-size:12px;color:${finishedExps.length ? 'var(--gold)' : 'var(--text-2)'};margin-left:4px;">
              ${finishedExps.length ? `Завершено и не собрано: ${finishedExps.length}` : (minExpRem > 0 ? `Ближайшая через ${fmtDurationRu(minExpRem)}` : 'Все в пути')}
            </span>
          </div>` : `<div class="sub" style="margin-bottom:8px;">${hlOk ? 'Активных экспедиций нет' : 'Войдите в HoYoLAB, чтобы видеть статус экспедиций'}</div>`}
        <div class="dn-mini-grid">
          <div class="dn-mini">
            <span>Ежедневные поручения</span>
            <strong>${note ? `${note.finished_tasks}/${note.total_tasks} ${note.extra_task_claimed ? '· ✓ Катерина' : '· не забрана'}` : '—'}</strong>
          </div>
          <div class="dn-mini">
            <span>Монеты Чайника</span>
            <strong>${note ? `${grouped(note.current_home_coin)}/${grouped(note.max_home_coin)}${hcRem > 0 ? ` · ${fmtDurationRu(hcRem)}` : ' · полн.'}` : '—'}</strong>
          </div>
          <div class="dn-mini">
            <span>Преобразователь</span>
            <strong style="color:${note?.transformer_ready ? 'var(--gold)' : 'var(--text-1)'};">${note ? (!note.transformer_obtained ? 'Не получен' : (note.transformer_ready ? 'Не использован' : fmtDurationRu(trRem))) : '—'}</strong>
          </div>
          <div class="dn-mini">
            <span>Скидки на боссов</span>
            <strong>${note ? `${note.weekly_discount_left} / ${note.weekly_discount_max}` : '—'}</strong>
          </div>
        </div>
      </div>

      <!-- DAILY CHECK-IN CARD -->
      <div class="card hoyo-card ${ciOk ? '' : 'locked'}" ${ciOk ? '' : `onclick="doOpenHoYoLogin()" title="Нажмите, чтобы войти в HoYoLAB"`}>
        <div class="kicker">
          <span>Ежедневные отметки HoYoLAB</span>
          ${ciOk
            ? `<span style="font-size:11px;color:${ci.is_signed ? 'var(--ok)' : 'var(--gold)'};font-weight:600;">${ci.is_signed ? '✓ Отмечено' : '● Не отмечено'}</span>`
            : `<span class="hoyo-lock-tag">Войти в HoYoLAB</span>`}
        </div>
        ${ci?.strip?.length ? `
          <div class="ci-strip">
            ${ci.strip.map(d => {
              const cls = d.state === 'today_signed' ? 'today-signed'
                : (d.state === 'today_unsigned' ? 'today-unsigned' : d.state);
              const mark = (d.state === 'claimed' || d.state === 'today_signed')
                ? '<span class="ci-day-mark ok">✓</span>'
                : (d.state === 'missed'
                  ? '<span class="ci-day-mark miss">✕</span>'
                  : (d.state === 'today_unsigned' ? '<span class="ci-day-mark wait">!</span>' : ''));
              const isToday = d.state === 'today_signed' || d.state === 'today_unsigned';
              return `
                <div class="ci-day ${cls}" title="День ${d.day}: ${esc(d.name)} ×${d.cnt}">
                  <div class="ci-day-ico">
                    <img src="${esc(d.icon)}" onerror="this.style.display='none'" />
                    ${mark}
                  </div>
                  <span class="ci-day-cnt">×${d.cnt}</span>
                  <span class="ci-day-num" style="${isToday ? 'color:var(--text-1);font-weight:700;' : ''}">${isToday ? 'Сегодня' : `День ${d.day}`}</span>
                </div>`;
            }).join('')}
          </div>` : `
          <div class="ci-box">
            <div class="resin-ico-lg" style="width:38px;height:38px;">✦</div>
            <div style="min-width:0;flex:1;">
              <strong style="font-size:13.5px;">Календарь отметок HoYoLAB</strong>
              <div class="sub">Проверяйте и забирайте ежедневные награды сайта</div>
            </div>
          </div>`}
        <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;margin-bottom:10px;padding:7px 10px;border-radius:8px;background:rgba(255,255,255,0.025);border:1px solid var(--border-subtle);" onclick="event.stopPropagation()">
          <div>
            <div style="font-size:12px;font-weight:600;color:var(--text-1);">Автоотметка</div>
            <div class="sub" style="font-size:10.5px;">При запуске Aaru и в 00:00 UTC+8</div>
          </div>
          <span class="switch ${hub.auto_checkin ? 'on' : ''}" onclick="event.stopPropagation();toggleAutoCheckin(this)"></span>
        </div>
        <div style="display:flex;gap:8px;align-items:center;">
          ${ciOk ? `
            <button class="btn ${ci.is_signed ? '' : 'btn-primary'} btn-sm" style="flex:1;" ${ci.is_signed ? 'disabled' : ''} onclick="event.stopPropagation();doHoYoCheckin()">${ci.is_signed ? '✓ Отмечено сегодня' : 'Отметиться'}</button>
            <button class="btn btn-sm" onclick="event.stopPropagation();openExternalCheckin()">Календарь</button>`
            : `<button class="btn btn-primary btn-sm" style="flex:1;" onclick="event.stopPropagation();doOpenHoYoLogin()">Войти в HoYoLAB</button>`}
        </div>
      </div>
    </div>

    <div class="hub-mini-row">
      <div class="card hub-mini-combined">
        <div class="hub-mini-half" onclick="setPage('achievements')">
          <div class="hub-mini-top">
            <span class="hub-mini-kicker">Достижения</span>
            ${primoHtml(hub.ach_primos_left)}
          </div>
          <div class="hub-mini-main">
            <div class="hub-mini-val">${grouped(hub.ach_done)} <span style="font-size:11.5px;font-weight:500;color:var(--text-3)">/ ${grouped(hub.ach_total)}</span></div>
            <span class="hub-mini-sub" style="font-family:var(--font-mono);">${achPct}%</span>
          </div>
          <div class="progress"><div style="width:${achPct}%"></div></div>
        </div>
        <div class="hub-mini-half" onclick="setPage('planner')">
          <div class="hub-mini-top">
            <span class="hub-mini-kicker">Планировщик</span>
            <span class="hub-mini-sub">→</span>
          </div>
          <div class="hub-mini-main">
            <div class="hub-mini-val">${hub.planner_goal_count}</div>
            <span class="hub-mini-sub">Активных целей</span>
          </div>
        </div>
      </div>
    </div>`;
  if (!hubTimerId) hubTimerId = setInterval(updateHubLiveTimers, 1000);
}

// ==================== CHARACTERS (Materials on Top, Levels-Only Talents, 1-Col 1-4 Substats) ====================
function renderChars() {
  if (!charsData) return;
  const upCount = charsData.upcoming_characters.length + charsData.upcoming_weapons.length;
  const el = document.getElementById('page-characters');
  el.innerHTML = `
    <div class="page-head">
      <div style="display:flex;align-items:center;gap:14px;flex-wrap:wrap;">
        <div class="h1">Герои и оружие</div>
        <div class="seg">
          <button class="seg-btn ${charTab === 'owned' ? 'active' : ''}" onclick="charTab='owned';renderChars()">Персонажи (${charsData.owned.length})</button>
          <button class="seg-btn ${charTab === 'weapons' ? 'active' : ''}" onclick="charTab='weapons';renderChars()">Оружие (${charsData.weapons.length})</button>
          <button class="seg-btn ${charTab === 'upcoming' ? 'active' : ''}" onclick="charTab='upcoming';renderChars()">Beta (${upCount})</button>
        </div>
      </div>
      <div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap;max-width:100%;">
        ${charTab !== 'weapons' ? `
        <div class="weapon-filter" role="group" aria-label="Фильтр по стихии">
          ${ELEM_FILTERS.map(e => `<button class="wf-btn ef-btn ${charElem === e.key ? 'active' : ''}" data-ef="${e.key}" style="--ef-col:${e.color}" title="${e.label}" onclick="toggleElemFilter('${e.key}')">${e.svg}</button>`).join('')}
        </div>` : ''}
        <div class="weapon-filter" role="group" aria-label="Фильтр по типу оружия">
          ${WEAPON_FILTERS.map(w => `<button class="wf-btn ${charWeapon === w.key ? 'active' : ''}" data-wf="${w.key}" title="${w.label}" onclick="toggleWeaponFilter('${w.key}')">${w.svg}</button>`).join('')}
        </div>
        <div class="input-wrap" style="width:180px;">
          <svg class="ico ico-sm" viewBox="0 0 24 24"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>
          <input value="${esc(charQuery)}" placeholder="Поиск..." oninput="charQuery=this.value;renderCharsListOnly()" />
        </div>
      </div>
    </div>
    <div class="roster-split">
      <div class="char-list" id="charListInner"></div>
      <div class="roster-detail" id="charDetailInner"></div>
    </div>`;
  renderCharsListOnly();
}

function renderCharsListOnly() {
  const list = document.getElementById('charListInner');
  const det = document.getElementById('charDetailInner');
  if (!list || !charsData) return;
  const q = normSearch(charQuery.trim());

  if (charTab === 'weapons') {
    const ws = charsData.weapons.filter(w => matchesWeaponFilter(w.weapon_type) && (!q || normSearch(w.name).includes(q)));
    if (!ws.some(w => 'ow-' + w.guid === selCharGuid) && ws.length) selCharGuid = 'ow-' + ws[0].guid;
    list.innerHTML = ws.map(w => `
      <div class="char-item ${selCharGuid === 'ow-' + w.guid ? 'active' : ''}" data-sel="ow-${w.guid}" onclick="selCharGuid='ow-${w.guid}';renderCharsListOnly()">
        <div class="ava r${w.rarity}"><img src="${iconUrl(w.icon)}" onerror="this.style.display='none'" /></div>
        <div style="min-width:0;flex:1;">
          <strong style="display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(w.name)}</strong>
          <div class="sub">Ур. ${w.level} · R${w.refinement}${w.equipped_on ? ' · ' + esc(w.equipped_on) : ''}</div>
        </div>
      </div>`).join('') || `<div class="empty-box">Оружие не найдено</div>`;

    const selW = ws.find(w => 'ow-' + w.guid === selCharGuid);
    if (!selW) { det.innerHTML = ''; return; }
    const wStats = [['Базовая атака', String(selW.attack)]];
    if (selW.sub_stat) wStats.push([selW.sub_stat[0], selW.sub_stat[1]]);
    const viewRef = weaponRefPreview[selW.guid] ?? selW.refinement;
    const prevLvl = weaponLvlPreview[selW.guid] || { level: selW.level, asc: selW.ascension };
    const isLvlMod = prevLvl.level !== selW.level || prevLvl.asc !== selW.ascension;
    const lang = hub?.language || 'ru';
    const cachedBundle = weaponPassiveCache[`${selW.id}:${lang}`];
    det.innerHTML = `
      <div class="card char-hero" style="margin-bottom:16px;">
        <div class="char-hero-main">
          <div class="ava r${selW.rarity}" style="width:60px;height:60px;"><img src="${iconUrl(selW.icon)}" onerror="this.style.display='none'" /></div>
          <div class="char-hero-info">
            <div class="h1">${esc(selW.name)}</div>
            <div style="display:flex;gap:8px;margin-top:7px;flex-wrap:wrap;">
              <span class="pill" style="color:var(--gold)">${selW.rarity}★</span>
              <span class="pill">${esc(selW.weapon_type)}</span>
              <span class="pill">Ур. ${selW.level}/${selW.max_level}</span>
              <span class="pill">Возв. ${selW.ascension}/6</span>
              <span class="pill">Пробуждение R${selW.refinement}</span>
              ${selW.equipped_on ? `<span class="pill">Надето: <strong>${esc(selW.equipped_on)}</strong></span>` : ''}
            </div>
          </div>
        </div>
        <button class="btn btn-primary btn-sm char-hero-btn" onclick="addGoalAndOpen('weapon',${selW.id},'${selW.guid}')">+ В планировщик</button>
      </div>
      <div class="card" style="margin-bottom:16px;">
        <div class="kicker"><span>Характеристики</span><span style="font-size:11px;color:var(--text-3);font-weight:500;text-transform:none;letter-spacing:0;">предпросмотр уровня</span></div>
        <div id="wpStatsGrid">${renderStatsGrid(wStats)}</div>
        <div class="lvl-slider-wrap" style="margin:14px 0 0;">
          <div class="lvl-stars-layer">
            ${STAR_LEVELS.map((st, sIdx) => `<button class="lvl-star-btn ${sIdx < prevLvl.asc ? 'lit' : ''}" id="wp-star-${sIdx}" style="left:${((st - 1) / 89) * 100}%" onclick="onWeaponStarClick('${selW.guid}',${selW.id},${selW.level},${selW.ascension},${sIdx})">★</button>`).join('')}
          </div>
          <div class="lvl-track-box">
            <input type="range" class="pl-range" id="wp-lvl-sl" min="1" max="90" value="${prevLvl.level}" style="background:${rangeBg(prevLvl.level, 1, 90)}" oninput="onWeaponLvlInput('${selW.guid}',${selW.id},${selW.level},${selW.ascension},this.value)" />
            <div class="lvl-ticks">${STAR_LEVELS.map((st, sIdx) => `<span class="lvl-tick ${sIdx < prevLvl.asc ? 'lit' : ''}" id="wp-tick-${sIdx}" style="left:${((st - 1) / 89) * 100}%"></span>`).join('')}</div>
          </div>
          <div class="lvl-readout" id="wp-lvl-read">Уровень <strong>${prevLvl.level}</strong>  ·  возвышение <strong>${prevLvl.asc}/6</strong>${isLvlMod ? ` <button class="btn btn-ghost btn-sm" style="height:22px;padding:0 7px;margin-left:6px;font-size:11px;color:var(--gold);" onclick="resetWeaponLevel('${selW.guid}',${selW.id},${selW.level},${selW.ascension})">Сброс (ур. ${selW.level})</button>` : ''}</div>
        </div>
      </div>
      <div class="card" id="wpPassiveBox">
        ${renderPassiveBoxHtml(selW.guid, selW.id, selW.refinement, viewRef, cachedBundle)}
      </div>`;
    if (isLvlMod) {
      syncWeaponPreviewDom(selW.guid, selW.id, selW.level, selW.ascension);
    }
    if (!cachedBundle) {
      updateWeaponPassiveBox(selW.guid, selW.id, selW.refinement, viewRef);
    }
    return;
  }

  if (charTab === 'upcoming') {
    const ucs = charsData.upcoming_characters.filter(c => (charElem === 'all' || c.element_key === charElem) && matchesWeaponFilter(c.weapon_type) && (!q || normSearch(c.name).includes(q) || normSearch(c.name_en).includes(q)));
    const uws = charsData.upcoming_weapons.filter(w => charElem === 'all' && matchesWeaponFilter(w.weapon_type) && (!q || normSearch(w.name).includes(q)));
    const validUc = ucs.some(c => 'uc-' + c.id === selCharGuid);
    const validUw = uws.some(w => 'uw-' + w.id === selCharGuid);
    if (!validUc && !validUw) {
      if (ucs.length) selCharGuid = 'uc-' + ucs[0].id;
      else if (uws.length) selCharGuid = 'uw-' + uws[0].id;
    }
    list.innerHTML = [
      ...ucs.map(c => `
        <div class="char-item ${selCharGuid === 'uc-' + c.id ? 'active' : ''}" data-sel="uc-${c.id}" onclick="selCharGuid='uc-${c.id}';renderCharsListOnly()">
          <div class="ava r${c.rarity}"><img src="${iconUrl(c.icon)}" onerror="this.style.display='none'" /></div>
          <div style="min-width:0;flex:1;"><strong style="display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(c.name)}</strong><div class="sub">${esc(c.element)} · ${esc(c.weapon_type)}</div></div>
        </div>`),
      ...uws.map(w => `
        <div class="char-item ${selCharGuid === 'uw-' + w.id ? 'active' : ''}" data-sel="uw-${w.id}" onclick="selCharGuid='uw-${w.id}';renderCharsListOnly()">
          <div class="ava r${w.rarity}"><img src="${iconUrl(w.icon)}" onerror="this.style.display='none'" /></div>
          <div style="min-width:0;flex:1;"><strong style="display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(w.name)}</strong><div class="sub">${esc(w.weapon_type)} · ${w.rarity}★</div></div>
        </div>`)
    ].join('') || `<div class="empty-box">Пока ничего нового</div>`;

    const selUc = ucs.find(c => 'uc-' + c.id === selCharGuid);
    const selUw = !selUc ? uws.find(w => 'uw-' + w.id === selCharGuid) : null;
    if (selUc) {
      det.innerHTML = `
        <div class="card char-hero" style="margin-bottom:16px;">
          <div class="char-hero-main">
            <div class="ava r${selUc.rarity}" style="width:60px;height:60px;"><img src="${iconUrl(selUc.icon)}" onerror="this.style.display='none'" /></div>
            <div class="char-hero-info"><div class="h1">${esc(selUc.name)}</div><div style="display:flex;gap:8px;margin-top:6px;flex-wrap:wrap;"><span class="pill" style="color:${elemColor(selUc.element_key)}">${esc(selUc.element)}</span><span class="pill">${esc(selUc.weapon_type)}</span><span class="pill" style="color:var(--gold)">Beta</span></div></div>
          </div>
          <button class="btn btn-primary btn-sm char-hero-btn" onclick="addGoalAndOpen('character',${selUc.id},null)">+ В планировщик</button>
        </div>
        <div class="card" style="margin-bottom:16px;">
          <div class="kicker">Базовые характеристики (90 ур.)</div>
          ${renderStatsGrid(selUc.stats)}
        </div>
        <div class="card">
          <div class="kicker">Материалы для прокачки</div>
          <div class="mat-grid">${selUc.materials.map(renderMatNeedTile).join('')}</div>
        </div>`;
    } else if (selUw) {
      const uwKey = String(selUw.id);
      const viewRef = weaponRefPreview[uwKey] ?? 1;
      const lang = hub?.language || 'ru';
      const fallbackBundle = (selUw.passive_name || selUw.passive_desc)
        ? { name: selUw.passive_name, upgrades: [selUw.passive_desc] }
        : null;
      const cachedBundle = weaponPassiveCache[`${selUw.id}:${lang}`];
      det.innerHTML = `
        <div class="card char-hero" style="margin-bottom:16px;">
          <div class="char-hero-main">
            <div class="ava r${selUw.rarity}" style="width:60px;height:60px;"><img src="${iconUrl(selUw.icon)}" onerror="this.style.display='none'" /></div>
            <div class="char-hero-info"><div class="h1">${esc(selUw.name)}</div><div style="display:flex;gap:8px;margin-top:6px;flex-wrap:wrap;"><span class="pill" style="color:var(--gold)">${selUw.rarity}★</span><span class="pill">${esc(selUw.weapon_type)}</span><span class="pill" style="color:var(--gold)">Beta</span></div></div>
          </div>
          <button class="btn btn-primary btn-sm char-hero-btn" onclick="addGoalAndOpen('weapon',${selUw.id},null)">+ В планировщик</button>
        </div>
        <div class="card" style="margin-bottom:16px;">
          <div class="kicker">Базовые характеристики (90 ур.)</div>
          ${renderStatsGrid(selUw.stats)}
        </div>
        <div class="card" style="margin-bottom:16px;" id="wpPassiveBox">
          ${renderPassiveBoxHtml(uwKey, selUw.id, 1, viewRef, cachedBundle || fallbackBundle, 'uw-')}
        </div>
        <div class="card">
          <div class="kicker">Материалы для прокачки</div>
          <div class="mat-grid">${selUw.materials.map(renderMatNeedTile).join('')}</div>
        </div>`;
      if (!cachedBundle) {
        updateWeaponPassiveBox(uwKey, selUw.id, 1, viewRef, 'uw-');
      }
    } else {
      det.innerHTML = '';
    }
    return;
  }

  const owned = charsData.owned.filter(c => (charElem === 'all' || c.element_key === charElem) && matchesWeaponFilter(c.weapon_type) && (!q || normSearch(c.name).includes(q) || normSearch(c.name_en).includes(q)));
  if (!owned.some(c => c.guid === selCharGuid) && owned.length) selCharGuid = owned[0].guid;

  list.innerHTML = owned.map(c => `
    <div class="char-item ${c.guid === selCharGuid ? 'active' : ''}" data-sel="${c.guid}" onclick="selCharGuid='${c.guid}';renderCharsListOnly()">
      <div class="ava r${c.rarity}"><img src="${iconUrl(c.icon)}" onerror="this.style.display='none'" /></div>
      <div style="min-width:0;flex:1;">
        <strong style="display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(c.name)}</strong>
        <div class="sub">Ур. ${c.level}/${c.max_level} · C${c.constellation} · ${esc(c.element)}</div>
      </div>
    </div>`).join('') || `<div class="empty-box">Персонажи не найдены</div>`;

  const c = owned.find(x => x.guid === selCharGuid);
  if (!c) { det.innerHTML = ''; return; }

  det.innerHTML = `
    <div class="card char-hero" style="margin-bottom:16px;">
      <div class="char-hero-main">
        <div class="ava r${c.rarity}" style="width:62px;height:62px;"><img src="${iconUrl(c.icon)}" onerror="this.style.display='none'" /></div>
        <div class="char-hero-info">
          <div class="h1">${esc(c.name)}</div>
          <div style="display:flex;gap:8px;margin-top:7px;flex-wrap:wrap;">
            <span class="pill" style="color:${elemColor(c.element_key)}">${esc(c.element)}</span>
            <span class="pill">${esc(c.weapon_type)}</span>
            <span class="pill">Ур. ${c.level}/${c.max_level}</span>
            <span class="pill">Возв. ${c.ascension}/${c.max_ascension}</span>
            <span class="pill">C${c.constellation}</span>
            <span class="pill">Дружба ${c.friendship}</span>
          </div>
        </div>
      </div>
      <button class="btn btn-primary btn-sm char-hero-btn" onclick="addGoalAndOpen('character',${c.id},null)">+ В планировщик</button>
    </div>

    <div class="card" style="margin-bottom:16px;">
      <div class="kicker">Материалы для прокачки</div>
      <div class="mat-grid">${c.materials.map(renderMatNeedTile).join('')}</div>
    </div>

    <div class="g-2">
      <div style="display:flex;flex-direction:column;gap:16px;">
        <div class="card">
          <div class="kicker">Характеристики</div>
          ${renderStatsGrid(c.stats)}
        </div>
        ${c.talents.length ? `
        <div class="card">
          <div class="kicker">Таланты</div>
          <div class="g-3">
            ${c.talents.map(t => `<div class="art-card" style="text-align:center;"><div class="sub" style="margin:0;">${esc(t.kind)}</div><strong style="font-family:var(--font-mono);font-size:16px;">Ур. ${t.level + t.extra}${t.extra ? ` (+${t.extra})` : ''}</strong></div>`).join('')}
          </div>
        </div>` : ''}
      </div>

      <div class="card">
        <div class="kicker">Оружие и Артефакты</div>
        ${c.weapon ? `
          <div class="list-row" style="margin-bottom:12px;">
            <div style="display:flex;gap:10px;align-items:center;">
              <div class="ava r${c.weapon.rarity}" style="width:38px;height:38px;"><img src="${iconUrl(c.weapon.icon)}" /></div>
              <div><strong>${esc(c.weapon.name)}</strong><div class="sub">Ур. ${c.weapon.level} · R${c.weapon.refinement} · АТК ${c.weapon.attack}${c.weapon.sub_stat ? ` · ${esc(c.weapon.sub_stat[0])} ${esc(c.weapon.sub_stat[1])}` : ''}</div></div>
            </div>
            <span class="pill" style="color:var(--gold)">${c.weapon.rarity}★</span>
          </div>` : `<div class="list-row" style="margin-bottom:12px;"><span class="sub">Нет оружия</span></div>`}
        <div class="art-grid">
          ${c.artifacts.map(a => a.equipped ? `
            <div class="art-card">
              <div class="art-head">
                <span class="sub" style="margin:0;">${esc(a.slot_name)} · +${a.level}</span>
                <strong style="font-family:var(--font-mono);font-size:12.5px;">${esc(a.main_label)} ${esc(a.main_value)}</strong>
              </div>
              <div class="art-subs">
                ${a.substats.map(([sk, sv]) => `<span class="art-sub">${esc(sk)} +${esc(sv)}</span>`).join('')}
              </div>
            </div>` : `<div class="art-card"><div class="art-head"><span class="sub" style="margin:0;">${esc(a.slot_name)}</span><span class="sub">—</span></div></div>`).join('')}
        </div>
      </div>
    </div>`;
}

function renderMatNeedTile(m) {
  const short = m.needed > 0 && m.owned < m.needed;
  const col = m.needed > 0 ? (short ? 'var(--bad)' : 'var(--ok)') : 'var(--text-2)';
  const label = m.needed > 0 ? `${compact(m.owned)}/${compact(m.needed)}` : compact(m.owned);
  return `
    <div class="mat-tile q${m.rarity}" title="${esc(m.name)}: ${grouped(m.owned)}${m.needed ? ' / ' + grouped(m.needed) : ''}">
      ${m.craftable ? `<span class="mat-craft">+${m.craftable}</span>` : ''}
      <div class="mat-glyph"><img src="${iconUrl(m.icon)}" onerror="this.style.display='none'" /></div>
      <div class="mat-name">${esc(m.name)}</div>
      <div class="mat-count" style="color:${col}">${label}</div>
    </div>`;
}

// ==================== MATERIALS ====================
function renderMats() {
  if (!matsData) return;
  const page = document.getElementById('page-materials');
  page.innerHTML = `
    <div class="page-head">
      <div><div class="h1">Материалы</div><div class="sub">Мора: ${grouped(matsData.mora)} · Предметов: ${matsData.items.length}</div></div>
      <div style="display:flex;gap:10px;align-items:center;flex-wrap:wrap;max-width:100%;">
        <div class="input-wrap" style="width:200px;">
          <svg class="ico ico-sm" viewBox="0 0 24 24"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>
          <input value="${esc(matQuery)}" placeholder="Поиск материала..." oninput="matQuery=this.value;renderMatsGrid()" />
        </div>
        <label style="display:flex;align-items:center;gap:8px;font-size:12.5px;color:var(--text-2);cursor:pointer;">
          <span class="switch ${matOnlyPlan ? 'on' : ''}" onclick="matOnlyPlan=!matOnlyPlan;this.classList.toggle('on',matOnlyPlan);renderMatsGrid()"></span>Только из плана
        </label>
      </div>
    </div>
    <div class="mat-split">
      <div class="mat-scroll"><div class="mat-grid" id="matGridInner"></div></div>
      <div class="mat-detail-pane"><div class="card" id="matDetailInner"></div></div>
    </div>`;
  renderMatsGrid();
}

async function openMatUser(kind, id, upcoming) {
  if (!charsData) charsData = await invoke('get_characters_data');
  charQuery = ''; charElem = 'all'; charWeapon = 'all';
  if (upcoming) {
    charTab = 'upcoming';
    selCharGuid = (kind === 'character' ? 'uc-' : 'uw-') + id;
  } else if (kind === 'character') {
    const owned = charsData.owned.find(c => c.id === id);
    if (owned) { charTab = 'owned'; selCharGuid = owned.guid; }
    else { addGoalAndOpen('character', id, null); return; }
  } else {
    const owned = charsData.weapons.find(w => w.id === id);
    if (owned) { charTab = 'weapons'; selCharGuid = 'ow-' + owned.guid; }
    else { addGoalAndOpen('weapon', id, null); return; }
  }
  await setPage('characters');
}

function renderMatsGrid() {
  const grid = document.getElementById('matGridInner');
  const det = document.getElementById('matDetailInner');
  if (!grid || !matsData) return;
  const q = normSearch(matQuery.trim());
  const list = matsData.items.filter(m => (!matOnlyPlan || m.needed > 0) && (!q || normSearch(m.name).includes(q)));
  if (!list.some(m => m.id === selMatId) && list.length) selMatId = list[0].id;

  grid.innerHTML = list.slice(0, 260).map(m => {
    const short = m.needed > 0 && m.owned < m.needed;
    const col = m.needed > 0 ? (short ? 'var(--bad)' : 'var(--ok)') : 'var(--text-2)';
    const lbl = m.needed > 0 ? `${compact(m.owned)}/${compact(m.needed)}` : compact(m.owned);
    return `
      <div class="mat-tile q${m.rarity} ${m.id === selMatId ? 'active' : ''}" title="${esc(m.name)}: ${grouped(m.owned)}${m.needed ? ' / ' + grouped(m.needed) : ''}" onclick="selMatId=${m.id};renderMatsGrid()">
        ${m.craftable ? `<span class="mat-craft">+${m.craftable}</span>` : ''}
        <div class="mat-glyph"><img src="${iconUrl(m.icon)}" onerror="this.style.display='none'" /></div>
        <div class="mat-name">${esc(m.name)}</div>
        <div class="mat-count" style="color:${col}">${lbl}</div>
      </div>`;
  }).join('') || `<div class="empty-box">Ничего не найдено</div>`;

  const m = list.find(x => x.id === selMatId);
  if (!m) { det.innerHTML = `<div class="sub">Выберите материал</div>`; return; }
  const chars = (m.used_by || []).filter(u => u.kind === 'character');
  const weaps = (m.used_by || []).filter(u => u.kind === 'weapon');
  const renderUserIcons = (arr) => arr.map(u => `
    <div class="used-by-ico r${u.rarity} ${u.owned || u.upcoming ? '' : 'unowned'}" title="${esc(u.name)}${u.upcoming ? ' (Beta)' : (u.owned ? ' (у вас)' : ' (нет на акк.)')}" onclick="openMatUser('${u.kind}',${u.id},${u.upcoming})">
      <img src="${iconUrl(u.icon)}" onerror="this.style.display='none'" />
      ${u.upcoming ? '<span class="used-by-dot"></span>' : ''}
    </div>`).join('');

  det.innerHTML = `
    <div class="kicker">Детали материала</div>
    <div style="display:flex;gap:12px;align-items:center;margin-bottom:12px;">
      <div class="ava r${m.rarity}" style="width:46px;height:46px;"><img src="${iconUrl(m.icon)}" onerror="this.style.display='none'" /></div>
      <div style="min-width:0;">
        <div style="font-size:16px;font-weight:700;overflow-wrap:anywhere;">${esc(m.name)}</div>
        <div class="sub">${esc(m.category)} · ${m.rarity}★</div>
      </div>
    </div>
    <div class="list-row"><span>В наличии</span><strong style="font-family:var(--font-mono)">${grouped(m.owned)}${m.craftable ? ` (+${m.craftable} крафт)` : ''}</strong></div>
    ${m.needed ? `<div class="list-row"><span>Нужно по плану</span><strong style="font-family:var(--font-mono);color:${m.owned < m.needed ? 'var(--bad)' : 'var(--ok)'}">${grouped(m.needed)}</strong></div>` : ''}
    ${m.on_map ? `<button class="btn btn-primary btn-sm" style="width:100%;margin-top:10px;justify-content:center;gap:7px;" onclick="showMaterialOnMap(${m.id})"><svg class="ico ico-sm" viewBox="0 0 24 24"><path d="M21 10c0 7-9 13-9 13s-9-6-9-13a9 9 0 0 1 18 0z"/><circle cx="12" cy="10" r="3"/></svg>Показать на карте</button>` : ''}
    ${chars.length ? `<div style="margin-top:14px;"><div class="kicker" style="margin-bottom:4px;">Персонажи (${chars.length})</div><div class="used-by-grid">${renderUserIcons(chars)}</div></div>` : ''}
    ${weaps.length ? `<div style="margin-top:14px;"><div class="kicker" style="margin-bottom:4px;">Оружие (${weaps.length})</div><div class="used-by-grid">${renderUserIcons(weaps)}</div></div>` : ''}`;
}

// ==================== PLANNER (Combined Level + Ascension Stars on Track) ====================
let plDebounce = null;
function rangeBg(val, min, max) {
  const pct = ((val - min) / (max - min)) * 100;
  return `linear-gradient(90deg, var(--primary) ${pct}%, var(--bg-active) ${pct}%)`;
}
function ascensionFor(level, curAsc) {
  const passed = STAR_LEVELS.filter(s => s < level).length;
  if (STAR_LEVELS.includes(level) && curAsc === passed + 1) return passed + 1;
  return passed;
}
function scheduleGoalSave(idx) {
  clearTimeout(plDebounce);
  plDebounce = setTimeout(async () => {
    const g = plannerData.goals[idx];
    if (!g) return;
    await invoke('planner_update_goal', {
      index: idx,
      level: g.level,
      ascension: g.ascension,
      talents: g.kind === 'character' ? g.talents : null,
    });
    plannerData = await invoke('get_planner_data');
    renderPlannerTotalsOnly();
  }, 180);
}
function syncLevelDom(idx) {
  const g = plannerData.goals[idx];
  const sl = document.getElementById(`pl-lvl-${idx}`);
  if (sl) { sl.value = g.level; sl.style.background = rangeBg(g.level, 1, 90); }
  const rd = document.getElementById(`pl-read-${idx}`);
  if (rd) rd.innerHTML = `Уровень <strong>${g.level}</strong>  ·  возвышение <strong>${g.ascension}/6</strong>`;
  STAR_LEVELS.forEach((_, sIdx) => {
    const lit = sIdx < g.ascension;
    document.getElementById(`pl-star-${idx}-${sIdx}`)?.classList.toggle('lit', lit);
    document.getElementById(`pl-tick-${idx}-${sIdx}`)?.classList.toggle('lit', lit);
  });
}
function onPlLevelInput(idx, val) {
  const g = plannerData.goals[idx];
  g.level = Math.max(1, parseInt(val, 10));
  g.ascension = ascensionFor(g.level, g.ascension);
  syncLevelDom(idx);
  scheduleGoalSave(idx);
}
function onPlStarClick(idx, sIdx) {
  const g = plannerData.goals[idx];
  const num = sIdx + 1;
  if (g.level === STAR_LEVELS[sIdx] && g.ascension === num) g.ascension = num - 1;
  else { g.level = STAR_LEVELS[sIdx]; g.ascension = num; }
  syncLevelDom(idx);
  scheduleGoalSave(idx);
}
function onPlTalentInput(idx, slot, val) {
  const g = plannerData.goals[idx];
  g.talents[slot] = parseInt(val, 10);
  const sl = document.getElementById(`pl-tal-${idx}-${slot}`);
  if (sl) sl.style.background = rangeBg(g.talents[slot], 1, 10);
  const lb = document.getElementById(`pl-tal-val-${idx}-${slot}`);
  if (lb) lb.textContent = 'Ур. ' + g.talents[slot];
  scheduleGoalSave(idx);
}
async function addGoalAndOpen(kind, id, guid) {
  await invoke('planner_add_goal', { kind, id, guid });
  hub = await invoke('get_hub_snapshot');
  showToast('Добавлено в планировщик', 'ok');
  await setPage('planner');
}
async function removeGoal(idx) {
  await invoke('planner_remove_goal', { index: idx });
  plannerData = await invoke('get_planner_data');
  hub = await invoke('get_hub_snapshot');
  renderPlanner();
}
async function togglePlFlags(which) {
  const om = which === 'missing' ? !plannerData.only_missing : plannerData.only_missing;
  const pm = which === 'percent' ? !plannerData.percent_mode : plannerData.percent_mode;
  await invoke('planner_set_flags', { onlyMissing: om, percentMode: pm });
  plannerData = await invoke('get_planner_data');
  renderPlanner();
}
function toggleOverlayPopup() {
  const el = document.getElementById('pop-overlay');
  el.classList.toggle('open');
  if (el.classList.contains('open') && plannerData) {
    el.innerHTML = `
      <div class="kicker" style="margin-bottom:10px;"><span>Плавающее окно · План</span><span style="cursor:pointer;" onclick="toggleOverlayPopup()">✕</span></div>
      ${plannerData.totals.slice(0, 6).map(m => `
        <div style="display:flex;justify-content:space-between;font-size:12.5px;margin-bottom:6px;">
          <span style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(m.name)}</span>
          <strong style="font-family:var(--font-mono);color:${m.missing ? 'var(--bad)' : 'var(--ok)'};flex-shrink:0;">${m.percent != null ? m.percent + '%' : `${compact(m.owned)}/${compact(m.needed)}`}</strong>
        </div>`).join('') || `<div class="sub">Всё собрано</div>`}`;
  }
}

function filterPlannerPicker(kind, query) {
  if (!plannerData) return;
  const q = normSearch((query || '').trim());
  const list = kind === 'c' ? plannerData.character_picker : plannerData.weapon_picker;
  const filtered = list.filter(e => !q || normSearch(e.name).includes(q) || normSearch(e.subtitle).includes(q));
  const box = document.getElementById(kind === 'c' ? 'pl-pick-c-list' : 'pl-pick-w-list');
  if (!box) return;
  box.innerHTML = filtered.slice(0, 120).map(e => {
    const tag = e.upcoming ? 'Beta' : (e.owned ? 'у вас' : 'нет');
    const col = e.upcoming ? 'var(--gold)' : (e.owned ? 'var(--ok)' : 'var(--text-4)');
    const arg = kind === 'c' ? `'character',${e.id},null` : `'weapon',${e.id},${e.guid ? `'${e.guid}'` : 'null'}`;
    return `<button class="dd-item" onclick="closeDD();addGoalAndOpen(${arg})"><span><strong>${esc(e.name)}</strong> · ${esc(e.subtitle)}</span><span style="color:${col};flex-shrink:0;font-size:11px;">${tag}</span></button>`;
  }).join('') || `<div class="sub" style="padding:8px 10px;">Ничего не найдено</div>`;
}

function renderPlanner() {
  if (!plannerData) return;
  const p = plannerData;
  document.getElementById('page-planner').innerHTML = `
    <div class="page-head">
      <div style="display:flex;align-items:center;gap:10px;flex-wrap:wrap;">
        <div class="h1">Планировщик</div>
        <div class="dd-anchor">
          <button class="btn btn-primary btn-sm" onclick="event.stopPropagation();toggleDD('dd-pl-c');setTimeout(()=>document.getElementById('pl-pick-c-in')?.focus(),20)">+ Персонаж</button>
          <div class="dropdown left" id="dd-pl-c" style="top:38px;width:300px;" onclick="event.stopPropagation()">
            <input class="dd-search" id="pl-pick-c-in" placeholder="Поиск персонажа (включая Beta)..." oninput="filterPlannerPicker('c',this.value)" />
            <div id="pl-pick-c-list"></div>
          </div>
        </div>
        <div class="dd-anchor">
          <button class="btn btn-sm" onclick="event.stopPropagation();toggleDD('dd-pl-w');setTimeout(()=>document.getElementById('pl-pick-w-in')?.focus(),20)">+ Оружие</button>
          <div class="dropdown left" id="dd-pl-w" style="top:38px;width:300px;" onclick="event.stopPropagation()">
            <input class="dd-search" id="pl-pick-w-in" placeholder="Поиск оружия (включая Beta)..." oninput="filterPlannerPicker('w',this.value)" />
            <div id="pl-pick-w-list"></div>
          </div>
        </div>
      </div>
      <div style="display:flex;gap:12px;align-items:center;flex-wrap:wrap;">
        <label style="display:flex;align-items:center;gap:8px;font-size:12.5px;color:var(--text-2);cursor:pointer;" onclick="togglePlFlags('missing')">
          <span class="chk ${p.only_missing ? 'on' : ''}">${p.only_missing ? '<svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="20 6 9 17 4 12"/></svg>' : ''}</span>Только недостающее
        </label>
        <label style="display:flex;align-items:center;gap:8px;font-size:12.5px;color:var(--text-2);cursor:pointer;" onclick="togglePlFlags('percent')">
          <span class="chk ${p.percent_mode ? 'on' : ''}">${p.percent_mode ? '<svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="20 6 9 17 4 12"/></svg>' : ''}</span>Проценты для составных
        </label>
        <button class="btn btn-sm" onclick="toggleOverlayPopup()">Плавающее окно</button>
      </div>
    </div>
    <div class="planner-split">
      <div style="display:flex;flex-direction:column;gap:14px;min-width:0;">
        ${p.goals.map((g, idx) => `
          <div class="card">
            <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:12px;margin-bottom:12px;">
              <div style="display:flex;gap:12px;align-items:center;">
                <div class="ava r${g.rarity}" style="width:48px;height:48px;"><img src="${iconUrl(g.icon)}" onerror="this.style.display='none'" /></div>
                <div>
                  <div style="display:flex;align-items:center;gap:8px;"><strong>${esc(g.name)}</strong>${g.upcoming ? `<span class="pill" style="height:22px;color:var(--gold)">Beta</span>` : ''}</div>
                  <div class="sub">${esc(g.now_text)}</div>
                </div>
              </div>
              <button class="btn btn-ghost btn-sm btn-icon" onclick="removeGoal(${idx})">✕</button>
            </div>
            <div class="lvl-slider-wrap">
              <div class="lvl-stars-layer">
                ${STAR_LEVELS.map((st, sIdx) => `<button class="lvl-star-btn ${sIdx < g.ascension ? 'lit' : ''}" id="pl-star-${idx}-${sIdx}" style="left:${((st - 1) / 89) * 100}%" onclick="onPlStarClick(${idx},${sIdx})">★</button>`).join('')}
              </div>
              <div class="lvl-track-box">
                <input type="range" class="pl-range" id="pl-lvl-${idx}" min="1" max="90" value="${g.level}" style="background:${rangeBg(g.level, 1, 90)}" oninput="onPlLevelInput(${idx}, this.value)" />
                <div class="lvl-ticks">${STAR_LEVELS.map((st, sIdx) => `<span class="lvl-tick ${sIdx < g.ascension ? 'lit' : ''}" id="pl-tick-${idx}-${sIdx}" style="left:${((st - 1) / 89) * 100}%"></span>`).join('')}</div>
              </div>
              <div class="lvl-readout" id="pl-read-${idx}">Уровень <strong>${g.level}</strong>  ·  возвышение <strong>${g.ascension}/6</strong></div>
            </div>
            ${g.kind === 'character' ? `
              <div class="pl-ctrl-row"><span>Атака</span><input type="range" class="pl-range" id="pl-tal-${idx}-0" min="1" max="10" value="${g.talents[0]}" style="background:${rangeBg(g.talents[0], 1, 10)}" oninput="onPlTalentInput(${idx},0,this.value)" /><strong id="pl-tal-val-${idx}-0" style="font-family:var(--font-mono);text-align:right;">Ур. ${g.talents[0]}</strong></div>
              <div class="pl-ctrl-row"><span>Навык</span><input type="range" class="pl-range" id="pl-tal-${idx}-1" min="1" max="10" value="${g.talents[1]}" style="background:${rangeBg(g.talents[1], 1, 10)}" oninput="onPlTalentInput(${idx},1,this.value)" /><strong id="pl-tal-val-${idx}-1" style="font-family:var(--font-mono);text-align:right;">Ур. ${g.talents[1]}</strong></div>
              <div class="pl-ctrl-row" style="margin-bottom:12px;"><span>Взрыв</span><input type="range" class="pl-range" id="pl-tal-${idx}-2" min="1" max="10" value="${g.talents[2]}" style="background:${rangeBg(g.talents[2], 1, 10)}" oninput="onPlTalentInput(${idx},2,this.value)" /><strong id="pl-tal-val-${idx}-2" style="font-family:var(--font-mono);text-align:right;">Ур. ${g.talents[2]}</strong></div>
            ` : ''}
            <div class="acc open">
              <button class="acc-head" onclick="this.parentElement.classList.toggle('open')"><span>Что нужно</span><span style="font-family:var(--font-mono);font-size:11.5px;color:var(--text-3);">${g.exp ? grouped(g.exp) + ' exp' : ''} ▾</span></button>
              <div class="acc-body">
                <div class="mat-grid" style="grid-template-columns:repeat(auto-fill, minmax(84px, 1fr));">
                  ${g.needs.map(n => `<div class="mat-tile q${n.rarity}" title="${esc(n.name)}: ${grouped(n.owned)} / ${grouped(n.needed)}"><div class="mat-glyph"><img src="${iconUrl(n.icon)}" onerror="this.style.display='none'" /></div><div class="mat-name">${esc(n.name)}</div><div class="mat-count" style="color:${n.ok ? 'var(--ok)' : 'var(--bad)'}">${n.percent != null ? n.percent + '%' : `${compact(n.owned)}/${compact(n.needed)}`}</div></div>`).join('')}
                </div>
              </div>
            </div>
          </div>`).join('') || `<div class="empty-box">Добавьте персонажа или оружие для планирования прокачки.</div>`}
      </div>
      <div style="display:flex;flex-direction:column;gap:14px;" id="plannerTotalsInner"></div>
    </div>`;
  filterPlannerPicker('c', '');
  filterPlannerPicker('w', '');
  renderPlannerTotalsOnly();
}

let selPlannerTotalMatId = null;

function selectPlannerTotalMat(id) {
  selPlannerTotalMatId = selPlannerTotalMatId === id ? null : id;
  renderPlannerTotalsOnly();
}

async function showMaterialOnMap(itemId) {
  let target = null;
  try {
    target = await invoke('locate_material_on_map', { itemId });
  } catch (e) {
    showToast('Не удалось найти материал на карте: ' + e, 'bad');
    return;
  }
  if (!target || !target.label_ids || !target.label_ids.length) {
    showToast('Этот материал не отмечен на карте (крафт / магазин / событие)', 'info');
    return;
  }

  // Clear all active markers & route/site state; keep `showTeleports` completely untouched.
  mapState.activeMap = target.map_id;
  mapState.selectedLabels = new Set(target.label_ids);
  mapState.focusedDomainId = target.focus_point ? target.focus_point.id : null;
  mapState.activeShortcut = null;
  mapState.activeSiteId = null;
  mapState.activeFloorId = 0;
  mapState.routeMode = false;
  mapState.routeData = null;
  mapState.routeStageIdx = 0;
  mapState.viewInitializedFor = target.map_id;
  closeMapPopover();

  // Switch to Map tab and load map definition + points
  await setPage('map');
  if (!mapData || mapData.active_map !== target.map_id) {
    const fresh = await invoke('get_map_data', { mapId: target.map_id });
    lastJson.map = hashData(fresh);
    mapData = fresh;
    renderMap();
  } else {
    renderMapSidebarBody();
    renderMapQuickStrip();
    syncOverlayLabelsState();
  }
  await fetchMapPoints();

  const def = getMapDef();
  if (target.focus_point && def) {
    const fp = target.focus_point;
    const canvas = document.getElementById('mapCanvas');
    const rect = canvas ? canvas.getBoundingClientRect() : { width: 1200, height: 700 };
    const scale = MAP_MAX_SCALE;
    mapState.scale = scale;
    // Place the domain marker clearly to the LEFT of its popover inside the visible map area
    const dockW = mapState.dockCollapsed ? 52 : 340;
    const visW = Math.max(420, rect.width - dockW);
    const pinSx = dockW + Math.max(70, Math.min(visW * 0.32, visW - 370));
    const pinSy = rect.height * 0.5;
    mapState.centerX = (def.origin[0] + fp.x) - (pinSx - rect.width / 2) / scale;
    mapState.centerY = def.origin[1] + fp.y;
    syncZoomSlider();
    scheduleMapDraw();
    const labelText = fp.subtitle ? `${fp.name} (${fp.subtitle})` : fp.name;
    showToast(`Подземелье: ${labelText}`, 'info');
    const pt = mapState.points.find(p => p.id === fp.id);
    if (pt) {
      openMapPopover(pt, pinSx, pinSy);
    }
  } else {
    fitMapToView();
  }
}

function renderPlannerTotalsOnly() {
  const el = document.getElementById('plannerTotalsInner');
  if (!el || !plannerData) return;
  const p = plannerData;
  const selMat = selPlannerTotalMatId != null ? p.totals.find(m => m.id === selPlannerTotalMatId) : null;
  if (selPlannerTotalMatId != null && !selMat) selPlannerTotalMatId = null;
  el.innerHTML = `
    <div class="card">
      <div class="kicker">Опыт</div>
      <div class="list-row"><div><strong>Опыт персонажей</strong><div class="sub">Книг в наличии: ${grouped(p.char_exp_have)}</div></div><strong style="font-family:var(--font-mono);color:${p.char_exp_have >= p.char_exp_need ? 'var(--ok)' : 'var(--bad)'}">${grouped(p.char_exp_need)}</strong></div>
      <div class="list-row"><div><strong>Опыт оружия</strong><div class="sub">Руды в наличии: ${grouped(p.weapon_exp_have)}</div></div><strong style="font-family:var(--font-mono);color:${p.weapon_exp_have >= p.weapon_exp_need ? 'var(--ok)' : 'var(--bad)'}">${grouped(p.weapon_exp_need)}</strong></div>
    </div>
    <div class="card">
      <div class="kicker"><span>Всего нужно</span><span>${p.percent_mode ? 'режим %' : 'по тирам'}</span></div>
      ${selMat ? `
        <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;padding:9px 11px;margin-bottom:10px;border-radius:10px;background:rgba(255,255,255,0.04);border:1px solid var(--border-strong);">
          <div style="display:flex;align-items:center;gap:9px;min-width:0;">
            <div class="ava r${selMat.rarity}" style="width:32px;height:32px;flex-shrink:0;"><img src="${iconUrl(selMat.icon)}" onerror="this.style.display='none'" /></div>
            <div style="min-width:0;">
              <div style="font-size:12.5px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(selMat.name)}</div>
              <div class="sub" style="font-size:11px;font-family:var(--font-mono);">${grouped(selMat.owned)} / ${grouped(selMat.needed)}</div>
            </div>
          </div>
          <div style="display:flex;align-items:center;gap:6px;flex-shrink:0;">
            ${selMat.on_map
              ? `<button class="btn btn-primary btn-sm" style="gap:5px;" onclick="showMaterialOnMap(${selMat.id})"><svg class="ico ico-sm" viewBox="0 0 24 24"><path d="M21 10c0 7-9 13-9 13s-9-6-9-13a9 9 0 0 1 18 0z"/><circle cx="12" cy="10" r="3"/></svg>Показать на карте</button>`
              : `<span class="sub" style="font-size:11px;">Нет на карте</span>`}
            <button class="btn btn-ghost btn-sm btn-icon" onclick="selectPlannerTotalMat(${selMat.id})">✕</button>
          </div>
        </div>` : ''}
      <div class="mat-grid" style="grid-template-columns:repeat(auto-fill, minmax(88px, 1fr));">
        ${p.totals.map(m => `<div class="mat-tile q${m.rarity} ${m.id === selPlannerTotalMatId ? 'active' : ''}" style="cursor:pointer;" title="${esc(m.name)}: ${grouped(m.owned)} / ${grouped(m.needed)}" onclick="selectPlannerTotalMat(${m.id})"><div class="mat-glyph"><img src="${iconUrl(m.icon)}" onerror="this.style.display='none'" /></div><div class="mat-name">${esc(m.name)}</div><div class="mat-count" style="color:${m.missing ? 'var(--bad)' : 'var(--ok)'}">${m.percent != null ? m.percent + '%' : `${compact(m.owned)}/${compact(m.needed)}`}</div></div>`).join('') || `<div class="sub">Всё собрано</div>`}
      </div>
    </div>`;
}

// ==================== ACHIEVEMENTS ====================
const ROMAN = ['I', 'II', 'III', 'IV', 'V'];

function renderAch() {
  if (!achData) return;
  const left = achData.total_count - achData.done_count;
  const primosLeft = achData.total_primos - achData.done_primos;
  const visibleCats = achOnlyUnfinished
    ? achData.categories.filter(c => c.done < c.total)
    : achData.categories;
  if (visibleCats.length && !visibleCats.some(c => c.index === selAchCat)) {
    selAchCat = visibleCats[0].index;
  }

  document.getElementById('page-achievements').innerHTML = `
    <div class="page-head">
      <div style="display:flex;align-items:center;gap:12px;flex-wrap:wrap;">
        <div class="h1">Достижения</div>
        <span class="pill"><strong>${grouped(left)} осталось</strong> · ${primoHtml(primosLeft)}</span>
      </div>
      <div style="display:flex;gap:10px;align-items:center;flex-wrap:wrap;max-width:100%;">
        <div class="input-wrap" style="width:170px;"><input value="${esc(achQuery)}" placeholder="Поиск..." oninput="achQuery=this.value;renderAchListOnly()" /></div>
        <select class="select" onchange="achVer=this.value;renderAchListOnly()">
          <option value="all" ${achVer==='all'?'selected':''}>Все версии</option>
          ${achData.versions.slice().reverse().map(v => `<option value="${esc(v)}" ${achVer===v?'selected':''}>${esc(v)}</option>`).join('')}
        </select>
        <label style="display:flex;align-items:center;gap:7px;font-size:12.5px;color:var(--text-2);cursor:pointer;"><span class="switch ${achOnlyUnfinished?'on':''}" onclick="toggleAchUnfinished()"></span>Незавершённые</label>
        <button class="btn btn-sm" ${hub?.can_sync_ach ? '' : 'disabled'} onclick="doSyncAch()">Синхр. из игры</button>
      </div>
    </div>
    <div class="roster-split">
      <div class="char-list" id="achCatList">
        ${visibleCats.map(c => `
          <div class="char-item ${c.index === selAchCat ? 'active' : ''}" data-ach-cat="${c.index}" onclick="selectAchCat(${c.index})">
            <div style="min-width:0;flex:1;">
              <strong style="display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(c.name)}</strong>
              <div class="sub" style="display:flex;align-items:center;gap:6px;">${c.done}/${c.total} · ${primoHtml(c.primos_left)}</div>
            </div>
          </div>`).join('') || `<div class="empty-box">Все категории завершены</div>`}
      </div>
      <div class="roster-detail" id="achListPane"></div>
    </div>`;
  renderAchListOnly();
}

function toggleAchUnfinished() {
  achOnlyUnfinished = !achOnlyUnfinished;
  const catScroll = document.getElementById('achCatList')?.scrollTop || 0;
  renderAch();
  const cEl = document.getElementById('achCatList');
  if (cEl) cEl.scrollTop = catScroll;
}

function selectAchCat(idx) {
  selAchCat = idx;
  document.querySelectorAll('#achCatList .char-item').forEach(el => {
    el.classList.toggle('active', Number(el.dataset.achCat) === idx);
  });
  renderAchListOnly();
  const pane = document.getElementById('achListPane');
  if (pane) pane.scrollTop = 0;
}

function renderAchListOnly() {
  const pane = document.getElementById('achListPane');
  if (!pane || !achData) return;
  const cat = achData.categories[selAchCat] || achData.categories[0];
  const q = normSearch(achQuery.trim());
  const rawGroups = (cat?.groups && cat.groups.length)
    ? cat.groups
    : (cat?.items || []).map(a => [a]);

  const matchItem = (a) =>
    (!achOnlyUnfinished || !a.done) &&
    (achVer === 'all' || a.ver === achVer) &&
    (!q || normSearch(a.name).includes(q) || normSearch(a.desc).includes(q));

  const visibleGroups = rawGroups
    .map(g => ({ all: g, shown: g.filter(matchItem) }))
    .filter(g => g.shown.length > 0);
  const shownCount = visibleGroups.reduce((s, g) => s + g.shown.length, 0);

  pane.innerHTML = `<div class="card">
    <div class="kicker">${esc(cat?.name || '')} · Показано ${shownCount}</div>
    ${visibleGroups.slice(0, 120).map(({ all, shown }) => {
      if (all.length === 1) {
        const a = shown[0];
        return `
          <div class="list-row">
            <div style="display:flex;gap:12px;align-items:flex-start;">
              <span class="chk ${a.done ? 'on' : ''}" onclick="doToggleAch(${a.id})">${a.done ? '<svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="20 6 9 17 4 12"/></svg>' : ''}</span>
              <div><strong>${esc(a.name)}</strong><div class="sub">${esc(a.desc)} · v${esc(a.ver)}</div></div>
            </div>
            ${primoHtml(a.reward)}
          </div>`;
      }
      const doneInGroup = all.filter(x => x.done).length;
      const totalReward = all.filter(x => !x.done).reduce((s, x) => s + x.reward, 0);
      return `
        <div class="ach-group">
          <div class="ach-group-hd">
            <div style="display:flex;align-items:center;gap:8px;min-width:0;">
              <strong style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(all[0].name)}</strong>
              <span class="pill" style="min-height:22px;padding:1px 8px;font-size:11px;">${doneInGroup}/${all.length}</span>
            </div>
            ${totalReward ? primoHtml(totalReward) : `<span style="font-size:11.5px;color:var(--ok);font-weight:600;">Выполнено</span>`}
          </div>
          ${shown.map(a => {
            const tierIdx = all.findIndex(x => x.id === a.id);
            return `
              <div class="ach-tier-row">
                <div style="display:flex;gap:10px;align-items:flex-start;min-width:0;">
                  <span class="chk ${a.done ? 'on' : ''}" onclick="doToggleAch(${a.id})">${a.done ? '<svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="20 6 9 17 4 12"/></svg>' : ''}</span>
                  <span class="ach-tier-num">${ROMAN[tierIdx] || (tierIdx + 1)}</span>
                  <div style="min-width:0;"><div style="color:${a.done ? 'var(--text-3)' : 'var(--text-1)'};">${esc(a.desc)}</div><div class="sub">v${esc(a.ver)}</div></div>
                </div>
                ${primoHtml(a.reward)}
              </div>`;
          }).join('')}
        </div>`;
    }).join('') || `<div class="sub">Нет достижений по текущему фильтру</div>`}
  </div>`;
}

async function doToggleAch(id) {
  await invoke('toggle_achievement', { id });
  achData = await invoke('get_achievements_data');
  lastJson.achievements = hashData(achData);
  const catScroll = document.getElementById('achCatList')?.scrollTop || 0;
  const listScroll = document.getElementById('achListPane')?.scrollTop || 0;
  renderAch();
  const cEl = document.getElementById('achCatList');
  const lEl = document.getElementById('achListPane');
  if (cEl) cEl.scrollTop = catScroll;
  if (lEl) lEl.scrollTop = listScroll;
}
async function doSyncAch() {
  try {
    const n = await invoke('sync_achievements');
    showToast(`Синхронизировано ${n} достижений`, 'ok');
    await refreshAll();
  } catch (e) { showToast('Ошибка синхронизации: ' + e, 'bad'); }
}

// ==================== INTERACTIVE MAP (HoYoLAB UX in Obsidian) ====================
const TELEPORT_LABELS = [2, 3, 154];
// Allowed groups in Route Mode: Local Specialties (10), Enemies (50), Inventory/Materials (60), Ores (11), Animals (273)
const ROUTE_ALLOWED_GROUPS = new Set([10, 50, 60, 11, 273]);
const MAP_MIN_SCALE = 0.04;
const MAP_MAX_SCALE = 1.6;

const mapState = {
  activeMap: 2, // WORLD = Teyvat
  dockCollapsed: false,
  regionMenuOpen: false,
  activeRail: 'materials', // 'materials' or group.id
  search: '',
  selectedLabels: new Set(),
  activeShortcut: null, // 'character:id' | 'weapon:id' | null
  showTeleports: true,
  hideCollected: false,
  showSiteEntrances: true,
  showRegions: true,
  focusedDomainId: null,
  floorMode: 'all', // 'all' | 'surface' | 'underground'
  activeSiteId: null, // atlas Site.id when inside a multi-level underground map
  activeFloorId: 0, // 0 = surface (G), or Floor.id
  settingsOpen: false,
  recordingHotkey: false,
  overlayHotkey: localStorage.getItem('aaru_overlay_hotkey') || 'CapsLock',
  routeMode: false,
  routeUseTeleports: true,
  routeShowAllStages: true,
  routeData: null, // MapRouteDto | null
  routeStageIdx: 0,
  routeBuilding: false,
  centerX: 0,
  centerY: 0,
  scale: 0.14,
  viewInitializedFor: null,
  points: [], // MapPointDto[]
  pointsVersion: 0,
  clusterCacheKey: '',
  clusterCache: [],
  renderedHits: [], // { sx, sy, r, label, count, point, points }
  renderedSites: [], // { sx, sy, r, site }
  popoverPoint: null,
  rafId: null,
};

const mapTileCache = new Map();
const mapMiconCache = new Map();
const mapFloorImgCache = new Map();

function getFloorImage(mapId, floorId) {
  const key = `${mapId}:${floorId}`;
  let entry = mapFloorImgCache.get(key);
  if (entry) return entry;
  const img = new Image();
  entry = { img, status: 'loading' };
  img.onload = () => {
    entry.status = 'ok';
    scheduleMapDraw();
  };
  img.onerror = () => {
    entry.status = 'err';
  };
  img.src = `http://aaru-floor.localhost/${mapId}/${floorId}.png`;
  mapFloorImgCache.set(key, entry);
  return entry;
}

function getActiveSite() {
  const def = getMapDef();
  if (!def || !def.sites || mapState.activeSiteId == null) return null;
  return def.sites.find(s => s.id === mapState.activeSiteId) || null;
}

function getWorldClusterCell(scale) {
  // Discrete world-space grid buckets so panning NEVER splits/merges/flickers clusters!
  if (scale >= 0.36) return 0;
  if (scale >= 0.22) return 140;
  if (scale >= 0.12) return 280;
  return 540;
}

function getWorldClusters(scale) {
  const cell = getWorldClusterCell(scale);
  const key = `${mapState.pointsVersion}:${mapState.hideCollected ? 1 : 0}:${mapState.focusedDomainId ?? ''}:${cell}`;
  if (mapState.clusterCacheKey === key) return mapState.clusterCache;

  const out = [];
  if (cell === 0) {
    for (const pt of mapState.points) {
      if (mapState.hideCollected && pt.collected) continue;
      if (mapState.focusedDomainId != null && pt.label === 154 && pt.id !== mapState.focusedDomainId) continue;
      out.push({ wx: pt.x, wy: pt.y, label: pt.label, count: 1, point: pt, points: [pt] });
    }
  } else {
    const buckets = new Map();
    for (const pt of mapState.points) {
      if (mapState.hideCollected && pt.collected) continue;
      if (mapState.focusedDomainId != null && pt.label === 154) {
        if (pt.id !== mapState.focusedDomainId) continue;
        out.push({ wx: pt.x, wy: pt.y, label: pt.label, count: 1, point: pt, points: [pt] });
        continue;
      }
      const gx = Math.floor(pt.x / cell);
      const gy = Math.floor(pt.y / cell);
      const bk = `${pt.label}:${gx}:${gy}`;
      let b = buckets.get(bk);
      if (!b) {
        b = { label: pt.label, sx: 0, sy: 0, items: [] };
        buckets.set(bk, b);
      }
      b.sx += pt.x;
      b.sy += pt.y;
      b.items.push(pt);
    }
    for (const b of buckets.values()) {
      const n = b.items.length;
      out.push({
        wx: b.sx / n,
        wy: b.sy / n,
        label: b.label,
        count: n,
        point: b.items[0],
        points: b.items,
      });
    }
  }

  // Draw teleports first so selected resource markers sit cleanly on top
  out.sort((a, b) => {
    const aTp = TELEPORT_LABELS.includes(a.label) ? 0 : 1;
    const bTp = TELEPORT_LABELS.includes(b.label) ? 0 : 1;
    return aTp - bTp;
  });

  mapState.clusterCacheKey = key;
  mapState.clusterCache = out;
  return out;
}

function miconUrl(labelId) {
  return `http://aaru-micon.localhost/${labelId}.webp`;
}

function getMapDef() {
  if (!mapData || !mapData.maps) return null;
  return mapData.maps.find(m => m.id === mapData.active_map) || mapData.maps[0] || null;
}

function getMapLabelMeta(labelId) {
  if (!mapData || !mapData.groups) return null;
  for (const g of mapData.groups) {
    for (const it of g.items) {
      if (it.id === labelId) return it;
    }
  }
  return null;
}

function getEffectiveLabelIds() {
  const s = new Set(mapState.selectedLabels);
  if (mapState.showTeleports) {
    for (const id of TELEPORT_LABELS) {
      if (getMapLabelMeta(id)) s.add(id);
    }
  }
  return Array.from(s);
}

function getTileImage(mapDef, level, tx, ty) {
  const key = `${mapDef.id}/${mapDef.version}/${level}/${tx}/${ty}`;
  let entry = mapTileCache.get(key);
  if (entry) {
    // Refresh LRU order
    mapTileCache.delete(key);
    mapTileCache.set(key, entry);
    return entry;
  }
  const img = new Image();
  entry = { img, status: 'loading' };
  img.onload = () => {
    entry.status = 'ok';
    scheduleMapDraw();
  };
  img.onerror = () => {
    entry.status = 'err';
  };
  img.src = `http://aaru-tile.localhost/${mapDef.id}/${encodeURIComponent(mapDef.version)}/${level}/${tx}/${ty}.webp`;
  mapTileCache.set(key, entry);
  if (mapTileCache.size > 280) {
    const oldest = mapTileCache.keys().next().value;
    mapTileCache.delete(oldest);
  }
  return entry;
}

function getMiconImage(labelId) {
  let entry = mapMiconCache.get(labelId);
  if (entry) return entry;
  const img = new Image();
  entry = { img, status: 'loading' };
  img.onload = () => {
    entry.status = 'ok';
    scheduleMapDraw();
  };
  img.onerror = () => {
    entry.status = 'err';
  };
  img.src = miconUrl(labelId);
  mapMiconCache.set(labelId, entry);
  return entry;
}

async function fetchMapPoints() {
  if (!mapData) return;
  const ids = getEffectiveLabelIds();
  if (!ids.length) {
    mapState.points = [];
    mapState.pointsVersion++;
    scheduleMapDraw();
    return;
  }
  const effectiveFloorMode = mapState.activeSiteId != null
    ? (mapState.activeFloorId === 0 ? 'surface' : `floor:${mapState.activeFloorId}`)
    : mapState.floorMode;
  mapState.points = await invoke('get_map_points', {
    mapId: mapData.active_map,
    labelIds: ids,
    floorMode: effectiveFloorMode,
  });
  mapState.pointsVersion++;
  scheduleMapDraw();
}

function scheduleMapDraw() {
  if (mapState.rafId != null) return;
  mapState.rafId = requestAnimationFrame(() => {
    mapState.rafId = null;
    drawMapCanvas();
  });
}

function syncZoomSlider() {
  const sl = document.getElementById('mapZoomSlider');
  const pct = document.getElementById('mapZoomPct');
  const norm = (Math.log(mapState.scale) - Math.log(MAP_MIN_SCALE)) / (Math.log(MAP_MAX_SCALE) - Math.log(MAP_MIN_SCALE));
  if (sl) sl.value = String(Math.round(Math.max(0, Math.min(1, norm)) * 100));
  if (pct) pct.textContent = `${Math.round(mapState.scale * 100)}%`;
}

function setMapZoom(nextScale, anchorSx = null, anchorSy = null) {
  const canvas = document.getElementById('mapCanvas');
  const clamped = Math.max(MAP_MIN_SCALE, Math.min(MAP_MAX_SCALE, nextScale));
  if (canvas && anchorSx !== null && anchorSy !== null) {
    const rect = canvas.getBoundingClientRect();
    const wx = mapState.centerX + (anchorSx - rect.width / 2) / mapState.scale;
    const wy = mapState.centerY + (anchorSy - rect.height / 2) / mapState.scale;
    mapState.scale = clamped;
    mapState.centerX = wx - (anchorSx - rect.width / 2) / mapState.scale;
    mapState.centerY = wy - (anchorSy - rect.height / 2) / mapState.scale;
  } else {
    mapState.scale = clamped;
  }
  closeMapPopover();
  syncZoomSlider();
  scheduleMapDraw();
}

function mapZoomStep(factor) {
  setMapZoom(mapState.scale * factor);
}

function onMapZoomSlider(val) {
  const t = Number(val) / 100;
  const sc = Math.exp(Math.log(MAP_MIN_SCALE) + t * (Math.log(MAP_MAX_SCALE) - Math.log(MAP_MIN_SCALE)));
  setMapZoom(sc);
}

function centerMapOnPlayer() {
  const def = getMapDef();
  if (!def) return;
  if (mapData?.player && mapData.player.map === def.id) {
    mapState.centerX = def.origin[0] + mapData.player.at[0];
    mapState.centerY = def.origin[1] + mapData.player.at[1];
    mapState.scale = Math.max(mapState.scale, 0.35);
    syncZoomSlider();
    scheduleMapDraw();
  } else {
    showToast('Позиция игрока в этом регионе не определена', 'info');
  }
}

function fitMapToView() {
  const def = getMapDef();
  const canvas = document.getElementById('mapCanvas');
  if (!def || !canvas) return;
  const pts = mapState.points.filter(p => !mapState.hideCollected || !p.collected);
  if (pts.length > 0 && mapState.selectedLabels.size > 0) {
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
    for (const p of pts) {
      if (!mapState.selectedLabels.has(p.label)) continue;
      const mx = def.origin[0] + p.x;
      const my = def.origin[1] + p.y;
      if (mx < minX) minX = mx;
      if (my < minY) minY = my;
      if (mx > maxX) maxX = mx;
      if (my > maxY) maxY = my;
    }
    if (Number.isFinite(minX)) {
      const rect = canvas.getBoundingClientRect();
      const w = Math.max(400, maxX - minX);
      const h = Math.max(400, maxY - minY);
      mapState.centerX = (minX + maxX) / 2;
      mapState.centerY = (minY + maxY) / 2;
      mapState.scale = Math.max(MAP_MIN_SCALE, Math.min(0.6, Math.min((rect.width * 0.65) / w, (rect.height * 0.72) / h)));
      syncZoomSlider();
      scheduleMapDraw();
      return;
    }
  }
  mapState.centerX = def.origin[0];
  mapState.centerY = def.origin[1];
  mapState.scale = def.id === 2 ? 0.14 : 0.25;
  syncZoomSlider();
  scheduleMapDraw();
}

function drawMapCanvas() {
  const canvas = document.getElementById('mapCanvas');
  const def = getMapDef();
  if (!canvas || !def) return;
  const rect = canvas.getBoundingClientRect();
  if (rect.width < 10 || rect.height < 10) return;

  const dpr = window.devicePixelRatio || 1;
  const cw = Math.round(rect.width * dpr);
  const ch = Math.round(rect.height * dpr);
  if (canvas.width !== cw || canvas.height !== ch) {
    canvas.width = cw;
    canvas.height = ch;
  }

  const ctx = canvas.getContext('2d');
  ctx.save();
  ctx.scale(dpr, dpr);

  // Dark Obsidian ocean background
  ctx.fillStyle = '#0a0d13';
  ctx.fillRect(0, 0, rect.width, rect.height);

  const scale = mapState.scale;
  const cx = mapState.centerX;
  const cy = mapState.centerY;
  const halfW = rect.width / 2;
  const halfH = rect.height / 2;
  const toSx = (mx) => halfW + (mx - cx) * scale;
  const toSy = (my) => halfH + (my - cy) * scale;

  // Choose sharpest tile level for current scale
  const idealLevel = Math.floor(-Math.log2(Math.max(0.01, scale)));
  const level = Math.max(0, Math.min(def.max_level, idealLevel));
  const tileSpan = 256 * (1 << level);
  const maxTx = Math.ceil(def.size[0] / tileSpan);
  const maxTy = Math.ceil(def.size[1] / tileSpan);

  const viewMinX = cx - halfW / scale;
  const viewMaxX = cx + halfW / scale;
  const viewMinY = cy - halfH / scale;
  const viewMaxY = cy + halfH / scale;

  const startTx = Math.max(0, Math.floor(viewMinX / tileSpan));
  const endTx = Math.min(maxTx - 1, Math.floor(viewMaxX / tileSpan));
  const startTy = Math.max(0, Math.floor(viewMinY / tileSpan));
  const endTy = Math.min(maxTy - 1, Math.floor(viewMaxY / tileSpan));

  for (let ty = startTy; ty <= endTy; ty++) {
    for (let tx = startTx; tx <= endTx; tx++) {
      const sx = toSx(tx * tileSpan);
      const sy = toSy(ty * tileSpan);
      const sw = tileSpan * scale + 0.6;
      const sh = tileSpan * scale + 0.6;
      const entry = getTileImage(def, level, tx, ty);
      if (entry.status === 'ok') {
        ctx.drawImage(entry.img, sx, sy, sw, sh);
      } else if (level < def.max_level) {
        // Draw coarser parent tile as smooth fallback while fine tile loads
        for (let up = 1; level + up <= def.max_level; up++) {
          const pLvl = level + up;
          const pTx = tx >> up;
          const pTy = ty >> up;
          const pKey = `${def.id}/${def.version}/${pLvl}/${pTx}/${pTy}`;
          const pEntry = mapTileCache.get(pKey);
          if (pEntry && pEntry.status === 'ok') {
            const div = 1 << up;
            const subW = 256 / div;
            const subX = (tx - pTx * div) * subW;
            const subY = (ty - pTy * div) * subW;
            ctx.drawImage(pEntry.img, subX, subY, subW, subW, sx, sy, sw, sh);
            break;
          }
        }
      }
    }
  }

  // Subtle dark vignette for Obsidian cohesion
  const vig = ctx.createRadialGradient(halfW, halfH, Math.min(rect.width, rect.height) * 0.35, halfW, halfH, Math.max(rect.width, rect.height) * 0.78);
  vig.addColorStop(0, 'rgba(0,0,0,0)');
  vig.addColorStop(1, 'rgba(5,7,11,0.34)');
  ctx.fillStyle = vig;
  ctx.fillRect(0, 0, rect.width, rect.height);

  // Active Multi-Level Underground Site Overlay (dims surface & draws floor image)
  const activeSite = getActiveSite();
  if (activeSite && mapState.activeFloorId !== 0) {
    ctx.fillStyle = 'rgba(6, 9, 15, 0.56)';
    ctx.fillRect(0, 0, rect.width, rect.height);
    const fl = activeSite.floors.find(f => f.id === mapState.activeFloorId);
    if (fl && fl.has_image) {
      const fEntry = getFloorImage(def.id, fl.id);
      if (fEntry.status === 'ok') {
        const x0 = toSx(def.origin[0] + fl.rect[0]);
        const y0 = toSy(def.origin[1] + fl.rect[1]);
        const x1 = toSx(def.origin[0] + fl.rect[2]);
        const y1 = toSy(def.origin[1] + fl.rect[3]);
        ctx.save();
        ctx.shadowColor = 'rgba(0, 0, 0, 0.75)';
        ctx.shadowBlur = 18;
        ctx.drawImage(fEntry.img, x0, y0, x1 - x0, y1 - y0);
        ctx.restore();
      }
    }
  } else if (!activeSite && mapState.floorMode === 'underground' && def.sites && def.sites.length) {
    // Global "Подземелье" mode: dim surface and preview all visible underground sites' default floors
    ctx.fillStyle = 'rgba(6, 9, 15, 0.48)';
    ctx.fillRect(0, 0, rect.width, rect.height);
    for (const s of def.sites) {
      const fl = s.floors[s.default_floor] || s.floors[0];
      if (!fl || !fl.has_image) continue;
      const x0 = toSx(def.origin[0] + fl.rect[0]);
      const y0 = toSy(def.origin[1] + fl.rect[1]);
      const x1 = toSx(def.origin[0] + fl.rect[2]);
      const y1 = toSy(def.origin[1] + fl.rect[3]);
      if (x1 < 0 || x0 > rect.width || y1 < 0 || y0 > rect.height || (x1 - x0) < 12) continue;
      const fEntry = getFloorImage(def.id, fl.id);
      if (fEntry.status === 'ok') {
        ctx.drawImage(fEntry.img, x0, y0, x1 - x0, y1 - y0);
      }
    }
  }

  // Region anchor labels
  if (mapState.showRegions && def.anchors && def.anchors.length) {
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    for (const a of def.anchors) {
      const isMajor = a.parent === 0;
      if (isMajor && scale > 0.35) continue;
      if (!isMajor && scale < 0.16) continue;
      const sx = toSx(def.origin[0] + a.x);
      const sy = toSy(def.origin[1] + a.y);
      if (sx < -100 || sx > rect.width + 100 || sy < -40 || sy > rect.height + 40) continue;
      ctx.font = isMajor ? '700 13px "Inter", system-ui, sans-serif' : '600 11.5px "Inter", system-ui, sans-serif';
      ctx.lineWidth = 3.5;
      ctx.strokeStyle = 'rgba(8, 10, 15, 0.82)';
      ctx.strokeText(a.name, sx, sy);
      ctx.fillStyle = isMajor ? 'rgba(244, 244, 247, 0.92)' : 'rgba(220, 224, 232, 0.78)';
      ctx.fillText(a.name, sx, sy);
    }
  }

  // Draw Multi-Level Entrance Badges ("Войти в многоуровневую карту") on surface
  const renderedSites = [];
  if (mapState.showSiteEntrances && !activeSite && def.sites && def.sites.length && scale >= 0.085) {
    for (const s of def.sites) {
      const sx = toSx(def.origin[0] + s.entrance[0]);
      const sy = toSy(def.origin[1] + s.entrance[1]);
      if (sx < -24 || sx > rect.width + 24 || sy < -24 || sy > rect.height + 24) continue;
      const r = 13;
      renderedSites.push({ sx, sy, r, site: s });

      ctx.save();
      ctx.translate(sx, sy);
      // Dark circular base shadow
      ctx.beginPath();
      ctx.arc(0, 0, r, 0, Math.PI * 2);
      ctx.fillStyle = 'rgba(15, 17, 24, 0.9)';
      ctx.fill();
      ctx.lineWidth = 1.4;
      ctx.strokeStyle = 'rgba(212, 180, 114, 0.82)';
      ctx.stroke();

      // Stacked layers diamond (bottom)
      ctx.beginPath();
      ctx.moveTo(0, 2);
      ctx.lineTo(7, 5.2);
      ctx.lineTo(0, 8.4);
      ctx.lineTo(-7, 5.2);
      ctx.closePath();
      ctx.fillStyle = '#9c7d56';
      ctx.fill();
      ctx.strokeStyle = '#1b1510';
      ctx.lineWidth = 0.9;
      ctx.stroke();

      // Downward golden arrow (top)
      ctx.beginPath();
      ctx.moveTo(-2.5, -7);
      ctx.lineTo(2.5, -7);
      ctx.lineTo(2.5, -2.5);
      ctx.lineTo(5.5, -2.5);
      ctx.lineTo(0, 3.2);
      ctx.lineTo(-5.5, -2.5);
      ctx.lineTo(-2.5, -2.5);
      ctx.closePath();
      ctx.fillStyle = '#f3ca6b';
      ctx.fill();
      ctx.strokeStyle = '#1b1510';
      ctx.lineWidth = 0.9;
      ctx.stroke();
      ctx.restore();
    }
  }
  mapState.renderedSites = renderedSites;

  // Draw Farming Route (under pins so markers stay crisp on top)
  if (mapState.routeMode && mapState.routeData && mapState.routeData.stages.length) {
    drawMapRoute(ctx, def, toSx, toSy);
  }

  // Render stable world-space clusters (zero flicker while panning!)
  const clusters = getWorldClusters(scale);
  const hits = [];
  for (const c of clusters) {
    const sx = toSx(def.origin[0] + c.wx);
    const sy = toSy(def.origin[1] + c.wy);
    if (sx < -28 || sx > rect.width + 28 || sy < -28 || sy > rect.height + 28) continue;
    const isTp = TELEPORT_LABELS.includes(c.label);
    const r = c.count > 1 ? 15 : (isTp ? 11.5 : 13.5);
    hits.push({ sx, sy, r, label: c.label, count: c.count, point: c.point, points: c.points });
  }

  for (const h of hits) {
    const isFocusedDom = mapState.focusedDomainId != null && h.count === 1 && h.point.id === mapState.focusedDomainId;
    const ptStatus = isFocusedDom ? 1 : (h.count === 1 ? (h.point.status ?? (h.point.collected ? 2 : 1)) : 1);
    const isCollected = !isFocusedDom && h.count === 1 && (h.point.collected || ptStatus === 2);
    const isUnknown = !isFocusedDom && h.count === 1 && ptStatus === 0;
    const isConfirmed = isFocusedDom || (h.count === 1 && ptStatus === 1);
    const isSelectedPop = isFocusedDom || (mapState.popoverPoint && h.count === 1 && mapState.popoverPoint.id === h.point.id);
    const isTp = TELEPORT_LABELS.includes(h.label);

    ctx.save();
    if (isCollected) ctx.globalAlpha = 0.28;
    else if (isUnknown) ctx.globalAlpha = 0.45;

    // Dark circular Obsidian pin badge
    ctx.beginPath();
    ctx.arc(h.sx, h.sy, h.r, 0, Math.PI * 2);
    ctx.fillStyle = isSelectedPop ? '#22201a' : (isTp ? 'rgba(13, 16, 23, 0.86)' : 'rgba(18, 20, 28, 0.92)');
    ctx.fill();
    ctx.lineWidth = isSelectedPop ? 2.2 : (isConfirmed && !isTp ? 1.8 : 1.35);
    ctx.strokeStyle = isSelectedPop
      ? '#d4b472'
      : (isCollected
        ? 'rgba(74, 222, 128, 0.65)'
        : (isUnknown ? 'rgba(200, 206, 220, 0.52)' : 'rgba(243, 202, 107, 0.92)'));
    ctx.stroke();

    // Marker icon
    const ico = getMiconImage(h.label);
    if (ico.status === 'ok') {
      const isz = h.r * 1.48;
      ctx.drawImage(ico.img, h.sx - isz / 2, h.sy - isz / 2, isz, isz);
    }

    // Cluster count badge (top-right dark pill, matching HoYoLAB screenshot)
    if (h.count > 1) {
      const txt = String(h.count);
      ctx.font = '700 10px "JetBrains Mono", monospace';
      const tw = ctx.measureText(txt).width;
      const bw = Math.max(16, tw + 7);
      const bh = 15;
      const bx = h.sx + h.r * 0.45 - bw / 2;
      const by = h.sy - h.r - 3;
      ctx.fillStyle = '#0e1017';
      ctx.strokeStyle = 'rgba(212, 180, 114, 0.75)';
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.roundRect(bx, by, bw, bh, 7);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = '#f4f4f7';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(txt, bx + bw / 2, by + bh / 2 + 0.5);
    }

    // Underground subtle indicator dot (bottom-left)
    if (h.count === 1 && h.point.floor !== 0) {
      ctx.beginPath();
      ctx.arc(h.sx - h.r * 0.72, h.sy + h.r * 0.72, 3.5, 0, Math.PI * 2);
      ctx.fillStyle = '#8b9cf4';
      ctx.fill();
      ctx.strokeStyle = '#0a0d13';
      ctx.lineWidth = 1;
      ctx.stroke();
    }

    ctx.restore();
  }
  mapState.renderedHits = hits;

  // Draw numbered step badges for the active route stage ON TOP of pins
  if (mapState.routeMode && mapState.routeData && mapState.routeData.stages.length) {
    drawMapRouteBadges(ctx, def, toSx, toSy);
  }

  // Live Player Marker with server visibility radius + directional cone
  if (mapData?.player && mapData.player.map === def.id) {
    const px = toSx(def.origin[0] + mapData.player.at[0]);
    const py = toSy(def.origin[1] + mapData.player.at[1]);
    const ang = mapData.player.facing || 0;
    if ((settingsCache?.show_range ?? true) && mapData.player.range_px > 0) {
      const rad = mapData.player.range_px * scale;
      if (rad >= 8) {
        ctx.save();
        ctx.beginPath();
        ctx.arc(px, py, rad, 0, Math.PI * 2);
        ctx.fillStyle = 'rgba(56, 189, 248, 0.08)';
        ctx.fill();
        ctx.lineWidth = 3.6;
        ctx.strokeStyle = 'rgba(6, 10, 18, 0.72)';
        ctx.stroke();
        ctx.lineWidth = 1.8;
        ctx.strokeStyle = 'rgba(56, 189, 248, 0.94)';
        ctx.stroke();
        ctx.restore();
      }
    }
    ctx.save();
    ctx.translate(px, py);
    // Outer pulse ring
    ctx.beginPath();
    ctx.arc(0, 0, 16, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(96, 165, 250, 0.18)';
    ctx.fill();
    // Directional arrow
    ctx.rotate(ang);
    ctx.beginPath();
    ctx.moveTo(0, -12);
    ctx.lineTo(8, 8);
    ctx.lineTo(0, 4);
    ctx.lineTo(-8, 8);
    ctx.closePath();
    ctx.fillStyle = '#60a5fa';
    ctx.fill();
    ctx.lineWidth = 1.8;
    ctx.strokeStyle = '#ffffff';
    ctx.stroke();
    ctx.restore();
  }

  ctx.restore();
}

function closeMapPopover() {
  mapState.popoverPoint = null;
  const pop = document.getElementById('mapPopover');
  if (pop) pop.classList.remove('open');
}

async function openMapPopover(pt, sx, sy) {
  const pop = document.getElementById('mapPopover');
  const stage = document.getElementById('mapStage');
  if (!pop || !stage) return;
  mapState.popoverPoint = pt;
  const meta = getMapLabelMeta(pt.label);
  const name = meta ? meta.name : `Метка #${pt.label}`;
  const sr = stage.getBoundingClientRect();

  // Rich Domain Popover (Artifacts, Talent Mastery, Weapon Forgery, Trounce Weekly Boss, Trial/Exploration)
  if (pt.label === 154) {
    let dom = null;
    try { dom = await invoke('get_domain_details', { pointId: pt.id }); } catch (_) {}
    if (mapState.popoverPoint?.id !== pt.id) return;
    if (dom) {
      pop.classList.add('domain-pop');
      const left = Math.min(Math.max(14, sx + 18), Math.max(14, sr.width - 336));
      const top = Math.min(Math.max(14, sy - 60), Math.max(14, sr.height - 340));
      pop.style.left = `${left}px`;
      pop.style.top = `${top}px`;

      let bodyHtml = '';
      if (dom.kind === 'talents' || dom.kind === 'weapons') {
        bodyHtml = dom.schedule.map(row => `
          <div class="dom-sched-row ${row.is_today ? 'today' : 'dim'}">
            <div class="dom-sched-hd">
              <strong style="color:${row.is_today ? 'var(--gold)' : 'var(--text-2)'};">${esc(row.days_label)}</strong>
              ${row.is_today ? '<span class="dom-today-tag">Сегодня</span>' : `<span style="color:var(--text-3);font-size:10.5px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(row.name)}</span>`}
            </div>
            <div class="dom-drop-list">
              ${row.items.map(it => `
                <div class="dom-drop-ico r${it.rarity || 3}" title="${esc(it.name)}">
                  <img src="${iconUrl(it.icon)}" onerror="this.style.display='none'" />
                </div>`).join('')}
            </div>
          </div>`).join('');
      } else if (dom.kind === 'artifacts') {
        bodyHtml = `
          <div class="dom-sched-row today">
            <div class="dom-sched-hd"><strong style="color:var(--text-2);">Доступные наборы артефактов</strong><span class="dom-today-tag">Ежедневно</span></div>
            <div class="dom-drop-list" style="flex-direction:column;">
              ${dom.sets.map(s => `
                <div class="dom-drop-chip">
                  <img src="${iconUrl(s.icon)}" onerror="this.style.display='none'" />
                  <span>${esc(s.name)}</span>
                </div>`).join('')}
            </div>
          </div>`;
      } else if (dom.kind === 'trounce') {
        bodyHtml = `
          ${dom.boss ? `<div style="font-size:11.5px;color:var(--text-2);">Босс: <strong style="color:var(--text-1);">${esc(dom.boss)}</strong></div>` : ''}
          <div class="dom-sched-row today">
            <div class="dom-sched-hd"><strong style="color:var(--text-2);">Уникальный дроп босса</strong><span class="dom-today-tag">Еженедельно</span></div>
            <div class="dom-drop-list">
              ${dom.drops.map(it => `
                <div class="dom-drop-chip" title="${esc(it.name)}">
                  <img src="${iconUrl(it.icon)}" onerror="this.style.display='none'" />
                  <span>${esc(it.name)}</span>
                </div>`).join('')}
            </div>
          </div>`;
      } else {
        bodyHtml = `
          <div class="dom-sched-row">
            <div class="dom-sched-hd"><strong style="color:var(--text-2);">Награды за первое прохождение</strong></div>
            <div class="dom-drop-list">
              ${dom.drops.map(it => `
                <div class="dom-drop-chip" title="${esc(it.name)}">
                  <img src="${iconUrl(it.icon)}" onerror="this.style.display='none'" />
                  <span>${esc(it.name)}${it.qty > 1 ? ` ×${it.qty}` : ''}</span>
                </div>`).join('')}
            </div>
          </div>`;
      }

      pop.innerHTML = `
        <div class="map-pop-hd">
          <div class="map-pop-ico"><img src="${miconUrl(pt.label)}" onerror="this.style.opacity='0.2'" /></div>
          <div style="min-width:0;flex:1;">
            <div style="font-size:13px;font-weight:700;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(dom.title)}</div>
            <div style="margin-top:3px;"><span class="dom-kind-pill ${esc(dom.kind)}">${esc(dom.kind_label)}</span></div>
          </div>
          <button class="btn btn-ghost btn-sm btn-icon" onclick="closeMapPopover()">✕</button>
        </div>
        ${bodyHtml}`;
      pop.classList.add('open');
      scheduleMapDraw();
      return;
    }
  }

  pop.classList.remove('domain-pop');
  const left = Math.min(Math.max(14, sx + 18), sr.width - 264);
  const top = Math.min(Math.max(14, sy - 44), sr.height - 170);
  pop.style.left = `${left}px`;
  pop.style.top = `${top}px`;
  pop.innerHTML = `
    <div class="map-pop-hd">
      <div class="map-pop-ico"><img src="${miconUrl(pt.label)}" onerror="this.style.opacity='0.2'" /></div>
      <div style="min-width:0;flex:1;">
        <div style="font-size:13px;font-weight:700;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(name)}</div>
        <div style="font-size:11px;color:var(--text-3);font-family:var(--font-mono);">${pt.x.toFixed(0)}, ${pt.y.toFixed(0)}${pt.floor ? ' · Подземелье' : ' · Поверхность'}</div>
      </div>
      <button class="btn btn-ghost btn-sm btn-icon" onclick="closeMapPopover()">✕</button>
    </div>
    ${pt.refresh > 0 ? `<div style="font-size:11.5px;color:var(--text-2);">Возрождение: <strong style="color:var(--text-1);">${pt.refresh} ч.</strong></div>` : ''}
    <div style="display:flex;gap:8px;align-items:center;">
      ${pt.can_mark || pt.refresh > 0 ? `
        <button class="btn ${pt.collected ? '' : 'btn-primary'} btn-sm" style="flex:1;" onclick="doToggleMapMark(${pt.id})">
          ${pt.collected ? 'Снять отметку' : 'Отметить собранной'}
        </button>` : `<span class="sub">Справочная точка</span>`}
    </div>`;
  pop.classList.add('open');
  scheduleMapDraw();
}

async function doToggleMapMark(pointId) {
  const isNow = await invoke('toggle_map_mark', { pointId });
  const pt = mapState.points.find(p => p.id === pointId);
  if (pt) {
    pt.collected = isNow;
    mapState.pointsVersion++;
  }
  if (mapState.popoverPoint && mapState.popoverPoint.id === pointId) {
    mapState.popoverPoint.collected = isNow;
    const pop = document.getElementById('mapPopover');
    if (pop && pop.classList.contains('open')) {
      const left = parseFloat(pop.style.left) || 20;
      const top = parseFloat(pop.style.top) || 20;
      openMapPopover(mapState.popoverPoint, left - 18, top + 44);
    }
  }
  // Refresh label collected counts in sidebar without tearing down canvas
  const fresh = await invoke('get_map_data', { mapId: mapState.activeMap });
  lastJson.map = hashData(fresh);
  mapData = fresh;
  renderMapSidebarBody();
  if (mapState.routeMode) renderMapRouteBar();
  scheduleMapDraw();
}

function toggleMapDock() {
  mapState.dockCollapsed = !mapState.dockCollapsed;
  document.getElementById('mapDock')?.classList.toggle('collapsed', mapState.dockCollapsed);
  document.getElementById('mapStage')?.classList.toggle('dock-collapsed', mapState.dockCollapsed);
  const btn = document.getElementById('mapCollapseBtn');
  if (btn) btn.innerHTML = mapState.dockCollapsed
    ? '<svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="9 18 15 12 9 6"/></svg>'
    : '<svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="15 18 9 12 15 6"/></svg>';
}

function toggleMapRegionMenu() {
  mapState.regionMenuOpen = !mapState.regionMenuOpen;
  document.getElementById('mapRegionDd')?.classList.toggle('open', mapState.regionMenuOpen);
}

async function selectMapRegion(mapId) {
  mapState.regionMenuOpen = false;
  mapState.activeMap = mapId;
  mapState.activeSiteId = null;
  mapState.activeFloorId = 0;
  mapState.routeData = null;
  mapState.routeStageIdx = 0;
  mapState.selectedLabels.clear();
  mapState.focusedDomainId = null;
  mapState.activeShortcut = null;
  mapState.viewInitializedFor = null;
  closeMapPopover();
  const fresh = await invoke('get_map_data', { mapId });
  lastJson.map = hashData(fresh);
  mapData = fresh;
  mapState.activeRail = (mapData.shortcuts && mapData.shortcuts.length) ? 'materials' : (mapData.groups[0]?.id ?? 'materials');
  renderMap();
}

// ==================== MAP SETTINGS POPOVER & ROUTE MODE ====================
function fmtHotkeyLabel(code) {
  if (!code) return 'Caps Lock';
  const map = {
    CapsLock: 'Caps Lock', Tab: 'Tab', Backquote: '`', Space: 'Space',
    Insert: 'Insert', Home: 'Home', PageUp: 'PgUp', PageDown: 'PgDn',
  };
  if (map[code]) return map[code];
  if (code.startsWith('Key')) return code.slice(3);
  if (code.startsWith('Digit')) return code.slice(5);
  return code;
}

function startRecordOverlayHotkey() {
  mapState.recordingHotkey = true;
  renderSettingsHotkeyRow();
}

async function resetOverlayHotkey() {
  mapState.recordingHotkey = false;
  mapState.overlayHotkey = 'CapsLock';
  localStorage.setItem('aaru_overlay_hotkey', 'CapsLock');
  if (settingsCache) {
    settingsCache.overlay_hotkey = 'CapsLock';
    await autoSaveSettings();
  }
  renderSettingsHotkeyRow();
  showToast('Горячая клавиша сброшена на Caps Lock', 'info');
}

function renderSettingsHotkeyRow() {
  const el = document.getElementById('settingsOverlayHotkeyWrap');
  if (!el) return;
  el.innerHTML = `
    <button class="map-hotkey-btn ${mapState.recordingHotkey ? 'recording' : ''}" onclick="startRecordOverlayHotkey()">
      ${mapState.recordingHotkey ? 'Нажмите клавишу...' : esc(fmtHotkeyLabel(mapState.overlayHotkey))}
    </button>
    ${mapState.overlayHotkey !== 'CapsLock' ? `<button class="btn btn-ghost btn-sm btn-icon" title="Сбросить" onclick="resetOverlayHotkey()">↺</button>` : ''}`;
}

function fmtRouteTime(sec) {
  const s = Math.max(0, Math.round(sec));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return m > 0 ? `${m}м ${rem}с` : `${rem}с`;
}

function findSpecialtyGroupId() {
  if (!mapData || !mapData.groups) return null;
  const g = mapData.groups.find(x => {
    const n = x.name.toLowerCase();
    return n.includes('диковин') || n.includes('specialt');
  });
  return g ? g.id : null;
}

function syncOverlayRouteState() {
  if (!mapState.routeMode || !mapState.routeData || !mapState.routeData.stages.length) {
    invoke('sync_active_route', { route: null }).catch(() => {});
    return;
  }
  const st = mapState.routeData.stages[mapState.routeStageIdx] || mapState.routeData.stages[0];
  const firstLid = Array.from(mapState.selectedLabels)[0];
  const lblName = firstLid ? (getMapLabelMeta(firstLid)?.name || '') : '';
  invoke('sync_active_route', {
    route: {
      map_id: mapData?.active_map || 2,
      stage_idx: mapState.routeStageIdx,
      total_stages: mapState.routeData.stages.length,
      label_name: lblName,
      stage: st,
      total_stops: mapState.routeData.total_stops,
      total_seconds: mapState.routeData.total_seconds,
    },
  }).catch(() => {});
}

function syncOverlayLabelsState() {
  invoke('set_overlay_selected_labels', {
    labelIds: Array.from(mapState.selectedLabels),
    showTeleports: mapState.showTeleports,
  }).catch(() => {});
}

async function toggleMapRouteMode() {
  mapState.routeMode = !mapState.routeMode;
  document.getElementById('mapRouteBtn')?.classList.toggle('active', mapState.routeMode);
  if (mapState.routeMode) {
    // Open dock & jump straight to Local Specialties (10) or first allowed group
    if (mapState.dockCollapsed) toggleMapDock();
    // Filter current selection: keep only markers from ONE allowed category
    let keptGroup = null;
    const filtered = new Set();
    for (const lid of mapState.selectedLabels) {
      const meta = getMapLabelMeta(lid);
      if (!meta || !ROUTE_ALLOWED_GROUPS.has(meta.parent)) continue;
      if (keptGroup === null) keptGroup = meta.parent;
      if (meta.parent === keptGroup) filtered.add(lid);
    }
    mapState.selectedLabels = filtered;
    mapState.activeShortcut = null;

    if (keptGroup != null) {
      mapState.activeRail = keptGroup;
    } else {
      const defaultGrp = mapData?.groups?.find(g => g.id === 10)
        || mapData?.groups?.find(g => ROUTE_ALLOWED_GROUPS.has(g.id));
      if (defaultGrp) mapState.activeRail = defaultGrp.id;
    }
    renderMapSidebarBody();
    renderMapQuickStrip();
    await fetchMapPoints();
    if (mapState.selectedLabels.size > 0) {
      await rebuildMapRoute(true);
    } else {
      mapState.routeData = null;
      renderMapRouteBar();
    }
  } else {
    mapState.routeData = null;
    mapState.routeStageIdx = 0;
    renderMapSidebarBody();
    renderMapRouteBar();
    syncOverlayRouteState();
    scheduleMapDraw();
  }
}

async function rebuildMapRoute(focusFirst = false) {
  if (!mapState.routeMode || !mapData) return;
  const ids = Array.from(mapState.selectedLabels);
  if (!ids.length) {
    mapState.routeData = null;
    mapState.routeStageIdx = 0;
    renderMapRouteBar();
    scheduleMapDraw();
    return;
  }
  mapState.routeBuilding = true;
  renderMapRouteBar();
  try {
    const res = await invoke('build_map_route', {
      mapId: mapData.active_map,
      labelIds: ids,
      hideCollected: mapState.hideCollected,
      useTeleports: mapState.routeUseTeleports,
      includeUnderground: mapState.floorMode !== 'surface',
    });
    mapState.routeData = res;
    if (focusFirst || mapState.routeStageIdx >= res.stages.length) {
      mapState.routeStageIdx = 0;
    }
    renderMapRouteBar();
    syncOverlayRouteState();
    if (res.stages.length > 0) focusMapRouteStage(mapState.routeStageIdx);
    else scheduleMapDraw();
  } finally {
    mapState.routeBuilding = false;
    renderMapRouteBar();
  }
}

function focusMapRouteStage(idx) {
  const def = getMapDef();
  const canvas = document.getElementById('mapCanvas');
  const st = mapState.routeData?.stages?.[idx];
  if (!def || !canvas || !st) return;
  const pts = st.teleport ? [st.teleport, ...st.stops] : st.stops;
  if (!pts.length) return;
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const p of pts) {
    const mx = def.origin[0] + p.x;
    const my = def.origin[1] + p.y;
    if (mx < minX) minX = mx;
    if (my < minY) minY = my;
    if (mx > maxX) maxX = mx;
    if (my > maxY) maxY = my;
  }
  const rect = canvas.getBoundingClientRect();
  const w = Math.max(260, maxX - minX);
  const h = Math.max(260, maxY - minY);
  mapState.centerX = (minX + maxX) / 2;
  mapState.centerY = (minY + maxY) / 2;
  mapState.scale = Math.max(0.18, Math.min(0.85, Math.min((rect.width * 0.48) / w, (rect.height * 0.52) / h)));
  syncZoomSlider();
  scheduleMapDraw();
}

function setMapRouteStage(idx) {
  const n = mapState.routeData?.stages?.length || 0;
  if (!n) return;
  mapState.routeStageIdx = Math.max(0, Math.min(n - 1, idx));
  closeMapPopover();
  renderMapRouteBar();
  syncOverlayRouteState();
  focusMapRouteStage(mapState.routeStageIdx);
}

function stepMapRouteStage(delta) {
  setMapRouteStage(mapState.routeStageIdx + delta);
}

async function toggleRouteUseTeleports() {
  mapState.routeUseTeleports = !mapState.routeUseTeleports;
  await rebuildMapRoute(true);
}

function toggleRouteShowAllStages() {
  mapState.routeShowAllStages = !mapState.routeShowAllStages;
  renderMapRouteBar();
  scheduleMapDraw();
}

function isPointCollected(pointId) {
  const pt = mapState.points.find(p => p.id === pointId);
  return !!pt?.collected;
}

function renderMapRouteBar() {
  const bar = document.getElementById('mapRouteBar');
  if (!bar) return;
  if (!mapState.routeMode) {
    bar.classList.remove('open');
    return;
  }
  bar.classList.add('open');

  if (mapState.routeBuilding) {
    bar.innerHTML = `<div class="map-rt-top"><strong style="font-size:12.5px;">Построение оптимального маршрута...</strong><button class="btn btn-ghost btn-sm btn-icon" onclick="toggleMapRouteMode()">✕</button></div>`;
    return;
  }

  const r = mapState.routeData;
  if (!r || !r.stages.length) {
    bar.innerHTML = `
      <div class="map-rt-top">
        <div style="display:flex;align-items:center;gap:8px;">
          <svg class="ico ico-sm" style="color:var(--gold);" viewBox="0 0 24 24"><circle cx="6" cy="18" r="2.2"/><path d="M6 15.8V9a3.5 3.5 0 0 1 7 0v6a3.5 3.5 0 0 0 7 0V6"/><polyline points="17 9 20 6 23 9"/></svg>
          <div>
            <strong style="font-size:12.5px;">Режим маршрута</strong>
            <div class="sub" style="font-size:11px;">Выберите диковинки или ресурсы в левой панели — маршрут построится автоматически</div>
          </div>
        </div>
        <button class="btn btn-ghost btn-sm btn-icon" title="Выйти из режима маршрута" onclick="toggleMapRouteMode()">✕</button>
      </div>`;
    return;
  }

  const st = r.stages[mapState.routeStageIdx] || r.stages[0];
  const nStages = r.stages.length;
  const doneInStage = st.stops.filter(s => isPointCollected(s.id)).length;

  bar.innerHTML = `
    <div class="map-rt-top">
      <div class="map-rt-stepper">
        <button class="map-rt-nav" ${mapState.routeStageIdx <= 0 ? 'disabled' : ''} title="Предыдущий этап (←)" onclick="stepMapRouteStage(-1)">‹</button>
        <strong style="font-size:12.5px;min-width:86px;text-align:center;">Этап ${mapState.routeStageIdx + 1} / ${nStages}</strong>
        <button class="map-rt-nav" ${mapState.routeStageIdx >= nStages - 1 ? 'disabled' : ''} title="Следующий этап (→)" onclick="stepMapRouteStage(1)">›</button>
      </div>
      <div class="map-rt-meta">
        <span><strong style="color:var(--text-1);">${doneInStage}/${st.stops.length}</strong> точ.</span>
        <span>~${fmtRouteTime(st.seconds)}</span>
        <span>${Math.round(st.metres)} м</span>
        <span style="color:var(--text-3);">· Всего ${r.total_stops} (${fmtRouteTime(r.total_seconds)})</span>
      </div>
      <button class="btn btn-ghost btn-sm btn-icon" title="Выйти из режима маршрута (Esc)" onclick="toggleMapRouteMode()">✕</button>
    </div>
    <div class="map-rt-stages">
      ${r.stages.map((stage, i) => {
        const allDone = stage.stops.length > 0 && stage.stops.every(s => isPointCollected(s.id));
        return `<button class="map-rt-pill ${i === mapState.routeStageIdx ? 'active' : ''} ${allDone ? 'done' : ''}" onclick="setMapRouteStage(${i})" title="Этап ${i + 1}: ${stage.stops.length} точек">${allDone ? '✓' : (i + 1)}</button>`;
      }).join('')}
    </div>
    <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap;">
      <div style="display:flex;align-items:center;gap:12px;">
        <label class="map-toggle-row" onclick="toggleRouteUseTeleports()">
          <span class="switch ${mapState.routeUseTeleports ? 'on' : ''}"></span>
          <span>Учитывать телепорты</span>
        </label>
        <label class="map-toggle-row" onclick="toggleRouteShowAllStages()">
          <span class="switch ${mapState.routeShowAllStages ? 'on' : ''}"></span>
          <span>Все этапы</span>
        </label>
      </div>
      <button class="btn btn-sm" style="height:24px;padding:0 9px;font-size:11px;" onclick="focusMapRouteStage(${mapState.routeStageIdx})">Показать этап</button>
    </div>`;
}

function drawArrowMid(ctx, x1, y1, x2, y2, color) {
  const dist = Math.hypot(x2 - x1, y2 - y1);
  if (dist < 28) return;
  const mx = (x1 + x2) / 2;
  const my = (y1 + y2) / 2;
  const ang = Math.atan2(y2 - y1, x2 - x1);
  ctx.save();
  ctx.translate(mx, my);
  ctx.rotate(ang);
  ctx.beginPath();
  ctx.moveTo(5, 0);
  ctx.lineTo(-4, -4);
  ctx.lineTo(-2, 0);
  ctx.lineTo(-4, 4);
  ctx.closePath();
  ctx.fillStyle = color;
  ctx.fill();
  ctx.restore();
}

function drawMapRoute(ctx, def, toSx, toSy) {
  const stages = mapState.routeData.stages;
  const activeIdx = mapState.routeStageIdx;

  // 1. Draw non-active stages subtly if "Все этапы" is enabled
  if (mapState.routeShowAllStages) {
    ctx.save();
    ctx.strokeStyle = 'rgba(220, 226, 238, 0.22)';
    ctx.lineWidth = 1.6;
    ctx.setLineDash([4, 5]);
    for (let i = 0; i < stages.length; i++) {
      if (i === activeIdx) continue;
      const st = stages[i];
      if (!st.stops.length) continue;
      ctx.beginPath();
      let started = false;
      if (st.teleport) {
        ctx.moveTo(toSx(def.origin[0] + st.teleport.x), toSy(def.origin[1] + st.teleport.y));
        started = true;
      }
      for (const s of st.stops) {
        const sx = toSx(def.origin[0] + s.x);
        const sy = toSy(def.origin[1] + s.y);
        if (!started) { ctx.moveTo(sx, sy); started = true; }
        else ctx.lineTo(sx, sy);
      }
      ctx.stroke();
    }
    ctx.restore();
  }

  // 2. Draw active stage prominently
  const st = stages[activeIdx];
  if (!st || !st.stops.length) return;

  // Cyan dashed teleport leg (Teleport -> Stop #1)
  if (st.teleport) {
    const tx = toSx(def.origin[0] + st.teleport.x);
    const ty = toSy(def.origin[1] + st.teleport.y);
    const s0x = toSx(def.origin[0] + st.stops[0].x);
    const s0y = toSy(def.origin[1] + st.stops[0].y);

    ctx.save();
    // Glowing cyan ring around the starting teleport
    ctx.beginPath();
    ctx.arc(tx, ty, 19, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(96, 165, 250, 0.22)';
    ctx.fill();
    ctx.lineWidth = 2.2;
    ctx.strokeStyle = '#60a5fa';
    ctx.stroke();

    // Dashed cyan walk-in line from teleport to Stop #1
    ctx.beginPath();
    ctx.setLineDash([6, 5]);
    ctx.moveTo(tx, ty);
    ctx.lineTo(s0x, s0y);
    ctx.strokeStyle = '#60a5fa';
    ctx.lineWidth = 2.6;
    ctx.stroke();
    ctx.setLineDash([]);
    drawArrowMid(ctx, tx, ty, s0x, s0y, '#93c5fd');
    ctx.restore();
  }

  // Solid luminous gold path between stops
  if (st.stops.length > 1) {
    ctx.save();
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    // Dark outline for contrast over bright snow/sand terrain
    ctx.beginPath();
    for (let i = 0; i < st.stops.length; i++) {
      const sx = toSx(def.origin[0] + st.stops[i].x);
      const sy = toSy(def.origin[1] + st.stops[i].y);
      if (i === 0) ctx.moveTo(sx, sy);
      else ctx.lineTo(sx, sy);
    }
    ctx.strokeStyle = 'rgba(10, 12, 18, 0.78)';
    ctx.lineWidth = 5.4;
    ctx.stroke();

    ctx.strokeStyle = '#f3ca6b';
    ctx.lineWidth = 2.8;
    ctx.stroke();

    for (let i = 0; i < st.stops.length - 1; i++) {
      const x1 = toSx(def.origin[0] + st.stops[i].x);
      const y1 = toSy(def.origin[1] + st.stops[i].y);
      const x2 = toSx(def.origin[0] + st.stops[i + 1].x);
      const y2 = toSy(def.origin[1] + st.stops[i + 1].y);
      drawArrowMid(ctx, x1, y1, x2, y2, '#fff5d6');
    }
    ctx.restore();
  }
}

function drawMapRouteBadges(ctx, def, toSx, toSy) {
  const st = mapState.routeData?.stages?.[mapState.routeStageIdx];
  if (!st || !st.stops.length) return;
  ctx.save();
  ctx.font = '800 10px "JetBrains Mono", monospace';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  for (let i = 0; i < st.stops.length; i++) {
    const s = st.stops[i];
    const sx = toSx(def.origin[0] + s.x) + 12;
    const sy = toSy(def.origin[1] + s.y) - 12;
    const done = isPointCollected(s.id);
    ctx.beginPath();
    ctx.arc(sx, sy, 8.5, 0, Math.PI * 2);
    ctx.fillStyle = done ? '#16a34a' : '#f3ca6b';
    ctx.fill();
    ctx.lineWidth = 1.4;
    ctx.strokeStyle = '#0b0c12';
    ctx.stroke();
    ctx.fillStyle = done ? '#ffffff' : '#0b0c12';
    ctx.fillText(done ? '✓' : String(i + 1), sx, sy + 0.5);
  }
  ctx.restore();
}

function renderMapSiteControls() {
  const banner = document.getElementById('mapSiteBanner');
  const sw = document.getElementById('mapFloorSwitcher');
  const site = getActiveSite();
  if (!banner || !sw) return;
  if (!site) {
    banner.classList.remove('open');
    sw.classList.remove('open');
    return;
  }
  const activeFl = site.floors.find(f => f.id === mapState.activeFloorId);
  banner.innerHTML = `
    <svg class="ico ico-sm" style="color:var(--gold);" viewBox="0 0 24 24"><polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 12 12 17 22 12"/><polyline points="2 17 12 22 22 17"/></svg>
    <span>${esc(site.name)}${activeFl ? ` · ${esc(activeFl.tag)}` : ' · Поверхность'}</span>`;
  banner.classList.add('open');

  sw.innerHTML = `
    <button class="map-fl-btn ${mapState.activeFloorId === 0 ? 'active' : ''}" title="Поверхность (G)" onclick="selectMapSiteFloor(0)">G</button>
    ${site.floors.map(f => `
      <button class="map-fl-btn ${mapState.activeFloorId === f.id ? 'active' : ''}" title="${esc(f.name)}" onclick="selectMapSiteFloor(${f.id})">${esc(f.tag)}</button>`).join('')}
    <div class="map-fl-div"></div>
    <button class="map-fl-close" title="Выйти из многоуровневой карты (Esc)" onclick="exitMapSite()">✕</button>`;
  sw.classList.add('open');
}

async function enterMapSite(siteId) {
  const def = getMapDef();
  const site = def?.sites?.find(s => s.id === siteId);
  if (!def || !site || !site.floors.length) return;
  mapState.activeSiteId = site.id;
  mapState.activeFloorId = site.floors[site.default_floor]?.id ?? site.floors[0].id;
  closeMapPopover();

  // Fit view comfortably to the underground site extent
  const canvas = document.getElementById('mapCanvas');
  if (site.extent && canvas) {
    const [x0, y0, x1, y1] = site.extent;
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(320, x1 - x0);
    const h = Math.max(320, y1 - y0);
    mapState.centerX = def.origin[0] + (x0 + x1) / 2;
    mapState.centerY = def.origin[1] + (y0 + y1) / 2;
    mapState.scale = Math.max(0.24, Math.min(0.85, Math.min((rect.width * 0.56) / w, (rect.height * 0.65) / h)));
    syncZoomSlider();
  }
  renderMapSiteControls();
  await fetchMapPoints();
  scheduleMapDraw();
}

async function selectMapSiteFloor(floorId) {
  if (mapState.activeFloorId === floorId) return;
  mapState.activeFloorId = floorId;
  closeMapPopover();
  renderMapSiteControls();
  await fetchMapPoints();
  scheduleMapDraw();
}

async function exitMapSite() {
  if (mapState.activeSiteId == null) return;
  mapState.activeSiteId = null;
  mapState.activeFloorId = 0;
  closeMapPopover();
  renderMapSiteControls();
  await fetchMapPoints();
  scheduleMapDraw();
}

function selectMapRail(id) {
  if (mapState.routeMode && !ROUTE_ALLOWED_GROUPS.has(id)) return;
  mapState.activeRail = id;
  renderMapSidebarBody();
}

function onMapSearch(val) {
  mapState.search = val;
  renderMapSidebarBody();
}

async function toggleMapLabel(labelId) {
  const meta = getMapLabelMeta(labelId);
  if (mapState.routeMode) {
    if (!meta || !ROUTE_ALLOWED_GROUPS.has(meta.parent)) return;
    // Enforce single-category selection in Route Mode: clear labels from any other category
    if (!mapState.selectedLabels.has(labelId)) {
      for (const existingId of Array.from(mapState.selectedLabels)) {
        const em = getMapLabelMeta(existingId);
        if (!em || em.parent !== meta.parent) {
          mapState.selectedLabels.delete(existingId);
        }
      }
    }
  }
  mapState.activeShortcut = null;
  mapState.focusedDomainId = null;
  if (mapState.selectedLabels.has(labelId)) mapState.selectedLabels.delete(labelId);
  else mapState.selectedLabels.add(labelId);
  closeMapPopover();
  renderMapSidebarBody();
  renderMapQuickStrip();
  syncOverlayLabelsState();
  await fetchMapPoints();
  if (mapState.routeMode) await rebuildMapRoute(true);
}

async function applyMapShortcut(kind, id) {
  const key = `${kind}:${id}`;
  const sc = (mapData?.shortcuts || []).find(s => s.kind === kind && s.id === id);
  if (!sc) return;
  mapState.focusedDomainId = null;
  if (mapState.activeShortcut === key) {
    mapState.activeShortcut = null;
    mapState.selectedLabels.clear();
  } else {
    mapState.activeShortcut = key;
    mapState.selectedLabels = new Set(sc.label_ids);
  }
  closeMapPopover();
  renderMapSidebarBody();
  renderMapQuickStrip();
  syncOverlayLabelsState();
  await fetchMapPoints();
  if (mapState.routeMode) await rebuildMapRoute(true);
  else if (mapState.selectedLabels.size > 0) fitMapToView();
}

async function resetMapSelection() {
  mapState.selectedLabels.clear();
  mapState.focusedDomainId = null;
  mapState.activeShortcut = null;
  closeMapPopover();
  renderMapSidebarBody();
  renderMapQuickStrip();
  syncOverlayLabelsState();
  await fetchMapPoints();
  if (mapState.routeMode) await rebuildMapRoute(true);
}

async function setMapFloorMode(mode) {
  mapState.floorMode = mode;
  if (mapState.activeSiteId != null) {
    mapState.activeSiteId = null;
    mapState.activeFloorId = 0;
    renderMapSiteControls();
  }
  document.querySelectorAll('#mapFloorSeg button').forEach(b => b.classList.toggle('active', b.dataset.fm === mode));
  await fetchMapPoints();
}

async function toggleMapTeleports() {
  mapState.showTeleports = !mapState.showTeleports;
  document.getElementById('mapTpSwitch')?.classList.toggle('on', mapState.showTeleports);
  syncOverlayLabelsState();
  await fetchMapPoints();
}

function toggleMapHideCollected() {
  mapState.hideCollected = !mapState.hideCollected;
  document.getElementById('mapHideColSwitch')?.classList.toggle('on', mapState.hideCollected);
  if (mapState.routeMode) rebuildMapRoute(false);
  else scheduleMapDraw();
}

function toggleMapSiteEntrances() {
  mapState.showSiteEntrances = !mapState.showSiteEntrances;
  document.getElementById('mapSitesSwitch')?.classList.toggle('on', mapState.showSiteEntrances);
  scheduleMapDraw();
}

function toggleMapRegions() {
  mapState.showRegions = !mapState.showRegions;
  document.getElementById('mapRegBtn')?.classList.toggle('active', mapState.showRegions);
  scheduleMapDraw();
}

function updateMapLiveStatus() {
  const el = document.getElementById('mapLiveStatus');
  if (!el || !mapData) return;
  if (mapData.player) {
    el.style.display = 'flex';
    el.style.cursor = 'pointer';
    el.title = 'Нажмите, чтобы центрировать карту по игроку';
    el.onclick = () => centerMapOnPlayer();
    el.innerHTML = `<span class="dot live"></span><span>Игрок: <strong style="font-family:var(--font-mono);color:var(--text-1);">${mapData.player.x.toFixed(0)}, ${mapData.player.z.toFixed(0)}</strong></span>`;
  } else {
    el.style.display = 'none';
    el.onclick = null;
    el.innerHTML = '';
  }
}

function renderMapQuickStrip() {
  const el = document.getElementById('mapStripPins');
  if (!el) return;
  const sel = Array.from(mapState.selectedLabels);
  if (!sel.length) {
    el.style.display = 'none';
    el.innerHTML = '';
    return;
  }
  el.style.display = 'flex';
  el.innerHTML = sel.map(id => {
    const m = getMapLabelMeta(id);
    return `<button class="map-strip-pin" title="${esc(m?.name || 'Метка')} (нажмите, чтобы скрыть)" onclick="toggleMapLabel(${id})"><img src="${miconUrl(id)}" /></button>`;
  }).join('');
}

function renderMapSidebarBody() {
  const railEl = document.getElementById('mapRail');
  const paneEl = document.getElementById('mapPane');
  const resetBtn = document.getElementById('mapResetBtn');
  if (!railEl || !paneEl || !mapData) return;

  const hasShortcuts = mapData.shortcuts && mapData.shortcuts.length > 0;
  if (mapState.activeRail === 'materials' && !hasShortcuts && mapData.groups.length) {
    mapState.activeRail = mapData.groups[0].id;
  }

  // Build left category rail
  let railHtml = '';
  if (hasShortcuts) {
    const dis = mapState.routeMode;
    railHtml += `<button class="map-rail-btn ${mapState.activeRail === 'materials' && !dis ? 'active' : ''}" ${dis ? 'disabled title="Недоступно в режиме маршрута"' : ''} onclick="selectMapRail('materials')"><span>Материалы развития</span></button>`;
  }
  for (const g of mapData.groups) {
    const dis = mapState.routeMode && !ROUTE_ALLOWED_GROUPS.has(g.id);
    const selInGroup = g.items.filter(it => mapState.selectedLabels.has(it.id)).length;
    railHtml += `
      <button class="map-rail-btn ${mapState.activeRail === g.id && !dis ? 'active' : ''}" ${dis ? 'disabled title="Недоступно в режиме маршрута"' : ''} onclick="selectMapRail(${g.id})">
        <span>${esc(g.name)}</span>
        ${selInGroup ? `<span class="map-rail-cnt">${selInGroup}</span>` : ''}
      </button>`;
  }
  railEl.innerHTML = railHtml;

  // Build right pane (search results, shortcuts, or active group grid)
  const q = normSearch(mapState.search.trim());
  let paneHtml = '';
  if (q) {
    const matches = [];
    for (const g of mapData.groups) {
      for (const it of g.items) {
        if (normSearch(it.name).includes(q)) matches.push(it);
      }
    }
    paneHtml = `
      <div>
        <div class="map-sec-title"><span>Результаты поиска</span><span>${matches.length}</span></div>
        ${matches.length ? `<div class="map-label-grid">${matches.map(renderMapLabelTile).join('')}</div>` : `<div class="sub" style="padding:12px 0;">Ничего не найдено</div>`}
      </div>`;
  } else if (mapState.activeRail === 'materials' && hasShortcuts) {
    const chars = mapData.shortcuts.filter(s => s.kind === 'character');
    const weaps = mapData.shortcuts.filter(s => s.kind === 'weapon');
    if (chars.length) {
      paneHtml += `
        <div>
          <div class="map-sec-title"><span>Материалы персонажей</span><span>${chars.length}</span></div>
          <div class="map-shortcut-grid">${chars.map(s => `
            <button class="map-sc-card r${s.rarity} ${mapState.activeShortcut === 'character:' + s.id ? 'active' : ''}" title="${esc(s.name)}" onclick="applyMapShortcut('character',${s.id})">
              <img src="${iconUrl(s.icon)}" loading="lazy" />
              <span class="map-sc-name">${esc(s.name)}</span>
            </button>`).join('')}</div>
        </div>`;
    }
    if (weaps.length) {
      paneHtml += `
        <div>
          <div class="map-sec-title"><span>Материалы оружия</span><span>${weaps.length}</span></div>
          <div class="map-shortcut-grid">${weaps.map(s => `
            <button class="map-sc-card r${s.rarity} ${mapState.activeShortcut === 'weapon:' + s.id ? 'active' : ''}" title="${esc(s.name)}" onclick="applyMapShortcut('weapon',${s.id})">
              <img src="${iconUrl(s.icon)}" loading="lazy" />
              <span class="map-sc-name">${esc(s.name)}</span>
            </button>`).join('')}</div>
        </div>`;
    }
    // Also show Teleports right underneath just like the HoYoLAB screenshot!
    const tpGroup = mapData.groups.find(g => g.id === 1);
    if (tpGroup) {
      paneHtml += `
        <div>
          <div class="map-sec-title"><span>${esc(tpGroup.name)}</span><span>${tpGroup.items.length}</span></div>
          <div class="map-label-grid">${tpGroup.items.map(renderMapLabelTile).join('')}</div>
        </div>`;
    }
  } else {
    const grp = mapData.groups.find(g => g.id === mapState.activeRail) || mapData.groups[0];
    if (grp) {
      paneHtml = `
        <div>
          <div class="map-sec-title"><span>${esc(grp.name)}</span><span>${grp.items.length}</span></div>
          <div class="map-label-grid">${grp.items.map(renderMapLabelTile).join('')}</div>
        </div>`;
    }
  }
  paneEl.innerHTML = paneHtml;

  if (resetBtn) {
    const cnt = mapState.selectedLabels.size;
    resetBtn.disabled = cnt === 0;
    resetBtn.innerHTML = `<svg class="ico ico-sm" viewBox="0 0 24 24"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><polyline points="3 3 3 8 8 8"/></svg><span>Сбросить${cnt ? ` (${cnt})` : ''}</span>`;
  }
}

function renderMapLabelTile(it) {
  const active = mapState.selectedLabels.has(it.id);
  const dis = mapState.routeMode && !ROUTE_ALLOWED_GROUPS.has(it.parent);
  const cntText = it.collected > 0 ? `${it.collected}/${it.total}` : `${it.total}`;
  return `
    <button class="map-lbl-tile ${active ? 'active' : ''}" ${dis ? 'disabled title="Недоступно в режиме маршрута"' : `title="${esc(it.name)} (${cntText})"`} onclick="toggleMapLabel(${it.id})">
      <span class="map-lbl-cnt">${cntText}</span>
      <div class="map-lbl-ico"><img src="${miconUrl(it.id)}" loading="lazy" onerror="this.style.opacity='0.15'" /></div>
      <span class="map-lbl-name">${esc(it.name)}</span>
    </button>`;
}

let mapWinMove = null;
let mapWinUp = null;

function bindMapCanvasInteractions() {
  const canvas = document.getElementById('mapCanvas');
  if (!canvas) return;
  if (mapWinMove) window.removeEventListener('mousemove', mapWinMove);
  if (mapWinUp) window.removeEventListener('mouseup', mapWinUp);

  let dragging = false;
  let moved = false;
  let lastX = 0, lastY = 0;

  canvas.onmousedown = (e) => {
    if (e.button !== 0) return;
    dragging = true;
    moved = false;
    lastX = e.clientX;
    lastY = e.clientY;
    canvas.classList.add('dragging');
  };

  mapWinMove = (e) => {
    if (!dragging) return;
    const dx = e.clientX - lastX;
    const dy = e.clientY - lastY;
    if (Math.abs(dx) > 2 || Math.abs(dy) > 2) moved = true;
    lastX = e.clientX;
    lastY = e.clientY;
    mapState.centerX -= dx / mapState.scale;
    mapState.centerY -= dy / mapState.scale;
    if (moved) closeMapPopover();
    scheduleMapDraw();
  };
  mapWinUp = () => {
    if (!dragging) return;
    dragging = false;
    canvas.classList.remove('dragging');
  };
  window.addEventListener('mousemove', mapWinMove);
  window.addEventListener('mouseup', mapWinUp);

  canvas.onclick = (e) => {
    if (moved) return;
    const rect = canvas.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;
    // Hit test rendered pins from top to bottom
    for (let i = mapState.renderedHits.length - 1; i >= 0; i--) {
      const h = mapState.renderedHits[i];
      const dist = Math.hypot(mx - h.sx, my - h.sy);
      if (dist <= h.r + 5) {
        if (h.count > 1) {
          // Zoom smoothly into cluster
          const def = getMapDef();
          if (def) {
            let ax = 0, ay = 0;
            for (const p of h.points) { ax += p.x; ay += p.y; }
            mapState.centerX = def.origin[0] + ax / h.points.length;
            mapState.centerY = def.origin[1] + ay / h.points.length;
            setMapZoom(Math.min(MAP_MAX_SCALE, mapState.scale * 2.15));
          }
        } else {
          openMapPopover(h.point, h.sx, h.sy);
        }
        return;
      }
    }
    // Hit test multi-level underground entrance badges ("Войти в многоуровневую карту")
    for (let i = mapState.renderedSites.length - 1; i >= 0; i--) {
      const s = mapState.renderedSites[i];
      if (Math.hypot(mx - s.sx, my - s.sy) <= s.r + 6) {
        enterMapSite(s.site.id);
        return;
      }
    }
    closeMapPopover();
  };

  canvas.onmousemove = (e) => {
    if (dragging) return;
    const rect = canvas.getBoundingClientRect();
    const mx = e.clientX - rect.left;
    const my = e.clientY - rect.top;
    let tip = '';
    let pointer = false;
    for (let i = mapState.renderedHits.length - 1; i >= 0; i--) {
      const h = mapState.renderedHits[i];
      if (Math.hypot(mx - h.sx, my - h.sy) <= h.r + 4) {
        const meta = getMapLabelMeta(h.label);
        tip = h.count > 1 ? `${meta?.name || 'Метки'} (${h.count})` : (meta?.name || '');
        pointer = true;
        break;
      }
    }
    if (!pointer) {
      for (let i = mapState.renderedSites.length - 1; i >= 0; i--) {
        const s = mapState.renderedSites[i];
        if (Math.hypot(mx - s.sx, my - s.sy) <= s.r + 5) {
          tip = `Войти в многоуровневую карту: ${s.site.name}`;
          pointer = true;
          break;
        }
      }
    }
    canvas.style.cursor = pointer ? 'pointer' : 'grab';
    if (canvas.title !== tip) canvas.title = tip;
  };

  canvas.onwheel = (e) => {
    e.preventDefault();
    const rect = canvas.getBoundingClientRect();
    const factor = e.deltaY < 0 ? 1.18 : 1 / 1.18;
    setMapZoom(mapState.scale * factor, e.clientX - rect.left, e.clientY - rect.top);
  };

  if (typeof ResizeObserver !== 'undefined') {
    const ro = new ResizeObserver(() => scheduleMapDraw());
    ro.observe(canvas);
  }
}

function renderMap() {
  if (!mapData) return;
  const def = getMapDef();
  if (!def) return;

  if (mapState.viewInitializedFor !== def.id) {
    mapState.viewInitializedFor = def.id;
    if (mapData.player && mapData.player.map === def.id) {
      mapState.centerX = def.origin[0] + mapData.player.at[0];
      mapState.centerY = def.origin[1] + mapData.player.at[1];
      mapState.scale = 0.28;
    } else {
      mapState.centerX = def.origin[0];
      mapState.centerY = def.origin[1];
      mapState.scale = def.id === 2 ? 0.14 : 0.24;
    }
  }

  document.getElementById('page-map').innerHTML = `
    <div class="map-stage ${mapState.dockCollapsed ? 'dock-collapsed' : ''}" id="mapStage">
      <canvas class="map-canvas" id="mapCanvas"></canvas>

      <!-- Floating Left Frosted Dock (HoYoLAB layout in Obsidian) -->
      <div class="map-dock ${mapState.dockCollapsed ? 'collapsed' : ''}" id="mapDock">
        <div class="map-panel">
          <div class="map-panel-hd">
            <button class="map-region-trigger" onclick="toggleMapRegionMenu()">
              <svg class="ico ico-sm" style="color:var(--gold);" viewBox="0 0 24 24"><polygon points="12 2 15 9 22 12 15 15 12 22 9 15 2 12 9 9 12 2"/></svg>
              <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(def.name)}</span>
              <span class="map-region-badge">Сменить</span>
            </button>
          </div>
          <div class="map-region-dd" id="mapRegionDd">
            ${mapData.maps.map(m => `
              <button class="dd-item ${m.id === def.id ? 'active' : ''}" onclick="selectMapRegion(${m.id})">
                <span>${esc(m.name)}</span>
                ${m.id === def.id ? '<span style="color:var(--gold);font-size:11px;">●</span>' : ''}
              </button>`).join('')}
          </div>
          <div class="map-search-row">
            <div class="map-search-wrap">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="11" cy="11" r="7"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>
              <input class="map-search-input" id="mapSearchInput" value="${esc(mapState.search)}" placeholder="Поиск меток в регионе..." oninput="onMapSearch(this.value)" />
              ${mapState.search ? `<button class="map-search-clear" onclick="document.getElementById('mapSearchInput').value='';onMapSearch('')">✕</button>` : ''}
            </div>
          </div>
          <div class="map-body">
            <div class="map-rail" id="mapRail"></div>
            <div class="map-pane" id="mapPane"></div>
          </div>
          <div class="map-panel-ft">
            <button class="map-reset-btn" id="mapResetBtn" onclick="resetMapSelection()">Сбросить</button>
          </div>
        </div>

        <!-- Attached Quick-Action Strip -->
        <div class="map-strip">
          <button class="map-strip-btn" id="mapCollapseBtn" title="Свернуть / развернуть панель" onclick="toggleMapDock()">
            <svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="${mapState.dockCollapsed ? '9 18 15 12 9 6' : '15 18 9 12 15 6'}"/></svg>
          </button>
          <button class="map-strip-btn" title="Центрировать на игроке" onclick="centerMapOnPlayer()">
            <svg class="ico ico-sm" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M12 2v4m0 12v4M2 12h4m12 0h4"/></svg>
          </button>
          <div class="map-strip-pins" id="mapStripPins" style="display:none;"></div>
        </div>
      </div>

      <!-- Bottom-Left Floating Controls (Floor Filter + Teleports + Hide Collected) -->
      <div class="map-bl">
        <div class="map-bl-card">
          ${def.has_underground ? `
            <div class="map-bl-seg" id="mapFloorSeg" title="Фильтр по уровням">
              <button data-fm="all" class="${mapState.floorMode === 'all' ? 'active' : ''}" onclick="setMapFloorMode('all')">Все уровни</button>
              <button data-fm="surface" class="${mapState.floorMode === 'surface' ? 'active' : ''}" onclick="setMapFloorMode('surface')">Поверхность</button>
              <button data-fm="underground" class="${mapState.floorMode === 'underground' ? 'active' : ''}" onclick="setMapFloorMode('underground')">Подземелье</button>
            </div>` : ''}
          <label class="map-toggle-row" onclick="toggleMapTeleports()">
            <span class="switch ${mapState.showTeleports ? 'on' : ''}" id="mapTpSwitch"></span>
            <span>Телепорты</span>
          </label>
          <label class="map-toggle-row" onclick="toggleMapHideCollected()">
            <span class="switch ${mapState.hideCollected ? 'on' : ''}" id="mapHideColSwitch"></span>
            <span>Скрыть собранные</span>
          </label>
          <label class="map-toggle-row" onclick="toggleMapSiteEntrances()">
            <span class="switch ${mapState.showSiteEntrances ? 'on' : ''}" id="mapSitesSwitch"></span>
            <span>Входы подземелий</span>
          </label>
        </div>
      </div>

      <!-- Top-Right Live Status & Utility Buttons -->
      <div class="map-tr">
        <div class="map-status-pill" id="mapLiveStatus" style="display:none;"></div>
        <div class="map-tools">
          <button class="map-strip-btn ${mapState.routeMode ? 'active' : ''}" id="mapRouteBtn" title="Режим построения маршрута" onclick="toggleMapRouteMode()">
            <svg class="ico ico-sm" viewBox="0 0 24 24"><circle cx="6" cy="18" r="2.2"/><path d="M6 15.8V9a3.5 3.5 0 0 1 7 0v6a3.5 3.5 0 0 0 7 0V6"/><polyline points="17 9 20 6 23 9"/></svg>
          </button>
          <button class="map-strip-btn ${mapState.showRegions ? 'active' : ''}" id="mapRegBtn" title="Названия регионов" onclick="toggleMapRegions()">
            <svg class="ico ico-sm" viewBox="0 0 24 24"><path d="M4 7V4h16v3M9 20h6M12 4v16"/></svg>
          </button>
          <button class="map-strip-btn" title="Подогнать масштаб под метки" onclick="fitMapToView()">
            <svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" y1="3" x2="14" y2="10"/><line x1="3" y1="21" x2="10" y2="14"/></svg>
          </button>
          <button class="map-strip-btn" id="mapSettingsBtn" title="Настройки карты" onclick="openMapSettings()">
            <svg class="ico ico-sm" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.09a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.09a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>
          </button>
        </div>
      </div>

      <!-- Route Mode Floating HUD -->
      <div class="map-route-bar" id="mapRouteBar"></div>

      <!-- Multi-Level Underground Site Banner -->
      <div class="map-site-banner" id="mapSiteBanner"></div>

      <!-- Bottom-Right Stacked Controls: Floor Switcher (when inside dungeon) + Vertical Zoom -->
      <div class="map-br-stack">
        <div class="map-floor-switcher" id="mapFloorSwitcher"></div>
        <div class="map-br">
          <button class="map-zoom-btn" title="Приблизить" onclick="mapZoomStep(1.25)">+</button>
          <input type="range" class="map-zoom-slider" id="mapZoomSlider" min="0" max="100" value="35" oninput="onMapZoomSlider(this.value)" />
          <button class="map-zoom-btn" title="Отдалить" onclick="mapZoomStep(0.8)">−</button>
          <span class="map-zoom-pct" id="mapZoomPct">14%</span>
        </div>
      </div>

      <!-- Marker Detail Popover -->
      <div class="map-popover" id="mapPopover"></div>
    </div>`;

  updateMapLiveStatus();
  renderMapSidebarBody();
  renderMapQuickStrip();
  renderMapSiteControls();
  renderMapRouteBar();
  syncOverlayLabelsState();
  bindMapCanvasInteractions();
  syncZoomSlider();
  fetchMapPoints();
  scheduleMapDraw();
}

function toggleSimpleEvents() {
  simpleEvents = !simpleEvents;
  localStorage.setItem('aaru_simple_events', simpleEvents ? '1' : '0');
  renderEvents();
}

const EV_PALETTE_EVENT = ['#e8d49a', '#8cc5dd', '#d9bdd4', '#9fd4cc', '#f3b37c', '#b7c7eb'];
const EV_PALETTE_BANNER = ['#d6f3f7', '#94d5dc', '#f7a75b', '#e6e0f0'];

function isNoiseEvent(e) {
  if (e.kind === 'Astral') return true;
  // Filter out permanent / multi-patch events (> 65 days)
  const durDays = (e.end - e.start) / 86400;
  if (durDays > 65) return true;
  const t = (e.title || '').toLowerCase();
  // Filter out shop booster bundles, world quest notices, TCG, rhythm game notices
  const noisy = [
    'наборы помощи приключенцам', 'booster bundle',
    'описание задания мира', 'world quest overview',
    'священный призыв семерых', 'genius invokation tcg',
    'репертуар мириад мелодий', 'repertoire of myriad melodies',
  ];
  return noisy.some(kw => t.includes(kw));
}

function isBattlePassEvent(e) {
  const t = (e.title || '').toLowerCase();
  return t.includes('бп ') || t.includes('«бп') || t.includes('battle pass') || t.includes('боевой пропуск');
}

function isWeaponBanner(e) {
  const t = (e.title || '').toLowerCase();
  return t.includes('воплощение божества') || t.includes('epitome invocation');
}

function isChronicledBanner(e) {
  const t = (e.title || '').toLowerCase();
  return t.includes('молитва хроник') || t.includes('chronicled wish');
}

function shortEventTitle(e) {
  let t = (e.title || '').trim();
  // Clean up noisy prefixes like "Описание события «БП Наследие»" -> "БП Наследие"
  const bpM = t.match(/[«"](БП[^»"]+)[»"]/i);
  if (bpM) return bpM[1];
  // Clean up "Событие «Название»: ..." -> "Название"
  const evM = t.match(/^Событие\s+[«"]([^»"]+)[»"]/i);
  if (evM) return evM[1];
  // Clean up "Молитва «Название»: повышен шанс ... Имя (Стихия)!"
  if (e.kind === 'Banner') {
    if (isWeaponBanner(e)) return 'Воплощение божества — Оружие';
    const qm = t.match(/[«"]([^»"]+)[»"]/);
    const charM = t.match(/[»"]\s+([А-ЯЁA-Z][а-яёa-zA-Z\s-]+?)\s*\(/);
    if (qm && charM) return `${qm[1]} — ${charM[1].trim()}`;
    if (qm) return qm[1];
  }
  // Cut long subtitle after colon if title is very long
  if (t.length > 48 && t.includes(':')) {
    return t.split(':')[0].trim();
  }
  return t;
}

// Greedy interval packing: packs non-overlapping (or touching) events onto shared lanes.
// `overlapTolSec` allows tiny boundary overlaps (e.g. back-to-back banners).
function packIntoLanes(items, overlapTolSec = 0) {
  const sorted = items.slice().sort((a, b) => a.start - b.start || a.end - b.end);
  const lanes = [];
  for (const ev of sorted) {
    let placed = false;
    for (const lane of lanes) {
      if (lane[lane.length - 1].end - overlapTolSec <= ev.start) {
        lane.push(ev);
        placed = true;
        break;
      }
    }
    if (!placed) lanes.push([ev]);
  }
  return lanes;
}

function fmtShortDate(ts) {
  const d = new Date(ts * 1000);
  return `${String(d.getDate()).padStart(2, '0')}.${String(d.getMonth() + 1).padStart(2, '0')}`;
}

function fmtFullDate(ts) {
  const d = new Date(ts * 1000);
  return `${fmtShortDate(ts)}.${d.getFullYear()} ${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}

let evClockTimer = null;
let evLiveMeta = null;

function fmtRelTime(sec) {
  const s = Math.max(0, Math.floor(sec));
  const d = Math.floor(s / 86400);
  const h = Math.floor((s % 86400) / 3600);
  if (d > 0) return `${d}д ${h}ч`;
  const m = Math.floor((s % 3600) / 60);
  if (h > 0) return `${h}ч ${m}м`;
  const ss = s % 60;
  return `${String(m).padStart(2, '0')}:${String(ss).padStart(2, '0')}`;
}

function updateEventsClock() {
  if (currentPage !== 'events' || !evLiveMeta) return;
  const line = document.getElementById('evNowLine');
  const pill = document.getElementById('evNowPill');
  if (!line || !pill) return;
  const nowDate = new Date();
  const nowSec = nowDate.getTime() / 1000;
  const nowX = ((nowSec - evLiveMeta.winStartSec) / 86400) * evLiveMeta.dayW;
  line.style.left = `${nowX}px`;
  pill.textContent = `${String(nowDate.getHours()).padStart(2, '0')}:${String(nowDate.getMinutes()).padStart(2, '0')}:${String(nowDate.getSeconds()).padStart(2, '0')}`;
  document.querySelectorAll('#page-events .ev-time-pill[data-target]').forEach(el => {
    const target = Number(el.dataset.target);
    if (!Number.isFinite(target)) return;
    el.textContent = fmtRelTime(target - nowSec);
  });
}

function openEventDetail(evId, startTs) {
  if (!eventsData) return;
  const e = eventsData.events.find(x => x.id === evId && x.start === startTs) || eventsData.events.find(x => x.id === evId);
  if (!e) return;
  document.getElementById('launchModalBody').innerHTML = `
    <div class="modal-hd"><strong style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(e.title)}</strong><button class="btn btn-ghost btn-sm btn-icon" onclick="closeModals()">✕</button></div>
    <div class="modal-bd">
      ${e.banner ? `<img class="ev-detail-cover" src="${esc(e.banner)}" onerror="this.remove()" />` : ''}
      <div style="display:flex;gap:8px;flex-wrap:wrap;">
        <span class="pill">${fmtFullDate(e.start)} — ${fmtFullDate(e.end)}</span>
      </div>
      ${e.description ? `<div class="passive-desc" style="max-height:240px;overflow-y:auto;">${esc(e.description)}</div>` : `<div class="sub">Подробное описание отсутствует</div>`}
    </div>
    <div class="modal-ft"><button class="btn btn-primary btn-sm" onclick="closeModals()">Закрыть</button></div>`;
  openModal('modal-launch');
}

function renderEvents() {
  if (!eventsData) return;
  const DAY_W = 36;
  const nowDate = new Date();
  const nowSec = Math.floor(nowDate.getTime() / 1000);
  const todayStart = new Date(nowDate.getFullYear(), nowDate.getMonth(), nowDate.getDate());

  // Calendar starts 4 days before the previous patch and ends 4 days after the current patch.
  const vers = (eventsData.versions || []).slice().sort((a, b) => a.start - b.start);
  let curVerIdx = -1;
  for (let i = 0; i < vers.length; i++) {
    if (vers[i].start <= nowSec) curVerIdx = i;
  }
  const curPatchStart = curVerIdx >= 0 ? vers[curVerIdx].start : nowSec;
  const prevPatchStart = curVerIdx > 0
    ? vers[curVerIdx - 1].start
    : curPatchStart - 42 * 86400;
  const curPatchEnd = (curVerIdx >= 0 && curVerIdx + 1 < vers.length)
    ? vers[curVerIdx + 1].start
    : (curVerIdx >= 0 && vers[curVerIdx].end ? vers[curVerIdx].end : curPatchStart + 42 * 86400);

  const prevPatchDate = new Date((prevPatchStart - 4 * 86400) * 1000);
  const winStartDate = new Date(prevPatchDate.getFullYear(), prevPatchDate.getMonth(), prevPatchDate.getDate());
  const winStartSec = Math.floor(winStartDate.getTime() / 1000);
  const endBoundDate = new Date((curPatchEnd + 4 * 86400) * 1000);
  const winEndDate = new Date(endBoundDate.getFullYear(), endBoundDate.getMonth(), endBoundDate.getDate() + 1);
  const winEndSec = Math.floor(winEndDate.getTime() / 1000);

  const clean = eventsData.events.filter(e => !isNoiseEvent(e) && e.end > winStartSec && e.start < winEndSec);
  const totalDays = Math.max(14, Math.round((winEndSec - winStartSec) / 86400));
  const canvasW = totalDays * DAY_W;

  const MONTHS_RU = ['Январь', 'Февраль', 'Март', 'Апрель', 'Май', 'Июнь', 'Июль', 'Август', 'Сентябрь', 'Октябрь', 'Ноябрь', 'Декабрь'];
  const DOW_RU = ['Вс', 'Пн', 'Вт', 'Ср', 'Чт', 'Пт', 'Сб'];
  let calHtml = '';
  for (let i = 0; i < totalDays; i++) {
    const d = new Date(winStartDate.getTime() + i * 86400_000);
    const x = i * DAY_W;
    if (i === 0 || d.getDate() === 1) {
      calHtml += `<span class="ev-month" style="left:${x}px;">${MONTHS_RU[d.getMonth()]}</span>`;
    }
    const isToday = d.getTime() === todayStart.getTime();
    calHtml += `<div class="ev-day-cell ${isToday ? 'today' : ''}" style="left:${x}px;"><span class="ev-dow">${DOW_RU[d.getDay()]}</span><span class="ev-dom">${d.getDate()}</span></div>`;
  }

  const nowX = ((nowSec - winStartSec) / 86400) * DAY_W;
  const nowTimeStr = `${String(nowDate.getHours()).padStart(2, '0')}:${String(nowDate.getMinutes()).padStart(2, '0')}:${String(nowDate.getSeconds()).padStart(2, '0')}`;
  const tzName = Intl.DateTimeFormat().resolvedOptions().timeZone || 'Местное время';
  evLiveMeta = { winStartSec, dayW: DAY_W };

  // Build Paimon.moe-style grouped lanes:
  // 1) Gameplay events (packed into minimal non-overlapping lanes)
  // 2) Character banners (packed), Weapon banners (1 lane), Chronicled banners (1 lane)
  // 3) Spiral Abyss (1 lane), Imaginarium Theater (1 lane), Battle Pass (1 lane)
  const bpEvs = clean.filter(e => e.kind === 'Event' && isBattlePassEvent(e));
  const normalEvs = clean.filter(e => e.kind === 'Event' && !isBattlePassEvent(e));
  const weapBanners = clean.filter(e => e.kind === 'Banner' && isWeaponBanner(e));
  const chronBanners = clean.filter(e => e.kind === 'Banner' && isChronicledBanner(e));
  const charBanners = clean.filter(e => e.kind === 'Banner' && !isWeaponBanner(e) && !isChronicledBanner(e));
  const abyssEvs = clean.filter(e => e.kind === 'Abyss');
  const theaterEvs = clean.filter(e => e.kind === 'Theater');

  const laneSpecs = [
    ...packIntoLanes(normalEvs, 60).map((items, idx) => ({ items, color: EV_PALETTE_EVENT[idx % EV_PALETTE_EVENT.length] })),
    ...packIntoLanes(charBanners, 3600).map((items, idx) => ({ items, color: idx % 2 === 0 ? '#d6f3f7' : '#94d5dc' })),
    ...packIntoLanes(weapBanners, 3600).map(items => ({ items, color: '#f7a75b' })),
    ...packIntoLanes(chronBanners, 3600).map(items => ({ items, color: '#e4dff0' })),
    ...packIntoLanes(abyssEvs, 60).map(items => ({ items, color: '#4b9ae6' })),
    ...packIntoLanes(theaterEvs, 60).map(items => ({ items, color: '#8d8ce6' })),
    ...packIntoLanes(bpEvs, 3600).map(items => ({ items, color: '#d9bdd4' })),
  ];

  const lanesHtml = laneSpecs.map(lane => {
    const bars = lane.items.map((e, idx) => {
      const sSec = Math.max(winStartSec, e.start);
      const eSec = Math.min(winStartSec + totalDays * 86400, e.end);
      if (eSec <= sSec) return '';
      const x = ((sSec - winStartSec) / 86400) * DAY_W;
      const w = Math.max(28, ((eSec - sSec) / 86400) * DAY_W - 4);
      const nextEv = lane.items[idx + 1];
      const prevEv = lane.items[idx - 1];
      const hasRoomRight = !nextEv || ((nextEv.start - e.end) / 86400) * DAY_W >= 58;
      const hasRoomLeft = !prevEv || ((e.start - prevEv.end) / 86400) * DAY_W >= 58;
      const isFuture = e.start > nowSec;
      const isActive = e.start <= nowSec && e.end > nowSec;
      const pillHtml = (isFuture && hasRoomLeft)
        ? `<span class="ev-time-pill before" data-target="${e.start}" style="left:${Math.max(4, x - 8)}px;">${fmtRelTime(e.start - nowSec)}</span>`
        : ((isActive && hasRoomRight) ? `<span class="ev-time-pill" data-target="${e.end}" style="left:${x + w + 8}px;">${fmtRelTime(e.end - nowSec)}</span>` : '');
      const label = shortEventTitle(e);
      const tip = `${e.title} (${fmtFullDate(e.start)} — ${fmtFullDate(e.end)})`;
      return `
        ${pillHtml}
        <div class="ev-bar" style="left:${x}px;width:${w}px;--ev-bg:${lane.color};" title="${esc(tip)}" onclick="openEventDetail(${e.id},${e.start})">
          ${(!simpleEvents && e.banner) ? `<img class="ev-bar-img" src="${esc(e.banner)}" loading="lazy" onerror="this.remove()" />` : ''}
          <span class="ev-bar-title">${esc(label)}</span>
        </div>`;
    }).join('');
    return `<div class="ev-lane">${bars}</div>`;
  }).join('');

  document.getElementById('page-events').innerHTML = `
    <div class="page-head">
      <div>
        <div class="h1">Лента событий</div>
        <div class="sub">Местное время (${esc(tzName)}) · Перетаскивайте ленту мышкой (история доступна слева)</div>
      </div>
      <div style="display:flex;align-items:center;gap:14px;flex-wrap:wrap;">
        <label style="display:flex;align-items:center;gap:8px;font-size:12.5px;color:var(--text-2);cursor:pointer;" onclick="toggleSimpleEvents()">
          <span class="switch ${simpleEvents ? 'on' : ''}"></span>Упрощённый режим
        </label>
      </div>
    </div>
    <div class="ev-shell ${simpleEvents ? 'ev-simple' : ''}">
      <div class="ev-scroll" id="evScroll">
        <div class="ev-canvas" style="width:${canvasW}px;--day-w:${DAY_W}px;">
          <div class="ev-grid-bg"></div>
          <div class="ev-cal-head">${calHtml}</div>
          <div class="ev-now-line" id="evNowLine" style="left:${nowX}px;"><span class="ev-now-pill" id="evNowPill">${nowTimeStr}</span></div>
          <div class="ev-rows">${lanesHtml || `<div class="sub" style="padding:20px;">События загружаются...</div>`}</div>
        </div>
      </div>
    </div>`;

  // Enable drag-to-scroll and scroll so Today sits comfortably near the left (history is scrollable to the left)
  const sc = document.getElementById('evScroll');
  if (sc) {
    sc.scrollLeft = Math.max(0, nowX - 3 * DAY_W);
    let down = false, startX = 0, startScroll = 0;
    sc.onmousedown = (ev) => {
      if (ev.target.closest('.ev-bar')) return;
      down = true; startX = ev.pageX; startScroll = sc.scrollLeft;
      sc.classList.add('dragging');
    };
    window.addEventListener('mouseup', () => { if (down) { down = false; sc.classList.remove('dragging'); } });
    sc.onmousemove = (ev) => { if (!down) return; ev.preventDefault(); sc.scrollLeft = startScroll - (ev.pageX - startX); };
    sc.onwheel = (ev) => {
      if (Math.abs(ev.deltaY) > Math.abs(ev.deltaX)) {
        sc.scrollLeft += ev.deltaY;
        ev.preventDefault();
      }
    };
  }
  if (evClockTimer) clearInterval(evClockTimer);
  evClockTimer = setInterval(updateEventsClock, 1000);
}

// ==================== SETTINGS MODAL ====================
let mapCacheInfo = null;
let mapDlSelected = new Set([2]); // Teyvat by default
let mapDlIncludeL0 = false;
let mapDlDuringGame = false;
let lastTileDlRunning = false;

function fmtBytes(b) {
  if (b >= 1024 * 1024 * 1024) return (b / (1024 * 1024 * 1024)).toFixed(2) + ' ГБ';
  if (b >= 1024 * 1024) return (b / (1024 * 1024)).toFixed(1) + ' МБ';
  if (b >= 1024) return Math.round(b / 1024) + ' КБ';
  return b + ' Б';
}

function updateTileDownloadBar(p) {
  const bar = document.getElementById('dlBar');
  const txt = document.getElementById('dlText');
  const meta = document.getElementById('dlMeta');
  const fill = document.getElementById('dlFill');
  const dot = document.getElementById('dlDot');
  if (!bar || !p) return;

  if (p.running) {
    lastTileDlRunning = true;
    bar.classList.add('open');
    const pct = p.total > 0 ? Math.min(100, Math.round((p.done / p.total) * 100)) : 0;
    const statusText = p.paused
      ? `Скачивание карты (${p.label}) — пауза: игра запущена`
      : `Скачивание карты: ${p.label}`;
    const metaText = `${grouped(p.done)} / ${grouped(p.total)} (${pct}%)${p.bytes > 0 ? ' · ' + fmtBytes(p.bytes) : ''}`;
    if (dot) dot.className = p.paused ? 'dot' : 'dot live';
    if (txt) txt.textContent = statusText;
    if (meta) meta.textContent = metaText;
    if (fill) fill.style.width = `${pct}%`;

    const inl = document.getElementById('mapDlInlineBar');
    if (inl) {
      inl.classList.add('open');
      const itxt = document.getElementById('mapDlInlineText');
      const imeta = document.getElementById('mapDlInlineMeta');
      const ifill = document.getElementById('mapDlInlineFill');
      if (itxt) itxt.textContent = statusText;
      if (imeta) imeta.textContent = metaText;
      if (ifill) ifill.style.width = `${pct}%`;
    }
  } else {
    bar.classList.remove('open');
    document.getElementById('mapDlInlineBar')?.classList.remove('open');
    if (lastTileDlRunning) {
      lastTileDlRunning = false;
      showToast(`Загрузка карты завершена (${grouped(p.done)} тайлов)`, 'ok');
      if (document.getElementById('modal-map-settings')?.classList.contains('open')) {
        refreshSettingsMapPane();
      }
    }
  }
  const btnStart = document.getElementById('mapDlStartBtn');
  const btnCancel = document.getElementById('mapDlCancelBtn');
  const btnClear = document.getElementById('mapDlClearBtn');
  if (btnStart) btnStart.disabled = p.running || !mapDlSelected.size;
  if (btnCancel) btnCancel.style.display = p.running ? '' : 'none';
  if (btnClear) btnClear.disabled = p.running;
}

async function refreshSettingsMapPane() {
  const pane = document.getElementById('msp-cache');
  if (!pane) return;
  mapCacheInfo = await invoke('get_map_cache_info');
  const info = mapCacheInfo;
  const allSelected = info.regions.length > 0 && info.regions.every(r => mapDlSelected.has(r.id));
  const totalSelectedTiles = info.regions
    .filter(r => mapDlSelected.has(r.id))
    .reduce((acc, r) => acc + (mapDlIncludeL0 ? r.tiles_full : r.tiles_std), 0);

  pane.innerHTML = `
    <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;">
      <div class="kicker" style="margin:0;">Предзагрузка тайлов карты</div>
      <button class="btn btn-sm btn-ghost" style="height:26px;padding:0 9px;font-size:11.5px;" onclick="toggleMapDlSelectAll()">
        ${allSelected ? 'Убрать выделение' : 'Выделить все'}
      </button>
    </div>
    <div class="sub" style="margin-top:-6px;">Кэш на диске: <strong style="color:var(--text-1);font-family:var(--font-mono);">${fmtBytes(info.cache_bytes)}</strong> · Уже скачанные тайлы пропускаются автоматически.</div>
    <div class="map-dl-inline ${info.progress.running ? 'open' : ''}" id="mapDlInlineBar">
      <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;font-size:12px;">
        <span id="mapDlInlineText" style="color:var(--text-1);font-weight:500;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">Скачивание карты...</span>
        <span id="mapDlInlineMeta" style="font-family:var(--font-mono);font-size:11px;color:var(--text-2);flex-shrink:0;">0%</span>
      </div>
      <div class="dl-bar-track"><div class="dl-bar-fill" id="mapDlInlineFill" style="width:0%;"></div></div>
    </div>
    <div style="display:flex;flex-direction:column;gap:4px;">
      ${info.regions.map(r => {
        const checked = mapDlSelected.has(r.id);
        const target = mapDlIncludeL0 ? r.tiles_full : r.tiles_std;
        return `
          <div class="list-row" style="margin:0;padding:7px 10px;cursor:pointer;" onclick="toggleMapDlRegion(${r.id})">
            <div style="display:flex;align-items:center;gap:9px;">
              <span class="chk ${checked ? 'on' : ''}">${checked ? '<svg class="ico ico-sm" viewBox="0 0 24 24"><polyline points="20 6 9 17 4 12"/></svg>' : ''}</span>
              <strong>${esc(r.name)}</strong>
            </div>
            <span style="font-family:var(--font-mono);font-size:11.5px;color:var(--text-3);">${grouped(r.cached_tiles)} / ${grouped(target)}</span>
          </div>`;
      }).join('')}
    </div>
    <div class="list-row" style="margin-top:4px;">
      <div><strong>Максимальная детализация (уровень 0)</strong><div class="sub">Существенно увеличивает объём загрузки</div></div>
      <span class="switch ${mapDlIncludeL0 ? 'on' : ''}" onclick="mapDlIncludeL0=!mapDlIncludeL0;refreshSettingsMapPane()"></span>
    </div>
    <div class="list-row">
      <div><strong>Скачивать и во время игры</strong><div class="sub">Если выключено, загрузка встаёт на паузу при запуске Genshin Impact</div></div>
      <span class="switch ${mapDlDuringGame ? 'on' : ''}" onclick="mapDlDuringGame=!mapDlDuringGame;this.classList.toggle('on')"></span>
    </div>
    <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;margin-top:4px;">
      <button class="btn btn-primary btn-sm" id="mapDlStartBtn" ${info.progress.running || !mapDlSelected.size ? 'disabled' : ''} onclick="startTileDownload()">
        Скачать выбранные (${grouped(totalSelectedTiles)} тайлов)
      </button>
      <button class="btn btn-danger btn-sm" id="mapDlCancelBtn" style="${info.progress.running ? '' : 'display:none;'}" onclick="cancelTileDownload()">Отменить</button>
      <button class="btn btn-sm" onclick="invoke('open_folder',{kind:'map_tiles'})">Открыть папку тайлов</button>
      <button class="btn btn-danger btn-sm" id="mapDlClearBtn" ${info.progress.running || info.cache_bytes === 0 ? 'disabled' : ''} onclick="confirmClearMapCache(this)">Очистить данные</button>
    </div>`;
  updateTileDownloadBar(info.progress);
}

function toggleMapDlSelectAll() {
  if (!mapCacheInfo) return;
  const allSelected = mapCacheInfo.regions.length > 0 && mapCacheInfo.regions.every(r => mapDlSelected.has(r.id));
  if (allSelected) {
    mapDlSelected.clear();
  } else {
    mapDlSelected = new Set(mapCacheInfo.regions.map(r => r.id));
  }
  refreshSettingsMapPane();
}

async function confirmClearMapCache(btn) {
  if (!btn.dataset.armed) {
    btn.dataset.armed = '1';
    btn.textContent = 'Точно очистить?';
    setTimeout(() => {
      if (btn.isConnected && btn.dataset.armed) {
        delete btn.dataset.armed;
        btn.textContent = 'Очистить данные';
      }
    }, 4000);
    return;
  }
  try {
    const freed = await invoke('clear_map_tile_cache');
    mapTileCache.clear();
    showToast(`Кэш карты очищен (${fmtBytes(freed)})`, 'ok');
    await refreshSettingsMapPane();
    if (currentPage === 'map') scheduleMapDraw();
  } catch (e) {
    showToast(String(e), 'bad');
  }
}

function toggleMapDlRegion(id) {
  if (mapDlSelected.has(id)) mapDlSelected.delete(id);
  else mapDlSelected.add(id);
  refreshSettingsMapPane();
}

async function startTileDownload() {
  try {
    await invoke('start_map_tile_download', {
      mapIds: Array.from(mapDlSelected),
      includeLevel0: mapDlIncludeL0,
      duringGame: mapDlDuringGame,
    });
    showToast('Предзагрузка карты запущена', 'info');
  } catch (e) {
    showToast(String(e), 'bad');
  }
}

async function cancelTileDownload() {
  await invoke('cancel_map_tile_download');
  showToast('Загрузка карты отменена', 'info');
}

async function openSettings(tab = 'general') {
  settingsCache = await invoke('get_settings');
  if (settingsCache.overlay_hotkey) mapState.overlayHotkey = settingsCache.overlay_hotkey;
  const autoOn = await invoke('autostart_status');
  const s = settingsCache;
  document.getElementById('settingsModalBody').innerHTML = `
    <div class="modal-hd"><strong>Настройки Aaru</strong><button class="btn btn-ghost btn-sm btn-icon" onclick="closeModals()">✕</button></div>
    <div class="settings-grid">
      <div class="settings-nav">
        <button class="nav-item ${tab==='general'?'active':''}" onclick="switchSetTab('general',this)">Общее и Трей</button>
        <button class="nav-item ${tab==='notifications'?'active':''}" onclick="switchSetTab('notifications',this)">Уведомления</button>
        <button class="nav-item ${tab==='hotkeys'?'active':''}" onclick="switchSetTab('hotkeys',this)">Горячие клавиши</button>
        <button class="nav-item ${tab==='capture'?'active':''}" onclick="switchSetTab('capture',this)">Захват и Игра</button>
        <button class="nav-item ${tab==='good'?'active':''}" onclick="switchSetTab('good',this)">Экспорт GOOD</button>
        <button class="nav-item ${tab==='accounts'?'active':''}" onclick="switchSetTab('accounts',this)">Аккаунты</button>
        <button class="nav-item ${tab==='updates'?'active':''}" onclick="switchSetTab('updates',this)">Обновления${hub?.update && ['available','downloading','installing','ready'].includes(hub.update.status) ? ' <span class="live-dot warn" style="width:6px;height:6px;margin-left:auto;"></span>' : ''}</button>
        <button class="nav-item ${tab==='backup'?'active':''}" onclick="switchSetTab('backup',this)">Бэкап данных</button>
        <button class="nav-item ${tab==='diag'?'active':''}" onclick="switchSetTab('diag',this)">Power Tools</button>
      </div>
      <div>
        <div class="settings-pane ${tab==='general'?'active':''}" id="sp-general">
          <div class="kicker">Окно, трей и автозапуск</div>
          <div class="list-row"><div><strong>Автозапуск с Windows</strong></div><span class="switch ${autoOn?'on':''}" onclick="toggleAutostart(this)"></span></div>
          <div class="list-row"><div><strong>Сворачивать в трей при закрытии</strong><div class="sub">Крестик скрывает окно в трей, захват продолжает работать</div></div><span class="switch ${s.close_to_tray?'on':''}" onclick="toggleSettingFlag('close_to_tray',this)"></span></div>
          <div class="list-row"><div><strong>Сворачивать при запуске игры</strong></div><span class="switch ${s.minimize_on_launch?'on':''}" onclick="toggleSettingFlag('minimize_on_launch',this)"></span></div>
          <div class="kicker" style="margin-top:6px;">Уведомления поверх игры</div>
          <div class="list-row"><div><strong>Попап синхронизации данных</strong><div class="sub">Сверху по центру экрана при подключении игры</div></div><span class="switch ${s.show_capture_popup?'on':''}" onclick="toggleSettingFlag('show_capture_popup',this)"></span></div>
          <div class="list-row"><div><strong>Живая лента изменений (лут)</strong><div class="sub">Слева внизу: мора, примогемы, предметы и апгрейды</div></div><span class="switch ${s.show_changes_popup?'on':''}" onclick="toggleSettingFlag('show_changes_popup',this)"></span></div>
        </div>
        <div class="settings-pane ${tab==='notifications'?'active':''}" id="sp-notifications">
          ${(() => {
            const n = Object.assign({
              enabled: true, sound: true, mute_in_game: false, group_notifications: true,
              dnd_enabled: false, dnd_start: '23:00', dnd_end: '08:00',
              resin_near: true, resin_near_threshold: 180, resin_full: true,
              checkin_available: true, transformer_ready: true,
              home_coin_near: true, home_coin_near_pct: 90, home_coin_full: true,
              daily_commissions: true, daily_commissions_time: '21:00',
              expeditions_done: true,
              event_started: true, event_ending_soon: true, event_ending_hours: 24,
            }, s.notifications || {});
            s.notifications = n;
            return `
              <div class="kicker">
                <span>Системные уведомления Windows</span>
                <button class="btn btn-sm" style="height:24px;padding:0 10px;font-size:11px;" onclick="invoke('test_notification');showToast('Тестовое уведомление отправлено','info')">Тест</button>
              </div>
              <div class="list-row">
                <div><strong>Включить уведомления</strong><div class="sub">Работают в фоне, даже когда Aaru свёрнута в трей</div></div>
                <span class="switch ${n.enabled?'on':''}" onclick="toggleNotifFlag('enabled',this)"></span>
              </div>
              <div class="list-row">
                <div><strong>Звук уведомлений</strong></div>
                <span class="switch ${n.sound?'on':''}" onclick="toggleNotifFlag('sound',this)"></span>
              </div>
              <div class="list-row">
                <div><strong>Не показывать во время игры</strong><div class="sub">Подавлять Windows-уведомления, пока запущен Genshin Impact</div></div>
                <span class="switch ${n.mute_in_game?'on':''}" onclick="toggleNotifFlag('mute_in_game',this)"></span>
              </div>
              <div class="list-row">
                <div><strong>Группировать уведомления</strong><div class="sub">Объединять несколько уведомлений в одно · пауза между отправками не менее 3 мин.</div></div>
                <span class="switch ${n.group_notifications !== false ? 'on' : ''}" onclick="toggleNotifFlag('group_notifications',this)"></span>
              </div>

              <div class="kicker" style="margin-top:10px;">Режим «Не беспокоить»</div>
              <div class="list-row">
                <div>
                  <strong>Тихие часы</strong>
                  <div class="sub">В указанный промежуток уведомления не присылаются</div>
                </div>
                <div class="notif-inline-ctrl">
                  <input class="notif-time-inp" type="time" value="${esc(n.dnd_start)}" onchange="setNotifVal('dnd_start', this.value)" title="Начало тихих часов" />
                  <span style="color:var(--text-3);font-size:12px;">—</span>
                  <input class="notif-time-inp" type="time" value="${esc(n.dnd_end)}" onchange="setNotifVal('dnd_end', this.value)" title="Конец тихих часов" />
                  <span class="switch ${n.dnd_enabled?'on':''}" onclick="toggleNotifFlag('dnd_enabled',this)"></span>
                </div>
              </div>

              <div class="kicker" style="margin-top:10px;">Ресурсы и активности HoYoLAB</div>
              <div class="list-row">
                <div><strong>Почти заполнена смола</strong><div class="sub">Уведомить при достижении указанного порога (из 200)</div></div>
                <div class="notif-inline-ctrl">
                  <input class="notif-num-inp" type="number" min="120" max="195" step="5" value="${n.resin_near_threshold}" onchange="setNotifVal('resin_near_threshold', Math.max(120, Math.min(195, Number(this.value)||180)))" />
                  <span class="switch ${n.resin_near?'on':''}" onclick="toggleNotifFlag('resin_near',this)"></span>
                </div>
              </div>
              <div class="list-row">
                <div><strong>Смола заполнена (200/200)</strong></div>
                <span class="switch ${n.resin_full?'on':''}" onclick="toggleNotifFlag('resin_full',this)"></span>
              </div>
              <div class="list-row">
                <div><strong>Доступна ежедневная отметка</strong><div class="sub">Если сегодня награда на сайте HoYoLAB ещё не забрана</div></div>
                <span class="switch ${n.checkin_available?'on':''}" onclick="toggleNotifFlag('checkin_available',this)"></span>
              </div>
              <div class="list-row">
                <div><strong>Доступен Параметрический преобразователь</strong></div>
                <span class="switch ${n.transformer_ready?'on':''}" onclick="toggleNotifFlag('transformer_ready',this)"></span>
              </div>
              <div class="list-row">
                <div><strong>Почти заполнены монеты Чайника</strong><div class="sub">Порог заполнения в процентах</div></div>
                <div class="notif-inline-ctrl">
                  <input class="notif-num-inp" type="number" min="50" max="98" step="5" value="${n.home_coin_near_pct}" onchange="setNotifVal('home_coin_near_pct', Math.max(50, Math.min(98, Number(this.value)||90)))" />
                  <span style="color:var(--text-3);font-size:11.5px;">%</span>
                  <span class="switch ${n.home_coin_near?'on':''}" onclick="toggleNotifFlag('home_coin_near',this)"></span>
                </div>
              </div>
              <div class="list-row">
                <div><strong>Монеты Чайника заполнены</strong></div>
                <span class="switch ${n.home_coin_full?'on':''}" onclick="toggleNotifFlag('home_coin_full',this)"></span>
              </div>
              <div class="list-row">
                <div><strong>Экспедиции завершены</strong><div class="sub">Когда есть готовые к сбору экспедиции</div></div>
                <span class="switch ${n.expeditions_done?'on':''}" onclick="toggleNotifFlag('expeditions_done',this)"></span>
              </div>
              <div class="list-row">
                <div><strong>Ежедневные поручения не выполнены / не забраны</strong><div class="sub">Напоминание после указанного местного времени</div></div>
                <div class="notif-inline-ctrl">
                  <input class="notif-time-inp" type="time" value="${esc(n.daily_commissions_time)}" onchange="setNotifVal('daily_commissions_time', this.value)" title="Время напоминания (местное)" />
                  <span class="switch ${n.daily_commissions?'on':''}" onclick="toggleNotifFlag('daily_commissions',this)"></span>
                </div>
              </div>

              <div class="kicker" style="margin-top:10px;">Игровые события</div>
              <div class="list-row">
                <div><strong>Началось новое событие</strong><div class="sub">Уведомление с названием события при его старте</div></div>
                <span class="switch ${n.event_started?'on':''}" onclick="toggleNotifFlag('event_started',this)"></span>
              </div>
              <div class="list-row">
                <div><strong>Событие скоро закончится</strong><div class="sub">За сколько часов до окончания напомнить</div></div>
                <div class="notif-inline-ctrl">
                  <input class="notif-num-inp" type="number" min="1" max="168" step="1" value="${n.event_ending_hours}" onchange="setNotifVal('event_ending_hours', Math.max(1, Math.min(168, Number(this.value)||24)))" />
                  <span style="color:var(--text-3);font-size:11.5px;">ч</span>
                  <span class="switch ${n.event_ending_soon?'on':''}" onclick="toggleNotifFlag('event_ending_soon',this)"></span>
                </div>
              </div>`;
          })()}
        </div>
        <div class="settings-pane ${tab==='hotkeys'?'active':''}" id="sp-hotkeys">
          <div class="kicker">Горячие клавиши приложения</div>
          <div class="list-row"><span>Глобальный поиск</span><span class="kbd">Ctrl + F</span></div>
          <div class="list-row"><span>Настройки Aaru</span><span class="kbd">Ctrl + ,</span></div>
          <div class="list-row"><span>Обновить интерфейс</span><span class="kbd">F5</span></div>
          <div class="sub" style="margin-top:6px;">Горячие клавиши оверлея и маршрутов находятся в настройках карты (иконка ⚙ на вкладке «Карта»).</div>
        </div>
        <div class="settings-pane ${tab==='capture'?'active':''}" id="sp-capture">
          <div class="kicker">Захват трафика и HoYoPlay</div>
          <div class="list-row"><div><strong>Автозапуск захвата при старте</strong></div><span class="switch ${s.auto_start_capture?'on':''}" onclick="toggleSettingFlag('auto_start_capture',this)"></span></div>
          <div class="list-row"><div><strong>Скрывать окно HoYoPlay</strong><div class="sub">Скрывает окно лаунчера при запуске игры через Aaru</div></div><span class="switch ${s.hide_launcher?'on':''}" onclick="toggleSettingFlag('hide_launcher',this)"></span></div>
        </div>
        <div class="settings-pane ${tab==='good'?'active':''}" id="sp-good">
          <div class="kicker">Фильтры экспорта GOOD</div>
          <div class="list-row"><span>Мин. уровень персонажей</span><div class="stepper"><button onclick="stepGood('min_character_level',-1,1,90,this)">−</button><span>${s.export_settings.min_character_level}</span><button onclick="stepGood('min_character_level',1,1,90,this)">+</button></div></div>
          <div class="list-row"><span>Мин. редкость артефактов ★</span><div class="stepper"><button onclick="stepGood('min_artifact_rarity',-1,1,5,this)">−</button><span>${s.export_settings.min_artifact_rarity}</span><button onclick="stepGood('min_artifact_rarity',1,1,5,this)">+</button></div></div>
          <div class="list-row"><span>Мин. редкость оружия ★</span><div class="stepper"><button onclick="stepGood('min_weapon_rarity',-1,1,5,this)">−</button><span>${s.export_settings.min_weapon_rarity}</span><button onclick="stepGood('min_weapon_rarity',1,1,5,this)">+</button></div></div>
          <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;margin-top:6px;">
            <button class="btn btn-primary btn-sm" onclick="exportGood(true)">Экспортировать GOOD JSON</button>
            <button class="btn btn-sm" onclick="exportGood(false)">Скопировать в буфер</button>
          </div>
        </div>
        <div class="settings-pane ${tab==='accounts'?'active':''}" id="sp-accounts">
          <div class="kicker">Игровые аккаунты и связка с HoYoLAB</div>
          ${(hub?.profiles || []).map(p => {
            const hm = hoyoStatusMeta(p.hoyolab_status);
            const hasKey = !!(hub && (hub.capture_progress?.key_found || hub.saved_key) && hub.saved_key_uid === p.uid);
            return `
              <div class="acc-hoyo-card ${hasKey ? 'has-key' : ''}">
                <div class="acc-hoyo-row">
                  <div>
                    <div style="display:flex;align-items:center;gap:6px;flex-wrap:wrap;">
                      <strong>${esc(p.nickname || 'UID')} (${p.uid})</strong>
                      <span class="region-tag">${esc(p.region || 'EU')}</span>
                      ${hasKey ? `<span class="key-badge" title="Сохранённый ключ данных относится к этому аккаунту"><svg class="key-badge-ico" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="7.5" cy="15.5" r="4.5"/><path d="m21 2-9.6 9.6"/><path d="m15.5 7.5 3 3L22 7l-3-3"/></svg>Ключ данных</span>` : ''}
                    </div>
                    <div class="sub">${p.items} предм. · ${p.characters} перс. · ${p.achievements} ачивок</div>
                  </div>
                  <button class="btn btn-danger btn-sm" onclick="confirmDelProfile(this,${p.uid})">Удалить</button>
                </div>
                <div class="acc-hoyo-row" style="padding-top:6px;border-top:1px solid var(--border-subtle);">
                  <div style="display:flex;align-items:center;gap:7px;font-size:12px;color:var(--text-2);">
                    <span class="live-dot ${hm.dot}"></span>
                    <span>HoYoLAB: <strong style="color:var(--text-1);">${hm.acc}</strong></span>
                  </div>
                  <div style="display:flex;align-items:center;gap:6px;flex-wrap:wrap;">
                    ${p.hoyolab_linked ? `
                      <button class="btn btn-sm" onclick="doRefreshHoYo(${p.uid})">Проверить</button>
                      <button class="btn btn-sm" onclick="doOpenHoYoLogin(${p.uid})">Войти заново</button>
                      <button class="btn btn-danger btn-sm" onclick="doLogoutHoYo(${p.uid})">Разлогиниться</button>
                    ` : `
                      <button class="btn btn-primary btn-sm" onclick="doOpenHoYoLogin(${p.uid})">Войти в HoYoLAB</button>
                      <button class="btn btn-ghost btn-sm" onclick="document.getElementById('hoyoCkWrap_${p.uid}').style.display='flex'">Cookie</button>
                    `}
                  </div>
                </div>
                <div id="hoyoCkWrap_${p.uid}" style="display:none;gap:6px;align-items:center;margin-top:4px;">
                  <input class="input" id="hoyoCkInp_${p.uid}" placeholder="ltuid_v2=...; ltoken_v2=..." style="flex:1;height:28px;font-size:11.5px;" />
                  <button class="btn btn-primary btn-sm" onclick="doSaveHoYoCookie(${p.uid})">Сохранить</button>
                </div>
              </div>`;
          }).join('') || `<div class="sub">Сначала войдите в игру при включённом захвате, чтобы появился игровой профиль.</div>`}
          <button class="btn btn-sm" onclick="invoke('open_folder',{kind:'profiles'})">Открыть папку профилей</button>
        </div>
        <div class="settings-pane ${tab==='updates'?'active':''}" id="sp-updates">
          <div class="kicker">Обновления приложения</div>
          <div id="sp-updates-live"></div>
          <div class="kicker" style="margin-top:14px;">Автообновление</div>
          <div class="list-row">
            <div>
              <strong>Автоматически проверять обновления</strong>
              <div class="sub">При запуске Aaru и каждые 4 часа</div>
            </div>
            <span class="switch ${s.auto_check_updates !== false ? 'on' : ''}" onclick="toggleSettingFlag('auto_check_updates',this)"></span>
          </div>
          <div class="list-row">
            <div>
              <strong>Автоматически скачивать и устанавливать</strong>
              <div class="sub">Скачивает новую версию в фоне и предлагает перезапустить Aaru</div>
            </div>
            <span class="switch ${s.auto_install_updates ? 'on' : ''}" onclick="toggleSettingFlag('auto_install_updates',this)"></span>
          </div>
        </div>
        <div class="settings-pane ${tab==='backup'?'active':''}" id="sp-backup">
          <div class="kicker">Резервная копия</div>
          <div class="list-row"><div><strong>Экспорт архива (.zip)</strong><div class="sub">Профили, отметки карты, цели планировщика</div></div><button class="btn btn-primary btn-sm" onclick="doExportBackup()">Создать бэкап</button></div>
        </div>
        <div class="settings-pane ${tab==='diag'?'active':''}" id="sp-diag">
          <div class="kicker">Power Tools</div>
          <div class="list-row"><div><strong>Traffic Probe (запись трафика)</strong></div><span class="switch" onclick="this.classList.toggle('on');invoke('set_probe_enabled',{enabled:this.classList.contains('on')})"></span></div>
          <button class="btn btn-sm" onclick="invoke('open_folder',{kind:'logs'})">Открыть папку логов</button>
        </div>
      </div>
    </div>`;
  openModal('modal-settings');
  renderSettingsUpdateLive();
}

function fmtBytesMb(bytes) {
  if (!bytes || bytes <= 0) return '0 МБ';
  return (bytes / (1024 * 1024)).toFixed(1) + ' МБ';
}

function renderReleaseNotesHtml(md) {
  if (!md) return '';
  return esc(md)
    .split(/\r?\n/)
    .map(line => {
      const t = line.trim();
      if (!t) return '<div style="height:6px;"></div>';
      if (t.startsWith('### ')) return `<div class="upd-rn-h3">${t.slice(4)}</div>`;
      if (t.startsWith('## ')) return `<div class="upd-rn-h2">${t.slice(3)}</div>`;
      const fmtInline = s => s
        .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
        .replace(/`([^`]+)`/g, '<code class="upd-rn-code">$1</code>');
      if (t.startsWith('- ')) return `<div class="upd-rn-li">• ${fmtInline(t.slice(2))}</div>`;
      return `<div class="upd-rn-p">${fmtInline(t)}</div>`;
    })
    .join('');
}

function renderSettingsUpdateLive() {
  const el = document.getElementById('sp-updates-live');
  if (!el) return;
  const u = hub?.update || { current_version: hub?.app_version || '—', status: 'idle' };
  const pct = u.total_bytes > 0 ? Math.min(100, Math.round((u.downloaded_bytes * 100) / u.total_bytes)) : 0;
  const busy = u.status === 'checking' || u.status === 'downloading' || u.status === 'installing';
  const statusMap = {
    idle: { dot: 'paused', text: 'Проверка ещё не выполнялась' },
    checking: { dot: 'warn', text: 'Проверка обновлений на GitHub...' },
    up_to_date: { dot: '', text: 'Установлена последняя версия' },
    available: { dot: 'warn', text: `Доступна новая версия v${u.latest_version || ''}` },
    downloading: { dot: 'warn', text: `Загрузка v${u.latest_version || ''} (${pct}%)` },
    installing: { dot: 'warn', text: 'Замена исполняемого файла...' },
    ready: { dot: '', text: `Версия v${u.latest_version || ''} установлена — нужен перезапуск` },
    error: { dot: 'bad', text: u.error || 'Ошибка обновления' },
  };
  const sm = statusMap[u.status] || statusMap.idle;
  const lastCheck = u.last_checked_at
    ? new Date(u.last_checked_at * 1000).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' })
    : null;

  el.innerHTML = `
    <div class="acc-hoyo-card ${u.status === 'ready' ? 'has-key' : ''}">
      <div class="acc-hoyo-row">
        <div>
          <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
            <strong style="font-size:14px;">Aaru v${esc(u.current_version)}</strong>
            ${u.latest_version && u.latest_version !== u.current_version ? `<span class="region-tag">→ v${esc(u.latest_version)}</span>` : ''}
          </div>
          <div style="display:flex;align-items:center;gap:6px;margin-top:4px;font-size:12px;color:var(--text-2);">
            <span class="live-dot ${sm.dot}"></span>
            <span>${esc(sm.text)}</span>
            ${lastCheck ? `<span style="color:var(--text-3);">· ${lastCheck}</span>` : ''}
          </div>
        </div>
        <div style="display:flex;align-items:center;gap:6px;flex-wrap:wrap;">
          ${u.status === 'ready' ? `
            <button class="btn btn-primary btn-sm" onclick="doRestartForUpdate()">Перезапустить и применить</button>
          ` : u.status === 'available' ? `
            <button class="btn btn-primary btn-sm" onclick="doInstallUpdate()">Скачать и установить</button>
          ` : `
            <button class="btn btn-primary btn-sm" ${busy ? 'disabled' : ''} onclick="doCheckForUpdates()">${u.status === 'checking' ? 'Проверка...' : 'Проверить обновления'}</button>
          `}
          ${u.release_url ? `<button class="btn btn-sm" onclick="invoke('open_external_url',{url:'${esc(u.release_url)}'})">GitHub</button>` : ''}
        </div>
      </div>
      ${(u.status === 'downloading' || u.status === 'installing') ? `
        <div style="margin-top:4px;">
          <div class="progress" style="height:6px;margin-top:4px;"><div style="width:${u.status === 'installing' ? 100 : pct}%;"></div></div>
          <div class="sub" style="font-family:var(--font-mono);font-size:11px;margin-top:4px;">
            ${u.status === 'installing' ? 'Проверка подписи и замена aaru.exe...' : `${fmtBytesMb(u.downloaded_bytes)} / ${fmtBytesMb(u.total_bytes)} (${pct}%)`}
          </div>
        </div>
      ` : ''}
      ${u.release_notes && (u.status === 'available' || u.status === 'ready' || u.status === 'up_to_date') ? `
        <div class="upd-notes-box">
          <div class="upd-notes-hd">${esc(u.release_name || ('Aaru v' + (u.latest_version || u.current_version)))}</div>
          <div class="upd-notes-body">${renderReleaseNotesHtml(u.release_notes)}</div>
        </div>
      ` : ''}
    </div>`;
}

async function doCheckForUpdates() {
  try {
    const snap = await invoke('check_for_updates');
    if (hub) hub.update = snap;
    updateChrome();
    if (currentPage === 'hub') renderHub();
    if (snap.status === 'up_to_date') showToast('Установлена актуальная версия Aaru', 'ok');
    else if (snap.status === 'available') showToast(`Доступна новая версия Aaru v${snap.latest_version}`, 'info');
    else if (snap.status === 'error' && snap.error) showToast(snap.error, 'bad');
  } catch (e) {
    showToast('Ошибка проверки обновлений: ' + e, 'bad');
  }
}

async function doInstallUpdate() {
  try {
    const snap = await invoke('install_update');
    if (hub) hub.update = snap;
    updateChrome();
    if (currentPage === 'hub') renderHub();
  } catch (e) {
    showToast('Ошибка установки обновления: ' + e, 'bad');
  }
}

async function doRestartForUpdate() {
  try {
    await invoke('restart_for_update');
  } catch (e) {
    showToast('Не удалось перезапустить Aaru: ' + e, 'bad');
  }
}
function switchSetTab(tab, btn) {
  const root = document.getElementById('modal-settings');
  if (!root) return;
  root.querySelectorAll('.settings-nav .nav-item').forEach(b => b.classList.remove('active'));
  btn.classList.add('active');
  root.querySelectorAll('.settings-pane').forEach(p => p.classList.remove('active'));
  root.querySelector('#sp-' + tab)?.classList.add('active');
}

async function openMapSettings(tab = 'overlay') {
  settingsCache = await invoke('get_settings');
  if (settingsCache.overlay_hotkey) mapState.overlayHotkey = settingsCache.overlay_hotkey;
  const s = settingsCache;
  const nearbyVal = Math.round(s.nearby_metres ?? 80);
  const radarVal = Math.round(s.radar_metres ?? 90);
  document.getElementById('mapSettingsModalBody').innerHTML = `
    <div class="modal-hd">
      <div style="display:flex;align-items:center;gap:8px;">
        <svg class="ico ico-sm" style="color:var(--gold);" viewBox="0 0 24 24"><polygon points="1 6 1 22 8 18 16 22 23 18 23 2 16 6 8 2 1 6"/><line x1="8" y1="2" x2="8" y2="18"/><line x1="16" y1="6" x2="16" y2="22"/></svg>
        <strong>Настройки карты</strong>
      </div>
      <button class="btn btn-ghost btn-sm btn-icon" onclick="closeModals()">✕</button>
    </div>
    <div class="settings-grid">
      <div class="settings-nav">
        <button class="nav-item ${tab==='overlay'?'active':''}" onclick="switchMapSetTab('overlay',this)">Оверлей и игра</button>
        <button class="nav-item ${tab==='radar'?'active':''}" onclick="switchMapSetTab('radar',this)">Радар и трекер</button>
        <button class="nav-item ${tab==='display'?'active':''}" onclick="switchMapSetTab('display',this)">Вид и маршруты</button>
        <button class="nav-item ${tab==='cache'?'active':''}" onclick="switchMapSetTab('cache',this)">Загрузка и кэш</button>
      </div>
      <div>
        <div class="settings-pane ${tab==='overlay'?'active':''}" id="msp-overlay">
          <div class="kicker">Оверлей-карта в игре</div>
          <div class="list-row">
            <div><strong>Горячая клавиша оверлея</strong><div class="sub">Короткое нажатие — вкл/выкл · Удержание — перемещение и масштаб</div></div>
            <div id="settingsOverlayHotkeyWrap" style="display:flex;align-items:center;gap:6px;"></div>
          </div>
          <div class="list-row">
            <div><strong>Позиция оверлей-карты</strong><div class="sub">Сбросить смещение и вернуть камеру на персонажа</div></div>
            <button class="btn btn-sm" onclick="invoke('center_map_overlay_on_player');showToast('Оверлей карты отцентрирован по игроку','ok')">Центрировать по игроку</button>
          </div>
          <div class="kicker" style="margin-top:6px;">Большая карта игры (M)</div>
          <div class="list-row">
            <div><strong>Метки поверх большой карты (M)</strong><div class="sub">Отрисовывает выбранные фильтры Aaru поверх игровой карты</div></div>
            <span class="switch ${s.on_game_map?'on':''}" onclick="toggleSettingFlag('on_game_map',this)"></span>
          </div>
          <div class="kicker" style="margin-top:6px;">Клавиши маршрута</div>
          <div class="list-row"><span>Переключение этапов маршрута</span><span class="kbd">← / →</span></div>
        </div>
        <div class="settings-pane ${tab==='radar'?'active':''}" id="msp-radar">
          <div class="kicker">Валидация данных сервера</div>
          <div class="list-row">
            <div><strong>Показывать круг радиуса</strong><div class="sub">Отображает зону проверки сундуков вокруг игрока на карте и оверлее</div></div>
            <span class="switch ${s.show_range?'on':''}" onclick="toggleSettingFlag('show_range',this)"></span>
          </div>
          <div class="list-row">
            <div><strong>Радиус валидации данных</strong><div class="sub">Дистанция проверки сундуков (40–130 м): меньше — точнее, больше — шире</div></div>
            <div style="display:flex;align-items:center;gap:8px;">
              <input type="range" min="40" max="130" step="5" value="${radarVal}" style="width:110px;accent-color:var(--gold);cursor:pointer;" oninput="onRadarMetresInput(this.value)" />
              <span id="radarMetresVal" style="font-family:var(--font-mono);font-size:12px;min-width:44px;text-align:right;color:var(--text-1);">${radarVal} м</span>
            </div>
          </div>
          <div class="kicker" style="margin-top:6px;">Трекер «Рядом с вами»</div>
          <div class="list-row">
            <div><strong>Показывать объекты рядом</strong><div class="sub">Мини-список ближайших меток с иконками, расстоянием и стрелками</div></div>
            <span class="switch ${s.show_nearby_tracker?'on':''}" onclick="toggleSettingFlag('show_nearby_tracker',this)"></span>
          </div>
          <div class="list-row">
            <div><strong>Дистанция трекера рядом</strong><div class="sub">На каком расстоянии показывать ближайшие объекты (30–180 м)</div></div>
            <div style="display:flex;align-items:center;gap:8px;">
              <input type="range" min="30" max="180" step="10" value="${nearbyVal}" style="width:110px;accent-color:var(--gold);cursor:pointer;" oninput="onNearbyMetresInput(this.value)" />
              <span id="nearbyMetresVal" style="font-family:var(--font-mono);font-size:12px;min-width:44px;text-align:right;color:var(--text-1);">${nearbyVal} м</span>
            </div>
          </div>
        </div>
        <div class="settings-pane ${tab==='display'?'active':''}" id="msp-display">
          <div class="kicker">Отображение карты</div>
          <div class="list-row">
            <div><strong>Названия регионов</strong><div class="sub">Подписи областей и локаций на карте</div></div>
            <span class="switch ${mapState.showRegions?'on':''}" onclick="toggleMapRegions();this.classList.toggle('on',mapState.showRegions)"></span>
          </div>
          <div class="list-row">
            <div><strong>Точки телепортации</strong><div class="sub">Показывать статуи Архонтов, телепорты и подземелья</div></div>
            <span class="switch ${mapState.showTeleports?'on':''}" onclick="toggleMapTeleports().then(()=>this.classList.toggle('on',mapState.showTeleports))"></span>
          </div>
          <div class="list-row">
            <div><strong>Скрывать собранные метки</strong><div class="sub">Убирает с карты уже открытые сундуки и отмеченные точки</div></div>
            <span class="switch ${mapState.hideCollected?'on':''}" onclick="toggleMapHideCollected();this.classList.toggle('on',mapState.hideCollected)"></span>
          </div>
          <div class="list-row">
            <div><strong>Входы многоуровневых карт</strong><div class="sub">Значки перехода в многоуровневые подземные области</div></div>
            <span class="switch ${mapState.showSiteEntrances?'on':''}" onclick="toggleMapSiteEntrances();this.classList.toggle('on',mapState.showSiteEntrances)"></span>
          </div>
          <div class="kicker" style="margin-top:6px;">Построение маршрутов</div>
          <div class="list-row">
            <div><strong>Учитывать телепорты</strong><div class="sub">Разбивать маршрут на этапы от ближайших точек телепортации</div></div>
            <span class="switch ${mapState.routeUseTeleports?'on':''}" onclick="toggleRouteUseTeleports().then(()=>this.classList.toggle('on',mapState.routeUseTeleports))"></span>
          </div>
          <div class="list-row">
            <div><strong>Показывать все этапы сразу</strong><div class="sub">Отображать неактивные этапы маршрута полупрозрачным пунктиром</div></div>
            <span class="switch ${mapState.routeShowAllStages?'on':''}" onclick="toggleRouteShowAllStages();this.classList.toggle('on',mapState.routeShowAllStages)"></span>
          </div>
        </div>
        <div class="settings-pane ${tab==='cache'?'active':''}" id="msp-cache">
          <div class="sub">Загрузка информации о кэше...</div>
        </div>
      </div>
    </div>`;
  mapState.recordingHotkey = false;
  renderSettingsHotkeyRow();
  openModal('modal-map-settings');
  if (tab === 'cache') refreshSettingsMapPane();
}
function switchMapSetTab(tab, btn) {
  const root = document.getElementById('modal-map-settings');
  if (!root) return;
  root.querySelectorAll('.settings-nav .nav-item').forEach(b => b.classList.remove('active'));
  btn.classList.add('active');
  root.querySelectorAll('.settings-pane').forEach(p => p.classList.remove('active'));
  root.querySelector('#msp-' + tab)?.classList.add('active');
  if (tab === 'cache') refreshSettingsMapPane();
}
async function onNearbyMetresInput(val) {
  const m = Math.max(30, Math.min(180, Number(val) || 80));
  const lbl = document.getElementById('nearbyMetresVal');
  if (lbl) lbl.textContent = `${m} м`;
  if (settingsCache) {
    settingsCache.nearby_metres = m;
    await autoSaveSettings();
  }
}
async function autoSaveSettings() {
  if (!settingsCache) return;
  await invoke('save_settings', { settings: settingsCache });
}
async function toggleSettingFlag(key, el) {
  settingsCache[key] = !settingsCache[key];
  el.classList.toggle('on', settingsCache[key]);
  await autoSaveSettings();
  if (key === 'show_range' && currentPage === 'map') scheduleMapDraw();
}
async function toggleNotifFlag(key, el) {
  if (!settingsCache.notifications) settingsCache.notifications = {};
  settingsCache.notifications[key] = !settingsCache.notifications[key];
  el.classList.toggle('on', settingsCache.notifications[key]);
  await autoSaveSettings();
}
async function setNotifVal(key, val) {
  if (!settingsCache.notifications) settingsCache.notifications = {};
  settingsCache.notifications[key] = val;
  await autoSaveSettings();
}
async function onRadarMetresInput(val) {
  const m = Math.max(40, Math.min(130, Number(val) || 90));
  const lbl = document.getElementById('radarMetresVal');
  if (lbl) lbl.textContent = `${m} м`;
  if (settingsCache) {
    settingsCache.radar_metres = m;
    await autoSaveSettings();
    if (currentPage === 'map' && mapData?.player) {
      mapData = await invoke('get_map_data', { mapId: mapState.activeMap });
      scheduleMapDraw();
    }
  }
}
async function stepGood(key, d, min, max, btn) {
  const v = Math.min(max, Math.max(min, settingsCache.export_settings[key] + d));
  settingsCache.export_settings[key] = v;
  btn.parentElement.querySelector('span').textContent = v;
  await autoSaveSettings();
}
async function toggleAutostart(el) {
  const next = !el.classList.contains('on');
  try { await invoke('set_autostart', { enabled: next }); el.classList.toggle('on', next); }
  catch (e) { showToast('Ошибка автозапуска: ' + e, 'bad'); }
}
async function confirmDelProfile(btn, uid) {
  if (btn.dataset.armed) { await invoke('delete_profile', { uid }); showToast('Профиль удалён', 'info'); closeModals(); await refreshAll(); }
  else { btn.dataset.armed = '1'; btn.textContent = 'Точно?'; }
}
async function doExportBackup() {
  try { const p = await invoke('export_backup_zip'); if (p) showToast('Бэкап сохранён: ' + p, 'ok'); }
  catch (e) { showToast('Ошибка бэкапа: ' + e, 'bad'); }
}
async function doSaveSettings() {
  await invoke('save_settings', { settings: settingsCache });
  closeModals();
  showToast('Настройки сохранены', 'ok');
  await refreshAll();
}

// ==================== WISHES (МОЛИТВЫ) ====================
const WISH_PAGE_SIZE = 100;

function fmtWishCountdown(endTs) {
  const diff = Math.max(0, Math.floor(endTs - Date.now() / 1000));
  if (diff <= 0) return { text: 'Завершён', urgent: true };
  const d = Math.floor(diff / 86400);
  const h = Math.floor((diff % 86400) / 3600);
  const m = Math.floor((diff % 3600) / 60);
  const s = diff % 60;
  const pad = n => String(n).padStart(2, '0');
  const text = d > 0 ? `${d}д ${pad(h)}ч ${pad(m)}м ${pad(s)}с` : `${pad(h)}ч ${pad(m)}м ${pad(s)}с`;
  return { text, urgent: diff < 48 * 3600 };
}

function updateWishBannerTimers() {
  if (currentPage !== 'wishes') return;
  document.querySelectorAll('.wish-banner-timer[data-end]').forEach(el => {
    const endTs = Number(el.dataset.end || 0);
    if (!endTs) return;
    const { text, urgent } = fmtWishCountdown(endTs);
    const span = el.querySelector('.wbt-val');
    if (span) span.textContent = text;
    el.classList.toggle('urgent', urgent);
  });
}

function ensureWishTimer() {
  if (wishTimerId) clearInterval(wishTimerId);
  wishTimerId = setInterval(updateWishBannerTimers, 1000);
}

function wishOutcomeLabel(o) {
  if (o === 'win') return 'Выигран 50/50';
  if (o === 'loss') return 'Проигран 50/50';
  if (o === 'guaranteed') return 'Гарант';
  return '—';
}

function wishOutcomeShort(o) {
  if (o === 'win') return '50/50 ✓';
  if (o === 'loss') return '50/50 ✕';
  if (o === 'guaranteed') return 'Гарант';
  return '';
}

function setWishBucket(bk) {
  wishBucket = bk;
  wishPage = 1;
  renderWishes();
}

function toggleWishStar(star) {
  if (wishStars.has(star)) {
    if (wishStars.size > 1) wishStars.delete(star);
  } else {
    wishStars.add(star);
  }
  wishPage = 1;
  renderWishesListOnly();
}

function toggleWishSort() {
  wishSort = wishSort === 'newest' ? 'oldest' : 'newest';
  wishPage = 1;
  renderWishesListOnly();
}

function setWishView(v) {
  wishView = v;
  renderWishesListOnly();
}

function setWishPage(p) {
  wishPage = Math.max(1, p);
  renderWishesListOnly();
  document.querySelector('.wish-history-shell')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
}

function onWishSearch(val) {
  wishQuery = val;
  wishPage = 1;
  renderWishesListOnly();
}

async function doFetchWishes() {
  if (wishFetching) return;
  wishFetching = true;
  wishProgressText = 'Загрузка...';
  renderWishes();
  try {
    const added = await invoke('fetch_wishes_from_game');
    showToast(added > 0 ? `Загружено новых молитв: ${added}` : 'Новых молитв не найдено (история актуальна)', 'ok');
    lastJson.wishes = null;
    await loadPageData('wishes', true);
  } catch (e) {
    showToast(String(e), 'bad');
  } finally {
    wishFetching = false;
    wishProgressText = '';
    if (currentPage === 'wishes') renderWishes();
  }
}

async function doImportWishes() {
  try {
    const added = await invoke('import_wishes_file');
    if (added > 0) {
      showToast(`Импортировано новых молитв: ${added}`, 'ok');
      lastJson.wishes = null;
      await loadPageData('wishes', true);
    } else {
      showToast('Новых записей для импорта не найдено', 'info');
    }
  } catch (e) {
    showToast('Ошибка импорта: ' + e, 'bad');
  }
}

async function doExportWishes() {
  try {
    const path = await invoke('export_wishes_file');
    if (path) showToast('Экспортировано в UIGF v4: ' + path, 'ok');
  } catch (e) {
    showToast('Ошибка экспорта: ' + e, 'bad');
  }
}

function cleanBannerTitle(raw) {
  const s = String(raw || '').trim();
  if (!s) return '';
  const mRu = s.match(/«([^»]+)»/);
  if (mRu && mRu[1].trim()) return mRu[1].trim();
  const mEn = s.match(/[""]([^""]+)[""]/);
  if (mEn && mEn[1].trim()) return mEn[1].trim();
  let t = s
    .replace(/^(?:Молитва\s+события\s+(?:персонажа|оружия)\s*\d*|Молитва\s+события|Молитва\s+хроник|Молитва|Character\s+Event\s+Wish(?:-\d+)?|Weapon\s+Event\s+Wish|Chronicled\s+Wish|Event\s+Wish|Wish)\s*[:\-—–]?\s*/i, '')
    .split(/\s+[—–-]\s+|\s*:\s*/)[0]
    .replace(/\s+Banner$/i, '')
    .trim();
  return t || s;
}

function getVisibleWishBanners() {
  if (!wishesData || !wishesData.banners) return [];
  return wishesData.banners.filter(b => b.total_pulls > 0);
}

function getActiveWishBanner() {
  const vis = getVisibleWishBanners();
  if (!vis.length) return null;
  const hit = vis.find(b => b.bucket === wishBucket);
  if (hit) return hit;
  wishBucket = vis[0].bucket;
  return vis[0];
}

let wishLazyList = [];
let wishLazyRendered = 0;
let wishLazyObserver = null;

function renderWishCardHtml(p) {
  const rankCls = `wish-r${p.rank}`;
  const toneCls = p.rank === 5 ? p.pity_tone : `r${p.rank}`;
  const outShort = p.rank === 5 ? wishOutcomeShort(p.outcome) : '';
  const tip = [
    `${p.name} (${p.rank}★)`,
    `Пити: ${p.pity}`,
    `Крутка: #${p.pull_num}`,
    p.rank === 5 && p.outcome && p.outcome !== 'standard' ? wishOutcomeLabel(p.outcome) : '',
    p.time,
  ].filter(Boolean).join('\n');
  const img = p.icon
    ? `<img class="wish-card-img" src="${iconUrl(p.icon)}" loading="lazy" alt="${esc(p.name)}" onerror="this.style.display='none';this.nextElementSibling.style.display='flex'" /><div class="wish-card-fallback" style="display:none;">${esc(p.name)}</div>`
    : `<div class="wish-card-fallback">${esc(p.name)}</div>`;
  return `
    <div class="wish-card ${rankCls} ${p.rank === 5 ? p.pity_tone : ''}" title="${esc(tip)}">
      ${img}
      <span class="wish-card-pity ${toneCls}">${p.pity}</span>
      ${outShort ? `<span class="wish-card-out ${p.outcome}">${outShort}</span>` : ''}
      <span class="wish-card-num">#${p.pull_num}</span>
    </div>`;
}

function renderWishRowHtml(p) {
  const pTone = p.rank === 5 ? p.pity_tone : 'neutral';
  const outHtml = (p.rank === 5 && p.outcome && p.outcome !== 'standard')
    ? `<span class="wish-out-badge ${p.outcome}">${wishOutcomeLabel(p.outcome)}</span>`
    : `<span style="color:var(--text-3);">—</span>`;
  const starCol = p.rank === 5 ? 'var(--gold)' : p.rank === 4 ? '#c084fc' : '#60a5fa';
  return `
    <tr>
      <td style="font-family:var(--font-mono);color:var(--text-3);">#${p.pull_num}</td>
      <td>
        <div class="wish-item-cell">
          ${p.icon ? `<img class="wish-item-ico" src="${iconUrl(p.icon)}" loading="lazy" alt="" onerror="this.style.display='none'" />` : ''}
          <span class="wish-item-name wish-r${p.rank}">${esc(p.name)}</span>
        </div>
      </td>
      <td style="font-family:var(--font-mono);font-weight:700;color:${starCol};">${p.rank}★</td>
      <td><span class="wish-pity-tag ${pTone}">${p.pity}</span></td>
      <td>${outHtml}</td>
      <td style="font-family:var(--font-mono);font-size:12px;color:var(--text-2);white-space:nowrap;">${esc(p.time)}</td>
    </tr>`;
}

function appendWishLazyBatch() {
  if (wishLazyRendered >= wishLazyList.length) {
    const sent = document.getElementById('wishLazySentinel');
    if (sent) sent.remove();
    if (wishLazyObserver) { wishLazyObserver.disconnect(); wishLazyObserver = null; }
    return;
  }
  const batchSize = wishView === 'grid' ? 100 : 80;
  const nextEnd = Math.min(wishLazyList.length, wishLazyRendered + batchSize);
  const chunk = wishLazyList.slice(wishLazyRendered, nextEnd);
  wishLazyRendered = nextEnd;

  if (wishView === 'grid') {
    const grid = document.getElementById('wishGridContainer');
    if (grid) grid.insertAdjacentHTML('beforeend', chunk.map(renderWishCardHtml).join(''));
  } else {
    const tbody = document.getElementById('wishTableBody');
    if (tbody) tbody.insertAdjacentHTML('beforeend', chunk.map(renderWishRowHtml).join(''));
  }

  const sent = document.getElementById('wishLazySentinel');
  if (sent) {
    if (wishLazyRendered >= wishLazyList.length) {
      sent.remove();
      if (wishLazyObserver) { wishLazyObserver.disconnect(); wishLazyObserver = null; }
    } else {
      sent.textContent = `Загружено ${grouped(wishLazyRendered)} из ${grouped(wishLazyList.length)}...`;
    }
  }
}

function updateWishScrollTopBtn() {
  const btn = document.getElementById('wishScrollTopBtn');
  const vp = document.getElementById('viewport') || document.querySelector('.viewport');
  const shell = document.querySelector('#page-wishes .wish-history-shell');
  if (!btn || !vp) return;
  const depth = shell ? (vp.scrollTop - shell.offsetTop) : 0;
  const show = currentPage === 'wishes' && !!shell && depth > 360;
  btn.classList.toggle('visible', show);
}

function scrollWishesToTop() {
  const vp = document.getElementById('viewport') || document.querySelector('.viewport');
  const shell = document.querySelector('#page-wishes .wish-history-shell');
  if (vp) vp.scrollTo({ top: shell ? shell.offsetTop : 0, behavior: 'smooth' });
}

function renderWishesListOnly() {
  const b = getActiveWishBanner();
  const wrap = document.getElementById('wishListWrap');
  const pagerEl = document.getElementById('wishPagerTop');
  if (!b || !wrap) return;

  if (wishLazyObserver) { wishLazyObserver.disconnect(); wishLazyObserver = null; }

  // Sync toolbar active states
  document.querySelectorAll('.wish-star-pill[data-star]').forEach(btn => {
    btn.classList.toggle('active', wishStars.has(Number(btn.dataset.star)));
  });
  const sortBtn = document.getElementById('wishSortBtn');
  if (sortBtn) {
    sortBtn.innerHTML = wishSort === 'newest'
      ? `Новые <svg class="ico ico-sm" viewBox="0 0 24 24"><path d="M12 5v14M5 12l7 7 7-7"/></svg>`
      : `Старые <svg class="ico ico-sm" viewBox="0 0 24 24"><path d="M12 19V5M5 12l7-7 7 7"/></svg>`;
  }
  document.querySelectorAll('.wish-view-btn[data-view]').forEach(btn => {
    btn.classList.toggle('active', btn.dataset.view === wishView);
  });

  const q = normSearch(wishQuery.trim());
  let list = b.pulls.filter(p => wishStars.has(p.rank) && (!q || normSearch(p.name).includes(q)));
  if (wishSort === 'newest') list = list.slice().reverse();

  const total = list.length;
  wishLazyList = list;
  wishLazyRendered = 0;

  if (pagerEl) {
    const word = (() => {
      const n100 = total % 100;
      const n10 = total % 10;
      if (n100 >= 11 && n100 <= 19) return 'молитв';
      if (n10 === 1) return 'молитва';
      if (n10 >= 2 && n10 <= 4) return 'молитвы';
      return 'молитв';
    })();
    pagerEl.innerHTML = `<div class="wish-pager-info">Показано <strong>${grouped(total)}</strong> ${word}</div>`;
  }

  if (!list.length) {
    wrap.innerHTML = `
      <div class="wish-empty">
        <div style="font-size:14px;font-weight:600;color:var(--text-2);">${b.total_pulls === 0 ? 'История молитв для этого баннера пуста' : 'Нет молитв по выбранным фильтрам'}</div>
        <div class="sub">${b.total_pulls === 0
          ? 'Откройте «Историю молитв» в Genshin Impact и нажмите «Загрузить из игры», либо импортируйте файл UIGF JSON.'
          : 'Попробуйте включить другие звёздности или очистить поиск.'}</div>
      </div>`;
    updateWishScrollTopBtn();
    return;
  }

  if (wishView === 'grid') {
    wrap.innerHTML = `<div class="wish-grid" id="wishGridContainer"></div><div class="wish-lazy-sentinel" id="wishLazySentinel"></div>`;
  } else {
    wrap.innerHTML = `
      <div class="wish-table-wrap">
        <table class="wish-table">
          <thead>
            <tr>
              <th>#</th>
              <th>Предмет</th>
              <th>Редкость</th>
              <th>Пити</th>
              <th>50/50 / Гарант</th>
              <th>Дата и время</th>
            </tr>
          </thead>
          <tbody id="wishTableBody"></tbody>
        </table>
      </div>
      <div class="wish-lazy-sentinel" id="wishLazySentinel"></div>`;
  }

  appendWishLazyBatch();

  const sentinel = document.getElementById('wishLazySentinel');
  const vp = document.getElementById('viewport') || document.querySelector('.viewport');
  if (sentinel && wishLazyRendered < wishLazyList.length) {
    wishLazyObserver = new IntersectionObserver((entries) => {
      if (entries.some(e => e.isIntersecting)) {
        appendWishLazyBatch();
      }
    }, { root: vp || null, rootMargin: '420px 0px' });
    wishLazyObserver.observe(sentinel);
  }
  updateWishScrollTopBtn();
}

function renderWishes() {
  const root = document.getElementById('page-wishes');
  if (!root || !wishesData) return;
  const visibleBanners = getVisibleWishBanners();
  const b = getActiveWishBanner();

  // Active banners strip with clean image on top and short title + live countdown below
  const activeHtml = (wishesData.active_banners && wishesData.active_banners.length)
    ? `<div class="wish-banners-grid">${wishesData.active_banners.map(ab => {
        const { text, urgent } = fmtWishCountdown(ab.end);
        const shortTitle = cleanBannerTitle(ab.title);
        return `
          <div class="wish-banner-card" title="${esc(ab.title)}">
            ${ab.banner ? `<div class="wish-banner-media"><img class="wish-banner-img" src="${esc(ab.banner)}" loading="lazy" alt="${esc(shortTitle)}" /></div>` : ''}
            <div class="wish-banner-foot">
              <div class="wish-banner-title">${esc(shortTitle)}</div>
              <div class="wish-banner-timer ${urgent ? 'urgent' : ''}" data-end="${ab.end}">
                <svg class="ico ico-sm" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15 15"/></svg>
                <span class="wbt-val">${text}</span>
              </div>
            </div>
          </div>`;
      }).join('')}</div>`
    : '';

  if (!b) {
    root.innerHTML = `
      <div class="page-head">
        <div>
          <h1>Молитвы</h1>
          <div class="sub">Всего молитв: <strong style="color:var(--text-1);font-family:var(--font-mono);">${grouped(wishesData.total_pulls || 0)}</strong></div>
        </div>
        <div class="wish-head-actions">
          <button class="btn btn-primary btn-sm" id="wishFetchBtn" ${wishFetching ? 'disabled' : ''} onclick="doFetchWishes()" title="${wishesData.wish_url_ready ? 'URL истории молитв найден в игре' : 'Откройте «Историю молитв» в игре, чтобы Aaru перехватила URL'}">
            <span class="wish-url-dot ${wishesData.wish_url_ready ? 'ready' : ''}"></span>
            ${wishFetching ? esc(wishProgressText || 'Загрузка...') : 'Загрузить из игры'}
          </button>
          <button class="btn btn-sm" onclick="doImportWishes()" title="Импорт истории из UIGF v2/v3/v4 JSON">
            <svg class="ico ico-sm" viewBox="0 0 24 24"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>
            Импорт
          </button>
        </div>
      </div>
      ${activeHtml}
      <div class="wish-history-shell">
        <div class="wish-empty">
          <div style="font-size:15px;font-weight:600;color:var(--text-1);">История молитв пока пуста</div>
          <div class="sub">Откройте «Историю молитв» в Genshin Impact и нажмите «Загрузить из игры», либо импортируйте файл UIGF JSON (Paimon.moe, StarDB и др.).</div>
        </div>
      </div>`;
    ensureWishTimer();
    return;
  }

  // Only show banners that have at least 1 pull
  const bucketsHtml = `<div class="wish-buckets">${visibleBanners.map(bk => {
    const pct = Math.min(100, Math.round((bk.current_pity_5 / bk.hard_pity) * 100));
    const fillCol = bk.current_pity_5 >= bk.soft_pity ? '#f87171' : bk.current_pity_5 >= Math.floor(bk.soft_pity * 0.55) ? '#f5c542' : '#34d399';
    const guarHtml = bk.bucket === '301'
      ? (bk.guaranteed_next ? `<span class="wish-guar-pill guar">100% Гарант</span>` : `<span class="wish-guar-pill fifty">50/50</span>`)
      : '';
    return `
      <button class="wish-bucket ${bk.bucket === b.bucket ? 'active' : ''}" onclick="setWishBucket('${bk.bucket}')">
        <div class="wish-bucket-top">
          <span class="wish-bucket-name">${esc(bk.title)}</span>
          <span class="wish-bucket-total">${grouped(bk.total_pulls)} кр.</span>
        </div>
        <div class="wish-bucket-pity">
          <div>
            <span class="wish-pity-num">${bk.current_pity_5}</span>
            <span class="wish-pity-sub">/ ${bk.hard_pity} · 4★ ${bk.current_pity_4}/10</span>
          </div>
          ${guarHtml}
        </div>
        <div class="wish-pity-bar"><div class="wish-pity-fill" style="width:${pct}%;background:${fillCol};"></div></div>
      </button>`;
  }).join('')}</div>`;

  // 6 Analytics Metrics (5 KPI cards + 6th Histogram card)
  const has5 = b.count_5 > 0;
  const medTone = !has5 ? '' : b.median_pity <= b.soft_pity * 0.65 ? 'good' : b.median_pity < b.soft_pity ? 'mid' : 'bad';
  const wrTone = b.win_rate_5050 == null ? '' : b.win_rate_5050 >= 55 ? 'good' : b.win_rate_5050 >= 45 ? 'mid' : 'bad';
  const luckTone = b.luck_pity_pct == null ? '' : b.luck_pity_pct <= 35 ? 'good' : b.luck_pity_pct <= 65 ? 'mid' : 'bad';
  const streakText = b.streak_5050 > 0 ? `Серия побед: +${b.streak_5050}` : b.streak_5050 < 0 ? `Серия поражений: ${b.streak_5050}` : 'Нет серии';

  const card2 = b.bucket === '301'
    ? `<div class="wish-kpi" title="Реальная средняя стоимость одного ивентового 5★ с учётом проигрышей 50/50">
        <div class="wish-kpi-label">Цена ивентового 5★</div>
        <div class="wish-kpi-val">${b.limited_count > 0 ? b.avg_limited_cost.toFixed(1) : '—'}</div>
        <div class="wish-kpi-sub">${b.limited_count > 0 ? `${grouped(Math.round(b.avg_limited_cost * 160))} примог. · ${b.limited_count} шт.` : 'Нет ивентовых 5★'}</div>
      </div>`
    : `<div class="wish-kpi" title="Количество выпавших 5★ предметов на баннере">
        <div class="wish-kpi-label">Всего 5★</div>
        <div class="wish-kpi-val" style="color:var(--gold);">${b.count_5}</div>
        <div class="wish-kpi-sub">${b.total_pulls > 0 ? ((b.count_5 * 100) / b.total_pulls).toFixed(2) + '% шанс · ' + grouped(b.total_pulls * 160) + ' примог.' : 'Нет круток'}</div>
      </div>`;

  const card3 = b.bucket === '301'
    ? `<div class="wish-kpi" title="Процент побед 50/50 без учёта гарантированных выпадений">
        <div class="wish-kpi-label">Победы 50/50</div>
        <div class="wish-kpi-val ${wrTone}">${b.win_rate_5050 != null ? b.win_rate_5050.toFixed(1) + '%' : '—'}</div>
        <div class="wish-kpi-sub">${(b.win_5050 + b.loss_5050) > 0 ? `${b.win_5050}W / ${b.loss_5050}L · ${streakText}` : 'Нет розыгрышей 50/50'}</div>
      </div>`
    : `<div class="wish-kpi" title="Суммарное количество выпавших 4★ предметов">
        <div class="wish-kpi-label">Всего 4★</div>
        <div class="wish-kpi-val" style="color:#c084fc;">${b.count_4}</div>
        <div class="wish-kpi-sub">${b.total_pulls > 0 ? ((b.count_4 * 100) / b.total_pulls).toFixed(1) + '% от всех круток' : 'Нет круток'}</div>
      </div>`;

  const metricsHtml = `
    <div class="wish-metrics-wrap">
      <div class="wish-kpi" title="Медиана пити 5★ не искажается единичными ранними выпадениями">
        <div class="wish-kpi-label">Медиана пити 5★</div>
        <div class="wish-kpi-val ${medTone}">${has5 ? b.median_pity.toFixed(1) : '—'}</div>
        <div class="wish-kpi-sub">${has5 ? `Среднее: ${b.mean_pity.toFixed(1)} · ${b.count_5} шт.` : 'Нет 5★ выпадений'}</div>
      </div>
      ${card2}
      ${card3}
      <div class="wish-kpi" title="Доля 5★, выпавших раньше мягкого гаранта (< ${b.soft_pity})">
        <div class="wish-kpi-label">Ранние 5★ (&lt; ${b.soft_pity})</div>
        <div class="wish-kpi-val ${has5 && b.early_rate >= 40 ? 'good' : ''}">${has5 ? b.early_rate.toFixed(1) + '%' : '—'}</div>
        <div class="wish-kpi-sub">${has5 ? `${b.early_count} из ${b.count_5} до софт-пити` : 'Нет 5★ выпадений'}</div>
      </div>
      <div class="wish-kpi" title="Перцентиль удачи относительно теоретического распределения игроков">
        <div class="wish-kpi-label">Индекс удачи</div>
        <div class="wish-kpi-val ${luckTone}">${b.luck_pity_pct != null ? 'Топ ' + b.luck_pity_pct.toFixed(1) + '%' : '—'}</div>
        <div class="wish-kpi-sub">${b.luck_5050_pct != null ? `50/50: Топ ${b.luck_5050_pct.toFixed(1)}%` : (b.luck_pity_pct != null ? 'По среднему пити 5★' : 'Нужно ≥ 3 выпадений 5★')}</div>
      </div>
    </div>`;

  // 6th metric: Pity Distribution Histogram
  const maxHist = Math.max(1, ...b.histogram.map(x => x.count));
  const histHtml = `
    <div class="wish-hist-card">
      <div class="wish-hist-hd">
        <span class="kicker" style="margin:0;">Распределение пити 5★</span>
        <span class="sub" style="font-family:var(--font-mono);">Софт-пити: ${b.soft_pity} · Хард-пити: ${b.hard_pity}</span>
      </div>
      <div class="wish-hist-bars">
        ${b.histogram.map(h => {
          const pct = h.count > 0 ? Math.max(8, Math.round((h.count / maxHist) * 100)) : 0;
          return `
            <div class="wish-hist-col" title="${h.label}: ${h.count} шт.">
              <span class="wish-hist-cnt">${h.count || ''}</span>
              <div class="wish-hist-track">
                ${h.count > 0 ? `<div class="wish-hist-bar ${h.tone}" style="height:${pct}%;"></div>` : ''}
              </div>
              <span class="wish-hist-lbl">${h.label}</span>
            </div>`;
        }).join('')}
      </div>
    </div>`;

  root.innerHTML = `
    <div class="page-head">
      <div>
        <h1>Молитвы</h1>
        <div class="sub">Всего молитв: <strong style="color:var(--text-1);font-family:var(--font-mono);">${grouped(wishesData.total_pulls || 0)}</strong></div>
      </div>
      <div class="wish-head-actions">
        <button class="btn btn-primary btn-sm" id="wishFetchBtn" ${wishFetching ? 'disabled' : ''} onclick="doFetchWishes()" title="${wishesData.wish_url_ready ? 'URL истории молитв найден в игре' : 'Откройте «Историю молитв» в игре, чтобы Aaru перехватила URL'}">
          <span class="wish-url-dot ${wishesData.wish_url_ready ? 'ready' : ''}"></span>
          ${wishFetching ? esc(wishProgressText || 'Загрузка...') : 'Загрузить из игры'}
        </button>
        <button class="btn btn-sm" onclick="doImportWishes()" title="Импорт истории из UIGF v2/v3/v4 JSON (Paimon.moe, StarDB и др.)">
          <svg class="ico ico-sm" viewBox="0 0 24 24"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>
          Импорт
        </button>
        <button class="btn btn-sm" onclick="doExportWishes()" title="Экспорт в формат UIGF v4.0 JSON">
          <svg class="ico ico-sm" viewBox="0 0 24 24"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>
          Экспорт
        </button>
      </div>
    </div>

    ${activeHtml}
    ${bucketsHtml}
    ${metricsHtml}
    ${histHtml}

    <div class="wish-history-shell">
      <div class="wish-history-sticky">
        <div class="wish-pager-row" id="wishPagerTop"></div>
        <div class="wish-search-row">
          <svg class="ico ico-sm" viewBox="0 0 24 24"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>
          <input class="wish-search-input" id="wishSearchInput" placeholder="Поиск по названию..." value="${esc(wishQuery)}" oninput="onWishSearch(this.value)" />
        </div>
        <div class="wish-toolbar">
          <div class="wish-toolbar-title">
            <svg class="ico ico-sm" style="color:#c084fc;" viewBox="0 0 24 24"><path d="M12 2.5 14.6 9.4 21.5 12 14.6 14.6 12 21.5 9.4 14.6 2.5 12 9.4 9.4 12 2.5Z"/></svg>
            <span>История молитв</span>
          </div>
          <div class="wish-toolbar-right">
            <button class="wish-star-pill s3" data-star="3" onclick="toggleWishStar(3)">★ 3</button>
            <button class="wish-star-pill s4" data-star="4" onclick="toggleWishStar(4)">★ 4</button>
            <button class="wish-star-pill s5" data-star="5" onclick="toggleWishStar(5)">★ 5</button>
            <button class="btn btn-sm" id="wishSortBtn" onclick="toggleWishSort()"></button>
            <div class="wish-view-toggle">
              <button class="wish-view-btn" data-view="table" onclick="setWishView('table')" title="Список">
                <svg class="ico ico-sm" viewBox="0 0 24 24"><line x1="8" y1="6" x2="21" y2="6"/><line x1="8" y1="12" x2="21" y2="12"/><line x1="8" y1="18" x2="21" y2="18"/><line x1="3" y1="6" x2="3.01" y2="6"/><line x1="3" y1="12" x2="3.01" y2="12"/><line x1="3" y1="18" x2="3.01" y2="18"/></svg>
              </button>
              <button class="wish-view-btn" data-view="grid" onclick="setWishView('grid')" title="Сетка">
                <svg class="ico ico-sm" viewBox="0 0 24 24"><rect x="3" y="3" width="7" height="7"/><rect x="14" y="3" width="7" height="7"/><rect x="14" y="14" width="7" height="7"/><rect x="3" y="14" width="7" height="7"/></svg>
              </button>
            </div>
          </div>
        </div>
      </div>
      <div id="wishListWrap"></div>
    </div>
  `;

  renderWishesListOnly();
  ensureWishTimer();
}

// ==================== COMMAND PALETTE (Global Search) ====================
let cmdItems = [];
let cmdSelIdx = 0;
let cmdLoading = false;

async function ensureCmdSearchData() {
  if (cmdLoading) return;
  const tasks = [];
  if (!charsData) tasks.push(invoke('get_characters_data').then(d => { charsData = d; lastJson.characters = hashData(d); }));
  if (!matsData) tasks.push(invoke('get_materials_data').then(d => { matsData = d; lastJson.materials = hashData(d); }));
  if (!achData) tasks.push(invoke('get_achievements_data').then(d => { achData = d; lastJson.achievements = hashData(d); }));
  if (!eventsData) tasks.push(invoke('get_events_data').then(d => { eventsData = d; lastJson.events = hashData(d); }));
  if (!tasks.length) return;
  cmdLoading = true;
  try {
    await Promise.allSettled(tasks);
  } finally {
    cmdLoading = false;
    if (document.getElementById('modal-cmd')?.classList.contains('open')) {
      renderCmdList();
    }
  }
}

function renderCmdList() {
  const q = normSearch((document.getElementById('cmdInput')?.value || '').trim());
  const out = [];

  const navs = [
    { label: 'Хаб — Главная сводка', tag: 'Раздел', fn: () => setPage('hub') },
    { label: 'Персонажи — список и статы', tag: 'Раздел', fn: () => { charTab = 'owned'; setPage('characters'); } },
    { label: 'Оружие — список и пассивки', tag: 'Раздел', fn: () => { charTab = 'weapons'; setPage('characters'); } },
    { label: 'Beta — будущие персонажи и оружие', tag: 'Раздел', fn: () => { charTab = 'upcoming'; setPage('characters'); } },
    { label: 'Материалы — компактная сетка', tag: 'Раздел', fn: () => setPage('materials') },
    { label: 'Планировщик прокачки', tag: 'Раздел', fn: () => setPage('planner') },
    { label: 'Достижения', tag: 'Раздел', fn: () => setPage('achievements') },
    { label: 'Молитвы — баннеры, история и аналитика', tag: 'Раздел', fn: () => setPage('wishes') },
    { label: 'Карта и метки', tag: 'Раздел', fn: () => setPage('map') },
    { label: 'События и баннеры', tag: 'Раздел', fn: () => setPage('events') },
    { label: 'Настройки Aaru', tag: 'Раздел', fn: () => openSettings('general') },
  ];

  if (!q) {
    out.push(...navs);
  } else {
    // 1. Owned characters
    if (charsData) {
      for (const c of charsData.owned) {
        if (normSearch(c.name).includes(q) || normSearch(c.name_en).includes(q)) {
          out.push({
            label: c.name,
            sub: `Ур. ${c.level} · C${c.constellation} · ${c.element}`,
            tag: 'Персонаж',
            tagCol: elemColor(c.element_key),
            fn: async () => {
              charTab = 'owned'; charQuery = ''; charElem = 'all'; charWeapon = 'all';
              selCharGuid = c.guid;
              await setPage('characters');
            },
          });
        }
      }
      // 2. Owned weapons (deduplicate by id+level+ref if huge, cap at 12)
      let wCount = 0;
      for (const w of charsData.weapons) {
        if (wCount >= 12) break;
        if (normSearch(w.name).includes(q)) {
          wCount++;
          out.push({
            label: w.name,
            sub: `Ур. ${w.level} · R${w.refinement}${w.equipped_on ? ' · ' + w.equipped_on : ''}`,
            tag: 'Оружие',
            tagCol: 'var(--gold)',
            fn: async () => {
              charTab = 'weapons'; charQuery = ''; charWeapon = 'all';
              selCharGuid = 'ow-' + w.guid;
              await setPage('characters');
            },
          });
        }
      }
      // 3. Upcoming characters & weapons
      for (const c of charsData.upcoming_characters) {
        if (normSearch(c.name).includes(q) || normSearch(c.name_en).includes(q)) {
          out.push({
            label: c.name,
            sub: `${c.element} · ${c.weapon_type}`,
            tag: 'Beta',
            tagCol: 'var(--gold)',
            fn: async () => {
              charTab = 'upcoming'; charQuery = ''; charElem = 'all'; charWeapon = 'all';
              selCharGuid = 'uc-' + c.id;
              await setPage('characters');
            },
          });
        }
      }
      for (const w of charsData.upcoming_weapons) {
        if (normSearch(w.name).includes(q)) {
          out.push({
            label: w.name,
            sub: `${w.weapon_type} · ${w.rarity}★`,
            tag: 'Beta',
            tagCol: 'var(--gold)',
            fn: async () => {
              charTab = 'upcoming'; charQuery = ''; charElem = 'all'; charWeapon = 'all';
              selCharGuid = 'uw-' + w.id;
              await setPage('characters');
            },
          });
        }
      }
    }

    // 4. Materials
    if (matsData) {
      let mCount = 0;
      for (const m of matsData.items) {
        if (mCount >= 12) break;
        if (normSearch(m.name).includes(q) || (m.category && normSearch(m.category).includes(q))) {
          mCount++;
          out.push({
            label: m.name,
            sub: `${grouped(m.owned)} шт.${m.needed ? ' · план ' + grouped(m.needed) : ''}`,
            tag: 'Материал',
            fn: async () => {
              matQuery = ''; matOnlyPlan = false; selMatId = m.id;
              await setPage('materials');
            },
          });
        }
      }
    }

    // 5. Achievements
    if (achData) {
      let aCount = 0;
      outer: for (const cat of achData.categories) {
        for (const a of cat.items) {
          if (aCount >= 15) break outer;
          if (normSearch(a.name).includes(q) || normSearch(a.desc).includes(q)) {
            aCount++;
            out.push({
              label: a.name,
              sub: `${cat.name} · +${a.reward}${a.done ? ' · выполнено' : ''}`,
              tag: 'Ачивка',
              tagCol: a.done ? 'var(--ok)' : 'var(--gold)',
              fn: async () => {
                selAchCat = cat.index;
                achQuery = a.name;
                achVer = 'all';
                if (a.done) achOnlyUnfinished = false;
                await setPage('achievements');
              },
            });
          }
        }
      }
    }

    // 6. Events
    if (eventsData) {
      let eCount = 0;
      for (const ev of eventsData.events) {
        if (eCount >= 5) break;
        if (normSearch(ev.title).includes(q)) {
          eCount++;
          out.push({
            label: ev.title,
            sub: `${ev.days_left} дн.`,
            tag: 'Событие',
            tagCol: 'var(--anemo)',
            fn: () => setPage('events'),
          });
        }
      }
    }

    // 7. Matching navigation sections
    for (const n of navs) {
      if (normSearch(n.label).includes(q)) out.push(n);
    }
  }

  cmdItems = out.slice(0, 40);
  if (cmdSelIdx >= cmdItems.length) cmdSelIdx = 0;

  const el = document.getElementById('cmdList');
  if (!cmdItems.length) {
    el.innerHTML = `<div class="sub" style="padding:14px 12px;text-align:center;">${cmdLoading ? 'Загрузка индекса поиска...' : 'Ничего не найдено'}</div>`;
    return;
  }
  el.innerHTML = cmdItems.map((it, i) => `
    <button class="dd-item ${i === cmdSelIdx ? 'active' : ''}" data-cidx="${i}">
      <span style="min-width:0;overflow:hidden;text-overflow:ellipsis;">
        <strong>${esc(it.label)}</strong>${it.sub ? ` <span style="color:var(--text-3);font-weight:400;">· ${esc(it.sub)}</span>` : ''}
      </span>
      <span style="font-family:var(--font-mono);font-size:10.5px;color:${it.tagCol || 'var(--text-3)'};flex-shrink:0;">${esc(it.tag)}</span>
    </button>`).join('');
  el.querySelectorAll('.dd-item').forEach((b, i) => {
    b.onclick = () => { closeModals(); cmdItems[i].fn(); };
    b.onmouseenter = () => { cmdSelIdx = i; syncCmdSelection(false); };
  });
}

function syncCmdSelection(scroll = true) {
  const el = document.getElementById('cmdList');
  if (!el) return;
  el.querySelectorAll('.dd-item').forEach((b, i) => {
    const active = i === cmdSelIdx;
    b.classList.toggle('active', active);
    if (active && scroll) b.scrollIntoView({ block: 'nearest' });
  });
}

function navigateRosterList(delta) {
  if (currentPage !== 'characters' || !charsData) return;
  const list = document.getElementById('charListInner');
  if (!list) return;
  const items = Array.from(list.querySelectorAll('.char-item[data-sel]'));
  if (!items.length) return;
  let idx = items.findIndex(el => el.dataset.sel === selCharGuid);
  if (idx < 0) idx = delta > 0 ? 0 : items.length - 1;
  else idx = Math.min(items.length - 1, Math.max(0, idx + delta));
  const nextSel = items[idx].dataset.sel;
  if (!nextSel || nextSel === selCharGuid) return;
  selCharGuid = nextSel;
  renderCharsListOnly();
  const activeEl = document.querySelector(`#charListInner .char-item[data-sel="${CSS.escape(nextSel)}"]`);
  activeEl?.scrollIntoView({ block: 'nearest' });
}

// Layout-independent keyboard shortcuts (using physical key `e.code`)
document.addEventListener('keydown', e => {
  if (mapState.recordingHotkey) {
    e.preventDefault();
    if (e.code === 'Escape') {
      mapState.recordingHotkey = false;
      renderSettingsHotkeyRow();
      return;
    }
    mapState.overlayHotkey = e.code;
    mapState.recordingHotkey = false;
    localStorage.setItem('aaru_overlay_hotkey', e.code);
    if (settingsCache) {
      settingsCache.overlay_hotkey = e.code;
      autoSaveSettings();
    }
    renderSettingsHotkeyRow();
    showToast(`Клавиша оверлея: ${fmtHotkeyLabel(e.code)}`, 'ok');
    return;
  }
  const cmdOpen = document.getElementById('modal-cmd')?.classList.contains('open');
  if ((e.ctrlKey || e.metaKey) && e.code === 'KeyF') {
    e.preventDefault();
    if (cmdOpen) closeModals(); else openModal('modal-cmd');
  } else if ((e.ctrlKey || e.metaKey) && e.code === 'Comma') {
    e.preventDefault();
    openSettings('general');
  } else if (e.code === 'F5' || ((e.ctrlKey || e.metaKey) && e.code === 'KeyR')) {
    e.preventDefault();
    location.reload();
  } else if (e.code === 'Escape' || e.key === 'Escape') {
    closeModals();
    closeDD();
    if (currentPage === 'map') {
      if (mapState.activeSiteId != null) exitMapSite();
      else if (mapState.routeMode) toggleMapRouteMode();
    }
  } else if (currentPage === 'map' && mapState.routeMode && (e.code === 'ArrowLeft' || e.code === 'ArrowRight')) {
    if (document.activeElement?.tagName === 'INPUT') return;
    e.preventDefault();
    stepMapRouteStage(e.code === 'ArrowRight' ? 1 : -1);
  } else if (cmdOpen && (e.code === 'ArrowDown' || e.code === 'ArrowUp')) {
    e.preventDefault();
    if (!cmdItems.length) return;
    cmdSelIdx = (cmdSelIdx + (e.code === 'ArrowDown' ? 1 : -1) + cmdItems.length) % cmdItems.length;
    syncCmdSelection(true);
  } else if (cmdOpen && e.code === 'Enter') {
    e.preventDefault();
    if (cmdItems[cmdSelIdx]) {
      const fn = cmdItems[cmdSelIdx].fn;
      closeModals();
      fn();
    }
  } else if ((e.code === 'ArrowDown' || e.code === 'ArrowUp') && currentPage === 'characters') {
    if (document.querySelector('.modal-bg.open')) return;
    if (document.activeElement?.tagName === 'SELECT') return;
    e.preventDefault();
    navigateRosterList(e.code === 'ArrowDown' ? 1 : -1);
  }
});

function openCloseConfirmModal() {
  document.getElementById('launchModalBody').innerHTML = `
    <div class="modal-hd">
      <strong>Закрыть Aaru?</strong>
      <button class="btn btn-ghost btn-sm btn-icon" onclick="closeModals()">✕</button>
    </div>
    <div class="modal-bd">
      <div style="font-size:13px;line-height:1.5;color:var(--text-2);">
        Сворачивание в трей при закрытии отключено. Если выйти сейчас, захват данных из игры, автоотметки и игровые оверлеи будут остановлены.
      </div>
    </div>
    <div class="modal-ft">
      <button class="btn btn-sm" onclick="closeModals()">Отмена</button>
      <button class="btn btn-sm" onclick="closeModals();getCurrentWindow().hide()">Свернуть в трей</button>
      <button class="btn btn-danger btn-sm" onclick="closeModals();invoke('quit_app')">Закрыть Aaru</button>
    </div>`;
  openModal('modal-launch');
}

(async () => {
  await refreshAll(true);
  try {
    const p = await invoke('get_tile_download_progress');
    updateTileDownloadBar(p);
  } catch (_) {}
  await listen('aaru://tile-progress', (ev) => {
    updateTileDownloadBar(ev.payload);
  });
  await listen('aaru://wish-progress', (ev) => {
    if (Array.isArray(ev.payload)) {
      wishProgressText = `${ev.payload[0]}: ${ev.payload[1]}`;
      const btn = document.getElementById('wishFetchBtn');
      if (btn && wishFetching) btn.textContent = wishProgressText;
    }
  });
  await listen('aaru://updated', () => {
    clearTimeout(refreshTimer);
    refreshTimer = setTimeout(() => { refreshAll(false); }, 250);
  });
  await listen('aaru://toast', (ev) => {
    if (Array.isArray(ev.payload)) showToast(ev.payload[0], ev.payload[1] || 'info');
    else if (ev.payload) showToast(String(ev.payload), 'info');
  });
  await listen('aaru://confirm-close', () => {
    openCloseConfirmModal();
  });
  (document.getElementById('viewport') || document.querySelector('.viewport'))?.addEventListener('scroll', updateWishScrollTopBtn, { passive: true });
})();
