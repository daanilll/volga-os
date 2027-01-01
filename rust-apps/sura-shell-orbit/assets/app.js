'use strict';

const STR = {
  ru: {
    search: 'Поиск приложений...',
    pin: 'Закрепить в доке',
    unpin: 'Открепить от дока',
    pinnedToast: 'Приложение закреплено в доке',
    unpinnedToast: 'Приложение откреплено от дока',
    open: 'Открыть',
    props: 'Свойства',
    create: 'Создать текстовый файл',
    arrange: 'Выстроить по сетке',
    refresh: 'Обновить',
    terminal: 'Открыть терминал',
    wallpaper: 'Сменить обои',
    noResults: 'Приложения не найдены',
    workspace: 'Рабочий стол',
    wifi: 'Wi-Fi',
    volume: 'Громкость',
    battery: 'Батарея',
    charging: 'зарядка',
    language: 'Язык / Language',
    clear: 'Очистить',
    shortcut: 'ярлык рабочего стола',
    fileCreated: 'Файл newfile.txt создан на рабочем столе',
    arranged: 'Ярлыки выстроены по сетке',
    refreshed: 'Рабочий стол обновлён',
    wallpaperChanged: 'Обои изменены',
    window: 'Окно',
    on: 'вкл',
    off: 'выкл'
  },
  en: {
    search: 'Search apps...',
    pin: 'Pin to Dock',
    unpin: 'Unpin from Dock',
    pinnedToast: 'Pinned to Dock',
    unpinnedToast: 'Unpinned from Dock',
    open: 'Open',
    props: 'Properties',
    create: 'Create text file',
    arrange: 'Arrange in grid',
    refresh: 'Refresh',
    terminal: 'Open terminal',
    wallpaper: 'Change wallpaper',
    noResults: 'No applications found',
    workspace: 'Desktop',
    wifi: 'Wi-Fi',
    volume: 'Volume',
    battery: 'Battery',
    charging: 'charging',
    language: 'Language / Язык',
    clear: 'Clear',
    shortcut: 'desktop shortcut',
    fileCreated: 'File newfile.txt created on the desktop',
    arranged: 'Shortcuts arranged in grid',
    refreshed: 'Desktop refreshed',
    wallpaperChanged: 'Wallpaper changed',
    window: 'Window',
    on: 'on',
    off: 'off'
  }
};

let lang = 'ru';
function t(key) {
  return (STR[lang] && STR[lang][key]) || (STR.ru[key] || key);
}

const state = {
  apps: Array.isArray(window.__APPS__) ? window.__APPS__ : [],
  desktop: Array.isArray(window.__DESKTOP__) ? window.__DESKTOP__ : [],
  pinned: Array.isArray(window.__PINNED__) ? window.__PINNED__.slice() : [],
  system: window.__SYSTEM__ || {
    wifi: false,
    volume: 70,
    batteryPercent: 100,
    charging: false,
    batteryFound: false
  },
  windows: (window.__WINDOWS__ && Array.isArray(window.__WINDOWS__.windows)) ? window.__WINDOWS__.windows : [],
  activeWindow: window.__WINDOWS__ ? Number(window.__WINDOWS__.active || 0) : 0,
  currentDesktop: window.__WINDOWS__ ? Number(window.__WINDOWS__.desktop || 0) : 0,
  desktops: window.__WINDOWS__ ? Math.min(8, Math.max(1, Number(window.__WINDOWS__.desktops || 4))) : 4,
  launcherOpen: false,
  query: '',
  positions: {},
  selected: new Set()
};

function $(id) {
  return document.getElementById(id);
}

function pad(n) {
  return String(n).padStart(2, '0');
}

function escapeHtml(value) {
  return String(value == null ? '' : value).replace(/[&<>"']/g, function (ch) {
    return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[ch];
  });
}

