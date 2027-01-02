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
  // Quick calculator in launcher search.
  const q = state.query.trim();
  if (/^[\d\s+\-*/().]+$/.test(q) && q.length > 0) {
    try {
      // eslint-disable-next-line no-eval
      const res = Function('"use strict"; return (' + q + ')')();
      if (typeof res === 'number' && isFinite(res)) {
        list.unshift({ id: '__calc__', nameEn: 'Calculator: ' + res, nameRu: 'Калькулятор: ' + res, exec: '' });
      }
    } catch (e) { /* ignore */ }
  }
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
      if (app.id === '__calc__') {
        showToast(String(app.nameEn || app.nameRu));
      } else {
        launch(app.exec);
      }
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

  // Lock screen unlock
  const lockBtn = $('lockUnlock');
  if (lockBtn) lockBtn.addEventListener('click', function () { hideLock(); });
  // Power menu actions
  const pm = $('powerMenu');
  if (pm) pm.addEventListener('click', function (e) {
    const btn = e.target.closest('button');
    if (!btn) return;
    const act = btn.dataset.action;
    if (act === 'cancel') hidePower();
    else if (act === 'lock') { hidePower(); showLock(); }
    else if (act === 'logout') { hidePower(); post({ cmd: 'launch', exec: 'pkill -f sura-session' }); }
    else if (act === 'reboot') { hidePower(); post({ cmd: 'launch', exec: 'systemctl reboot' }); }
    else if (act === 'shutdown') { hidePower(); post({ cmd: 'launch', exec: 'systemctl poweroff' }); }
  });
  // Notify center
  const nc = $('notifyCenter');
  if (nc) {
    const wc = $('ncWifi'); if (wc) wc.addEventListener('change', function () { post({ cmd: 'setWifi', value: wc.checked }); });
    const bt = $('ncBt'); if (bt) bt.addEventListener('change', function () { post({ cmd: 'setBt', value: bt.checked }); });
    const nt = $('ncNight'); if (nt) nt.addEventListener('change', function () { post({ cmd: 'setNightLight', value: nt.checked }); });
    const dn = $('ncDnd'); if (dn) dn.addEventListener('change', function () { state.dnd = dn.checked; });
    const vv = $('ncVol'); if (vv) vv.addEventListener('input', function () { post({ cmd: 'setVolume', value: Number(vv.value) }); });
    const bb = $('ncBright'); if (bb) bb.addEventListener('input', function () { post({ cmd: 'setBrightness', value: Number(bb.value) }); });
    const cl = $('ncClear'); if (cl) cl.addEventListener('click', function () { const l = $('notifyList'); if (l) l.innerHTML = ''; });
  }
  // Calendar on clock click
  const clockWrap = document.querySelector('.clock-wrap');
  if (clockWrap) clockWrap.addEventListener('click', function (e) { e.stopPropagation(); showCalendar(); });
  document.addEventListener('click', function (e) {
    if (!e.target.closest('#calendarPopup')) hideCalendar();
    if (!e.target.closest('#clipboardHistory')) hideClipboard();
    if (!e.target.closest('#notifyCenter')) hideNotify();
  });
  // Keybinds modal
  const kbAdd = $('kbAdd');
  if (kbAdd) kbAdd.addEventListener('click', function () {
    const combo = $('kbCombo').value.trim();
    const cmd = $('kbCmd').value.trim();
    if (combo && cmd) { keybinds.push({ combo: combo, cmd: cmd }); saveKeybinds(); renderKeybinds(); $('kbCombo').value = ''; $('kbCmd').value = ''; }
  });
  const kbClose = $('kbClose');
  if (kbClose) kbClose.addEventListener('click', hideKeybinds);
  // Right wing click opens notify center
  const wingRight = document.querySelector('.wing-right');
  if (wingRight) wingRight.addEventListener('click', function (e) { if (e.target.closest('.status-item, #langBtn')) return; showNotify(); });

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
  setInterval(requestWindows, 800);
  setInterval(requestSystem, 12000);
  setInterval(pollFlags, 700);
}

window.addEventListener('DOMContentLoaded', init);

