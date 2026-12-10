/* HGOJ Deploy · UI mockup (static prototype) */
const $ = (s, r) => (r || document).querySelector(s);
const $$ = (s, r) => Array.from((r || document).querySelectorAll(s));

const ICONS = {
  grid: '<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
  server: '<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5h.01M7 16.5h.01"/>',
  terminal: '<path d="M4 17l6-5-6-5"/><path d="M12 19h8"/>',
  archive: '<rect x="3" y="4" width="18" height="5" rx="1.5"/><path d="M5 9v10a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V9"/><path d="M10 13h4"/>',
  sliders: '<path d="M4 6h16M4 12h16M4 18h16"/><circle cx="9" cy="6" r="2"/><circle cx="15" cy="12" r="2"/><circle cx="8" cy="18" r="2"/>',
  play: '<path d="M7 4l12 8-12 8z"/>',
  stop: '<rect x="6" y="6" width="12" height="12" rx="2"/>',
  rotate: '<path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/>',
  save: '<path d="M5 3h11l3 3v15H5z"/><path d="M8 3v6h8"/><path d="M8 14h8v7H8z"/>',
  qr: '<rect x="3" y="3" width="7" height="7"/><rect x="14" y="3" width="7" height="7"/><rect x="3" y="14" width="7" height="7"/><path d="M14 14h3v3h-3zM20 14h1M14 20h1M18 18h3v3"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/>',
  external: '<path d="M14 4h6v6"/><path d="M20 4l-9 9"/><path d="M18 14v5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h5"/>',
  more: '<circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>',
  check: '<path d="M20 6L9 17l-5-5"/>',
  alert: '<path d="M12 3l9 16H3z"/><path d="M12 9v5M12 17h.01"/>',
  x: '<path d="M6 6l12 12M18 6L6 18"/>',
  refresh: '<path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/>',
  download: '<path d="M12 3v12"/><path d="M7 10l5 5 5-5"/><path d="M4 21h16"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  trash: '<path d="M4 7h16"/><path d="M9 7V4h6v3"/><path d="M6 7l1 14h10l1-14"/>',
  restore: '<path d="M4 11a8 8 0 1 1 2.3 5.7"/><path d="M4 4v7h7"/><path d="M12 8v5l3 2"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  moon: '<path d="M21 12.8A8.5 8.5 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  minimize: '<path d="M5 12h14"/>',
  maximize: '<rect x="5" y="5" width="14" height="14" rx="1.5"/>',
  tray: '<path d="M4 13h4l2 3h4l2-3h4"/><path d="M5 5h14a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z"/>',
  scale: '<path d="M4 20V10M10 20V4M16 20v-7M22 20H2"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/>',
  database: '<ellipse cx="12" cy="5" rx="8" ry="3"/><path d="M4 5v7c0 1.7 3.6 3 8 3s8-1.3 8-3V5"/><path d="M4 12v7c0 1.7 3.6 3 8 3s8-1.3 8-3v-7"/>',
  cache: '<path d="M4 7h16M4 12h16M4 17h16"/><circle cx="8" cy="7" r="1"/><circle cx="15" cy="12" r="1"/><circle cx="10" cy="17" r="1"/>',
  web: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a15 15 0 0 1 0 18M12 3a15 15 0 0 0 0 18"/>',
  judge: '<path d="M9 3h6l1 3h3v15H5V6h3z"/><path d="M9 12l2 2 4-4"/>',
  api: '<path d="M8 9l-4 3 4 3M16 9l4 3-4 3M13 5l-2 14"/>',
  cpu: '<rect x="7" y="7" width="10" height="10" rx="2"/><path d="M9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3"/>',
  memory: '<rect x="3" y="7" width="18" height="10" rx="2"/><path d="M7 7v10M11 7v10M15 7v10M19 7v10"/>',
  disk: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 14h18"/><circle cx="8" cy="17" r="1"/>',
  users: '<circle cx="9" cy="8" r="3"/><path d="M3 20a6 6 0 0 1 12 0"/><path d="M16 5a3 3 0 0 1 0 6M18 20a6 6 0 0 0-3-5.2"/>',
  key: '<circle cx="8" cy="15" r="4"/><path d="M11 12l8-8M16 4l4 4M14 6l3 3"/>',
  arrow: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  shield: '<path d="M12 3l7 3v6c0 4.4-3 7.4-7 9-4-1.6-7-4.6-7-9V6z"/><path d="M9 12l2 2 4-4"/>'
};

function icon(name, size) {
  const s = size || 18;
  return '<svg width="' + s + '" height="' + s + '" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + (ICONS[name] || '') + '</svg>';
}

function esc(v) {
  return String(v == null ? '' : v).replace(/[&<>"]/g, function (c) {
    return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c];
  });
}