function post(obj) {
  try {
    if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.sura) {
      window.webkit.messageHandlers.sura.postMessage(JSON.stringify(obj));
    }
  } catch (err) {
    /* backend not available */
  }
}

function launch(exec) {
  if (!exec) return;
  post({ cmd: 'launch', exec: String(exec) });
  setTimeout(requestWindows, 700);
}

/* ---------- Apps and icons ---------- */
function appById(id) {
  for (let i = 0; i < state.apps.length; i++) {
    if (state.apps[i].id === id) return state.apps[i];
  }
  return null;
}

function displayName(app) {
  if (!app) return '';
  if (lang === 'ru') return app.nameRu || app.nameEn || app.name || '';
  return app.nameEn || app.name || app.nameRu || '';
}

function iconMarkup(item) {
  const label = item && (item.label || item.nameEn || item.nameRu || item.name || item.title);
  const letter = escapeHtml((label || '?').trim().charAt(0).toUpperCase() || '?');
  const src = item && (item.icon || '');
  if (src) {
    return '<img src="' + escapeHtml(src) + '" alt="" draggable="false" ' +
      'onerror="this.style.display=\'none\';this.nextElementSibling.style.display=\'inline-flex\'">' +
      '<span class="icon-fallback" style="display:none">' + letter + '</span>';
  }
  return '<span class="icon-fallback">' + letter + '</span>';
}

function isPinned(id) {
  return state.pinned.indexOf(id) !== -1;
}

/* ---------- Clock and system indicators ---------- */
function updateClock() {
  const now = new Date();
  $('clock').textContent = pad(now.getHours()) + ':' + pad(now.getMinutes());
  $('date').textContent = pad(now.getDate()) + '.' + pad(now.getMonth() + 1);
}

function updateSystemUI() {
  const s = state.system || {};
  const wifiOn = !!s.wifi;
  $('wifiItem').classList.toggle('offline', !wifiOn);
  $('wifiSlash').style.display = wifiOn ? 'none' : 'inline';
  $('wifiItem').title = t('wifi') + ': ' + (wifiOn ? t('on') : t('off'));

  const vol = Math.max(0, Math.min(100, Math.round(Number(s.volume) || 0)));
  $('volumeLabel').textContent = vol + '%';
  $('volumeItem').classList.toggle('muted', vol <= 0);
  $('volumeItem').title = t('volume') + ': ' + vol + '%';

  const found = !!s.batteryFound;
  const pct = found ? Math.max(0, Math.min(100, Math.round(Number(s.batteryPercent) || 0))) : 100;
  $('batteryLabel').textContent = pct + '%';
  const fill = $('batteryFill');
  fill.setAttribute('width', Math.max(1, 15 * pct / 100).toFixed(2));
  fill.setAttribute('fill', s.charging ? '#86EFAC' : (pct <= 20 ? '#FCA5A5' : '#7DD3FC'));
  $('batteryItem').title = t('battery') + ': ' + pct + '%' + (s.charging ? ' • ' + t('charging') : '');
}

/* ---------- Workspace dots ---------- */
function renderWorkspaces() {
  const box = $('workspaces');
  if (!box) return;
  box.innerHTML = '';
  const count = Math.max(1, Math.min(8, state.desktops || 4));
  for (let i = 0; i < count; i++) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'ws-dot' + (i === state.currentDesktop ? ' active' : '');
    btn.title = t('workspace') + ' ' + (i + 1);
    btn.setAttribute('aria-label', t('workspace') + ' ' + (i + 1));
    btn.addEventListener('click', function (e) {
      e.stopPropagation();
      state.currentDesktop = i;
      renderWorkspaces();
      post({ cmd: 'setDesktop', desktop: i });
    });
    box.appendChild(btn);
  }
}

/* ---------- Desktop icons, drag and lasso ---------- */
function defaultDesktopPos(index) {
  return { x: Math.max(8, window.innerWidth - 28 - 92), y: 88 + index * 104 };
}

