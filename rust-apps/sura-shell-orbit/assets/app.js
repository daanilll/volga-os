const STR = {
  ru: { search: "Поиск", open: "Открыть", props: "Свойства", rename: "Переименовать", del: "Удалить", create: "Создать текстовый файл", arrange: "Выстроить по сетке", refresh: "Обновить", terminal: "Открыть терминал", wallpaper: "Сменить обои" },
  en: { search: "Search", open: "Open", props: "Properties", rename: "Rename", del: "Delete", create: "Create text file", arrange: "Arrange in grid", refresh: "Refresh", terminal: "Open terminal", wallpaper: "Change wallpaper" }
};
let lang = 'ru';
function t(k){ return (STR[lang] && STR[lang][k]) || k; }

let running = new Set();
let battery = window.__BATTERY__ || {percent:0, charging:false, found:false};

function init() {
  renderDesktop();
  renderDock();
  renderHub();
  updateClock();
  setInterval(updateClock, 1000);
  updateBatteryUI();
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Meta') { toggleHub(); }
  });
  window.suraReceiveBattery = (info) => { battery = info; updateBatteryUI(); };
  window.suraReceiveIcon = (name, path) => {};
}
function updateClock() {
  const now = new Date();
  document.getElementById('clock').textContent = now.toLocaleTimeString('ru-RU', {hour:'2-digit', minute:'2-digit'});
  document.getElementById('date').textContent = now.toLocaleDateString('ru-RU', {day:'2-digit', month:'2-digit'});
}

function updateBatteryUI() {
  const el = document.getElementById('battery');
  const pct = battery.found ? battery.percent : 100;
  el.textContent = (battery.charging ? '⚡' : '🔋') + (battery.found ? (pct + '%') : '');
}

function renderDesktop() {
  const container = document.getElementById('desktop-icons');
  container.innerHTML = '';
  (window.__DESKTOP__ || []).forEach((ic, i) => {
    const col = Math.floor(i / 6);
    const row = i % 6;
    const el = document.createElement('div');
    el.className = 'desktop-icon';
    el.style.left = (16 + col*104) + 'px';
    el.style.top = (84 + row*104) + 'px';
    el.innerHTML = `<img src="${ic.icon}"><span>${ic.label}</span>`;
    // drag
    let dragging = false, ox=0, oy=0;
    el.addEventListener('mousedown', (e) => {
      if (e.button !== 0) return;
      dragging = true; ox = e.clientX - el.offsetLeft; oy = e.clientY - el.offsetTop;
      e.preventDefault();
    });
    document.addEventListener('mousemove', (e) => {
      if (!dragging) return;
      el.style.left = (e.clientX - ox) + 'px';
      el.style.top = (e.clientY - oy) + 'px';
    });
    document.addEventListener('mouseup', () => { dragging = false; });
    el.addEventListener('dblclick', () => { if (ic.path) launch(ic.path); });
    el.addEventListener('contextmenu', (e) => { e.preventDefault(); showCtx(e.clientX, e.clientY, ic); });
    container.appendChild(el);
  });
}

function launch(cmd) {
  if (!cmd) return;
  window.webkit.messageHandlers.sura.postMessage(JSON.stringify({cmd:'launch', exec: cmd}));
  // mark running by cmd basename
  running.add(cmd);
  renderDock();
}

function renderDock() {
  const dock = document.getElementById('dock');
  const pinned = [
    {name:'Orbit Hub', type:'orbit', icon:''},
    {name:'Firefox', icon:'firefox', cmd:'/usr/bin/firefox'},
    {name:'VTerminal', icon:'vterminal', cmd:'/usr/bin/vterminal'},
    {name:'Settings', icon:'volga-settings', cmd:'/usr/bin/volga-settings'},
    {name:'Files', icon:'system-file-manager', cmd:'/usr/bin/nautilus'},
    {name:'Trash', icon:'user-trash', cmd:''}
  ];
  // resolve icons from desktop? Use file paths from resolveIcon not available; use direct known paths
  const iconMap = {
    'firefox': 'file:///usr/share/icons/hicolor/48x48/apps/firefox.png',
    'vterminal': 'file:///usr/share/pixmaps/vterminal.png',
    'volga-settings': 'file:///usr/share/pixmaps/volga-settings.png',
    'system-file-manager': 'file:///usr/share/icons/hicolor/48x48/apps/system-file-manager.png',
    'user-trash': 'file:///usr/share/icons/hicolor/48x48/places/user-trash.png'
  };
  dock.innerHTML = '';
  pinned.forEach((p) => {
    const btn = document.createElement('button');
    if (p.type === 'orbit') {
      btn.className = 'orbit-btn';
      btn.innerHTML = `<span style="font-size:16px">orbit</span> Orbit Hub`;
      btn.onclick = () => toggleHub();
    } else {
      const img = document.createElement('img');
      img.src = iconMap[p.icon] || '';
      img.onerror = () => { img.style.display='none'; };
      btn.appendChild(img);
      if (running.has(p.cmd) && p.cmd) {
        const dot = document.createElement('div');
        dot.className = 'active-dot';
        btn.appendChild(dot);
      }
      btn.addEventListener('mouseenter', (e) => showTooltip(e, p.name));
      btn.addEventListener('mouseleave', hideTooltip);
      btn.onclick = () => { if (p.cmd) launch(p.cmd); };
    }
    dock.appendChild(btn);
  });
}