/* ---------- New Year snow ---------- */
/* Adapted from lightweight MIT Canvas snow accumulators:
 *   Jayasurya-JK/snowpile      (per-column depth array, drift limit, settle)
 *   Yvsleyen00941/frostline-snow (surface collision, spill, delta time)
 * Snow settles in columns on the top edge of each window frame from
 * _NET_CLIENT_LIST coordinates and slides off when a window moves. */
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
  var ctx = canvas.getContext('2d', { alpha: true });
  var W = 0, H = 0;
  function resize() {
    W = canvas.width = window.innerWidth;
    H = canvas.height = window.innerHeight;
  }
  resize();
  window.addEventListener('resize', resize);

  var STEP = 3;              // width of one pile column, px
  var MAX_H = 14;            // max pile height, px
  var FLAKE_COUNT = 86;      // bounded count for 2 GB / software rendering
  var piles = {};            // window id -> { x, y, w, depth[] }
  var ledges = [];
  var flakes = [];
  var shed = [];

  function newFlake(y) {
    var r = 0.7 + Math.random() * 1.8;
    return {
      x: Math.random() * W,
      y: y,
      r: r,
      fall: 26 + r * 20,
      phase: Math.random() * 6.28,
      sway: 8 + Math.random() * 14
    };
  }
  for (var i = 0; i < FLAKE_COUNT; i++) flakes.push(newFlake(Math.random() * H));

  // Drift shape: higher in the middle, tapered at window edges.
  function limit(j, n) {
    var x = j * STEP;
    var drift = 0.74 + 0.17 * Math.sin(x * 0.045) + 0.09 * Math.sin(x * 0.13 + 2);
    var end = Math.min(1, (Math.min(j, n - 1 - j) + 0.5) * STEP / 16);
    return MAX_H * drift * Math.sqrt(end);
  }
  function resample(old, n) {
    var next = new Float32Array(n);
    if (old) for (var i = 0; i < n; i++) next[i] = old[Math.floor((i * old.length) / n)];
    return next;
  }
  function hasSnow(p) {
    for (var c = 0; c < p.depth.length; c++) if (p.depth[c] > 0.4) return true;
    return false;
  }
  function spawnShed(p, strength) {
    var n = Math.max(5, Math.min(22, Math.round(p.w / 18)));
    for (var k = 0; k < n; k++) {
      var ci = Math.floor(Math.random() * p.depth.length);
      shed.push({
        x: p.x + ci * STEP + Math.random() * STEP,
        y: p.y - p.depth[ci] - Math.random() * 3,
        vx: (Math.random() - 0.5) * (30 + strength * 45),
        vy: -18 - Math.random() * 55 * strength,
        r: 0.8 + Math.random() * 1.8,
        a: 0.85,
        life: 0.75
      });
    }
    if (shed.length > 220) shed.splice(0, shed.length - 220);
  }

  // Sync pile surfaces with the window list (updated by getWindows every 800 ms).
  function syncWindows() {
    var wins = (window.state && window.state.windows) || [];
    var seen = {};
    for (var i = 0; i < wins.length; i++) {
      var w = wins[i];
      if (!w || !w.id || !w.w || w.w < 40) continue;
      var id = String(w.id);
      seen[id] = true;
      var p = piles[id];
      if (!p) {
        piles[id] = {
          id: id, x: w.x, y: w.y, w: w.w,
          depth: new Float32Array(Math.max(1, Math.floor(w.w / STEP)))
        };
      } else {
        var moved = Math.abs(p.x - w.x) > 1 || Math.abs(p.y - w.y) > 1;
        var resized = Math.abs(p.w - w.w) > 1;
        if (moved || resized) {
          if (hasSnow(p)) spawnShed(p, moved ? 1.5 : 1.0);
          p.depth.fill(0);
        }
        p.x = w.x;
        p.y = w.y;
        p.w = w.w;
        var n = Math.max(1, Math.floor(w.w / STEP));
        if (p.depth.length !== n) p.depth = resample(p.depth, n);
      }
    }
    for (var oldId in piles) {
      if (!seen[oldId]) {
        if (hasSnow(piles[oldId])) spawnShed(piles[oldId], 1.2);
        delete piles[oldId];
      }
    }
    ledges = [];
    for (var pid in piles) ledges.push(piles[pid]);
  }
  syncWindows();
  setInterval(syncWindows, 800);

  function deposit(ledge, i, amount) {
    var d = ledge.depth;
    for (var k = -3; k <= 3; k++) {
      var j = i + k;
      if (j < 0 || j >= d.length) continue;
      d[j] = Math.min(limit(j, d.length), d[j] + amount * (1 - Math.abs(k) / 4));
    }
  }
  function landing(x, y0, y1) {
    for (var k = 0; k < ledges.length; k++) {
      var l = ledges[k];
      var i = Math.floor((x - l.x) / STEP);
      if (i < 0 || i >= l.depth.length) continue;
      var top = l.y - l.depth[i];
      if (y0 <= top && y1 >= top) return { l: l, i: i };
    }
    return null;
  }

  function drawPile(l) {
    var d = l.depth, n = d.length;
    var first = -1, last = -1;
    for (var i = 0; i < n; i++) if (d[i] >= 0.4) { first = i; break; }
    if (first < 0) return;
    for (var j = n - 1; j >= 0; j--) if (d[j] >= 0.4) { last = j; break; }
    var x = l.x, y = l.y;
    var grad = ctx.createLinearGradient(0, y - MAX_H, 0, y + 2);
    grad.addColorStop(0, 'rgba(245, 251, 255, 0.95)');
    grad.addColorStop(0.65, 'rgba(222, 239, 252, 0.9)');
    grad.addColorStop(1, 'rgba(186, 216, 240, 0.35)');
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.moveTo(x + first * STEP, y + 1.5);
    var px = x + first * STEP + STEP / 2;
    var py = y - d[first];
    ctx.lineTo(px, y + 1.5);
    ctx.lineTo(px, py);
    for (var c = first + 1; c <= last; c++) {
      var nx = x + c * STEP + STEP / 2;
      var ny = y - d[c];
      ctx.quadraticCurveTo(px, py, (px + nx) / 2, (py + ny) / 2);
      px = nx;
      py = ny;
    }
    ctx.lineTo(x + Math.min(l.w, (last + 1) * STEP), y + 1.5);
    ctx.closePath();
    ctx.fill();
  }

  var last = performance.now();
  function draw(now) {
    var dt = Math.min((now - last) / 1000, 0.05);
    last = now;
    ctx.clearRect(0, 0, W, H);

    for (var k = 0; k < ledges.length; k++) {
      var l = ledges[k], d = l.depth;
      // Gentle settling so piles look rounded, as in snowpile.js.
      for (var i = 1; i < d.length - 1; i++) {
        d[i] += ((d[i - 1] + d[i + 1]) / 2 - d[i]) * 0.06;
      }
      drawPile(l);
    }

    var wind = Math.sin(now * 0.00013) * 8 + Math.sin(now * 0.00005) * 6;
    ctx.fillStyle = 'rgba(240, 248, 255, 0.92)';
    for (var f = 0; f < flakes.length; f++) {
      var fl = flakes[f], y0 = fl.y;
      fl.phase += dt * 1.2;
      fl.y += fl.fall * dt;
      fl.x += (wind + Math.cos(fl.phase) * fl.sway) * dt;
      if (fl.x < -10) fl.x = W + 8;
      else if (fl.x > W + 10) fl.x = -8;
      var hit = landing(fl.x, y0, fl.y);
      if (hit) {
        deposit(hit.l, hit.i, fl.r * 1.5);
        flakes[f] = newFlake(-4 - Math.random() * 20);
        continue;
      }
      if (fl.y > H + 4) {
        flakes[f] = newFlake(-4 - Math.random() * 20);
        continue;
      }
      ctx.beginPath();
      ctx.arc(fl.x, fl.y, fl.r, 0, Math.PI * 2);
      ctx.fill();
    }

    for (var s = shed.length - 1; s >= 0; s--) {
      var q = shed[s];
      q.vy += 260 * dt;
      q.x += q.vx * dt;
      q.y += q.vy * dt;
      q.life -= dt;
      q.a *= 0.985;
      if (q.life <= 0 || q.y > H + 8) { shed.splice(s, 1); continue; }
      ctx.fillStyle = 'rgba(242, 250, 255, ' + q.a.toFixed(3) + ')';
      ctx.beginPath();
      ctx.arc(q.x, q.y, q.r, 0, Math.PI * 2);
      ctx.fill();
    }
    requestAnimationFrame(draw);
  }
  requestAnimationFrame(draw);
})();