function clearSelection() {
  state.selected.clear();
  syncSelection();
}

function syncSelection() {
  const nodes = document.querySelectorAll('.desktop-icon');
  for (let i = 0; i < nodes.length; i++) {
    nodes[i].classList.toggle('selected', state.selected.has(nodes[i].dataset.id));
  }
}

function renderDesktop() {
  const box = $('desktop-icons');
  if (!box) return;
  box.innerHTML = '';
  state.desktop.forEach(function (ic, index) {
    const pos = state.positions[ic.id] || defaultDesktopPos(index);
    state.positions[ic.id] = { x: pos.x, y: pos.y };
    const el = document.createElement('div');
    el.className = 'desktop-icon' + (state.selected.has(ic.id) ? ' selected' : '');
    el.dataset.id = ic.id;
    el.style.left = Math.round(pos.x) + 'px';
    el.style.top = Math.round(pos.y) + 'px';
    el.title = ic.label;
    el.innerHTML = '<div class="icon-tile">' + iconMarkup(ic) + '</div>' +
      '<span class="icon-label">' + escapeHtml(ic.label) + '</span>';
    bindIconDrag(el, ic, index);
    el.addEventListener('dblclick', function (e) {
      e.preventDefault();
      if (ic.path) launch(ic.path);
    });
    box.appendChild(el);
  });
}

function bindIconDrag(el, ic, index) {
  el.addEventListener('pointerdown', function (e) {
    if (e.button !== 0) return;
    e.stopPropagation();
    const startX = e.clientX;
    const startY = e.clientY;
    const origX = parseFloat(el.style.left) || 0;
    const origY = parseFloat(el.style.top) || 0;
    let moved = false;
    try { el.setPointerCapture(e.pointerId); } catch (err) { /* ignore */ }

    function onMove(ev) {
      const dx = ev.clientX - startX;
      const dy = ev.clientY - startY;
      if (!moved && Math.hypot(dx, dy) > 4) {
        moved = true;
        el.classList.add('dragging');
        if (!state.selected.has(ic.id)) {
          state.selected.clear();
          state.selected.add(ic.id);
          syncSelection();
        }
      }
      if (!moved) return;
      const nx = Math.max(4, Math.min(window.innerWidth - 96, origX + dx));
      const ny = Math.max(60, Math.min(window.innerHeight - 154, origY + dy));
      el.style.left = nx + 'px';
      el.style.top = ny + 'px';
      state.positions[ic.id] = { x: nx, y: ny };
    }

    function onEnd(ev) {
      el.removeEventListener('pointermove', onMove);
      el.removeEventListener('pointerup', onEnd);
      el.removeEventListener('pointercancel', onEnd);
      try { el.releasePointerCapture(e.pointerId); } catch (err) { /* ignore */ }
      el.classList.remove('dragging');
      if (!moved) {
        if (ev.shiftKey) {
          if (state.selected.has(ic.id)) state.selected.delete(ic.id);
          else state.selected.add(ic.id);
        } else {
          state.selected.clear();
          state.selected.add(ic.id);
        }
        syncSelection();
      }
    }

    el.addEventListener('pointermove', onMove);
    el.addEventListener('pointerup', onEnd);
    el.addEventListener('pointercancel', onEnd);
  });
}

let lasso = null;

document.addEventListener('mousedown', function (e) {
  if (e.button !== 0) return;
  const target = e.target;
  if (!target || !target.closest) return;
  if (target.closest('.desktop-icon, .wing, .capsule, .launcher, .ctxmenu')) return;
  if (state.launcherOpen) return;
  if (!e.shiftKey) clearSelection();
  lasso = {
    sx: e.clientX,
    sy: e.clientY,
    cx: e.clientX,
    cy: e.clientY,
    moved: false,
    shift: e.shiftKey,
    base: new Set(state.selected)
  };
  const l = $('lasso');
  l.style.left = e.clientX + 'px';
  l.style.top = e.clientY + 'px';
  l.style.width = '0px';
  l.style.height = '0px';
  l.style.display = 'block';
});