function renderHub() {
  const disk = document.getElementById('hub-apps');
  disk.innerHTML = '';
  const apps = window.__APPS__ || [];
  const n = apps.length;
  apps.forEach((a, i) => {
    const angle = (i / Math.max(1,n)) * 2 * Math.PI - Math.PI/2;
    const radius = 170;
    const el = document.createElement('div');
    el.className = 'hub-app';
    el.style.left = (230 + radius*Math.cos(angle) - 38) + 'px';
    el.style.top = (230 + radius*Math.sin(angle) - 38) + 'px';
    el.innerHTML = `<img src="${a.icon}"><span>${ (lang==='ru'?a.nameRu:a.nameEn) }</span>`;
    el.onclick = () => { launch(a.exec); toggleHub(); };
    disk.appendChild(el);
  });
}

function toggleHub() {
  const o = document.getElementById('hub-overlay');
  o.classList.toggle('show');
}

function showCtx(x,y,ic) {
  const m = document.getElementById('ctxmenu');
  m.style.left = x + 'px';
  m.style.top = y + 'px';
  m.classList.add('show');
  m.innerHTML = `
    <div onclick="ctxAction('open','${ic.path}')">${t('open')}</div>
    <div onclick="ctxAction('props')">${t('props')}</div>
    <div onclick="ctxAction('rename')">${t('rename')}</div>
    <div onclick="ctxAction('delete')">${t('del')}</div>
    <div onclick="ctxAction('create')">${t('create')}</div>
    <div onclick="ctxAction('arrange')">${t('arrange')}</div>
    <div onclick="ctxAction('refresh')">${t('refresh')}</div>
    <div onclick="ctxAction('terminal')">${t('terminal')}</div>
    <div onclick="ctxAction('wallpaper')">${t('wallpaper')}</div>
  `;
  const hide = (e) => { if (!m.contains(e.target)) { m.classList.remove('show'); document.removeEventListener('click', hide); } };
  setTimeout(() => document.addEventListener('click', hide), 0);
}
function ctxAction(a, path) {
  document.getElementById('ctxmenu').classList.remove('show');
  if (a === 'open' && path) launch(path);
  if (a === 'refresh' || a === 'arrange') renderDesktop();
  if (a === 'terminal') launch('/usr/bin/vterminal');
  if (a === 'create') launch('touch ~/Desktop/newfile.txt');
}

// lasso
let lassoActive=false, lx=0, ly=0;
document.addEventListener('mousedown', (e) => {
  if (e.button !== 0) return;
  const target = e.target;
  if (target.closest('.desktop-icon') || target.closest('.dock') || target.closest('.beacon') || target.closest('.hub-overlay') || target.closest('.ctxmenu')) return;
  lassoActive = true;
  lx = e.clientX; ly = e.clientY;
  const l = document.getElementById('lasso');
  l.style.left = lx + 'px'; l.style.top = ly + 'px'; l.style.width = '0px'; l.style.height = '0px'; l.style.display = 'block';
});
document.addEventListener('mousemove', (e) => {
  if (!lassoActive) return;
  const l = document.getElementById('lasso');
  const x = Math.min(lx, e.clientX), y = Math.min(ly, e.clientY);
  const w = Math.abs(e.clientX - lx), h = Math.abs(e.clientY - ly);
  l.style.left = x + 'px'; l.style.top = y + 'px'; l.style.width = w + 'px'; l.style.height = h + 'px';
});
document.addEventListener('mouseup', () => {
  lassoActive = false;
  document.getElementById('lasso').style.display = 'none';
});

// tooltip
let tooltipEl = null;
function showTooltip(e, text) {
  if (!tooltipEl) { tooltipEl = document.createElement('div'); tooltipEl.className='tooltip'; document.body.appendChild(tooltipEl); }
  tooltipEl.textContent = text;
  tooltipEl.style.left = (e.clientX + 10) + 'px';
  tooltipEl.style.top = (e.clientY + 10) + 'px';
  tooltipEl.classList.add('show');
}
function hideTooltip() { if (tooltipEl) tooltipEl.classList.remove('show'); }

// search
function onSearchInput(v) {
  const res = document.getElementById('calcResult');
  if (v.startsWith('=')) {
    try {
      // safe eval: only digits/operators
      if (/^[0-9+\-*/(). ]+$/.test(v.slice(1))) {
        res.textContent = Function('"use strict"; return (' + v.slice(1) + ')')();
      } else res.textContent = '';
    } catch(e) { res.textContent = ''; }
  } else {
    res.textContent = '';
  }
  // filter hub apps
  const q = v.toLowerCase();
  document.querySelectorAll('.hub-app').forEach(el => {
    const name = el.querySelector('span').textContent.toLowerCase();
    el.style.display = (!q || name.includes(q)) ? '' : 'none';
  });
}

function setLang(l) {
  lang = l;
  document.getElementById('langBtn').textContent = l.toUpperCase();
  renderDesktop();
  renderHub();
  // update static labels
}

function requestBattery() {
  window.webkit.messageHandlers.sura.postMessage(JSON.stringify({cmd:'getBattery'}));
}
setInterval(requestBattery, 30000);
requestBattery();

window.addEventListener('DOMContentLoaded', init);