/* ---------- Extra desktop features (polling + UI) ---------- */
let keybinds = [];
function loadKeybinds() {
  try {
    const raw = localStorage.getItem('suraKeybinds');
    keybinds = raw ? JSON.parse(raw) : [
      { combo: 'Super+K', cmd: 'keybinds' },
      { combo: 'Print', cmd: 'screenshot' }
    ];
  } catch (e) { keybinds = []; }
}
function saveKeybinds() {
  localStorage.setItem('suraKeybinds', JSON.stringify(keybinds));
  post({ cmd: 'saveKeybinds', data: JSON.stringify(keybinds) });
}
function renderKeybinds() {
  const box = $('kbList');
  if (!box) return;
  box.innerHTML = '';
  keybinds.forEach(function (kb, i) {
    const row = document.createElement('div');
    row.className = 'sura-row';
    row.innerHTML = '<span>' + escapeHtml(kb.combo) + ' → ' + escapeHtml(kb.cmd) + '</span>';
    const del = document.createElement('button');
    del.textContent = '×';
    del.addEventListener('click', function () { keybinds.splice(i, 1); saveKeybinds(); renderKeybinds(); });
    row.appendChild(del);
    box.appendChild(row);
  });
}
function showKeybinds() { loadKeybinds(); renderKeybinds(); $('keybindsModal').classList.add('show'); }
function hideKeybinds() { $('keybindsModal').classList.remove('show'); }