document.addEventListener('mousemove', function (e) {
  if (!lasso) return;
  lasso.cx = e.clientX;
  lasso.cy = e.clientY;
  if (!lasso.moved && Math.hypot(lasso.cx - lasso.sx, lasso.cy - lasso.sy) > 4) lasso.moved = true;
  const x = Math.min(lasso.sx, lasso.cx);
  const y = Math.min(lasso.sy, lasso.cy);
  const w = Math.abs(lasso.cx - lasso.sx);
  const h = Math.abs(lasso.cy - lasso.sy);
  const l = $('lasso');
  l.style.left = x + 'px';
  l.style.top = y + 'px';
  l.style.width = w + 'px';
  l.style.height = h + 'px';
  if (!lasso.moved) return;
  state.selected = new Set(lasso.shift ? lasso.base : []);
  const nodes = document.querySelectorAll('.desktop-icon');
  for (let i = 0; i < nodes.length; i++) {
    const r = nodes[i].getBoundingClientRect();
    const hit = !(r.right < x || r.left > x + w || r.bottom < y || r.top > y + h);
    if (hit) state.selected.add(nodes[i].dataset.id);
  }
  syncSelection();
});

document.addEventListener('mouseup', function (e) {
  if (!lasso) return;
  const wasMoved = lasso.moved;
  const shift = lasso.shift;
  lasso = null;
  $('lasso').style.display = 'none';
  if (!wasMoved && !shift && e.button === 0) clearSelection();
});

/* ---------- Context menu ---------- */
const MARK_PIN = '<svg viewBox="0 0 24 24"><path d="M9 3h6l-1.2 6.2L17 12H7l3.2-2.8L9 3Z"/><path d="M12 12v8"/></svg>';
const MARK_OPEN = '<svg viewBox="0 0 24 24"><path d="M5 12V5h7"/><path d="M5 5l9 9"/><path d="M12 19h7V12"/></svg>';

let menuOpen = false;

function closeMenu() {
  const m = $('ctxmenu');
  if (!m) return;
  m.classList.remove('show');
  m.innerHTML = '';
  menuOpen = false;
}

function openMenu(x, y, items) {
  const m = $('ctxmenu');
  m.innerHTML = '';
  menuOpen = true;
  items.forEach(function (it) {
    if (!it) return;
    if (it.sep) {
      const sep = document.createElement('div');
      sep.className = 'menu-sep';
      m.appendChild(sep);
      return;
    }
    const el = document.createElement('div');
    el.className = 'menu-item';
    el.setAttribute('role', 'menuitem');
    el.innerHTML = '<span class="menu-mark">' + (it.mark || '') + '</span><span>' + escapeHtml(it.label) + '</span>';
    el.addEventListener('click', function (ev) {
      ev.stopPropagation();
      closeMenu();
      try { it.action(); } catch (err) { console.error(err); }
    });
    m.appendChild(el);
  });
  m.style.left = '0px';
  m.style.top = '0px';
  m.classList.add('show');
  const rect = m.getBoundingClientRect();
  const px = Math.max(8, Math.min(x, window.innerWidth - rect.width - 8));
  const py = Math.max(8, Math.min(y, window.innerHeight - rect.height - 8));
  m.style.left = px + 'px';
  m.style.top = py + 'px';
}

function appMenuItems(appId) {
  const pinned = isPinned(appId);
  return [{
    label: pinned ? t('unpin') : t('pin'),
    mark: MARK_PIN,
    action: function () { togglePin(appId); }
  }];
}

function appForDesktop(ic) {
  if (!ic || !ic.path) return null;
  const base = String(ic.path).split('/').pop().toLowerCase();
  for (let i = 0; i < state.apps.length; i++) {
    const a = state.apps[i];
    const execBase = String(a.exec || '').trim().split(/\s+/)[0].split('/').pop().toLowerCase();
    const idBase = String(a.id || '').toLowerCase().replace(/\.desktop$/, '');
    if (execBase === base || idBase === base) return a;
  }
  return null;
}