function readTheme() {
  try {
    const q = new URLSearchParams(location.search).get('theme');
    if (q === 'light' || q === 'dark') return q;
  } catch (e) {}
  try {
    const t = localStorage.getItem('hgoj-deploy-theme');
    if (t === 'light' || t === 'dark') return t;
  } catch (e) {}
  return window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

const state = {
  view: 'overview',
  theme: readTheme(),
  running: true,
  degraded: false,
  starting: false,
  uptimeStart: Date.now() - ((2 * 3600 + 14 * 60 + 33) * 1000),
  role: 'server',
  scale: { workers: 1, concurrency: 4, cores: 4, memTotal: 8 },
  scaleDraft: { workers: 1, concurrency: 4 },
  localJudges: [
    { id: 'judge-1', name: '本机判题 1', status: 'running', instances: 1, concurrency: 4, version: 'v3.16.1', uptime: '02:14:14', tokenSet: true }
  ],
  addJudgeName: '机房 5 号机',
  accessInfo: null,
  judgeLocation: 'remote',
  adminSession: true,
  serverUrl: 'http://10.20.30.40:8080',
  joinCode: 'HGOJ-TOKEN-7K2M-9Q4X',
  remoteJudges: [
    { id: 'r1', name: '机房 3 号机', host: '10.20.30.41', status: 'online', concurrency: 4, version: 'v3.16.1', last: '2 秒前', node: 'judge-room3' },
    { id: 'r2', name: '机房 4 号机', host: '10.20.30.42', status: 'online', concurrency: 4, version: 'v3.16.1', last: '5 秒前', node: 'judge-room4' },
    { id: 'r3', name: '备用机', host: '10.20.30.43', status: 'offline', concurrency: 2, version: 'v3.16.0', last: '2 小时前', node: 'judge-backup' }
  ],
  judgeConn: { status: 'connected', server: 'http://10.20.30.40:8080', name: '机房 3 号机', version: 'v3.16.1', instances: 1, concurrency: 4, last: '5 秒前' },
  events: [
    { time: '10:32', text: '判题服务 judge-1 已连接', type: 'ok' },
    { time: '10:30', text: '全部服务启动完成（本机 1 台 + 远程 2 台 / 12 判题位）', type: 'ok' },
    { time: '10:29', text: '数据库就绪', type: 'ok' },
    { time: '10:28', text: '镜像校验完成（5/5）', type: 'ok' }
  ],
  backups: [
    { id: 'b1', time: '2026-12-08 10:30', version: 'v3.16.1', size: '128 MB', contents: '数据库 + 题目' },
    { id: 'b2', time: '2026-12-07 18:02', version: 'v3.16.1', size: '126 MB', contents: '数据库 + 题目' }
  ],
  logs: [],
  logSel: 'all',
  logJudge: 'all',
  logLevel: 'ALL',
  logQuery: '',
  follow: true,
  newLogs: 0,
  wizardStep: 1,
  wizardStarted: false,
  wizardDone: false,
  wizard: {
    port: 8080,
    adminUser: 'admin',
    adminEmail: 'admin@example.com',
    adminPass: 'HgOJ-2026-demo!',
    dataDir: 'C:/Users/teacher/AppData/Local/HGOJ Deploy',
    workers: 0,
    concurrency: 4,
    openBrowser: true,
    serverUrl: 'http://10.20.30.40:8080',
    joinCode: 'HGOJ-TOKEN-7K2M-9Q4X',
    judgeName: '机房 3 号机',
    instances: 1,
    judgeConcurrency: 4
  },
  tipDismissed: false,
  trayOpen: false,
  closeExplained: false,
  modalScale: null,
  taskDone: null
};

const SVC_META = [
  { id: 'web', name: '比赛网站', desc: 'nginx + 前端', icon: 'web', version: 'v3.16.1', mem: '—' },
  { id: 'api', name: '业务接口', desc: 'REST / SSE / 判题控制面', icon: 'api', version: 'v3.16.1', mem: '418 MB' },
  { id: 'postgres', name: '数据库', desc: 'PostgreSQL 18', icon: 'database', version: '18-alpine', mem: '212 MB' },
  { id: 'redis', name: '缓存', desc: 'Redis 7', icon: 'cache', version: '7-alpine', mem: '27 MB' }
];

const LOG_SAMPLES = [
  ['api', 'INFO', 'GET /api/v1/site 200 3ms'],
  ['judge-1', 'DEBUG', 'JobProgress submission=42 stage=Compiling'],
  ['judge-1', 'INFO', 'Submission 42 finished: AC (123ms, 8.2MB)'],
  ['web', 'INFO', 'client 10.20.30.77 GET /assets/index-8f2c.js 200'],
  ['postgres', 'LOG', 'checkpoint starting: time'],
  ['redis', 'INFO', 'Background saving started by pid 27'],
  ['api', 'INFO', 'GET /api/v1/submissions?page=1 200 8ms'],
  ['judge-1', 'INFO', 'Submission 43 finished: WA (case 2)'],
  ['api', 'WARN', 'rate limit bucket near threshold ip=10.20.30.88'],
  ['web', 'INFO', 'client 10.20.30.65 GET /api/v1/contests/1/scoreboard 200']
];

function fmtUptime(ms) {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = String(Math.floor(total / 3600)).padStart(2, '0');
  const m = String(Math.floor((total % 3600) / 60)).padStart(2, '0');
  const s = String(total % 60).padStart(2, '0');
  return h + ':' + m + ':' + s;
}

function nowTime() {
  const d = new Date();
  return [d.getHours(), d.getMinutes(), d.getSeconds()].map(function (n) { return String(n).padStart(2, '0'); }).join(':');
}

function estimate(w, c) {
  const mem = w * 2 + 1.3;
  const slots = w * c;
  const cpuLimit = state.scale.cores * 2;
  return {
    mem: mem,
    slots: slots,
    cpuLimit: cpuLimit,
    memRatio: Math.min(1, mem / state.scale.memTotal),
    memOk: mem <= state.scale.memTotal,
    cpuOk: slots <= cpuLimit
  };
}

const SERVER_VERSION = 'v3.16.1';

function seedLocalJudges(n, c) {
  state.localJudges = Array.from({ length: n }, function (_, i) {
    return { id: 'judge-' + (i + 1), name: '本机判题 ' + (i + 1), status: 'running', instances: 1, concurrency: c, version: SERVER_VERSION, uptime: '02:14:' + String(12 + i * 2).padStart(2, '0'), tokenSet: true };
  });
}
function localMachines() { return state.localJudges.length; }
function localSlots() { return state.localJudges.reduce(function (n, j) { return n + (j.status === 'running' ? j.instances * j.concurrency : 0); }, 0); }
function remoteOnline() { return state.remoteJudges.filter(function (r) { return r.status === 'online'; }).length; }
function remoteSlots() { return state.remoteJudges.filter(function (r) { return r.status === 'online'; }).reduce(function (a, r) { return a + r.concurrency; }, 0); }
function totalSlots() {
  if (state.role === 'judge') return state.judgeConn.instances * state.judgeConn.concurrency;
  return localSlots() + remoteSlots();
}
function totalMachines() {
  if (state.role === 'judge') return state.judgeConn.instances;
  return localMachines() + remoteOnline();
}
function judgeMeta() {
  if (state.judgeConn.status === 'connected') return { label: '已连接', desc: '主控端 ' + state.judgeConn.server, dot: 'ok', pill: 'ok' };
  if (state.judgeConn.status === 'connecting') return { label: '连接中', desc: '正在连接主控端…', dot: 'warn', pill: 'warn' };
  return { label: '连接失败', desc: '无法连接主控端', dot: 'danger', pill: 'danger' };
}
function roleMeta() { return state.role === 'judge' ? judgeMeta() : statusMeta(); }
function judgeCount() { return localMachines(); }

function judgeRows() {
  return state.localJudges.map(function (j, i) {
    const bad = state.degraded && i === state.localJudges.length - 1 && state.localJudges.length > 1;
    const stopped = !state.running || j.status !== 'running';
    return {
      id: j.id,
      name: j.name,
      idx: i + 1,
      status: stopped ? '已停止' : bad ? '异常' : '运行中',
      dot: stopped ? '' : bad ? 'danger' : 'ok',
      health: bad ? '失败' : '通过',
      uptime: j.uptime,
      mem: (j.instances * 2).toFixed(1) + ' GB',
      concurrency: j.concurrency,
      bad: bad
    };
  });
}

function statusMeta() {
  if (!state.running) {
    return { key: 'stopped', label: '已停止', desc: '比赛系统未运行', dot: '', card: 'stopped', pill: '' };
  }
  if (state.running && totalMachines() === 0) {
    return { key: 'degraded', label: '无判题机', desc: '提交会排队，请添加判题机', dot: 'warn', card: 'degraded', pill: 'warn' };
  }
  if (state.degraded) {
    const total = localMachines();
    const online = Math.max(0, total - 1);
    return { key: 'degraded', label: '降级运行', desc: '判题机 ' + online + '/' + total + ' 在线', dot: 'warn', card: 'degraded', pill: 'warn' };
  }
  return { key: 'running', label: '运行中', desc: '比赛系统已就绪', dot: 'ok', card: '', pill: 'ok' };
}

function currentUrl() { return 'http://10.20.30.40:8080'; }

function addEvent(text, type) {
  state.events.unshift({ time: nowTime().slice(0, 5), text: text, type: type || 'ok' });
  if (state.events.length > 8) state.events.length = 8;
}

function toast(msg, type) {
  const host = $('#toasts');
  if (!host) return;
  const el = document.createElement('div');
  el.className = 'toast ' + (type || 'info');
  el.innerHTML = '<span>' + (type === 'ok' ? icon('check', 14) : type === 'err' ? icon('alert', 14) : icon('clock', 14)) + '</span><span>' + esc(msg) + '</span>';
  host.appendChild(el);
  setTimeout(function () { el.remove(); }, type === 'err' ? 6000 : 3200);
}

function applyTheme() {
  document.documentElement.setAttribute('data-theme', state.theme);
  try { localStorage.setItem('hgoj-deploy-theme', state.theme); } catch (e) {}
}

function seedLogs() {
  const base = Date.now() - 28000;
  for (let i = 0; i < 26; i++) {
    const s = LOG_SAMPLES[i % LOG_SAMPLES.length];
    const d = new Date(base + i * 1000);
    const hh = String(d.getHours()).padStart(2, '0');
    const mm = String(d.getMinutes()).padStart(2, '0');
    const ss = String(d.getSeconds()).padStart(2, '0');
    state.logs.push({ time: hh + ':' + mm + ':' + ss, svc: s[0], level: s[1], msg: s[2] });
  }
}


const NAV = [
  { id: 'overview', label: '概览', icon: 'grid', roles: ['server', 'judge'] },
  { id: 'services', label: '服务', icon: 'server', roles: ['server'] },
  { id: 'judges', label: '判题机', icon: 'judge', roles: ['server', 'judge'] },
  { id: 'logs', label: '日志', icon: 'terminal', roles: ['server', 'judge'] },
  { id: 'backups', label: '备份', icon: 'archive', roles: ['server'] },
  { id: 'settings', label: '设置', icon: 'sliders', roles: ['server', 'judge'] }
];

const VIEW_META = {
  overview: ['概览', '本机比赛服务与运行状态'],
  services: ['服务', '查看与重启每个服务，调整本机判题规模'],
  judges: ['判题机', '本机判题与远程电脑上的判题 worker'],
  logs: ['日志', '实时日志、筛选与导出'],
  backups: ['备份与恢复', '保护比赛数据，赛前建议创建一次'],
  settings: ['设置', '网络、判题规模、数据与版本']
};

function renderSidebar() {
  const meta = roleMeta();
  const items = NAV.filter(function (n) { return n.roles.indexOf(state.role) >= 0; }).map(function (n) {
    const badge = n.id === 'judges' && state.role === 'server'
      ? '<span class="nav-badge">' + (localMachines() + remoteOnline()) + '</span>'
      : n.id === 'services'
        ? '<span class="nav-badge">' + (4 + localMachines()) + '</span>'
        : '';
    return '<button class="nav-item ' + (state.view === n.id ? 'active' : '') + '" data-action="nav" data-view="' + n.id + '">' +
      icon(n.icon, 18) + '<span>' + n.label + '</span>' + badge +
      '</button>';
  }).join('');
  $('#sidebar').innerHTML =
    '<div class="brand">' +
      '<div class="brand-mark">H</div>' +
      '<div class="brand-text"><div class="brand-name">HGOJ Deploy</div><div class="brand-sub">内网比赛部署与运维</div></div>' +
    '</div>' +
    '<div class="role-line"><span class="role-chip">' + (state.role === 'server' ? '主控端' : '判题机') + '</span></div>' +
    '<nav class="nav">' + items + '</nav>' +
    '<div class="sidebar-foot">' +
      '<div class="mini-status"><span class="dot ' + (meta.dot || '') + '"></span><div class="grow"><strong>' + meta.label + '</strong><span>' + (state.role === 'server' ? 'Docker 27.4.0' : state.judgeConn.server.replace('http://', '')) + '</span></div></div>' +
      '<button class="theme-btn" data-action="toggle-theme">' + icon(state.theme === 'dark' ? 'sun' : 'moon', 15) + '<span>' + (state.theme === 'dark' ? '浅色主题' : '深色主题') + '</span></button>' +
    '</div>';
}

function renderHeader() {
  const meta = roleMeta();
  const m = VIEW_META[state.view] || VIEW_META.overview;
  let sub = m[1];
  if (state.role === 'judge') {
    if (state.view === 'overview') sub = '本机判题机与主控端的连接状态';
    if (state.view === 'judges') sub = '加入主控端、设置本机判题实例';
    if (state.view === 'settings') sub = '主控端、判题实例与版本';
  }
  const primary = state.role === 'judge'
    ? '<button class="btn primary" data-action="reconnect">' + icon('rotate', 15) + (state.judgeConn.status === 'connected' ? '重新连接' : '重试连接') + '</button>'
    : '<button class="btn primary" data-action="open-site" ' + (state.running ? '' : 'disabled') + '>' + icon('external', 15) + '打开比赛系统</button>';
  $('#header').innerHTML =
    '<div><h1>' + m[0] + '</h1><p>' + sub + '</p></div>' +
    '<div class="header-actions">' +
      '<span class="pill ' + meta.pill + '"><span class="dot ' + (meta.dot || '') + '"></span>' + meta.label + '</span>' +
      primary +
      '<div class="menu-wrap">' +
        '<button class="icon-btn" data-action="toggle-menu" aria-label="更多">' + icon('more', 18) + '</button>' +
        '<div class="menu-pop hidden" id="headerMenu">' +
          '<button class="menu-item" data-action="doctor">' + icon('shield', 15) + '诊断</button>' +
          '<button class="menu-item" data-action="copy-url">' + icon('copy', 15) + (state.role === 'server' ? '复制内网地址' : '复制主控端地址') + '</button>' +
          '<button class="menu-item" data-action="close-window">' + icon('close', 15) + '关闭窗口</button>' +
        '</div>' +
      '</div>' +
    '</div>';
}

function renderStatusbar() {
  const meta = roleMeta();
  const judgePart = state.role === 'server'
    ? '判题 ' + totalMachines() + ' 台 / ' + totalSlots() + ' 位'
    : '判题位 ' + totalSlots() + ' · ' + (state.judgeConn.status === 'connected' ? '已连接' : state.judgeConn.status === 'connecting' ? '连接中' : '连接失败');
  $('#statusbar').innerHTML =
    '<span class="dot ok"></span><span>Docker 正常</span>' +
    '<span class="sep">·</span><span>' + judgePart + '</span>' +
    '<span class="sep">·</span>' + (state.role === 'server'
      ? '<button class="link" data-action="open-data-dir">数据目录 …/HGOJ Deploy</button>'
      : '<span>主控端 ' + state.judgeConn.server.replace('http://', '') + '</span>') +
    '<span class="grow"></span><span>Ctrl+1…5 切换</span><span class="sep">·</span><span>v0.1.0</span>';
}

function serviceChip(id, label, dot) {
  return '<button class="svc-chip" data-action="nav" data-view="services"><span class="dot ' + dot + '"></span>' + label + '</button>';
}

function renderOverview() {
  const meta = statusMeta();
  const n = localMachines();
  const c = state.localJudges.length ? state.localJudges[0].concurrency : state.scale.concurrency;
  const slots = totalSlots();
  const est = estimate(n, c);
  const judgeChip = '<button class="svc-chip" data-action="nav" data-view="services"><span class="dot ' + (state.degraded ? 'warn' : state.running ? 'ok' : '') + '"></span>本机判题 <strong>' + n + ' 台</strong></button>';
  const remoteChip = '<button class="svc-chip" data-action="nav" data-view="judges"><span class="dot ' + (remoteOnline() ? 'ok' : '') + '"></span>远程判题 <strong>' + remoteOnline() + ' 台</strong></button>';
  const chips = ['web', 'api', 'postgres', 'redis'].map(function (id) {
    const s = SVC_META.filter(function (x) { return x.id === id; })[0];
    return serviceChip(id, s.name, state.running ? 'ok' : '');
  }).join('');
  const actions = state.running
    ? '<button class="btn ghost-danger" data-action="stop">' + icon('stop', 15) + '停止服务</button>' +
      '<button class="btn" data-action="restart">' + icon('rotate', 15) + '重启</button>' +
      '<button class="btn" data-action="backup">' + icon('save', 15) + '立即备份</button>' +
      '<button class="btn" data-action="add-judge" data-loc="remote">' + icon('plus', 15) + '添加判题机</button>' +
      '<span class="muted">上次备份：今天 10:30</span>'
    : '<button class="btn primary" data-action="start">' + icon('play', 15) + '启动比赛系统</button>' +
      '<button class="btn" data-action="add-judge" data-loc="remote">' + icon('plus', 15) + '添加判题机</button>' +
      '<span class="muted">上次备份：今天 10:30</span>';
  const stats = [
    { label: '判题机', icon: 'server', value: totalMachines(), unit: '台', sub: '本机 ' + n + ' · 远程 ' + remoteOnline() },
    { label: '判题位', icon: 'judge', value: slots, unit: '位', sub: '本机 ' + localSlots() + ' · 远程 ' + remoteSlots() },
    { label: 'CPU', icon: 'cpu', value: state.running ? '23' : '—', unit: state.running ? '%' : '', sub: '8 核' },
    { label: '内存', icon: 'memory', value: state.running ? '3.1' : '—', unit: state.running ? 'G' : '', sub: '预计 ' + est.mem.toFixed(1) + 'G' },
    { label: '磁盘', icon: 'disk', value: state.running ? '12' : '—', unit: state.running ? 'G' : '', sub: '可用 42G' }
  ].map(function (s) {
    return '<div class="stat"><div class="stat-label">' + icon(s.icon, 14) + s.label + '</div>' +
      '<div class="stat-value">' + s.value + (s.unit ? '<small>' + s.unit + '</small>' : '') + '</div>' +
      '<div class="stat-sub">' + s.sub + '</div></div>';
  }).join('');
  const events = state.events.slice(0, 6).map(function (e) {
    return '<li class="event"><time>' + e.time + '</time><span class="e-dot ' + e.type + '"></span><span>' + esc(e.text) + '</span></li>';
  }).join('');
  const banner = state.degraded
    ? '<div class="banner warn">' + icon('alert', 15) + '<span class="grow">判题机 ' + Math.max(0, n - 1) + '/' + n + ' 在线，学生提交会排队，不会丢失。</span><button class="btn sm" data-action="doctor">查看诊断</button></div>'
    : '';
  const tip = state.tipDismissed ? '' :
    '<div class="tip-banner">' + icon('key', 15) + '<span class="grow">建议登录比赛系统后台，修改初始管理员密码。</span><button class="btn sm" data-action="dismiss-tip">知道了</button></div>';
  return '<section class="view active">' + banner +
    '<div class="status-card ' + meta.card + '">' +
      '<div class="status-main">' +
        '<div class="hero-line"><span class="dot ' + (meta.dot || '') + '"></span><span class="hero-state">' + meta.label + '</span><span class="hero-desc">' + meta.desc + '</span></div>' +
        '<div class="hero-url">' + (state.running
          ? '<code>' + currentUrl() + '</code>' +
            '<button class="btn sm" data-action="copy-url">' + icon('copy', 13) + '复制</button>' +
            '<button class="btn sm" data-action="qr">' + icon('qr', 13) + '二维码</button>'
          : '<code>服务未启动</code>') +
          '<button class="btn sm primary" data-action="open-site" ' + (state.running ? '' : 'disabled') + '>' + icon('external', 13) + '打开比赛系统</button>' +
        '</div>' +
      '</div>' +
      '<div class="hero-side">' + (state.running ? '<div class="uptime">已运行<strong id="uptime">' + fmtUptime(Date.now() - state.uptimeStart) + '</strong></div>' : '') +
        '<span class="pill ' + meta.pill + '">' + (state.running ? '比赛可访问' : '学生无法访问') + '</span></div>' +
    '</div>' +
    '<div class="stat-grid">' + stats + '</div>' +
    '<div class="action-row">' + actions + '</div>' +
    '<div class="panel"><div class="panel-head"><h2>服务状态</h2><span class="grow"></span><button class="link" data-action="nav" data-view="services">查看全部 →</button></div>' +
      '<div class="panel-body"><div class="service-strip">' + chips + '<span class="svc-sep"></span>' + judgeChip + remoteChip +
      '<button class="btn sm" data-action="nav" data-view="judges">管理判题机</button></div></div></div>' +
    '<div class="panel"><div class="panel-head"><h2>最近事件</h2></div><div class="panel-body"><ul class="event-list">' + events + '</ul></div></div>' +
    tip +
  '</section>';
}

function renderJudgeOverview() {
  const meta = judgeMeta();
  const c = state.judgeConn;
  const slots = c.instances * c.concurrency;
  const down = c.status !== 'connected';
  const banner = down
    ? '<div class="banner ' + (c.status === 'connecting' ? 'warn' : 'danger') + '">' + icon('alert', 15) + '<span class="grow">' + (c.status === 'connecting' ? '正在连接主控端，判题任务会暂时排队。' : '无法连接主控端，判题任务会排队；请检查地址、令牌与网络。') + '</span><button class="btn sm" data-action="reconnect">重试连接</button></div>'
    : '';
  const stats = [
    { label: '判题位', icon: 'judge', value: slots, unit: '位', sub: c.instances + ' 实例 × ' + c.concurrency + ' 并发' },
    { label: '单机并发', icon: 'scale', value: c.concurrency, unit: '并发', sub: '每实例 2 GB 内存' },
    { label: 'CPU', icon: 'cpu', value: down ? '—' : '23', unit: down ? '' : '%', sub: '8 核' },
    { label: '内存', icon: 'memory', value: down ? '—' : '2.4', unit: down ? '' : 'G', sub: '判题容器 2.0G' },
    { label: '磁盘', icon: 'disk', value: '9', unit: 'G', sub: '可用 42G' }
  ].map(function (s) {
    return '<div class="stat"><div class="stat-label">' + icon(s.icon, 14) + s.label + '</div>' +
      '<div class="stat-value">' + s.value + (s.unit ? '<small>' + s.unit + '</small>' : '') + '</div>' +
      '<div class="stat-sub">' + s.sub + '</div></div>';
  }).join('');
  return '<section class="view active">' + banner +
    '<div class="status-card ' + (down ? (c.status === 'connecting' ? 'degraded' : 'error') : '') + '">' +
      '<div class="status-main">' +
        '<div class="hero-line"><span class="dot ' + (meta.dot || '') + '"></span><span class="hero-state">' + meta.label + '</span><span class="hero-desc">主控端 ' + c.server.replace('http://', '') + '</span></div>' +
        '<div class="hero-url"><code>' + c.server + '</code>' +
          '<button class="btn sm" data-action="copy-url">' + icon('copy', 13) + '复制</button>' +
          '<button class="btn sm" data-action="reconnect">' + icon('rotate', 13) + '重新连接</button>' +
          '<button class="btn sm" data-action="open-logs" data-svc="judge-1">' + icon('terminal', 13) + '日志</button>' +
        '</div>' +
      '</div>' +
      '<div class="hero-side"><div class="uptime">已运行<strong>01:22:10</strong></div><span class="pill ' + meta.pill + '">判题位 ' + slots + '</span></div>' +
    '</div>' +
    '<div class="stat-grid">' + stats + '</div>' +
    '<div class="panel"><div class="panel-head"><h2>连接信息</h2><span class="grow"></span><button class="link" data-action="nav" data-view="judges">修改配置 →</button></div><div class="panel-body">' +
      '<div class="kv-grid">' +
        '<div class="kv"><span>主控端版本</span><strong>' + c.version + '</strong></div>' +
        '<div class="kv"><span>判题机名称</span><strong>' + esc(c.name) + '</strong></div>' +
        '<div class="kv"><span>实例数</span><strong>' + c.instances + ' 个</strong></div>' +
        '<div class="kv"><span>单机并发</span><strong>' + c.concurrency + '</strong></div>' +
        '<div class="kv"><span>最后心跳</span><strong>' + c.last + '</strong></div>' +
        '<div class="kv"><span>令牌</span><strong class="mono">••••••••••</strong></div>' +
      '</div>' +
      '<div class="tiny muted" style="margin-top:10px">判题机只主动连出站，不需要在防火墙开放端口；主控端需放行 8080。</div>' +
    '</div></div>' +
    '<div class="panel"><div class="panel-head"><h2>最近事件</h2></div><div class="panel-body"><ul class="event-list">' +
      '<li class="event"><time>10:32</time><span class="e-dot ok"></span><span>已连接主控端 ' + c.server.replace('http://', '') + '</span></li>' +
      '<li class="event"><time>10:32</time><span class="e-dot ok"></span><span>注册为判题机 ' + esc(c.name) + '（' + slots + ' 判题位）</span></li>' +
      '<li class="event"><time>10:31</time><span class="e-dot ok"></span><span>判题镜像加载完成</span></li>' +
    '</ul></div></div>' +
  '</section>';
}

function renderServices() {
  const rows = SVC_META.map(function (s) {
    const running = state.running;
    const dot = running ? 'ok' : '';
    const status = running ? '运行中' : '已停止';
    const health = running ? '通过' : '—';
    const uptime = running ? (s.id === 'web' ? '02:14:33' : s.id === 'api' ? '02:14:30' : s.id === 'postgres' ? '02:13:40' : '02:13:38') : '—';
    return '<div class="trow">' +
      '<div class="cell-name"><span class="cell-icon">' + icon(s.icon, 16) + '</span><div><div class="cell-title">' + s.name + ' <span class="tiny muted mono">' + s.id + '</span></div><div class="cell-desc">' + s.desc + '</div></div></div>' +
      '<div><span class="dot ' + dot + '"></span> ' + status + '</div>' +
      '<div class="muted">' + health + '</div>' +
      '<div class="mono tiny">' + s.version + '</div>' +
      '<div class="mono tiny">' + uptime + '</div>' +
      '<div>' + (running ? s.mem : '—') + '</div>' +
      '<div class="cell-actions">' + (s.id === 'api' && running ? '<button class="btn sm" data-action="restart-service" data-svc="api">重启</button>' : '') +
        '<button class="btn sm" data-action="open-logs" data-svc="' + s.id + '" ' + (running ? '' : 'disabled') + '>日志</button></div>' +
    '</div>';
  }).join('');
  const judgeRowsHtml = judgeRows().map(function (j) {
    return '<div class="trow">' +
      '<div class="cell-name"><span class="cell-icon">' + icon('judge', 16) + '</span><div><div class="cell-title">' + j.name + ' <span class="tiny muted">判题机 ' + j.idx + '</span></div><div class="cell-desc">' + j.concurrency + ' 并发 · 独立缓存</div></div></div>' +
      '<div><span class="dot ' + j.dot + '"></span> ' + j.status + '</div>' +
      '<div class="muted">' + j.health + '</div>' +
      '<div class="mono tiny">v3.16.1</div>' +
      '<div class="mono tiny">' + (state.running ? j.uptime : '—') + '</div>' +
      '<div>' + (state.running ? j.mem : '—') + '</div>' +
      '<div class="cell-actions"><button class="btn sm" data-action="restart-service" data-svc="' + j.id + '" ' + (state.running ? '' : 'disabled') + '>重启</button>' +
        '<button class="btn sm" data-action="open-logs" data-svc="' + j.id + '" ' + (state.running ? '' : 'disabled') + '>日志</button></div>' +
    '</div>';
  }).join('');
  return '<section class="view active">' +
    '<div class="row"><span class="muted small">共 ' + (4 + localMachines()) + ' 个服务</span><span class="grow"></span>' +
      '<button class="btn" data-action="restart-all" ' + (state.running ? '' : 'disabled') + '>' + icon('rotate', 15) + '全部重启</button>' +
      '<button class="btn" data-action="refresh">' + icon('refresh', 15) + '刷新</button></div>' +
    '<div class="panel">' +
      '<div class="trow thead"><div>服务</div><div>状态</div><div>健康</div><div>版本</div><div>运行时长</div><div>内存</div><div style="text-align:right">操作</div></div>' +
      rows +
      '<div class="judge-group-head"><span class="dot ' + (state.degraded ? 'warn' : state.running ? 'ok' : '') + '"></span><strong>判题服务</strong><span>（' + localMachines() + ' 台 · ' + localSlots() + ' 判题位）</span><span class="grow"></span><button class="btn sm" data-action="add-judge" data-loc="local">' + icon('plus', 13) + '添加判题机</button></div>' +
      judgeRowsHtml +
      '<div class="table-foot"><span>每台判题机独占 2 GB 内存</span><span>在“判题机”页添加/移除本机或远程判题机</span><span>正在判题的提交会重新排队</span></div>' +
    '</div>' +
  '</section>';
}

function remoteStatusText(status) {
  return status === 'online' ? '在线' : status === 'draining' ? '排空中' : status === 'pending' ? '待接入' : '离线';
}
function remoteStatusDot(status) {
  return status === 'online' ? 'ok' : status === 'draining' || status === 'pending' ? 'warn' : '';
}

function renderJudges() {
  if (state.role === 'judge') return renderJudgeNodePage();
  const online = remoteOnline();
  const total = state.remoteJudges.length;
  const localRows = judgeRows().map(function (j) {
    return '<div class="node-row">' +
      '<div class="cell-name"><span class="cell-icon">' + icon('judge', 16) + '</span><div><div class="cell-title">' + j.name + '</div><div class="cell-desc">本机 · ' + j.concurrency + ' 并发</div></div></div>' +
      '<div><span class="dot ' + j.dot + '"></span> ' + j.status + '</div>' +
      '<div class="mono tiny">v3.16.1</div>' +
      '<div class="muted">' + (state.running ? j.uptime : '—') + '</div>' +
      '<div class="cell-actions"><button class="btn sm" data-action="restart-service" data-svc="' + j.id + '">重启</button>' +
      '<button class="btn sm" data-action="open-logs" data-svc="' + j.id + '">日志</button>' +
      '<button class="btn sm ghost-danger" data-action="remove-local-judge" data-id="' + j.id + '">移除</button></div></div>';
  }).join('') || '<div class="log-empty">本机未运行判题（0 台）。点击“添加判题机”选择“本机”，或只使用远程判题机。</div>';
  const remoteRows = state.remoteJudges.map(function (r) {
    const mismatch = r.version !== '—' && r.version !== SERVER_VERSION;
    return '<div class="node-row">' +
      '<div class="cell-name"><span class="cell-icon">' + icon('server', 16) + '</span><div><div class="cell-title">' + esc(r.name) + '</div><div class="cell-desc">' + r.host + ' · ' + r.node + '</div></div></div>' +
      '<div><span class="dot ' + remoteStatusDot(r.status) + '"></span> ' + remoteStatusText(r.status) + '</div>' +
      '<div>' + (r.concurrency ? r.concurrency + ' 并发' : '—') + '</div>' +
      '<div class="mono tiny">' + r.version + (mismatch ? ' <span class="badge-warn">版本不一致</span>' : '') + '</div>' +
      '<div class="muted tiny">' + r.last + '</div>' +
      '<div class="cell-actions"><button class="btn sm" data-action="remote-detail" data-id="' + r.id + '">详情</button>' +
      '<button class="btn sm ghost-danger" data-action="remote-remove" data-id="' + r.id + '">移除</button></div></div>';
  }).join('') || '<div class="log-empty">还没有远程判题机。点击“添加判题机”，填写名称、API 地址和后台生成的令牌。</div>';
  return '<section class="view active">' +
    '<div class="row"><span class="muted small">判题机可以分布在多台电脑上；主控端只负责调度与下发任务。</span><span class="grow"></span>' +
      '<button class="btn primary" data-action="add-judge" data-loc="remote">' + icon('plus', 15) + '添加判题机</button>' +
      '<button class="btn" data-action="refresh">' + icon('refresh', 15) + '刷新</button></div>' +
    '<div class="stat-grid cols-3">' +
      '<div class="stat"><div class="stat-label">' + icon('judge', 14) + '在线判题位</div><div class="stat-value">' + totalSlots() + '<small>位</small></div><div class="stat-sub">本机 ' + localSlots() + ' + 远程 ' + remoteSlots() + '</div></div>' +
      '<div class="stat"><div class="stat-label">' + icon('server', 14) + '本机判题</div><div class="stat-value">' + localMachines() + '<small>台</small></div><div class="stat-sub">共 ' + localSlots() + ' 判题位</div></div>' +
      '<div class="stat"><div class="stat-label">' + icon('web', 14) + '远程判题</div><div class="stat-value">' + online + '<small>台在线</small></div><div class="stat-sub">共配置 ' + total + ' 台 · ' + remoteSlots() + ' 判题位</div></div>' +
    '</div>' +
    '<div class="panel"><div class="panel-head"><h2>本机判题</h2><span class="grow"></span><button class="btn sm" data-action="add-judge" data-loc="local">' + icon('plus', 13) + '添加判题机</button></div>' +
      '<div class="panel-body">' + localRows + '</div>' +
      '<div class="table-foot"><span>每台本机判题独占 2 GB 内存</span><span>添加时可填本机或远程；本机填 0 台则只做主控端</span></div></div>' +
    '<div class="panel"><div class="panel-head"><h2>远程判题机</h2><span class="grow"></span><span class="tiny muted">admin API</span><button class="btn sm" data-action="open-token-admin">令牌管理</button><span class="tiny muted">' + online + '/' + total + ' 在线</span></div>' +
      '<div class="node-head"><div>名称</div><div>状态</div><div>并发</div><div>版本</div><div>最后心跳</div><div style="text-align:right">操作</div></div>' +
      remoteRows +
      '<div class="table-foot"><span>数据来自 HGOJ admin API</span><span>远程判题机只主动连出站，无需开放端口</span><span>判题机版本需与主控端一致</span></div></div>' +
    '<div class="banner">' + icon('info', 15) + '<span class="grow">添加判题机：先在 HGOJ 后台“判题机 → 令牌”生成令牌，再填写名称、API 地址和令牌。远程判题机上线后会自动出现在这里。</span><button class="btn sm" data-action="add-judge">添加判题机</button></div>' +
  '</section>';
}

function renderJudgeNodePage() {
  const c = state.judgeConn;
  const slots = c.instances * c.concurrency;
  const status = c.status === 'connected' ? '已连接' : c.status === 'connecting' ? '连接中' : '连接失败';
  const dot = c.status === 'connected' ? 'ok' : c.status === 'connecting' ? 'warn' : 'danger';
  return '<section class="view active">' +
    '<div class="status-card ' + (c.status === 'connected' ? '' : c.status === 'connecting' ? 'degraded' : 'error') + '">' +
      '<div class="status-main"><div class="hero-line"><span class="dot ' + dot + '"></span><span class="hero-state">' + status + '</span><span class="hero-desc">主控端 ' + c.server.replace('http://', '') + '</span></div>' +
        '<div class="hero-url"><code>' + slots + ' 判题位 · ' + c.instances + ' 实例 × ' + c.concurrency + ' 并发</code>' +
          '<button class="btn sm" data-action="test-connection">' + icon('refresh', 13) + '测试连接</button>' +
          '<button class="btn sm" data-action="reconnect">' + icon('rotate', 13) + '重新连接</button>' +
          '<button class="btn sm" data-action="open-logs" data-svc="judge-1">' + icon('terminal', 13) + '日志</button></div></div>' +
      '<div class="hero-side"><div class="uptime">最后心跳<strong>' + c.last + '</strong></div><span class="pill ' + (c.status === 'connected' ? 'ok' : c.status === 'connecting' ? 'warn' : 'danger') + '">' + status + '</span></div>' +
    '</div>' +
    '<div class="panel"><div class="panel-head"><h2>接入配置</h2><span class="grow"></span><button class="btn sm" data-action="add-judge">添加判题机</button><span class="tiny muted">修改后需要重新连接</span></div><div class="panel-body">' +
      '<div class="form-grid">' +
        '<div class="field"><label>主控端地址</label><input class="input mono" id="judgeServer" value="' + esc(c.server) + '"></div>' +
        '<div class="field"><label>令牌</label><div class="input-row"><input class="input mono" id="judgeCode" type="password" value="' + esc(state.joinCode) + '"><button class="btn" data-action="toggle-join-code">显示</button><button class="btn" data-action="copy-join">复制</button></div><div class="row" style="margin-top:6px"><span class="tiny muted">没有令牌？用管理员 API 创建。</span><span class="grow"></span>' + (state.adminSession ? '<button class="btn sm" data-action="generate-token" data-target="judgeCode">从后台生成</button>' : '<span class="tiny muted">未保存管理员凭据</span>') + '</div></div>' +
        '<div class="field"><label>判题机名称</label><input class="input" id="judgeName" value="' + esc(c.name) + '"></div>' +
        '<div class="field"><label>数据目录</label><input class="input mono" value="C:/ProgramData/HGOJ Deploy Judge" readonly></div>' +
      '</div>' +
      '<div class="judge-box"><div class="j-title">' + icon('judge', 15) + '<span>本机判题实例</span><span class="grow"></span><span class="tiny muted">总判题位 <b class="slot-big" id="judgeSlots">' + slots + '</b></span></div>' +
        '<div class="judge-fields">' +
          '<div class="field"><label>实例数</label><select class="select" data-judge="instances">' + optionRange(1, 4, c.instances) + '</select></div>' +
          '<div class="field"><label>单机并发</label><select class="select" data-judge="concurrency">' + optionRange(1, 8, c.concurrency) + '</select></div>' +
          '<div class="field"><label>预计内存</label><div class="input" style="display:flex;align-items:center">' + (c.instances * 2).toFixed(1) + ' GB</div></div>' +
        '</div>' +
        '<div class="tiny muted">每个实例独占 2 GB 内存；建议实例数不超过 CPU 核数的一半。</div></div>' +
      '<div class="row" style="margin-top:12px"><span class="muted tiny">令牌由 HGOJ 后台生成；判题机只主动连出站，不需要开放端口。</span><span class="grow"></span><button class="btn primary" data-action="save-judge">保存并重连</button></div>' +
    '</div></div>' +
    '<div class="panel"><div class="panel-head"><h2>本机资源</h2></div><div class="panel-body"><div class="kv-grid">' +
      '<div class="kv"><span>Docker</span><strong>27.4.0 正常</strong></div>' +
      '<div class="kv"><span>可用内存</span><strong>8.0 GB</strong></div>' +
      '<div class="kv"><span>磁盘可用</span><strong>42 GB</strong></div>' +
      '<div class="kv"><span>主控端版本</span><strong>' + c.version + ' · 一致</strong></div>' +
    '</div></div></div>' +
    '<div class="panel danger-zone"><div class="panel-head"><h2 style="color:var(--danger)">离开比赛系统</h2></div><div class="panel-body"><div class="danger-row"><div class="grow"><strong>停止本机判题并清除加入配置</strong><span>不会影响主控端和其他判题机；之后可重新加入。</span></div><button class="btn ghost-danger" data-action="leave-server">离开…</button></div></div></div>' +
  '</section>';
}

function logLine(l) {
  const cls = l.level === 'WARN' ? 'lvl-WARN' : l.level === 'ERROR' ? 'lvl-ERROR' : l.level === 'DEBUG' ? 'lvl-DEBUG' : l.level === 'INFO' ? 'lvl-INFO' : '';
  return '<div class="log-line"><span class="l-time">' + l.time + '</span><span class="l-svc">' + esc(l.svc) + '</span><span class="l-lvl ' + cls + '">' + l.level + '</span><span class="l-msg">' + esc(l.msg) + '</span></div>';
}

function filteredLogs() {
  const q = state.logQuery.toLowerCase();
  return state.logs.filter(function (l) {
    const svcOk = state.logSel === 'all' || (state.logSel === 'judge' ? l.svc.indexOf('judge') === 0 : l.svc === state.logSel);
    const oneOk = state.logJudge === 'all' || l.svc === state.logJudge;
    const lvlOk = state.logLevel === 'ALL' || l.level === state.logLevel;
    const qOk = !q || (l.svc + ' ' + l.msg).toLowerCase().indexOf(q) >= 0;
    return svcOk && oneOk && lvlOk && qOk;
  }).slice(-300);
}

function renderLogs() {
  if (state.role === 'judge' && state.logSel !== 'all' && state.logSel !== 'judge') state.logSel = 'all';
  const chipDefs = state.role === 'judge'
    ? [['all', '全部'], ['judge', '判题']]
    : [['all', '全部'], ['web', 'web'], ['api', 'api'], ['judge', '判题'], ['postgres', 'postgres'], ['redis', 'redis']];
  const chips = chipDefs.map(function (c) {
    return '<button class="chip ' + (state.logSel === c[0] ? 'active' : '') + '" data-action="log-sel" data-svc="' + c[0] + '">' + c[1] + '</button>';
  }).join('');
  let judgeSel = '';
  if (state.logSel === 'judge' && (state.role === 'judge' ? state.judgeConn.instances : localMachines()) > 1) {
    const opts = [['all', '全部判题机']].concat(judgeRows().map(function (j) { return [j.id, j.name]; })).map(function (o) {
      return '<option value="' + o[0] + '" ' + (state.logJudge === o[0] ? 'selected' : '') + '>' + o[1] + '</option>';
    }).join('');
    judgeSel = '<select class="select w-sm" id="logJudge">' + opts + '</select>';
  }
  const levels = ['ALL', 'INFO', 'WARN', 'ERROR', 'DEBUG'].map(function (l) {
    return '<option value="' + l + '" ' + (state.logLevel === l ? 'selected' : '') + '>' + (l === 'ALL' ? '全部级别' : l) + '</option>';
  }).join('');
  return '<section class="view active logs-view">' +
    '<div class="panel" style="display:flex;flex-direction:column;flex:1;min-height:0;overflow:hidden">' +
      '<div class="log-toolbar">' +
        '<div class="chips">' + chips + '</div>' +
        '<div class="log-tools">' +
          '<div class="search">' + icon('search', 13) + '<input class="input" id="logSearch" placeholder="搜索日志…" value="' + esc(state.logQuery) + '"></div>' +
          '<select class="select w-sm" id="logLevel">' + levels + '</select>' + judgeSel +
          '<label class="toggle"><input type="checkbox" id="followToggle" ' + (state.follow ? 'checked' : '') + '>跟随</label>' +
          '<button class="btn sm" data-action="export-logs">' + icon('download', 13) + '导出</button>' +
          '<button class="btn sm" data-action="clear-logs">清空</button>' +
        '</div>' +
      '</div>' +
      '<div class="logpanel">' +
        '<div class="log-head"><span class="dot ok"></span><span>实时日志</span><span class="grow"></span><span id="logCount"></span></div>' +
        '<div class="log-body" id="logBody"></div>' +
        '<div class="log-foot" id="logFoot"></div>' +
      '</div>' +
    '</div>' +
  '</section>';
}

function renderLogsBody() {
  const body = $('#logBody');
  if (!body) return;
  const rows = filteredLogs();
  body.innerHTML = rows.length ? rows.map(logLine).join('') : '<div class="log-empty">没有匹配的日志</div>';
  const count = $('#logCount');
  if (count) count.textContent = rows.length + ' 行';
  const foot = $('#logFoot');
  if (foot) {
    foot.innerHTML = '<span class="grow">上限 5000 行' + (state.follow ? ' · 实时跟随' : ' · 已暂停（' + state.newLogs + ' 条新日志）') + '</span>' +
      '<button data-action="jump-latest">' + (state.follow ? '已是最新' : '跳到最新') + '</button>';
  }
  if (state.follow) body.scrollTop = body.scrollHeight;
}

function renderBackups() {
  const rows = state.backups.map(function (b) {
    return '<div class="trow" style="grid-template-columns:1.4fr .8fr .7fr 1.2fr 1fr">' +
      '<div class="mono tiny">' + b.time + '</div><div class="mono tiny">' + b.version + '</div><div>' + b.size + '</div><div class="muted">' + b.contents + '</div>' +
      '<div class="cell-actions"><button class="btn sm" data-action="restore" data-id="' + b.id + '">恢复</button>' +
      '<button class="btn sm ghost-danger" data-action="delete-backup" data-id="' + b.id + '">删除</button></div></div>';
  }).join('');
  return '<section class="view active">' +
    '<div class="row"><span class="muted small">备份包含数据库与题目测试数据</span><span class="grow"></span><button class="btn primary" data-action="backup">' + icon('save', 15) + '创建备份</button></div>' +
    '<div class="panel">' +
      '<div class="trow thead" style="grid-template-columns:1.4fr .8fr .7fr 1.2fr 1fr"><div>时间</div><div>版本</div><div>大小</div><div>内容</div><div style="text-align:right">操作</div></div>' +
      (rows || '<div class="log-empty">还没有备份，建议现在创建第一个备份</div>') +
      '<div class="table-foot"><span>备份包含初始管理员密码，请妥善保管</span><span>建议赛前 30 分钟创建一次</span></div>' +
    '</div>' +
    '<div class="panel danger-zone"><div class="panel-head"><h2 style="color:var(--danger)">危险操作</h2></div><div class="panel-body">' +
      '<div class="danger-row"><div class="grow"><strong>重置比赛数据</strong><span>清空提交、比赛、题目，保留用户与设置</span></div><button class="btn ghost-danger" data-action="reset-data">重置…</button></div>' +
      '<div class="danger-row"><div class="grow"><strong>恢复出厂设置</strong><span>删除数据库、题目与配置，重新初始化</span></div><button class="btn ghost-danger" data-action="factory-reset">恢复…</button></div>' +
    '</div></div>' +
  '</section>';
}

function optionRange(from, to, sel) {
  let out = '';
  for (let i = from; i <= to; i++) out += '<option value="' + i + '" ' + (i === sel ? 'selected' : '') + '>' + i + '</option>';
  return out;
}

function resourceHTML(w, c) {
  const est = estimate(w, c);
  const cls = !est.memOk ? 'danger' : (est.mem > state.scale.memTotal * 0.8 ? 'warn' : '');
  const pct = Math.min(100, Math.round(est.memRatio * 100));
  return '<div class="r-row"><span class="grow">预计内存 <b>' + est.mem.toFixed(1) + ' GB</b> / 可用 ' + state.scale.memTotal.toFixed(1) + ' GB</span></div>' +
    '<div class="bar ' + cls + '"><i style="width:' + pct + '%"></i></div>' +
    '<div class="tiny" style="margin-top:6px">每台判题机 2 GB；0 台表示本机不判题；建议总判题位 ≤ ' + est.cpuLimit + '（CPU 核数 × 2）</div>';
}

function judgeScaleBox(scope, w, c) {
  return '<div class="judge-box">' +
    '<div class="j-title">' + icon('judge', 15) + '<span>判题服务</span><span class="grow"></span></div>' +
    '<div class="judge-fields">' +
      '<div class="field"><label>判题机数量</label><select class="select" data-scope="' + scope + '" data-scale="workers">' + optionRange(0, 8, w) + '</select></div>' +
      '<div class="field"><label>单机并发</label><select class="select" data-scope="' + scope + '" data-scale="concurrency">' + optionRange(1, 8, c) + '</select></div>' +
      '<div class="field"><label>本机判题位</label><div class="input" id="' + scope + '-slots" style="display:flex;align-items:center;font-weight:600;color:var(--brand)">' + (w * c) + '</div></div>' +
    '</div>' +
    '<div class="resource" id="' + scope + '-resource">' + resourceHTML(w, c) + '</div>' +
  '</div>';
}

function renderSettings() {
  return '<section class="view active">' +
    '<div class="settings-grid">' +
      '<div class="section"><div class="section-head">' + icon('web', 15) + '<h3>网络</h3></div><div class="section-body">' +
        '<div class="form-grid">' +
          '<div class="field"><label>对外端口</label><input class="input" value="8080"></div>' +
          '<div class="field"><label>监听地址</label><input class="input" value="0.0.0.0" disabled></div>' +
        '</div>' +
        '<div class="field"><label>内网地址</label><div class="input-row"><input class="input mono" value="http://10.20.30.40:8080" readonly><button class="btn" data-action="copy-url">' + icon('copy', 14) + '复制</button></div></div>' +
        '<div class="row"><span class="muted small">Windows / Linux 自动切换防火墙命令</span><span class="grow"></span><button class="btn sm" data-action="firewall">' + icon('shield', 13) + '复制放行命令</button></div>' +
      '</div></div>' +
      '<div class="section"><div class="section-head">' + icon('judge', 15) + '<h3>判题</h3><span class="grow"></span><span class="tiny muted">统一在“判题机”页添加/管理</span></div><div class="section-body">' +
        '<div class="remote-summary"><div class="grow"><strong>本机判题</strong><span>' + localMachines() + ' 台 · ' + localSlots() + ' 判题位</span></div><button class="btn sm" data-action="nav" data-view="judges">管理</button><button class="btn sm" data-action="add-judge" data-loc="local">添加</button></div>' +
        '<div class="remote-summary"><div class="grow"><strong>远程判题机</strong><span>' + remoteOnline() + '/' + state.remoteJudges.length + ' 在线 · ' + remoteSlots() + ' 判题位</span></div><button class="btn sm" data-action="nav" data-view="judges">管理</button><button class="btn sm" data-action="add-judge" data-loc="remote">添加</button></div>' +
        '<div class="row"><div class="role"><div class="switch-row"><span class="muted small">相似度查重</span><label class="switch"><input type="checkbox" checked><span></span></label></div></div><span class="grow"></span><span class="muted small">判题工作目录 …/judge</span><button class="btn sm" data-action="open-workdir">打开</button></div>' +
      '</div><div class="section-foot"><span class="muted">本机/远程使用同一个“添加判题机”表单；令牌来自 HGOJ 后台。正在判题的提交会重新排队。</span></div></div>' +
      '<div class="section"><div class="section-head">' + icon('users', 15) + '<h3>HGOJ 管理员</h3><span class="grow"></span><span class="pill ' + (state.adminSession ? 'ok' : 'warn') + '">' + (state.adminSession ? '已登录' : '未登录') + '</span></div><div class="section-body">' +
        '<div class="form-grid"><div class="field"><label>账号</label><input class="input" id="adminUser" value="admin"></div><div class="field"><label>密码</label><input class="input" id="adminPass" type="password" placeholder="已保存在系统密钥链" readonly></div></div>' +
        '<div class="row"><span class="muted tiny">用于 admin API：读取判题机状态、创建/撤销令牌；密码保存在系统密钥链。</span><span class="grow"></span><button class="btn" data-action="admin-login">' + icon('refresh', 13) + '重新登录</button><button class="btn" data-action="admin-test">测试 API</button></div>' +
        '<div class="tiny muted">初始账号 admin · admin@example.com。首次登录后请在比赛系统后台修改密码；若站点开启登录验证码，需在浏览器完成一次登录。</div>' +
      '</div></div>' +
      '<div class="section"><div class="section-head">' + icon('folder', 15) + '<h3>数据</h3></div><div class="section-body">' +
        '<div class="form-grid"><div class="field"><label>数据目录</label><div class="input-row"><input class="input mono" value="C:/Users/teacher/AppData/Local/HGOJ Deploy" readonly><button class="btn" data-action="open-data-dir">打开</button></div></div>' +
        '<div class="field"><label>备份目录</label><div class="input-row"><input class="input mono" value="C:/Users/teacher/AppData/Local/HGOJ Deploy/backups" readonly><button class="btn" data-action="open-backup-dir">打开</button></div></div></div>' +
        '<div class="tiny muted">卷占用约 1.2 GB；判题缓存每台约 1 GB。</div>' +
      '</div></div>' +
      '<div class="section"><div class="section-head">' + icon('download', 15) + '<h3>版本与升级</h3></div><div class="section-body">' +
        '<div class="row"><div><div style="font-weight:500">HGOJ Deploy 0.1.0 · HGOJ v3.16.1</div><div class="tiny muted">镜像 5/5 已就绪；最近检查：今天 10:28</div></div><span class="grow"></span><button class="btn" data-action="upgrade">' + icon('download', 14) + '从离线包升级</button><button class="btn" data-action="rollback">回滚</button></div>' +
      '</div></div>' +
      '<details class="advanced"><summary>' + icon('sliders', 15) + '高级（compose 预览、环境变量、卸载）</summary><div class="adv-body">' +
        '<pre class="code">services:\n  web:\n    image: hgoj-web:v3.16.1\n    ports: ["8080:80"]\n  api:\n    image: hgoj-api:v3.16.1\n  judge-1:\n    image: hgoj-judge:v3.16.1\n    environment:\n      JUDGE_CONCURRENCY: "4"</pre>' +
        '<div class="row" style="margin-top:10px"><span class="muted small">环境变量已脱敏</span><span class="grow"></span><button class="btn sm ghost-danger" data-action="uninstall">卸载</button></div>' +
      '</div></details>' +
    '</div>' +
  '</section>';
}

function renderJudgeSettings() {
  const c = state.judgeConn;
  const slots = c.instances * c.concurrency;
  const mismatch = c.version !== SERVER_VERSION;
  return '<section class="view active">' +
    '<div class="settings-grid">' +
      '<div class="section"><div class="section-head">' + icon('web', 15) + '<h3>主控端</h3><span class="grow"></span><span class="pill ' + (c.status === 'connected' ? 'ok' : 'warn') + '">' + (c.status === 'connected' ? '已连接' : '连接中') + '</span></div><div class="section-body">' +
        '<div class="form-grid">' +
          '<div class="field"><label>主控端地址</label><input class="input mono" id="judgeServer" value="' + esc(c.server) + '"></div>' +
          '<div class="field"><label>令牌</label><div class="input-row"><input class="input mono" id="judgeCode" type="password" value="' + esc(state.joinCode) + '"><button class="btn" data-action="toggle-join-code">显示</button></div><div class="row" style="margin-top:6px"><span class="tiny muted">没有令牌？用管理员 API 创建。</span><span class="grow"></span>' + (state.adminSession ? '<button class="btn sm" data-action="generate-token" data-target="judgeCode">从后台生成</button>' : '<span class="tiny muted">未保存管理员凭据</span>') + '</div></div>' +
        '</div>' +
        '<div class="row"><span class="muted tiny">令牌由 HGOJ 后台“判题机 → 令牌”生成，请向主控端管理员索取；泄露后在后台撤销。</span><span class="grow"></span><button class="btn" data-action="test-connection">' + icon('refresh', 14) + '测试连接</button><button class="btn" data-action="reconnect">重新连接</button></div>' +
      '</div></div>' +
      '<div class="section"><div class="section-head">' + icon('judge', 15) + '<h3>本机判题</h3></div><div class="section-body">' +
        '<div class="form-grid">' +
          '<div class="field"><label>判题机名称</label><input class="input" id="judgeName" value="' + esc(c.name) + '"></div>' +
          '<div class="field"><label>数据目录</label><input class="input mono" value="C:/ProgramData/HGOJ Deploy Judge" readonly></div>' +
        '</div>' +
        '<div class="judge-box"><div class="j-title">' + icon('judge', 15) + '<span>判题实例</span><span class="grow"></span><span class="tiny muted">总判题位 <b class="slot-big" id="judgeSlots">' + slots + '</b></span></div>' +
          '<div class="judge-fields">' +
            '<div class="field"><label>实例数</label><select class="select" data-judge="instances">' + optionRange(1, 4, c.instances) + '</select></div>' +
            '<div class="field"><label>单机并发</label><select class="select" data-judge="concurrency">' + optionRange(1, 8, c.concurrency) + '</select></div>' +
            '<div class="field"><label>预计内存</label><div class="input" style="display:flex;align-items:center">' + (c.instances * 2).toFixed(1) + ' GB</div></div>' +
          '</div>' +
          '<div class="tiny muted">每个实例独占 2 GB 内存；建议实例数不超过 CPU 核数的一半。</div></div>' +
      '</div><div class="section-foot"><span class="muted">修改实例数或并发会重启本机判题容器。</span><button class="btn primary" data-action="save-judge">保存并重连</button></div></div>' +
      '<div class="section"><div class="section-head">' + icon('download', 15) + '<h3>版本</h3></div><div class="section-body">' +
        '<div class="kv-grid"><div class="kv"><span>HGOJ Deploy</span><strong>0.1.0</strong></div><div class="kv"><span>判题镜像</span><strong>' + c.version + '</strong></div><div class="kv"><span>主控端</span><strong>' + c.version + '</strong></div></div>' +
        (mismatch ? '<div class="banner warn">' + icon('alert', 15) + '<span class="grow">判题镜像与主控端版本不一致，可能无法判题。请使用与主控端相同版本的判题机包。</span></div>' : '<div class="tiny muted">版本与主控端一致。</div>') +
      '</div></div>' +
      '<details class="advanced"><summary>' + icon('sliders', 15) + '高级（compose 预览、日志、卸载）</summary><div class="adv-body">' +
        '<pre class="code">services:\n  judge-1:\n    image: hgoj-judge:v3.16.1\n    environment:\n      JUDGE_HUB_URL: ws://10.20.30.40:8080/api/v1/internal/judge/ws\n      JUDGE_CONCURRENCY: "4"</pre>' +
        '<div class="row" style="margin-top:10px"><span class="muted small">只运行判题容器，不含数据库与网站</span><span class="grow"></span><button class="btn sm ghost-danger" data-action="leave-server">离开比赛系统</button></div>' +
      '</div></details>' +
    '</div>' +
  '</section>';
}

function doctorChecks() {
  if (state.role === 'judge') {
    const c = state.judgeConn;
    return [
      { lvl: 'ok', name: 'Docker 引擎', detail: '27.4.0' },
      { lvl: 'ok', name: 'Docker Compose', detail: 'v2.31' },
      { lvl: 'ok', name: '可用内存', detail: '8.0 GB（判题实例预计 ' + (c.instances * 2).toFixed(1) + ' GB）' },
      { lvl: 'ok', name: '磁盘空间', detail: '42 GB 可用' },
      { lvl: c.status === 'connected' ? 'ok' : 'bad', name: '主控端连接', detail: c.status === 'connected' ? c.server : '无法连接 ' + c.server },
      { lvl: c.version === SERVER_VERSION ? 'ok' : 'warn', name: '版本匹配', detail: c.version + ' / 主控端 ' + SERVER_VERSION },
      { lvl: 'ok', name: '时间同步', detail: '偏差 < 1s' }
    ];
  }
  const est = estimate(localMachines(), state.localJudges.length ? state.localJudges[0].concurrency : state.scale.concurrency);
  const memOk = est.mem <= state.scale.memTotal;
  return [
    { lvl: 'ok', name: 'Docker 引擎', detail: '27.4.0' },
    { lvl: 'ok', name: 'Docker Compose', detail: 'v2.31' },
    { lvl: memOk ? 'ok' : 'warn', name: '可用内存', detail: state.scale.memTotal.toFixed(1) + ' GB（当前配置预计 ' + est.mem.toFixed(1) + ' GB）' },
    { lvl: 'ok', name: '判题规模', detail: localMachines() + ' 台本机 / ' + est.slots + ' 判题位（含远程在线）' },
    { lvl: 'ok', name: '端口 8080', detail: '可用' },
    { lvl: 'ok', name: '随包镜像', detail: '5/5 校验通过' },
    { lvl: 'ok', name: '时间同步', detail: '偏差 < 1s' }
  ];
}

function renderDoctor() {
  const checks = doctorChecks().map(function (c) {
    const ic = c.lvl === 'ok' ? icon('check', 16) : c.lvl === 'warn' ? icon('alert', 16) : icon('x', 16);
    return '<div class="check ' + c.lvl + '"><span class="c-icon">' + ic + '</span><div class="grow"><strong>' + c.name + '</strong><span>' + c.detail + '</span></div></div>';
  }).join('');
  $('#drawer').innerHTML = '<div class="drawer-head"><h2>诊断</h2><span class="grow"></span><button class="icon-btn" data-action="close-doctor" aria-label="关闭">' + icon('x', 16) + '</button></div>' +
    '<div class="drawer-body"><div class="check-list">' + checks + '</div>' +
      '<div class="tiny muted" style="margin-top:14px">诊断信息不包含题目内容；日志会脱敏。</div></div>' +
    '<div class="drawer-foot"><button class="btn" data-action="copy-diag">复制诊断信息</button><button class="btn primary" data-action="export-diag">导出诊断包</button></div>';
}

function renderWizard() {
  const s = state.wizard;
  const judge = state.role === 'judge';
  const steps = judge ? ['环境检查', '连接主控端', '加入比赛'] : ['环境检查', '基本设置', '准备启动'];
  const rail = steps.map(function (t, i) {
    const cls = state.wizardStep === i + 1 ? 'active' : state.wizardStep > i + 1 ? 'done' : '';
    return '<div class="wstep ' + cls + '"><span class="num">' + (state.wizardStep > i + 1 ? '✓' : i + 1) + '</span><span>' + t + '</span></div>';
  }).join('');
  let body = '';
  let foot = '';
  if (state.wizardStep === 1) {
    const checkDefs = judge
      ? [
        { lvl: 'ok', name: 'Docker 引擎', detail: '已就绪 · 27.4.0' },
        { lvl: 'ok', name: 'Docker Compose', detail: 'v2.31' },
        { lvl: 'ok', name: '可用内存', detail: '8.0 GB（判题实例需要 2 GB/个）' },
        { lvl: 'ok', name: '磁盘空间', detail: '42 GB 可用' },
        { lvl: 'ok', name: '出站网络', detail: '可访问主控端 8080' },
        { lvl: 'ok', name: '时间同步', detail: '偏差 < 1s' }
      ]
      : [
        { lvl: 'ok', name: 'Docker 引擎', detail: '已就绪 · 27.4.0' },
        { lvl: 'ok', name: 'Docker Compose', detail: 'v2.31' },
        { lvl: 'ok', name: '可用内存', detail: '8.0 GB（需要 ≥ 6 GB）' },
        { lvl: 'ok', name: '磁盘空间', detail: '42 GB 可用' },
        { lvl: 'ok', name: '端口 8080', detail: '可用' },
        { lvl: 'ok', name: 'WSL2（Windows）', detail: '已启用' }
      ];
    const checks = checkDefs.map(function (c) {
      return '<div class="check ' + c.lvl + '"><span class="c-icon">' + (c.lvl === 'ok' ? icon('check', 16) : icon('alert', 16)) + '</span><div class="grow"><strong>' + c.name + '</strong><span>' + c.detail + '</span></div></div>';
    }).join('');
    const roleCards = '<div class="role-cards">' +
      '<button class="role-card ' + (judge ? '' : 'selected') + '" data-action="select-role" data-role="server">' + icon('server', 22) + '<div><strong>主控端</strong><span>运行比赛网站、数据库与 API；可本机判题</span></div></button>' +
      '<button class="role-card ' + (judge ? 'selected' : '') + '" data-action="select-role" data-role="judge">' + icon('judge', 22) + '<div><strong>判题机</strong><span>只运行判题 worker，加入已有主控端</span></div></button>' +
    '</div>';
    body = roleCards + '<div class="check-table">' + checks + '</div>';
    foot = '<span class="muted tiny">检查在启动时自动执行</span><span class="grow"></span><button class="btn" data-action="wizard-recheck">' + icon('refresh', 14) + '重新检测</button><button class="btn primary" data-action="wizard-next">下一步 →</button>';
  } else if (state.wizardStep === 2) {
    if (judge) {
      body = '<div class="form-grid">' +
        '<div class="field"><label>主控端地址</label><input class="input mono" data-wizard="serverUrl" placeholder="http://10.20.30.40:8080" value="' + esc(s.serverUrl) + '"></div>' +
        '<div class="field"><label>令牌</label><div class="input-row"><input class="input mono" data-wizard="joinCode" value="' + esc(s.joinCode) + '"><button class="btn" data-action="copy-join">复制</button></div></div>' +
        '<div class="field"><label>判题机名称</label><input class="input" data-wizard="judgeName" value="' + esc(s.judgeName) + '"></div>' +
        '<div class="field"><label>数据目录</label><div class="input-row"><input class="input mono" value="C:/ProgramData/HGOJ Deploy Judge" readonly><button class="btn" data-action="open-data-dir">更改</button></div></div>' +
      '</div>' +
      '<div class="judge-box"><div class="j-title">' + icon('judge', 15) + '<span>本机判题实例</span><span class="grow"></span><span class="tiny muted">总判题位 <b class="slot-big" id="wizardJudgeSlots">' + (s.instances * s.judgeConcurrency) + '</b></span></div>' +
        '<div class="judge-fields">' +
          '<div class="field"><label>实例数</label><select class="select" data-wiz-judge="instances">' + optionRange(1, 4, s.instances) + '</select></div>' +
          '<div class="field"><label>单机并发</label><select class="select" data-wiz-judge="judgeConcurrency">' + optionRange(1, 8, s.judgeConcurrency) + '</select></div>' +
          '<div class="field"><label>预计内存</label><div class="input" style="display:flex;align-items:center">' + (s.instances * 2).toFixed(1) + ' GB</div></div>' +
        '</div>' +
        '<div class="tiny muted">每个实例独占 2 GB 内存；判题机只主动连出站，不需要开放端口。</div></div>' +
      '<label class="toggle" style="margin:10px 0 12px"><input type="checkbox" checked>启动完成后打开控制台</label>';
      foot = '<button class="btn" data-action="wizard-back">← 上一步</button><span class="grow"></span><button class="btn" data-action="test-connection">' + icon('refresh', 14) + '测试连接</button><button class="btn primary" data-action="wizard-start">加入比赛</button>';
    } else {
      body = '<div class="form-grid">' +
        '<div class="field"><label>对外端口</label><input class="input" data-wizard="port" value="' + s.port + '"></div>' +
        '<div class="field"><label>数据目录</label><div class="input-row"><input class="input mono" data-wizard="dataDir" title="' + esc(s.dataDir) + '" value="' + esc(s.dataDir) + '"><button class="btn" data-action="open-data-dir">更改</button></div></div>' +
        '<div class="field"><label>管理员用户名</label><input class="input" data-wizard="adminUser" value="' + esc(s.adminUser) + '"></div>' +
        '<div class="field"><label>管理员邮箱</label><input class="input" data-wizard="adminEmail" value="' + esc(s.adminEmail) + '"></div>' +
        '<div class="field"><label>管理员密码</label><div class="input-row"><input class="input mono" data-wizard="adminPass" value="' + esc(s.adminPass) + '"><button class="btn" data-action="gen-pass">生成</button><button class="btn" data-action="copy-pass">复制</button></div></div>' +
      '</div>' +
      '<label class="toggle" style="margin:10px 0 12px"><input type="checkbox" checked>启动完成后打开浏览器</label>' +
      '<div class="banner">' + icon('info', 15) + '<span class="grow">启动后进入“判题机”页，添加本机或远程判题机；令牌由 HGOJ 后台生成。</span></div>' +
      '<label class="toggle" style="margin-top:10px"><input type="checkbox" checked>允许远程判题机接入（令牌在 HGOJ 后台生成）</label>';
      foot = '<button class="btn" data-action="wizard-back">← 上一步</button><span class="grow"></span><button class="btn primary" data-action="wizard-start">开始启动</button>';
    }
  } else {
    const imgs = judge ? ['judge'] : ['api', 'judge', 'web', 'postgres', 'redis'];
    const startSteps = judge ? ['启动判题容器', '连接主控端', '注册节点', '健康检查'] : ['数据库', '缓存', 'API', '健康检查'];
    const note = judge
      ? '加入主控端 ' + s.serverUrl.replace('http://', '') + ' · ' + (s.instances * s.judgeConcurrency) + ' 判题位'
      : '启动后请到“判题机”页添加本机或远程判题机';
    body = '<div class="row" style="align-items:flex-start;gap:28px">' +
      '<div style="flex:1"><div class="tiny muted" style="margin-bottom:6px">镜像检查</div><div class="img-checks">' +
        imgs.map(function (x) {
          return '<div class="img-check" id="wizImg-' + x + '"><span class="t-icon">' + (state.wizardStarted ? '<span class="spin"></span>' : '○') + '</span><span class="mono tiny">' + x + '</span><span class="grow"></span><span class="tiny muted">' + (state.wizardDone ? '完成' : '等待') + '</span></div>';
        }).join('') +
      '</div></div>' +
      '<div style="flex:1"><div class="tiny muted" style="margin-bottom:6px">启动步骤</div><div class="img-checks">' +
        startSteps.map(function (x, i) {
          return '<div class="img-check" id="wizStep-' + i + '"><span class="t-icon">○</span><span>' + x + '</span></div>';
        }).join('') +
      '</div></div></div>' +
      '<div class="progress-line" style="margin-top:16px"><i id="wizBar"></i></div>' +
      '<div class="tiny muted" style="margin-top:8px">' + note + '</div>';
    foot = '<button class="btn" data-action="wizard-view-logs">查看日志</button><span class="grow"></span><button class="btn primary" id="wizFinish" data-action="wizard-finish" ' + (state.wizardDone ? '' : 'disabled') + '>' + (judge ? '进入判题机控制台' : '进入控制台') + '</button>';
  }
  $('#wizardCard').innerHTML = '<button class="icon-btn wizard-close" data-action="close-wizard" aria-label="关闭">' + icon('x', 16) + '</button>' + '<div class="wizard-rail"><h2>HGOJ Deploy</h2><div class="sub">首次启动初始化</div>' + rail + '</div>' +
    '<div class="wizard-main"><div class="wizard-head"><h3>' + steps[state.wizardStep - 1] + '</h3><p>' + (state.wizardStep === 1 ? '选择本机角色并确认运行条件' : state.wizardStep === 2 ? (judge ? '填写主控端地址与令牌，设置本机判题实例' : '设置访问方式与管理员；判题机启动后添加') : (judge ? '加载判题镜像并加入主控端' : '加载镜像并启动全部服务')) + '</p></div>' +
    '<div class="wizard-body">' + body + '</div>' +
    '<div class="wizard-foot">' + foot + '</div></div>';
}

function openModal(html) {
  $('#modal').innerHTML = html;
  $('#modalOverlay').classList.remove('hidden');
}
function closeModal() {
  $('#modalOverlay').classList.add('hidden');
  $('#modal').innerHTML = '';
  state.taskDone = null;
  state.accessInfo = null;
}
function openDoctor() {
  renderDoctor();
  $('#drawerOverlay').classList.remove('hidden');
}
function closeDoctor() {
  $('#drawerOverlay').classList.add('hidden');
}
function openWizard() {
  if (state.role === 'judge') {
    const c = state.judgeConn;
    state.wizard.serverUrl = c.server;
    state.wizard.joinCode = state.joinCode;
    state.wizard.judgeName = c.name;
    state.wizard.instances = c.instances;
    state.wizard.judgeConcurrency = c.concurrency;
  }
  state.wizardStep = 1;
  state.wizardStarted = false;
  state.wizardDone = false;
  renderWizard();
  $('#wizardOverlay').classList.remove('hidden');
}
function closeWizard() {
  $('#wizardOverlay').classList.add('hidden');
}
function drawPseudoQr(id, seed) {
  const canvas = $('#' + id);
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  const size = 200, cells = 25, cell = size / cells;
  ctx.fillStyle = '#ffffff'; ctx.fillRect(0, 0, size, size);
  ctx.fillStyle = '#0f172a';
  function finder(x, y) {
    ctx.fillRect(x, y, 7 * cell, 7 * cell);
    ctx.fillStyle = '#ffffff'; ctx.fillRect(x + cell, y + cell, 5 * cell, 5 * cell);
    ctx.fillStyle = '#0f172a'; ctx.fillRect(x + 2 * cell, y + 2 * cell, 3 * cell, 3 * cell);
  }
  for (let y = 0; y < cells; y++) {
    for (let x = 0; x < cells; x++) {
      if ((x < 8 && y < 8) || (x > cells - 9 && y < 8) || (x < 8 && y > cells - 9)) continue;
      if (((x * 7 + y * 13 + x * y + seed) % 5) < 2) ctx.fillRect(x * cell, y * cell, cell, cell);
    }
  }
  finder(0, 0); finder((cells - 7) * cell, 0); finder(0, (cells - 7) * cell);
}
function drawQr() { drawPseudoQr('qrCanvas', 1); }
function drawJoinQr() { drawPseudoQr('joinQr', 3); }

function openAddJudge() {
  const judge = state.role === 'judge';
  const loc = judge ? 'local' : (state.judgeLocation || 'remote');
  const address = loc === 'local' ? 'http://127.0.0.1:8080' : state.serverUrl;
  const locationHtml = judge ? '' : '<div class="row" style="margin-bottom:10px"><span class="muted small">运行位置</span><span class="grow"></span><div class="seg">' +
    '<button class="seg-btn ' + (loc === 'local' ? 'selected' : '') + '" data-action="judge-location" data-loc="local">本机</button>' +
    '<button class="seg-btn ' + (loc === 'remote' ? 'selected' : '') + '" data-action="judge-location" data-loc="remote">远程</button>' +
  '</div></div>';
  openModal('<h3>添加判题机</h3><p>' + (judge ? '在本机添加一个判题机。' : '添加本机或远程判题机；两端使用同一套表单。') + '</p>' +
    locationHtml +
    '<div class="form-grid">' +
      '<div class="field"><label>判题机名称</label><input class="input" id="newJudgeName" value="' + esc(state.addJudgeName) + '"></div>' +
      '<div class="field"><label>API 地址</label><input class="input mono" id="newJudgeAddress" value="' + esc(address) + '"></div>' +
      '<div class="field span-2"><label>令牌</label><div class="input-row"><input class="input mono" id="newJudgeToken" type="password" placeholder="粘贴后台生成的令牌" autocomplete="off"><button class="btn" data-action="toggle-new-token">显示</button></div>' +
        '<div class="row" style="margin-top:6px"><span class="tiny muted">' + (judge ? '判题机端建议只粘贴令牌；可信机器可保存管理员凭据后用 API 生成。' : '没有令牌？用设置中的管理员账号调用 admin API 创建。') + '</span><span class="grow"></span>' + (state.adminSession ? '<button class="btn sm" data-action="generate-token" data-target="newJudgeToken">从后台生成</button>' : '<span class="tiny muted">未保存管理员凭据，请粘贴令牌</span>') + '</div></div>' +
    '</div>' +
    '<div class="hint-line">' + icon('info', 14) + '<span class="grow">令牌由 HGOJ 后台创建；可直接粘贴，或用管理员 API 生成。</span><button class="link" data-action="open-token-admin">打开令牌管理</button></div>' +
    '<div class="tiny muted" id="addJudgeNote">' + (loc === 'local' ? '添加后会立即在本机启动 judge 容器。' : '远程判题机在另一台电脑选择“判题机”，填写同样三项。') + '</div>' +
    '<div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn primary" data-action="add-judge-confirm">添加</button></div>');
}

function openAccessInfo() {
  const a = state.accessInfo;
  if (!a) return;
  openModal('<h3>判题机接入信息</h3><p>在远程判题机选择“判题机”，填写以下三项即可接入。</p>' +
    '<div class="kv-grid access-grid">' +
      '<div class="kv"><span>名称</span><strong>' + esc(a.name) + '</strong></div>' +
      '<div class="kv"><span>API 地址</span><strong class="mono">' + esc(a.address) + '</strong></div>' +
      '<div class="kv"><span>令牌</span><strong class="mono">' + esc(a.token) + '</strong></div>' +
    '</div>' +
    '<div class="warn-box">令牌只在这里显示一次；关闭后请到 HGOJ 后台重新获取。不要截图外传。</div>' +
    '<div class="modal-actions"><button class="btn" data-action="copy-access-info">复制接入信息</button><button class="btn primary" data-action="close-modal">完成</button></div>');
}

function openChangeLocalToken() {
  openModal('<h3>更换本机判题令牌</h3><p>粘贴 HGOJ 后台生成的令牌；保存后会重启本机判题容器。</p>' +
    '<div class="field"><label>令牌</label><input class="input mono" id="localToken" type="password" placeholder="粘贴后台生成的令牌" autocomplete="off"></div>' +
    '<div class="row" style="margin-top:6px"><span class="tiny muted">没有令牌？用管理员 API 创建。</span><span class="grow"></span><button class="btn sm" data-action="generate-token" data-target="localToken">从后台生成</button></div>' +
    '<div class="hint-line">' + icon('info', 14) + '<span class="grow">令牌由 HGOJ 后台创建；工具不自行发令牌。</span><button class="link" data-action="open-token-admin">打开令牌管理</button></div>' +
    '<div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn primary" data-action="save-local-token">保存并重启</button></div>');
}

function openRemoteDetail(id) {
  const r = state.remoteJudges.filter(function (x) { return x.id === id; })[0];
  if (!r) return;
  const mismatch = r.version !== '—' && r.version !== SERVER_VERSION;
  openModal('<h3>' + esc(r.name) + '</h3>' +
    '<div class="kv-grid">' +
      '<div class="kv"><span>状态</span><strong>' + remoteStatusText(r.status) + '</strong></div>' +
      '<div class="kv"><span>地址</span><strong>' + r.host + '</strong></div>' +
      '<div class="kv"><span>节点 ID</span><strong class="mono">' + r.node + '</strong></div>' +
      '<div class="kv"><span>并发</span><strong>' + (r.concurrency || '—') + '</strong></div>' +
      '<div class="kv"><span>版本</span><strong>' + r.version + '</strong></div>' +
      '<div class="kv"><span>最后心跳</span><strong>' + r.last + '</strong></div>' +
    '</div>' +
    (mismatch ? '<div class="warn-box">版本与主控端（' + SERVER_VERSION + '）不一致，建议升级该判题机。</div>' : '') +
    '<div class="modal-actions"><button class="btn ghost-danger" data-action="remote-remove" data-id="' + r.id + '">移除</button><button class="btn" data-action="close-modal">关闭</button></div>');
}



function openLeaveJudge() {
  openModal('<h3>离开比赛系统</h3><p>将停止本机判题容器并清除加入配置，不影响主控端和其他判题机。</p>' +
    '<div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn danger" data-action="do-leave-judge">离开</button></div>');
}

function renderView() {
  const host = $('#views');
  if (!host) return;
  const valid = NAV.some(function (n) { return n.id === state.view && n.roles.indexOf(state.role) >= 0; });
  if (!valid) state.view = 'overview';
  if (state.view === 'overview') host.innerHTML = state.role === 'judge' ? renderJudgeOverview() : renderOverview();
  else if (state.view === 'services') host.innerHTML = renderServices();
  else if (state.view === 'judges') host.innerHTML = renderJudges();
  else if (state.view === 'logs') host.innerHTML = renderLogs();
  else if (state.view === 'backups') host.innerHTML = renderBackups();
  else if (state.view === 'settings') host.innerHTML = state.role === 'judge' ? renderJudgeSettings() : renderSettings();
}

function render() {
  renderSidebar();
  renderHeader();
  renderStatusbar();
  renderView();
  if (state.view === 'logs') renderLogsBody();
  renderDemoBar();
}

function setView(view) {
  state.view = view;
  if (view === 'settings') {
    state.scaleDraft = { workers: state.scale.workers, concurrency: state.scale.concurrency };
  }
  render();
}

function showTask(title, steps, done) {
  state.taskDone = done;
  const rows = steps.map(function (s, i) {
    return '<div class="task-step ' + (i === 0 ? 'active' : '') + '" data-step="' + i + '"><span class="t-icon">' + (i === 0 ? '<span class="spin"></span>' : '○') + '</span><span>' + s + '</span></div>';
  }).join('');
  openModal('<h3>' + title + '</h3><div class="task-steps" id="taskSteps">' + rows + '</div><div class="progress-line"><i id="taskBar"></i></div><div class="modal-actions"><button class="btn" id="taskFinish" data-action="finish-task" disabled>请稍候…</button></div>');
  let i = 0;
  function tick() {
    const root = $('#taskSteps');
    if (!root) return;
    const cur = root.querySelector('[data-step="' + i + '"]');
    if (cur) {
      cur.classList.remove('active');
      cur.classList.add('done');
      cur.querySelector('.t-icon').textContent = '✓';
    }
    i++;
    const bar = $('#taskBar');
    if (bar) bar.style.width = Math.round((i / steps.length) * 100) + '%';
    const next = root.querySelector('[data-step="' + i + '"]');
    if (next) {
      next.classList.add('active');
      next.querySelector('.t-icon').innerHTML = '<span class="spin"></span>';
      setTimeout(tick, 650);
    } else {
      const btn = $('#taskFinish');
      if (btn) { btn.disabled = false; btn.textContent = '完成'; }
    }
  }
  setTimeout(tick, 650);
}

function confirmScale(d) {
  const est = estimate(d.workers, d.concurrency);
  const same = d.workers === state.scale.workers && d.concurrency === state.scale.concurrency;
  if (same) { closeModal(); toast('判题规模没有变化', 'info'); return; }
  const warn = !est.memOk ? '<div class="warn-box">预计内存 ' + est.mem.toFixed(1) + ' GB 超过可用 ' + state.scale.memTotal.toFixed(1) + ' GB，可能启动失败。</div>' : '';
  openModal('<h3>调整判题规模</h3>' +
    '<p>将从 <b>' + state.scale.workers + ' 台 × ' + state.scale.concurrency + ' 并发</b> 调整为 <b>' + d.workers + ' 台 × ' + d.concurrency + ' 并发</b>（' + est.slots + ' 个判题位）。</p>' +
    '<p>所有判题机将重启；正在判题的提交会重新排队并自动重试，不会丢失。</p>' + warn +
    '<div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn primary" data-action="confirm-scale">确认调整</button></div>');
}

function runScale() {
  const d = { workers: state.scaleDraft.workers, concurrency: state.scaleDraft.concurrency };
  closeModal();
  showTask('正在调整判题规模', ['保存判题配置', '重建判题容器', '等待判题机就绪', '同步 HGOJ 节点'], function () {
    state.scale.workers = d.workers;
    state.scale.concurrency = d.concurrency;
    state.scaleDraft = { workers: d.workers, concurrency: d.concurrency };
    addEvent('判题规模已更新为 ' + d.workers + ' 台 × ' + d.concurrency + ' 并发');
    toast('判题规模已更新为 ' + d.workers + ' 台 × ' + d.concurrency + ' 并发', 'ok');
    render();
  });
}

function handleWindowClose() {
  if (!state.closeExplained) {
    state.closeExplained = true;
    openModal('<h3>最小化到托盘</h3><p>窗口将最小化到托盘，比赛服务继续运行，学生仍可访问。<br>需要退出时，请使用托盘菜单中的“退出”。</p>' +
      '<div class="modal-actions"><button class="btn primary" data-action="confirm-minimize">最小化到托盘</button></div>');
  } else {
    minimizeToTray();
  }
}

function openQuitDialog() {
  openModal('<h3>退出 HGOJ Deploy</h3><p>退出窗口不会自动停止比赛服务，请选择：</p>' +
    '<div class="close-options">' +
      '<button class="close-option primary" data-action="quit-app"><strong>退出，服务继续运行</strong><span>学生仍可访问，之后可从托盘重新打开</span></button>' +
      '<button class="close-option danger" data-action="stop-and-quit"><strong>停止服务并退出</strong><span>学生将无法访问，正在判题的提交会重新排队</span></button>' +
    '</div>' +
    '<div class="modal-actions"><button class="btn" data-action="close-modal">取消</button></div>');
}

function openScaleEditor() {
  state.scaleDraft = { workers: state.scale.workers, concurrency: state.scale.concurrency };
  openModal('<h3>调整判题规模</h3><p>运行中可直接调整，应用后会重启判题服务。</p>' +
    judgeScaleBox('modal', state.scaleDraft.workers, state.scaleDraft.concurrency) +
    '<div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn primary" data-action="apply-scale-modal">应用</button></div>');
}

function updateScaleUI(scope) {
  const wEl = $('select[data-scope="' + scope + '"][data-scale="workers"]');
  const cEl = $('select[data-scope="' + scope + '"][data-scale="concurrency"]');
  if (!wEl || !cEl) return;
  const w = +wEl.value, c = +cEl.value;
  if (scope === 'wizard') { state.wizard.workers = w; state.wizard.concurrency = c; }
  else { state.scaleDraft.workers = w; state.scaleDraft.concurrency = c; }
  const slots = $('#' + scope + '-slots');
  if (slots) slots.textContent = w * c;
  const res = $('#' + scope + '-resource');
  if (res) {
    const est = estimate(w, c);
    res.className = 'resource ' + (!est.memOk ? 'danger' : est.mem > state.scale.memTotal * 0.8 ? 'warn' : '');
    res.innerHTML = resourceHTML(w, c);
  }
}

function startWizardProgress() {
  if (state.wizardStarted) return;
  state.wizardStarted = true;
  const judge = state.role === 'judge';
  const imgs = judge ? ['judge'] : ['api', 'judge', 'web', 'postgres', 'redis'];
  const steps = judge ? ['启动判题容器', '连接主控端', '注册节点', '健康检查'] : ['数据库', '缓存', 'API', '健康检查'];
  const total = imgs.length + steps.length;
  imgs.forEach(function (x) {
    const el = $('#wizImg-' + x);
    if (el) el.querySelector('.t-icon').innerHTML = '<span class="spin"></span>';
  });
  imgs.forEach(function (x, i) {
    setTimeout(function () {
      const el = $('#wizImg-' + x);
      if (!el) return;
      el.classList.add('done');
      el.querySelector('.t-icon').textContent = '✓';
      const label = el.lastElementChild;
      if (label) label.textContent = '完成';
      const bar = $('#wizBar');
      if (bar) bar.style.width = Math.round(((i + 1) / total) * 100) + '%';
    }, 300 + i * 280);
  });
  const first = $('#wizStep-0');
  if (first) {
    first.classList.add('active');
    first.querySelector('.t-icon').innerHTML = '<span class="spin"></span>';
  }
  const startAt = judge ? 1100 : 1900;
  steps.forEach(function (s, i) {
    setTimeout(function () {
      const el = $('#wizStep-' + i);
      if (el) {
        el.classList.remove('active');
        el.classList.add('done');
        el.querySelector('.t-icon').textContent = '✓';
      }
      const next = $('#wizStep-' + (i + 1));
      if (next) {
        next.classList.add('active');
        next.querySelector('.t-icon').innerHTML = '<span class="spin"></span>';
      }
      const bar = $('#wizBar');
      if (bar) bar.style.width = Math.round(((imgs.length + i + 1) / total) * 100) + '%';
    }, startAt + i * 620);
  });
  setTimeout(function () {
    state.wizardDone = true;
    const btn = $('#wizFinish');
    if (btn) btn.disabled = false;
    const bar = $('#wizBar');
    if (bar) bar.style.width = '100%';
  }, startAt + steps.length * 620 + 300);
}

function finishWizard() {
  state.running = true;
  state.degraded = false;
  state.uptimeStart = Date.now();
  if (state.role === 'judge') {
    state.judgeConn = {
      status: 'connected',
      server: state.wizard.serverUrl,
      name: state.wizard.judgeName,
      version: SERVER_VERSION,
      instances: state.wizard.instances,
      concurrency: state.wizard.judgeConcurrency,
      last: '刚刚'
    };
    state.joinCode = state.wizard.joinCode;
    state.serverUrl = state.wizard.serverUrl;
    closeWizard();
    setView('overview');
    toast('已加入主控端，' + (state.judgeConn.instances * state.judgeConn.concurrency) + ' 个判题位已上线', 'ok');
    return;
  }
  state.scale.workers = state.wizard.workers;
  state.scale.concurrency = state.wizard.concurrency;
  state.scaleDraft = { workers: state.scale.workers, concurrency: state.scale.concurrency };
  seedLocalJudges(state.scale.workers, state.scale.concurrency);
  addEvent('比赛服务启动完成，请添加判题机');
  closeWizard();
  setView('overview');
  toast('比赛系统已就绪，可以开始比赛了', 'ok');
}

function startStack() {
  showTask('正在启动比赛系统', ['启动数据库', '启动缓存', '启动 API', '启动判题机', '健康检查'], function () {
    state.running = true;
    state.degraded = false;
    state.uptimeStart = Date.now();
    addEvent('全部服务启动完成（' + state.scale.workers + ' 台判题机 / ' + totalSlots() + ' 判题位）');
    toast('比赛系统已启动', 'ok');
    render();
  });
}

function stopStack(thenQuit) {
  showTask('正在停止服务', ['停止接收新请求', '停止判题机', '停止 API', '停止数据库', '清理资源'], function () {
    state.running = false;
    state.degraded = false;
    addEvent('服务已停止');
    toast('服务已停止', 'ok');
    render();
    if (thenQuit) {
      closeModal();
      minimizeToTray();
    }
  });
}

function minimizeToTray() {
  $('#appWindow').classList.add('hidden');
  $('#minimizedStage').classList.remove('hidden');
  showTray();
  closeModal();
  toast('已最小化到托盘（演示）', 'ok');
}

function restoreWindow() {
  $('#appWindow').classList.remove('hidden');
  $('#minimizedStage').classList.add('hidden');
  hideTray();
}

function showTray() {
  const meta = statusMeta();
  const t = $('#tray');
  t.innerHTML = '<div class="tray-head"><span class="dot ' + (meta.dot || '') + '"></span><span>HGOJ Deploy</span><span class="muted">' + meta.label + '</span></div>' +
    '<button class="tray-item" data-action="restore-window">' + icon('grid', 14) + '打开控制台</button>' +
    '<button class="tray-item" data-action="tray-site">' + icon('external', 14) + '打开比赛系统</button>' +
    '<div class="tray-sep"></div>' +
    (state.running
      ? '<button class="tray-item" data-action="tray-stop">' + icon('stop', 14) + '停止服务</button>'
      : '<button class="tray-item" data-action="tray-start">' + icon('play', 14) + '启动服务</button>') +
    '<button class="tray-item" data-action="tray-quit">' + icon('x', 14) + '退出</button>';
  t.classList.remove('hidden');
}

function hideTray() {
  $('#tray').classList.add('hidden');
}

function renderDemoBar() {
  $('#demoBar').innerHTML = '<span class="tag">MOCKUP</span>' +
    '<select id="demoRole"><option value="server" ' + (state.role === 'server' ? 'selected' : '') + '>主控端</option><option value="judge" ' + (state.role === 'judge' ? 'selected' : '') + '>判题机</option></select>' +
    '<span>状态</span>' +
    '<select id="demoState">' +
      '<option value="running" ' + (state.running && !state.degraded ? 'selected' : '') + '>运行中</option>' +
      '<option value="stopped" ' + (!state.running ? 'selected' : '') + '>已停止</option>' +
      '<option value="degraded" ' + (state.running && state.degraded ? 'selected' : '') + '>判题降级</option>' +
    '</select>' +
    '<button data-action="open-wizard">首启向导</button>' +
    '<button data-action="doctor">诊断</button>' +
    '<button data-action="toggle-theme">' + (state.theme === 'dark' ? '浅色主题' : '深色主题') + '</button>';
}

function copyText(text, okMsg) {
  function done() { toast(okMsg || '已复制', 'ok'); }
  if (navigator.clipboard && navigator.clipboard.writeText) {
    navigator.clipboard.writeText(text).then(done).catch(function () { fallback(); });
  } else { fallback(); }
  function fallback() {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.appendChild(ta);
    ta.select();
    try { document.execCommand('copy'); } catch (e) {}
    ta.remove();
    done();
  }
}

function openQr() {
  openModal('<h3>扫码访问</h3><div class="qr-wrap"><canvas id="qrCanvas" width="200" height="200" class="qr-canvas"></canvas>' +
    '<div class="qr-url">' + currentUrl() + '</div><div class="tiny muted">二维码仅作设计示意</div></div>' +
    '<div class="modal-actions"><button class="btn" data-action="close-modal">关闭</button><button class="btn primary" data-action="copy-url">复制地址</button></div>');
  drawQr();
}

document.addEventListener('click', function (e) {
  const menu = $('#headerMenu');
  if (menu && !e.target.closest('.menu-wrap')) menu.classList.add('hidden');
  const el = e.target.closest('[data-action]');
  if (!el) return;
  const action = el.getAttribute('data-action');
  if (action === 'nav') { setView(el.getAttribute('data-view')); return; }
  if (action === 'toggle-theme') {
    state.theme = state.theme === 'dark' ? 'light' : 'dark';
    applyTheme();
    renderDemoBar();
    render();
    return;
  }
  if (action === 'toggle-menu') { const m = $('#headerMenu'); if (m) m.classList.toggle('hidden'); return; }
  if (action === 'doctor') { renderDemoBar(); openDoctor(); return; }
  if (action === 'close-doctor') { closeDoctor(); return; }
  if (action === 'close-modal') { closeModal(); return; }
  if (action === 'copy-url') { copyText(state.role === 'judge' ? state.judgeConn.server : currentUrl(), state.role === 'judge' ? '主控端地址已复制' : '内网地址已复制'); return; }
  if (action === 'qr') { openQr(); return; }
  if (action === 'open-site') { toast('将在系统浏览器打开 ' + (state.role === 'judge' ? state.judgeConn.server : currentUrl()), 'info'); return; }
  if (action === 'select-role') { state.role = el.getAttribute('data-role'); state.wizardStep = 1; state.wizardStarted = false; state.wizardDone = false; renderWizard(); return; }
  if (action === 'add-judge') { const loc = el.getAttribute('data-loc'); if (loc) state.judgeLocation = loc; openAddJudge(); return; }
  if (action === 'judge-location') {
    state.judgeLocation = el.getAttribute('data-loc');
    const addr = $('#newJudgeAddress');
    if (addr) addr.value = state.judgeLocation === 'local' ? 'http://127.0.0.1:8080' : state.serverUrl;
    Array.from(document.querySelectorAll('.seg [data-action="judge-location"]')).forEach(function (b) {
      b.classList.toggle('selected', b.getAttribute('data-loc') === state.judgeLocation);
    });
    const note = $('#addJudgeNote');
    if (note) note.textContent = state.judgeLocation === 'local' ? '添加后会立即在本机启动 judge 容器。' : '远程判题机在另一台电脑选择“判题机”，填写同样三项。';
    return;
  }
  if (action === 'add-judge-confirm') {
    const nameEl = $('#newJudgeName'); const addrEl = $('#newJudgeAddress'); const tokenEl = $('#newJudgeToken');
    const name = nameEl ? nameEl.value.trim() : '';
    const addr = addrEl ? addrEl.value.trim() : '';
    const token = tokenEl ? tokenEl.value.trim() : '';
    if (!name || !addr || !token) { toast('请填写名称、API 地址和令牌', 'err'); return; }
    state.addJudgeName = name;
    if (state.role === 'judge') {
      state.judgeConn = { status: 'connected', server: addr, name: name, version: SERVER_VERSION, instances: state.judgeConn.instances, concurrency: state.judgeConn.concurrency, last: '刚刚' };
      state.joinCode = token;
      closeModal(); toast('判题机已添加并连接', 'ok'); render(); return;
    }
    if (state.judgeLocation === 'local') {
      state.localJudges.push({ id: 'judge-' + Date.now(), name: name, status: 'running', instances: 1, concurrency: state.scale.concurrency || 4, version: SERVER_VERSION, uptime: '00:00:00', tokenSet: true });
      closeModal(); toast('本机判题机已添加并启动', 'ok'); render(); return;
    }
    state.accessInfo = { name: name, address: addr, token: token };
    state.remoteJudges.push({ id: 'r' + Date.now(), name: name, host: addr.replace(/^https?:\/\//, '').replace(/\/$/, ''), status: 'pending', concurrency: 0, version: '—', last: '等待接入', node: 'judge-' + Math.random().toString(36).slice(2, 6) });
    render(); openAccessInfo(); return;
  }
  if (action === 'toggle-new-token') { const input = $('#newJudgeToken'); if (input) input.type = input.type === 'password' ? 'text' : 'password'; return; }
  if (action === 'copy-access-info') { const a = state.accessInfo; if (a) copyText('HGOJ Deploy 判题机接入信息\n名称: ' + a.name + '\nAPI 地址: ' + a.address + '\n令牌: ' + a.token, '接入信息已复制'); return; }
  if (action === 'open-token-admin') { window.open(state.serverUrl + '/admin/judges', '_blank'); toast('已打开 HGOJ 后台判题令牌页', 'info'); return; }
  if (action === 'admin-login') { state.adminSession = true; toast('已用保存的账号登录 HGOJ 管理员 API', 'ok'); render(); return; }
  if (action === 'admin-test') { toast('admin API 正常：3 个节点 / 3 个令牌', 'ok'); return; }
  if (action === 'generate-token') {
    if (!state.adminSession) { toast('请先在设置中登录 HGOJ 管理员', 'err'); return; }
    const target = el.getAttribute('data-target') || 'newJudgeToken';
    const input = $('#' + target);
    if (!input) return;
    el.disabled = true;
    const old = el.textContent;
    el.textContent = '生成中…';
    setTimeout(function () {
      input.value = 'HGOJ-TOKEN-' + Math.random().toString(36).slice(2, 6).toUpperCase() + '-' + Math.random().toString(36).slice(2, 6).toUpperCase();
      input.type = 'text';
      el.disabled = false;
      el.textContent = old;
      toast('已通过 admin API 创建令牌', 'ok');
    }, 900);
    return;
  }
  if (action === 'change-local-token') { openChangeLocalToken(); return; }
  if (action === 'save-local-token') { const input = $('#localToken'); if (!input || !input.value.trim()) { toast('请粘贴令牌', 'err'); return; } closeModal(); toast('本机判题令牌已更新，判题容器将重启', 'ok'); render(); return; }
  if (action === 'copy-join') { copyText(state.joinCode, '令牌已复制'); return; }
  if (action === 'copy-server') { copyText(state.serverUrl, '主控端地址已复制'); return; }
  if (action === 'toggle-join-code') { const input = $('#judgeCode') || $('input[data-wizard="joinCode"]'); if (input) input.type = input.type === 'password' ? 'text' : 'password'; return; }
  if (action === 'remove-local-judge') {
    const id = el.getAttribute('data-id');
    openModal('<h3>移除本机判题机</h3><p>将停止并移除这台本机判题容器；不会撤销 HGOJ 后台的令牌。</p><div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn danger" data-action="confirm-remove-local" data-id="' + id + '">移除</button></div>');
    return;
  }
  if (action === 'confirm-remove-local') {
    const id = el.getAttribute('data-id');
    state.localJudges = state.localJudges.filter(function (j) { return j.id !== id; });
    closeModal(); toast('本机判题机已移除', 'ok'); render(); return;
  }
  if (action === 'remote-detail') { openRemoteDetail(el.getAttribute('data-id')); return; }
  if (action === 'remote-remove') { const id = el.getAttribute('data-id'); openModal('<h3>移除判题机</h3><p>将通过 admin API 撤销该判题机的令牌并断开连接；正在判题的提交会重新排队。</p><div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn danger" data-action="confirm-remote-remove" data-id="' + id + '">移除</button></div>'); return; }
  if (action === 'confirm-remote-remove') { const id = el.getAttribute('data-id'); state.remoteJudges = state.remoteJudges.filter(function (r) { return r.id !== id; }); closeModal(); toast('已通过 admin API 撤销令牌并断开', 'ok'); render(); return; }
  if (action === 'reconnect') { if (state.role !== 'judge') { toast('仅判题机模式需要连接主控端', 'info'); return; } state.judgeConn.status = 'connecting'; render(); setTimeout(function () { state.judgeConn.status = 'connected'; state.judgeConn.last = '刚刚'; toast('已连接主控端', 'ok'); render(); }, 1200); return; }
  if (action === 'test-connection') { toast('连接正常：主控端可达（演示）', 'ok'); return; }
  if (action === 'save-judge') { const srv = $('#judgeServer'); const nm = $('#judgeName'); const code = $('#judgeCode'); if (srv) state.judgeConn.server = srv.value.trim(); if (nm) state.judgeConn.name = nm.value.trim(); if (code) state.joinCode = code.value; state.judgeConn.status = 'connecting'; render(); setTimeout(function () { state.judgeConn.status = 'connected'; state.judgeConn.last = '刚刚'; toast('判题机配置已保存并重新连接', 'ok'); render(); }, 1000); return; }
  if (action === 'leave-server') { openLeaveJudge(); return; }
  if (action === 'do-leave-judge') { state.judgeConn.status = 'disconnected'; closeModal(); setView('overview'); toast('已离开比赛系统', 'ok'); return; }
  if (action === 'stop') {
    openModal('<h3>停止比赛系统</h3><p>停止后学生将无法访问，正在判题的提交会中断并重新排队。数据不会丢失。</p>' +
      '<div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn danger" data-action="confirm-stop">停止服务</button></div>');
    return;
  }
  if (action === 'confirm-stop') { closeModal(); stopStack(false); return; }
  if (action === 'start') { startStack(); return; }
  if (action === 'restart') {
    openModal('<h3>重启全部服务</h3><p>重启会短暂中断访问，正在判题的提交会重新排队。</p><div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn primary" data-action="confirm-restart">确认重启</button></div>');
    return;
  }
  if (action === 'confirm-restart') { closeModal(); showTask('正在重启服务', ['停止判题机', '重启 API', '启动判题机', '健康检查'], function () { state.running = true; state.degraded = false; state.uptimeStart = Date.now(); addEvent('全部服务已重启'); toast('服务已重启', 'ok'); render(); }); return; }
  if (action === 'backup') {
    showTask('正在创建备份', ['导出数据库', '打包题目数据', '写入备份文件'], function () {
      const d = new Date();
      const time = d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0') + ' ' + String(d.getHours()).padStart(2, '0') + ':' + String(d.getMinutes()).padStart(2, '0');
      state.backups.unshift({ id: 'b' + Date.now(), time: time, version: 'v3.16.1', size: '129 MB', contents: '数据库 + 题目' });
      addEvent('已创建备份 ' + time);
      toast('备份已创建', 'ok');
      render();
    });
    return;
  }
  if (action === 'apply-scale') { confirmScale(state.scaleDraft); return; }
  if (action === 'apply-scale-modal') { confirmScale(state.scaleDraft); return; }
  if (action === 'confirm-scale') { runScale(); return; }
  if (action === 'finish-task') { const fn = state.taskDone; closeModal(); if (fn) fn(); return; }
  if (action === 'dismiss-tip') { state.tipDismissed = true; render(); return; }
  if (action === 'open-data-dir') { toast('已打开数据目录（演示）', 'info'); return; }
  if (action === 'open-backup-dir') { toast('已打开备份目录（演示）', 'info'); return; }
  if (action === 'open-workdir') { toast('已打开判题工作目录（演示）', 'info'); return; }
  if (action === 'firewall') { copyText('netsh advfirewall firewall add rule name="HGOJ Deploy" dir=in action=allow protocol=TCP localport=8080', '防火墙放行命令已复制'); return; }
  if (action === 'refresh') { render(); toast('状态已刷新', 'ok'); return; }
  if (action === 'restart-service') {
    const svc = el.getAttribute('data-svc');
    openModal('<h3>重启 ' + svc + '</h3><p>重启会短暂中断该服务；判题机重启时，正在判题的提交会重新排队。</p><div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn primary" data-action="confirm-service" data-svc="' + svc + '">确认重启</button></div>');
    return;
  }
  if (action === 'confirm-service') { const svc = el.getAttribute('data-svc'); closeModal(); showTask('正在重启 ' + svc, ['停止服务', '启动服务', '健康检查'], function () { addEvent('服务 ' + svc + ' 已重启'); toast(svc + ' 已重启', 'ok'); render(); }); return; }
  if (action === 'restart-all') { openModal('<h3>重启全部服务</h3><p>所有服务会依次重启，期间学生无法访问。</p><div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn primary" data-action="confirm-restart">确认重启</button></div>'); return; }
  if (action === 'open-logs') {
    const svc = el.getAttribute('data-svc');
    state.logSel = svc.indexOf('judge') === 0 ? 'judge' : svc;
    state.logJudge = svc.indexOf('judge') === 0 ? svc : 'all';
    state.follow = true;
    state.newLogs = 0;
    setView('logs');
    return;
  }
  if (action === 'log-sel') { state.logSel = el.getAttribute('data-svc'); state.logJudge = 'all'; state.follow = true; state.newLogs = 0; renderView(); renderLogsBody(); return; }
  if (action === 'export-logs') { toast('已导出到 …/logs/export-' + nowTime().replace(/:/g, '') + '.log', 'ok'); return; }
  if (action === 'clear-logs') { state.logs = []; state.newLogs = 0; renderLogsBody(); toast('日志视图已清空', 'info'); return; }
  if (action === 'jump-latest') { state.follow = true; state.newLogs = 0; renderLogsBody(); return; }
  if (action === 'restore') {
    const id = el.getAttribute('data-id');
    const b = state.backups.filter(function (x) { return x.id === id; })[0];
    openModal('<h3>恢复备份</h3><p>将把数据库与题目恢复到 <b>' + b.time + '</b> 的状态。当前数据会被覆盖，服务会先停止再启动。</p>' +
      '<div class="warn-box">恢复前建议先创建一次当前备份；此操作不可撤销。</div>' +
      '<div class="field"><label>输入 RESTORE 确认</label><input class="input mono" id="confirmInput" data-requires="RESTORE" placeholder="RESTORE"></div>' +
      '<div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn danger" id="confirmBtn" data-action="do-restore" disabled>恢复</button></div>');
    return;
  }
  if (action === 'do-restore') { closeModal(); showTask('正在恢复备份', ['停止服务', '恢复数据库', '恢复题目数据', '启动服务', '健康检查'], function () { state.running = true; addEvent('已从备份恢复'); toast('备份已恢复', 'ok'); render(); }); return; }
  if (action === 'delete-backup') {
    const id = el.getAttribute('data-id');
    openModal('<h3>删除备份</h3><p>只删除备份文件，不会影响当前数据。</p><div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn danger" data-action="confirm-delete" data-id="' + id + '">删除</button></div>');
    return;
  }
  if (action === 'confirm-delete') { const id = el.getAttribute('data-id'); state.backups = state.backups.filter(function (x) { return x.id !== id; }); closeModal(); toast('备份已删除', 'ok'); render(); return; }
  if (action === 'reset-data' || action === 'factory-reset') {
    const all = action === 'factory-reset';
    openModal('<h3>' + (all ? '恢复出厂设置' : '重置比赛数据') + '</h3><p>' + (all ? '将删除数据库、题目与配置，重新初始化。' : '将清空提交、比赛、题目，保留用户与设置。') + '此操作不可撤销，执行前会自动创建备份。</p>' +
      '<div class="field"><label>输入 RESET 确认</label><input class="input mono" id="confirmInput" data-requires="RESET" placeholder="RESET"></div>' +
      '<div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn danger" id="confirmBtn" data-action="do-reset" data-all="' + (all ? '1' : '') + '" disabled>确认重置</button></div>');
    return;
  }
  if (action === 'do-reset') { closeModal(); showTask('正在重置数据', ['创建自动备份', '清空数据', '重新初始化', '启动服务'], function () { state.running = true; addEvent('数据已重置'); toast('数据已重置', 'ok'); render(); }); return; }
  if (action === 'upgrade') { toast('Mockup：将打开离线包目录选择', 'info'); return; }
  if (action === 'rollback') { toast('Mockup：将回滚到上一版镜像', 'info'); return; }
  if (action === 'uninstall') { openModal('<h3>卸载 HGOJ Deploy</h3><p>将停止并删除容器、镜像与数据目录。此操作不可撤销。</p><div class="modal-actions"><button class="btn" data-action="close-modal">取消</button><button class="btn danger" data-action="confirm-uninstall">卸载</button></div>'); return; }
  if (action === 'confirm-uninstall') { closeModal(); toast('Mockup：卸载流程已取消', 'info'); return; }
  if (action === 'copy-diag') { copyText('HGOJ Deploy 0.1.0 · Docker 27.4.0 · 本机判题 ' + localMachines() + ' 台 / ' + localSlots() + ' 判题位', '诊断信息已复制'); return; }
  if (action === 'export-diag') { toast('诊断包已导出到 …/backups/diag-' + nowTime().replace(/:/g, '') + '.tar.gz', 'ok'); return; }
  if (action === 'open-wizard') { openWizard(); return; }
  if (action === 'close-wizard') { closeWizard(); return; }
  if (action === 'wizard-recheck') { toast('环境检查已通过', 'ok'); return; }
  if (action === 'wizard-next') { state.wizardStep = Math.min(3, state.wizardStep + 1); renderWizard(); if (state.wizardStep === 3) startWizardProgress(); return; }
  if (action === 'wizard-back') { state.wizardStep = Math.max(1, state.wizardStep - 1); state.wizardStarted = false; state.wizardDone = false; renderWizard(); return; }
  if (action === 'wizard-start') { state.wizardStep = 3; renderWizard(); startWizardProgress(); return; }
  if (action === 'wizard-finish') { finishWizard(); return; }
  if (action === 'wizard-view-logs') { toast('启动日志可在日志页查看', 'info'); return; }
  if (action === 'gen-pass') { state.wizard.adminPass = 'HgOJ-' + Math.random().toString(36).slice(2, 10) + '!'; renderWizard(); return; }
  if (action === 'copy-pass') { copyText(state.wizard.adminPass, '管理员密码已复制'); return; }
  if (action === 'close-window') { handleWindowClose(); return; }
  if (action === 'confirm-minimize') { closeModal(); minimizeToTray(); return; }
  if (action === 'minimize-window' || action === 'minimize-tray') { minimizeToTray(); return; }
  if (action === 'maximize-window') { $('#appWindow').classList.toggle('fullscreen'); return; }
  if (action === 'restore-window') { restoreWindow(); return; }
  if (action === 'quit-app') { closeModal(); toast('已退出 HGOJ Deploy（服务继续运行，演示保留窗口）', 'ok'); return; }
  if (action === 'stop-and-quit') { closeModal(); stopStack(true); return; }
  if (action === 'tray-site') { toast('将在系统浏览器打开 ' + currentUrl(), 'info'); return; }
  if (action === 'tray-stop') { hideTray(); stopStack(false); return; }
  if (action === 'tray-start') { hideTray(); startStack(); return; }
  if (action === 'tray-quit') { hideTray(); restoreWindow(); openQuitDialog(); return; }
});

document.addEventListener('change', function (e) {
  const wizJudge = e.target.closest('[data-wiz-judge]');
  if (wizJudge) {
    const k = wizJudge.getAttribute('data-wiz-judge');
    state.wizard[k] = +wizJudge.value;
    const slots = $('#wizardJudgeSlots');
    if (slots) slots.textContent = state.wizard.instances * state.wizard.judgeConcurrency;
    return;
  }
  const judgeField = e.target.closest('[data-judge]');
  if (judgeField) {
    const k = judgeField.getAttribute('data-judge');
    state.judgeConn[k] = +judgeField.value;
    const slots = $('#judgeSlots');
    if (slots) slots.textContent = state.judgeConn.instances * state.judgeConn.concurrency;
    return;
  }
  if (e.target.id === 'demoRole') { state.role = e.target.value; state.view = 'overview'; if (state.role === 'judge') state.judgeConn.status = 'connected'; render(); return; }
  const scale = e.target.closest('[data-scale]');
  if (scale) { updateScaleUI(scale.getAttribute('data-scope')); return; }
  if (e.target.id === 'logLevel') { state.logLevel = e.target.value; state.follow = true; state.newLogs = 0; renderLogsBody(); return; }
  if (e.target.id === 'logJudge') { state.logJudge = e.target.value; state.newLogs = 0; state.follow = true; renderLogsBody(); return; }
  if (e.target.id === 'followToggle') { state.follow = e.target.checked; state.newLogs = 0; renderLogsBody(); return; }
  if (e.target.id === 'demoState') {
    if (state.role === 'judge') { state.judgeConn.status = e.target.value === 'stopped' ? 'disconnected' : e.target.value === 'degraded' ? 'connecting' : 'connected'; render(); return; }
    const v = e.target.value;
    if (v === 'stopped') { state.running = false; state.degraded = false; }
    if (v === 'running') { state.running = true; state.degraded = false; state.scale.workers = 1; state.scale.concurrency = 4; state.scaleDraft = { workers: 1, concurrency: 4 }; seedLocalJudges(1, 4); }
    if (v === 'degraded') { state.running = true; state.degraded = true; state.scale.workers = 2; state.scaleDraft = { workers: 2, concurrency: state.scale.concurrency }; seedLocalJudges(2, state.scale.concurrency); }
    state.uptimeStart = Date.now() - ((2 * 3600 + 14 * 60 + 33) * 1000);
    render();
    return;
  }
});

document.addEventListener('input', function (e) {
  if (e.target.id === 'newJudgeName') { state.addJudgeName = e.target.value; return; }
  if (e.target.id === 'logSearch') { state.logQuery = e.target.value; state.follow = true; state.newLogs = 0; renderLogsBody(); return; }
  if (e.target.id === 'confirmInput') {
    const need = e.target.getAttribute('data-requires');
    const btn = $('#confirmBtn');
    if (btn) btn.disabled = e.target.value.trim() !== need;
    return;
  }
  const w = e.target.closest('[data-wizard]');
  if (w) {
    const key = w.getAttribute('data-wizard');
    state.wizard[key] = w.value;
  }
}, true);

document.addEventListener('scroll', function (e) {
  if (e.target && e.target.id === 'logBody') {
    const el = e.target;
    const near = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
    if (!near && state.follow) {
      state.follow = false;
      state.newLogs = 0;
      const cb = $('#followToggle');
      if (cb) cb.checked = false;
      const foot = $('#logFoot');
      if (foot) foot.innerHTML = '<span class="grow">上限 5000 行 · 已暂停（0 条新日志）</span><button data-action="jump-latest">跳到最新</button>';
    }
  }
}, true);

document.addEventListener('keydown', function (e) {
  if (e.key === 'Escape') {
    if (!$('#modalOverlay').classList.contains('hidden')) { closeModal(); return; }
    if (!$('#drawerOverlay').classList.contains('hidden')) { closeDoctor(); return; }
    if (!$('#wizardOverlay').classList.contains('hidden')) { closeWizard(); return; }
    hideTray();
  }
  if (e.ctrlKey && e.key >= '1' && e.key <= '5') {
    e.preventDefault();
    const idx = parseInt(e.key, 10) - 1;
    if (NAV[idx]) setView(NAV[idx].id);
  }
});

function updateFoot() {
  const foot = $('#logFoot');
  if (!foot) return;
  foot.innerHTML = '<span class="grow">上限 5000 行' + (state.follow ? ' · 实时跟随' : ' · 已暂停（' + state.newLogs + ' 条新日志）') + '</span><button data-action="jump-latest">' + (state.follow ? '已是最新' : '跳到最新') + '</button>';
}

function init() {
  seedLogs();
  applyTheme();
  renderDemoBar();
  const params = new URLSearchParams(location.search);
  if (params.get('role') === 'judge') state.role = 'judge';
  const qloc = params.get('loc');
  if (qloc === 'local' || qloc === 'remote') state.judgeLocation = qloc;
  const startView = params.get('view');
  if (startView && NAV.some(function (n) { return n.id === startView && n.roles.indexOf(state.role) >= 0; })) state.view = startView;
  if (state.role === 'judge' && (state.view === 'services' || state.view === 'backups')) state.view = 'overview';
  const qw = parseInt(params.get('workers'), 10);
  if (qw >= 1 && qw <= 8) { state.scale.workers = qw; state.scaleDraft.workers = qw; }
  if (qw > 1) { let k = 0; state.logs.forEach(function (l) { if (l.svc === 'judge-1') { k++; l.svc = 'judge-' + (1 + (k % qw)); } }); }
  const qc = parseInt(params.get('concurrency'), 10);
  if (qc >= 1 && qc <= 8) { state.scale.concurrency = qc; state.scaleDraft.concurrency = qc; }
  if (qw >= 1 || qc >= 1) seedLocalJudges(state.scale.workers, state.scale.concurrency);
  const qs = params.get('state');
  if (qs === 'stopped') { state.running = false; state.degraded = false; }
  if (qs === 'degraded') { state.running = true; state.degraded = true; state.scale.workers = Math.max(2, state.scale.workers); state.scaleDraft.workers = state.scale.workers; seedLocalJudges(state.scale.workers, state.scale.concurrency); addEvent('判题机 judge-2 未连接，已降级运行', 'warn'); }
  const qlog = params.get('log');
  if (qlog) state.logSel = qlog;
  if (state.view === 'settings') state.scaleDraft = { workers: state.scale.workers, concurrency: state.scale.concurrency };
  render();
  setInterval(function () {
    if (!state.running) return;
    const el = $('#uptime');
    if (el) el.textContent = fmtUptime(Date.now() - state.uptimeStart);
  }, 1000);
  setInterval(function () {
    if (!state.running) return;
    const s = LOG_SAMPLES[Math.floor(Math.random() * LOG_SAMPLES.length)];
    let svc = s[0];
    if (svc === 'judge-1' && localMachines() > 1) svc = state.localJudges[Math.floor(Math.random() * state.localJudges.length)].id;
    state.logs.push({ time: nowTime(), svc: svc, level: s[1], msg: s[2] });
    if (state.logs.length > 500) state.logs.shift();
    if (state.view === 'logs') {
      if (state.follow) renderLogsBody();
      else { state.newLogs++; updateFoot(); }
    } else {
      state.newLogs++;
    }
  }, 1800);
  try {
    const ro = new ResizeObserver(function (entries) {
      const width = entries[0].contentRect.width;
      $('#appWindow').classList.toggle('compact', width < 1120);
    });
    ro.observe($('#appWindow'));
  } catch (e) {}
  const wq = params.get('wizard');
  if (wq) {
    openWizard();
    if (wq === '2') { state.wizardStep = 2; renderWizard(); }
    if (wq === '3') { state.wizardStep = 3; renderWizard(); startWizardProgress(); }
  }
  if (params.get('doctor') === '1') openDoctor();
  if (params.get('qr') === '1') openQr();
  if (params.get('close') === '1') handleWindowClose();
  if (params.get('addjudge') === '1') openAddJudge();
  if (params.get('access') === '1') { state.accessInfo = { name: state.addJudgeName, address: state.serverUrl, token: state.joinCode }; openAccessInfo(); }
  if (params.get('pending') === '1') state.remoteJudges.push({ id: 'rp', name: '机房 6 号机', host: '10.20.30.44', status: 'pending', concurrency: 0, version: '—', last: '等待接入', node: 'judge-room6' });
  if (params.get('scroll') === 'bottom') setTimeout(function () { const v = $('.view.active'); if (v) v.scrollTop = v.scrollHeight; }, 150);
  if (params.get('minimized') === '1') minimizeToTray();
}

init();