function showLock() { $('lockScreen').classList.add('show'); }
function hideLock() { $('lockScreen').classList.remove('show'); }
function showPower() { $('powerMenu').classList.add('show'); }
function hidePower() { $('powerMenu').classList.remove('show'); }
function showNotify() { $('notifyCenter').classList.add('show'); }
function hideNotify() { $('notifyCenter').classList.remove('show'); }
function showCalendar() {
  const g = $('calendarGrid');
  const now = new Date();
  g.textContent = now.toLocaleString(lang === 'ru' ? 'ru-RU' : 'en-US', { month: 'long', year: 'numeric', day: 'numeric', weekday: 'long' });
  $('calendarPopup').classList.add('show');
}
function hideCalendar() { $('calendarPopup').classList.remove('show'); }
function showClipboard() { $('clipboardHistory').classList.add('show'); }
function hideClipboard() { $('clipboardHistory').classList.remove('show'); }

function showOsd(text) {
  const el = $('osd');
  if (!el) return;
  el.textContent = text;
  el.classList.add('show');
  setTimeout(function () { el.classList.remove('show'); }, 1200);
}

let lastToast = '';
let lastOsd = '';
let lastScreenshot = '';
function pollFlags() {
  // Toast from WM
  fetch('file:///tmp/sura-toast').then(function (r) { return r.text(); }).then(function (t) {
    if (t && t !== lastToast) { lastToast = t; showToast(t); try { fetch('file:///tmp/sura-toast-clear'); } catch (e) {} }
  }).catch(function () {});
  // OSD
  fetch('file:///tmp/sura-osd').then(function (r) { return r.text(); }).then(function (t) {
    if (t && t !== lastOsd) { lastOsd = t; showOsd(t); }
  }).catch(function () {});
  // Lock
  fetch('file:///tmp/sura-shell-lock').then(function (r) { return r.text(); }).then(function (t) {
    if (t) { showLock(); try { fetch('file:///tmp/sura-shell-lock-clear'); } catch (e) {} }
  }).catch(function () {});
  // Power
  fetch('file:///tmp/sura-shell-power').then(function (r) { return r.text(); }).then(function (t) {
    if (t) { showPower(); try { fetch('file:///tmp/sura-shell-power-clear'); } catch (e) {} }
  }).catch(function () {});
  // Keybinds
  fetch('file:///tmp/sura-shell-keybinds').then(function (r) { return r.text(); }).then(function (t) {
    if (t) { showKeybinds(); try { fetch('file:///tmp/sura-shell-keybinds-clear'); } catch (e) {} }
  }).catch(function () {});
  // Clipboard
  fetch('file:///tmp/sura-shell-clipboard').then(function (r) { return r.text(); }).then(function (t) {
    if (t) { showClipboard(); try { fetch('file:///tmp/sura-shell-clipboard-clear'); } catch (e) {} }
  }).catch(function () {});
  // Overview
  fetch('file:///tmp/sura-shell-overview').then(function (r) { return r.text(); }).then(function (t) {
    if (t) { closeLauncher(); openLauncher(); try { fetch('file:///tmp/sura-shell-overview-clear'); } catch (e) {} }
  }).catch(function () {});
}