function openIconMenu(ic, x, y) {
  const app = appForDesktop(ic);
  const items = [{
    label: t('open'),
    mark: MARK_OPEN,
    action: function () { if (ic.path) launch(ic.path); }
  }];
  if (app) {
    items.push({
      label: isPinned(app.id) ? t('unpin') : t('pin'),
      mark: MARK_PIN,
      action: function () { togglePin(app.id); }
    });
  }
  items.push({ sep: true });
  items.push({
    label: t('props'),
    action: function () { showToast(ic.label + ' — ' + t('shortcut')); }
  });
  openMenu(x, y, items);
}

function openDesktopMenu(x, y) {
  openMenu(x, y, [
    {
      label: t('terminal'),
      action: function () { launch('/usr/bin/vterminal'); }
    },
    {
      label: t('create'),
      action: function () {
        launch('mkdir -p ~/Desktop && touch ~/Desktop/newfile.txt');
        showToast(t('fileCreated'));
      }
    },
    { sep: true },
    {
      label: t('arrange'),
      action: function () {
        state.positions = {};
        clearSelection();
        renderDesktop();
        showToast(t('arranged'));
      }
    },
    {
      label: t('refresh'),
      action: function () {
        requestWindows();
        requestSystem();
        renderDesktop();
        showToast(t('refreshed'));
      }
    },
    {
      label: t('wallpaper'),
      action: function () {
        document.body.classList.toggle('wp-aurora');
        showToast(t('wallpaperChanged'));
      }
    }
  ]);
}

document.addEventListener('contextmenu', function (e) {
  e.preventDefault();
  const target = e.target;
  if (!target || !target.closest) return;

  const card = target.closest('.fan-card');
  if (card && card.dataset.appId) {
    openMenu(e.clientX, e.clientY, appMenuItems(card.dataset.appId));
    return;
  }
  const mini = target.closest('.dock-mini');
  if (mini) {
    if (mini.dataset.appId) openMenu(e.clientX, e.clientY, appMenuItems(mini.dataset.appId));
    return;
  }
  const icEl = target.closest('.desktop-icon');
  if (icEl) {
    const ic = state.desktop.find(function (d) { return d.id === icEl.dataset.id; });
    if (ic) openIconMenu(ic, e.clientX, e.clientY);
    return;
  }
  if (target.closest('.launcher, .wing, .capsule')) return;
  openDesktopMenu(e.clientX, e.clientY);
});

document.addEventListener('mousedown', function (e) {
  if (!menuOpen) return;
  const target = e.target;
  if (target && target.closest && target.closest('.ctxmenu')) return;
  closeMenu();
});

/* ---------- Pinned apps and capsule ---------- */
function togglePin(appId) {
  if (!appById(appId)) return;
  if (isPinned(appId)) {
    state.pinned = state.pinned.filter(function (x) { return x !== appId; });
  } else {
    state.pinned = state.pinned.concat([appId]);
  }
  post({ cmd: 'setPinned', pinned: state.pinned });
  renderCapsulePins();
  if (state.launcherOpen) renderFan();
  showToast(isPinned(appId) ? t('pinnedToast') : t('unpinnedToast'));
}

function renderCapsulePins() {
  const box = $('capsulePins');
  if (!box) return;
  box.innerHTML = '';
  state.pinned.map(appById).filter(Boolean).forEach(function (app) {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'dock-mini pin';
    btn.dataset.appId = app.id;
    btn.title = displayName(app);
    btn.setAttribute('aria-label', displayName(app));
    btn.innerHTML = iconMarkup(app);
    btn.addEventListener('click', function (e) {
      e.stopPropagation();
      launch(app.exec);
    });
    box.appendChild(btn);
  });
}

function windowApp(w) {
  if (w.appId) {
    const app = appById(w.appId);
    if (app) return app;
  }
  if (w.icon) {
    return { id: '', name: w.title || '', nameEn: w.title || '', nameRu: w.title || '', icon: w.icon };
  }
  return null;
}

function renderCapsuleWindows() {
  const box = $('capsuleWindows');
  if (!box) return;
  box.innerHTML = '';
  state.windows.forEach(function (w) {
    const app = windowApp(w);
    const focused = Number(w.id) === Number(state.activeWindow);
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'dock-mini running' + (focused ? ' focused' : '');
    btn.dataset.windowId = String(w.id);
    if (w.appId) btn.dataset.appId = w.appId;
    btn.title = w.title || (app ? displayName(app) : t('window'));
    btn.setAttribute('aria-label', btn.title);
    btn.innerHTML = app ? iconMarkup(app) :
      '<span class="icon-fallback">' + escapeHtml((w.title || 'W').trim().charAt(0).toUpperCase()) + '</span>';
    btn.addEventListener('click', function (e) {
      e.stopPropagation();
      if (Number(w.id) === Number(state.activeWindow)) {
        post({ cmd: 'minimizeWindow', id: Number(w.id) });
      } else {
        state.activeWindow = Number(w.id);
        renderCapsuleWindows();
        post({ cmd: 'focusWindow', id: Number(w.id) });
      }
    });
    box.appendChild(btn);
  });
}

let lastWindowsSig = '';

function receiveWindows(data) {
  if (!data) return;
  const wins = Array.isArray(data.windows) ? data.windows : [];
  state.windows = wins;
  state.activeWindow = Number(data.active || 0);

  const desktop = Number(data.desktop || 0);
  if (desktop !== state.currentDesktop) {
    state.currentDesktop = desktop;
    renderWorkspaces();
  }
  const count = Number(data.desktops || 4);
  if (count > 0 && count !== state.desktops) {
    state.desktops = Math.min(8, Math.max(1, count));
    renderWorkspaces();
  }

  const sig = JSON.stringify([wins, state.activeWindow]);
  if (sig === lastWindowsSig) return;
  lastWindowsSig = sig;
  renderCapsuleWindows();
}

/* ---------- Orbit Fan Launcher ---------- */
function openLauncher() {
  if (state.launcherOpen) return;
  state.launcherOpen = true;
  state.query = '';
  const input = $('hubSearch');
  input.value = '';
  $('searchClear').classList.remove('show');
  $('launcher').classList.add('show');
  $('launcher').setAttribute('aria-hidden', 'false');
  $('orbitBtn').classList.add('open');
  $('orbitBtn').setAttribute('aria-expanded', 'true');
  renderFan();
  setTimeout(function () {
    try { input.focus(); } catch (err) { /* ignore */ }
  }, 50);
}

function closeLauncher() {
  if (!state.launcherOpen) return;
  state.launcherOpen = false;
  state.query = '';
  const input = $('hubSearch');
  if (input) input.value = '';
  $('searchClear').classList.remove('show');
  $('launcher').classList.remove('show');
  $('launcher').setAttribute('aria-hidden', 'true');
  $('orbitBtn').classList.remove('open');
  $('orbitBtn').setAttribute('aria-expanded', 'false');
}

function toggleLauncher() {
  if (state.launcherOpen) closeLauncher();
  else openLauncher();
}
window.suraToggleLauncher = toggleLauncher;

function filteredApps() {
  const q = state.query.trim().toLowerCase();
  if (!q) return state.apps;
  return state.apps.filter(function (a) {
    const hay = [a.nameEn, a.nameRu, a.name, a.id].filter(Boolean).join(' ').toLowerCase();
    return hay.indexOf(q) !== -1;
  });
}

function renderFan() {
  const deck = $('fanDeck');
  const empty = $('fanEmpty');
  if (!deck) return;
  deck.innerHTML = '';
  const list = filteredApps();
  const has = list.length > 0;
  deck.style.display = has ? 'block' : 'none';
  empty.style.display = has ? 'none' : 'block';
  empty.textContent = t('noResults');

  const n = list.length;
  const step = n > 1 ? Math.min(118, 880 / (n - 1)) : 0;
  list.forEach(function (app, i) {
    const d = i - (n - 1) / 2;
    const fx = d * step;
    const fy = Math.abs(d) * 9 - 6;
    const fr = d * 4.2;
    const card = document.createElement('div');
    card.className = 'fan-card' + (isPinned(app.id) ? ' pinned' : '');
    card.dataset.appId = app.id;
    card.tabIndex = 0;
    card.setAttribute('role', 'button');
    card.setAttribute('aria-label', displayName(app));
    card.style.setProperty('--fx', fx.toFixed(1) + 'px');
    card.style.setProperty('--fy', fy.toFixed(1) + 'px');
    card.style.setProperty('--fr', fr.toFixed(1) + 'deg');
    card.style.setProperty('--i', String(i));
    card.innerHTML = '<div class="fan-pin"></div><div class="fan-card-inner">' +
      '<div class="icon-tile">' + iconMarkup(app) + '</div>' +
      '<div class="fan-label">' + escapeHtml(displayName(app)) + '</div></div>';
    card.addEventListener('click', function (e) {
      e.stopPropagation();
      launch(app.exec);
      closeLauncher();
    });
    card.addEventListener('keydown', function (e) {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        launch(app.exec);
        closeLauncher();
      }
    });
    deck.appendChild(card);
  });
}

/* ---------- Toast ---------- */
let toastTimer = 0;
function showToast(message) {
  const el = $('toast');
  if (!el) return;
  el.textContent = message;
  el.classList.add('show');
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(function () { el.classList.remove('show'); }, 1900);
}

/* ---------- Backend polling ---------- */
function requestWindows() {
  post({ cmd: 'getWindows' });
}

function requestSystem() {
  post({ cmd: 'getSystem' });
}

window.suraReceiveWindows = receiveWindows;
window.suraReceiveSystem = function (info) {
  if (!info) return;
  state.system = info;
  updateSystemUI();
};

/* ---------- Language ---------- */
function updateStaticText() {
  document.documentElement.lang = lang;
  $('langBtn').textContent = lang.toUpperCase();
  $('langBtn').title = t('language');
  $('hubSearch').placeholder = t('search');
  $('hubSearch').setAttribute('aria-label', t('search'));
  $('searchClear').title = t('clear');
  $('searchClear').setAttribute('aria-label', t('clear'));
  renderWorkspaces();
  renderCapsulePins();
  renderCapsuleWindows();
  updateSystemUI();
  if (state.launcherOpen) renderFan();
}

function setLang(next) {
  lang = next === 'en' ? 'en' : 'ru';
  updateStaticText();
}

/* ---------- Event wiring ---------- */
function init() {
  updateClock();
  setInterval(updateClock, 1000);

  $('langBtn').addEventListener('click', function () {
    setLang(lang === 'ru' ? 'en' : 'ru');
  });

  $('orbitBtn').addEventListener('click', function (e) {
    e.stopPropagation();
    closeMenu();
    toggleLauncher();
  });

  $('launcher').addEventListener('mousedown', function (e) {
    if (e.target && e.target.classList && e.target.classList.contains('launcher-shade')) {
      closeLauncher();
    }
  });

  $('hubSearch').addEventListener('input', function (e) {
    state.query = e.target.value;
    $('searchClear').classList.toggle('show', !!state.query);
    renderFan();
  });

  $('hubSearch').addEventListener('keydown', function (e) {
    if (e.key === 'Enter') {
      const first = document.querySelector('.fan-card');
      if (first) first.click();
    } else if (e.key === 'Escape') {
      closeLauncher();
    }
  });

  $('searchClear').addEventListener('click', function (e) {
    e.stopPropagation();
    const input = $('hubSearch');
    input.value = '';
    state.query = '';
    $('searchClear').classList.remove('show');
    renderFan();
    input.focus();
  });

  document.addEventListener('keydown', function (e) {
    if (e.key === 'Escape') {
      if (menuOpen) closeMenu();
      else if (state.launcherOpen) closeLauncher();
    } else if (e.key === 'Meta') {
      e.preventDefault();
      toggleLauncher();
    }
  });

  window.addEventListener('blur', closeMenu);

  state.positions = {};
  state.selected.clear();
  renderDesktop();
  updateStaticText();
  renderFan();
  renderCapsuleWindows();
  requestWindows();
  requestSystem();
  setInterval(requestWindows, 900);
  setInterval(requestSystem, 12000);
}

window.addEventListener('DOMContentLoaded', init);

/* ---------- New Year snow ---------- */
(function () {
  if (!window.SURA_NEWYEAR) return;
  document.body.classList.add('ny');
  document.querySelectorAll('.wing, .capsule').forEach(function (el) {
    var f = document.createElement('div');
    f.className = 'frost';
    el.appendChild(f);
  });
  var canvas = document.getElementById('snow');
  if (!canvas) return;
  var ctx = canvas.getContext('2d');
  var W = 0, H = 0;
  function resize() { W = canvas.width = window.innerWidth; H = canvas.height = window.innerHeight; }
  resize();
  window.addEventListener('resize', resize);

  var flakes = [];
  for (var i = 0; i < 140; i++) {
    flakes.push({ x: Math.random()*W, y: Math.random()*H, r: 1 + Math.random()*2.2, v: 0.6 + Math.random()*1.6, d: Math.random()*Math.PI*2 });
  }

  // piles: array of {x, y, w, h} accumulated on window tops
  var piles = [];
  function updatePiles() {
    piles = [];
    var wins = (window.state && window.state.windows) || [];
    wins.forEach(function (w) {
      if (!w || !w.w || !w.h) return;
      piles.push({ x: w.x, y: w.y - 6, w: w.w, h: 6 });
    });
  }
  setInterval(updatePiles, 1000);
  // shake detection: rapid horizontal mouse movement sheds snow
  var lastX = null, lastT = 0;
  window.addEventListener('mousemove', function (e) {
    var now = Date.now();
    if (lastX !== null) {
      var dt = now - lastT;
      if (dt > 0 && dt < 80) {
        var speed = Math.abs(e.clientX - lastX) / dt;
        if (speed > 2.5) { piles = []; }
      }
    }
    lastX = e.clientX; lastT = now;
  });

  function draw() {
    ctx.clearRect(0, 0, W, H);
    // draw piles
    ctx.fillStyle = 'rgba(235, 245, 255, 0.85)';
    piles.forEach(function (p) {
      ctx.fillRect(p.x, p.y, p.w, p.h);
    });
    // flakes
    ctx.fillStyle = 'rgba(240, 248, 255, 0.9)';
    flakes.forEach(function (f) {
      ctx.beginPath();
      ctx.arc(f.x, f.y, f.r, 0, Math.PI*2);
      ctx.fill();
      f.y += f.v;
      f.x += Math.sin(f.d) * 0.6;
      f.d += 0.01;
      // collision with piles / window tops
      var hit = false;
      for (var i = 0; i < piles.length; i++) {
        var p = piles[i];
        if (f.x >= p.x && f.x <= p.x + p.w && f.y >= p.y && f.y <= p.y + p.h + 2) { hit = true; break; }
      }
      if (f.y > H) { f.y = -5; f.x = Math.random()*W; }
      if (hit) { f.y = -5; f.x = Math.random()*W; }
    });
    requestAnimationFrame(draw);
  }
  draw();
})();
