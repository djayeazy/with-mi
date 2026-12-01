// With Mi 手機端畫面（M2 CarPlay 模式，依 Wei 的線框「With Mi 線框」）。語法上限 ES2020。
//
// 原生 → 網頁：WithMi.onStatus(status)、WithMi.onMessage(msg)
//   msg：layout {scenes:[{id,name,slots:[大,小,小]}]}、scene {active, reason}、widget_data {widget, data}
// 網頁 → 原生：post({type:'scan'|'unpair'|'telemetry'|'widget_action'|'cast', ...})
// 版面在電腦端設定，手機上只能長按卡片換 Widget（D-25：Wei 2026-10-30 選 b），換完送回電腦存檔並同步到其他手機。
// 場景由電腦端自動切換，左右滑只是暫時手動覆寫。
// 沒有原生橋接（瀏覽器開發）或網址帶 ?demo 時用內建假資料（截圖、介面審查用）。
'use strict';

(function () {
  var $ = function (id) { return document.getElementById(id); };
  var native = (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.withmi) ||
    (window.WithMiAndroid ? { postMessage: function (m) { window.WithMiAndroid.postMessage(JSON.stringify(m)); } } : null);
  function post(msg) { if (native) native.postMessage(msg); }
  var DEMO = !native || /[?&]demo\b/.test(location.search);

  // ── 圖示（24×24 線條） ──
  var ICONS = {
    home: '<path d="M3 11l9-7 9 7v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>',
    grid: '<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
    cast: '<path d="M2 8V6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6"/><path d="M2 12a9 9 0 0 1 9 9"/><path d="M2 16a5 5 0 0 1 5 5"/>',
    clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
    weather: '<path d="M7 18h10a4 4 0 0 0 0-8 6 6 0 0 0-11.6 1.5A3.3 3.3 0 0 0 7 18z"/>',
    sysmon: '<rect x="6" y="6" width="12" height="12" rx="2"/><rect x="9.5" y="9.5" width="5" height="5"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>',
    media: '<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>',
    calendar: '<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M3 10h18M8 3v4M16 3v4"/>',
    stocks: '<path d="M3 20h18"/><path d="M4 16l5-5 4 3 7-8"/>',
    photos: '<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="2"/><path d="M21 16l-5-5-9 9"/>',
    back: '<path d="M15 18l-6-6 6-6"/>',
    prev: '<path d="M19 20L9 12l10-8z"/><path d="M5 19V5"/>',
    next: '<path d="M5 4l10 8-10 8z"/><path d="M19 5v14"/>',
    play: '<path d="M7 4l13 8-13 8z"/>',
    pause: '<path d="M9 5v14"/><path d="M15 5v14"/>'
  };
  function icon(n) { return '<svg class="i" viewBox="0 0 24 24" aria-hidden="true">' + ICONS[n] + '</svg>'; }
  function esc(s) { return String(s == null ? '' : s).replace(/[&<>"]/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]; }); }
  function pad(n) { return n < 10 ? '0' + n : '' + n; }
  function hhmm(d) { return pad(d.getHours()) + ':' + pad(d.getMinutes()); }
  function mmss(s) { s = Math.max(0, Math.floor(s)); return pad(Math.floor(s / 60)) + ':' + pad(s % 60); }
  var WEEK = '日一二三四五六';
  function dateText(d) { return (d.getMonth() + 1) + ' 月 ' + d.getDate() + ' 日 週' + WEEK[d.getDay()]; }
  function num(v, d) { return v == null || isNaN(v) ? '—' : Number(v).toFixed(d); }
  function rate(n) { return n >= 1e6 ? num(n / 1e6, 1) + ' MB/s' : num(n / 1e3, 0) + ' KB/s'; }
  function minsUntil(t) { return Math.round((t - Date.now()) / 6e4); }

  // ── 卡片組件：標題、1 個主值、最多 2 個副值 ──
  function small(c) {
    return '<span class="t">' + c.t + '</span><span class="m">' + c.m + '</span>' +
      '<div class="subs">' + (c.s1 ? '<span class="s1">' + c.s1 + '</span>' : '') + (c.s2 ? '<span class="s2">' + c.s2 + '</span>' : '') + '</div>';
  }
  function bigValue(c) {
    return '<div class="top">' + (c.badge ? '<span class="badge"><i></i>' + c.badge + '</span>' : '<span class="t">' + c.t + '</span>') +
      (c.r ? '<span class="r">' + c.r + '</span>' : '') + '</div>' +
      '<div class="subs" style="gap:6px"><span class="m">' + c.m + '</span>' + (c.s1 ? '<span class="s1">' + c.s1 + '</span>' : '') + '</div>' +
      (c.extra || '') + (c.s2 ? '<span class="s2">' + c.s2 + '</span>' : '');
  }
  function listHtml(rows, empty) {
    if (!rows.length) return '<div class="list"><div class="li"><span class="l" style="color:var(--dim)">' + esc(empty) + '</span></div></div>';
    return '<div class="list">' + rows.map(function (r) {
      return '<div class="li"><span class="l">' + esc(r.l) + '</span>' + (r.v != null ? '<span class="v">' + esc(r.v) + '</span>' : '') +
        (r.x != null ? '<span class="x">' + esc(r.x) + '</span>' : '') + '</div>';
    }).join('') + '</div>';
  }
  function spark(hist) {
    if (!hist || hist.length < 2) return '';
    var n = hist.length, pts = hist.map(function (v, i) { return Math.round(i / (n - 1) * 400) + ',' + Math.round(52 - v / 100 * 48); }).join(' ');
    return '<svg class="spark" viewBox="0 0 400 56" preserveAspectRatio="none" role="img" aria-label="近 5 分鐘 CPU 趨勢">' +
      '<line x1="0" y1="18" x2="400" y2="18" stroke="#3a3a3a" stroke-dasharray="4 4"/>' +
      '<polyline points="' + pts + '" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linejoin="round"/></svg>';
  }
  function playBtn(playing, cls) {
    return '<button class="cb main ' + (cls || '') + '" data-act="toggle" aria-label="' + (playing ? '暫停' : '播放') + '">' + icon(playing ? 'pause' : 'play') + '</button>';
  }

  // ── Widget：size = 'small' | 'big' | 'detail'。回傳 {cls, html}；d 為最近一次 widget_data 的 data ──
  var CPU_WARN = 70;
  var GIB = 1073741824; // 記憶體用 1024 進位，16 GB 才不會顯示成 17
  var WIDGETS = {
    clock: { name: '時鐘', render: function (d, size) {
      var n = new Date();
      if (size === 'small') return { html: small({ t: '時間', m: hhmm(n), s1: dateText(n) }) };
      return { html: bigValue({ t: '時間', m: hhmm(n), s1: dateText(n) }) };
    } },
    weather: { name: '天氣', render: function (d, size) {
      var t = '天氣' + (d && d.location ? ' · ' + esc(d.location) : '');
      if (!d || d.error) return { html: small({ t: t, m: '—', s1: d ? esc(d.error) : '等待電腦端資料', s2: '資料來源：中央氣象署' }) };
      var s1 = esc(d.desc || '') + (d.pop != null ? ' · 降雨 ' + d.pop + '%' : '');
      if (size === 'small') return { html: small({ t: t, m: num(d.temp, 0) + '°', s1: s1, s2: '資料來源：中央氣象署' }) };
      return { html: bigValue({ t: t, m: num(d.temp, 0) + '°', s1: s1, s2: '今日 ' + num(d.low, 0) + '°～' + num(d.high, 0) + '° · 資料來源：中央氣象署' }) };
    } },
    sysmon: { name: '系統監控', render: function (d, size) {
      if (!d) return { html: small({ t: 'CPU', m: '—', s1: '等待電腦端資料' }) };
      var warn = d.cpu >= CPU_WARN;
      var gpu = d.gpu == null ? 'N/A' : num(d.gpu, 0) + '%';
      var temp = d.temp == null ? 'N/A' : num(d.temp, 0) + ' °C';
      if (size === 'small') return { cls: warn ? 'warn hot' : '', html: small({ t: 'CPU', m: num(d.cpu, 0) + '<small>%</small>', s1: 'GPU ' + gpu, s2: temp }) };
      if (size === 'big') return { cls: warn ? 'warn hot' : '', html: bigValue({ t: 'CPU 使用率', r: warn ? '<span style="color:var(--warn);font-size:13px;font-weight:500">高負載</span>' : '',
        m: num(d.cpu, 0) + '<small>%</small>', extra: spark(cpuHist) + '<div class="pair"><span>GPU <b>' + gpu + '</b></span><span>溫度 <b>' + temp + '</b></span></div>' }) };
      function cell(t, m, unit, side) {
        return '<div class="card cell"><div><span class="t">' + t + '</span><div class="m">' + m + '<small>' + unit + '</small></div></div><span class="side">' + side + '</span></div>';
      }
      return { raw: true, html: '<div class="cells">' +
        cell('CPU', num(d.cpu, 0), '%', (d.cores ? d.cores + ' 核 · ' : '') + temp) +
        cell('GPU', d.gpu == null ? 'N/A' : num(d.gpu, 0), d.gpu == null ? '' : '%', (d.gpuTemp == null ? 'N/A' : num(d.gpuTemp, 0) + ' °C') + (d.gpuWatts != null ? ' · ' + num(d.gpuWatts, 1) + ' W' : '')) +
        cell('記憶體', num(d.ramUsed / GIB, 1), ' GB', '共 ' + num(d.ramTotal / GIB, 0) + ' GB') +
        cell('網路', '↓ ' + num((d.netRx || 0) / 1e6, 1), ' MB/s', '↑ ' + rate(d.netTx || 0)) + '</div>' };
    } },
    media: { name: '媒體控制', render: function (d, size) {
      d = d || {};
      var track = esc(d.title || '沒有播放'), artist = esc(d.artist || '');
      if (size === 'small') return { html: '<span class="t">正在播放</span><div class="row-play"><div class="subs"><span class="track">' + track + '</span><span class="s2">' + artist + '</span></div>' + playBtn(d.playing) + '</div>' };
      var frac = d.duration ? Math.min(1, (d.position || 0) / d.duration) : 0;
      return { cls: 'media', html: '<div class="art' + (d.art ? '' : ' empty') + '"' + (d.art ? ' style="background-image:url(' + esc(d.art) + ')"' : '') + '>' + (d.art ? '' : '專輯封面') + '</div>' +
        '<div class="minfo"><div class="subs" style="gap:4px"><span class="t">正在播放' + (d.app ? ' · ' + esc(d.app) : '') + '</span><span class="track">' + track + '</span><span style="font-size:15px;color:var(--fg-3)">' + artist + '</span></div>' +
        '<div><div class="bar"><i style="transform:scaleX(' + frac + ')"></i></div><div class="times num"><span>' + mmss(d.position || 0) + '</span><span>' + mmss(d.duration || 0) + '</span></div></div>' +
        '<div class="ctrls"><button class="cb" data-act="prev" aria-label="上一首">' + icon('prev') + '</button>' + playBtn(d.playing) +
        '<button class="cb" data-act="next" aria-label="下一首">' + icon('next') + '</button></div></div>' };
    } },
    calendar: { name: '行事曆', render: function (d, size) {
      var ev = upcoming(d);
      var e = ev[0];
      if (size === 'small') {
        if (!e) return { html: small({ t: '下一個會議', m: '—', s1: d ? (d.error || '今天沒有行程') : '等待電腦端資料' }) };
        var m = minsUntil(e.start);
        return { html: small({ t: '下一個會議', m: e.allDay ? '整天' : hhmm(new Date(e.start)), s1: esc(e.title),
          s2: m <= 0 ? '進行中' : m < 60 ? '還有 ' + m + ' 分鐘' : dateText(new Date(e.start)) }) };
      }
      if (e && soon(e)) {
        return { cls: 'warn', html: bigValue({ badge: '即將開始', m: mmss((e.start - Date.now()) / 1000), s1: esc(e.title),
          s2: hhmm(new Date(e.start)) + (e.end ? '–' + hhmm(new Date(e.end)) : '') + (e.location ? ' · ' + esc(e.location) : '') }) };
      }
      return { cls: 'listcard', html: '<span class="t">行事曆</span>' + listHtml(ev.slice(0, size === 'detail' ? 8 : 5).map(function (x) {
        var s = new Date(x.start), today = s.toDateString() === new Date().toDateString();
        return { l: x.title, x: x.allDay ? (today ? '整天' : (s.getMonth() + 1) + '/' + s.getDate()) : (today ? '' : (s.getMonth() + 1) + '/' + s.getDate() + ' ') + hhmm(s) };
      }), d ? (d.error || '今天之後沒有行程') : '等待電腦端資料') };
    } },
    stocks: { name: '台股', render: function (d, size) {
      var ix = d && d.index;
      var s2 = !d ? '等待電腦端資料' : d.error ? esc(d.error) : d.session === 'pre' ? '尚未開盤' : d.marketOpen ? '盤中' : '已收盤';
      function chg(x) { return (x.change > 0 ? '+' : '') + num(x.change, 2) + ' · ' + (x.changePct > 0 ? '+' : '') + num(x.changePct, 2) + '%'; }
      if (size === 'small') return { html: small({ t: '台股 · 加權指數', m: ix ? num(ix.value, 0) : '—', s1: ix ? chg(ix) : '', s2: s2 }) };
      var rows = ((d && d.quotes) || []).map(function (q) { return { l: q.name || q.code, v: num(q.price, 2), x: (q.changePct > 0 ? '+' : '') + num(q.changePct, 2) + '%' }; });
      if (ix) rows.unshift({ l: '加權指數', v: num(ix.value, 0), x: (ix.changePct > 0 ? '+' : '') + num(ix.changePct, 2) + '%' });
      return { cls: 'listcard', html: '<div class="top"><span class="t">台股</span><span class="r">' + s2 + '</span></div>' + listHtml(rows.slice(0, size === 'detail' ? 8 : 5), d ? '沒有自選股' : '等待電腦端資料') };
    } },
    photos: { name: '相簿', render: function (d) {
      return { cls: 'photo', html: '<div class="img"' + (d && d.src ? ' style="background-image:url(' + esc(d.src) + ')"' : '') + '></div><span class="t">相簿</span>' };
    } },
    cast: { name: '視窗投射', render: function (d, size) {
      var t = '投射' + (d && d.window ? ' · ' + esc(d.window) : '');
      return { cls: 'cast', html: '<div class="top"><span class="t">' + t + '</span>' + (size !== 'small' && d && d.fmt ? '<span class="r num">' + esc(d.fmt) + '</span>' : '') + '</div>' +
        (size === 'small' ? '<div class="screen">暫時縮小</div>' : '<div class="screen" data-cast><span class="cmsg">' + esc(castText()) + '</span></div>') };
    } }
  };
  var ORDER = ['clock', 'weather', 'sysmon', 'media', 'calendar', 'stocks', 'photos', 'cast'];
  var GRID_ICON = { clock: 'clock', weather: 'weather', sysmon: 'sysmon', media: 'media', calendar: 'calendar', stocks: 'stocks', photos: 'photos', cast: 'cast' };

  function upcoming(d) {
    var now = Date.now();
    return ((d && d.events) || []).filter(function (e) { return (e.end || e.start + 36e5) > now; })
      .sort(function (a, b) { return a.start - b.start; });
  }
  function soon(e) { var m = (e.start - Date.now()) / 6e4; return !e.allDay && m > 0 && m <= 10; }

  // ── 狀態 ──
  var DEFAULT_LAYOUT = { scenes: [
    { id: 'work', name: '工作', slots: ['cast', 'calendar', 'sysmon'] },
    { id: 'leisure', name: '休閒', slots: ['media', 'weather', 'stocks'] },
    { id: 'compute', name: '運算', slots: ['sysmon', 'media', 'clock'] },
    { id: 'photos', name: '相簿', slots: ['photos', 'clock', 'weather'] }
  ] };
  function load(k, def) { try { var v = JSON.parse(localStorage.getItem(k)); return v || def; } catch (e) { return def; } }
  function save(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch (e) { /* 私密模式等情況，忽略 */ } }
  var layout = validLayout(load('withmi.layout', null)) || DEFAULT_LAYOUT;
  var data = {};
  var cpuHist = [];                 // 近 5 分鐘 CPU（運算場景大卡的趨勢線）
  var scene = 0;
  var auto = { active: null, reason: '' };   // 電腦端指定的場景
  var manualUntil = 0;              // 左右滑手動覆寫的期限
  var view = 'dash';                // dash | grid | detail
  var detailId = null;
  var nightWakeUntil = 0;
  var last = {};

  function validLayout(l) {
    if (!l || !l.scenes || !l.scenes.length) return null;
    for (var i = 0; i < l.scenes.length; i++) {
      var s = l.scenes[i];
      if (!s.id || !s.slots || s.slots.length !== 3) return null;
      for (var j = 0; j < 3; j++) if (!WIDGETS[s.slots[j]]) return null;
    }
    return l;
  }

  // 事件升級：會議前 10 分鐘，行事曆升為大卡，原本的大卡暫時縮到第一個小卡位置
  function effectiveSlots(s) {
    var slots = s.slots.slice();
    var e = upcoming(data.calendar)[0];
    if (e && soon(e) && slots[0] !== 'calendar') {
      var i = slots.indexOf('calendar');
      if (i > 0) slots.splice(i, 1); else slots.pop();
      slots = ['calendar', slots[0], slots[1]];
    }
    return slots;
  }

  // ── 繪製 ──
  function card(id, size) {
    var el = document.createElement('div');
    el.dataset.w = id;
    el.dataset.size = size;
    fill(el);
    return el;
  }
  function fill(el) {
    var r = WIDGETS[el.dataset.w].render(data[el.dataset.w], el.dataset.size);
    if (r.raw) { el.className = 'raw'; el.style.display = 'flex'; el.style.flex = '1'; el.innerHTML = r.html; return; }
    el.className = 'card ' + (el.dataset.size === 'small' ? '' : 'big ') + (r.cls || '');
    el.innerHTML = r.html;
  }
  function refresh(id) {
    var els = document.querySelectorAll('[data-w="' + id + '"]');
    for (var i = 0; i < els.length; i++) fill(els[i]);
  }

  var sceneKey = '';
  function renderScenes(force) {
    var key = JSON.stringify(layout.scenes.map(effectiveSlots));
    if (key === sceneKey && !force) return;
    sceneKey = key;
    var t = $('track');
    t.innerHTML = '';
    layout.scenes.forEach(function (s, i) {
      var el = document.createElement('div');
      el.className = 'scene';
      el.dataset.scene = i;
      var eff = effectiveSlots(s);
      // 事件升級中的卡片位置跟設定不同，這時不給長按換（避免換到錯的格子）
      var editable = eff.join() === s.slots.join();
      eff.forEach(function (id, j) {
        var c = card(id, j === 0 ? 'big' : 'small');
        if (editable) c.dataset.slot = j;
        el.appendChild(c);
      });
      t.appendChild(el);
    });
    goScene(scene, false);
  }
  function goScene(i, anim) {
    scene = Math.max(0, Math.min(layout.scenes.length - 1, i));
    var t = $('track');
    t.classList.toggle('anim', anim !== false);
    t.style.transform = 'translateX(' + (-scene * 100) + '%)';
    $('pager').innerHTML = layout.scenes.map(function (_, k) { return '<i class="' + (k === scene ? 'on' : '') + '"></i>'; }).join('');
    $('pager').setAttribute('aria-label', '場景 ' + (scene + 1) + ' / ' + layout.scenes.length);
    header();
    if (anim !== false) navMark(300);
  }
  function header() {
    var s = layout.scenes[scene];
    $('scene-name').textContent = s.name;
    var e = upcoming(data.calendar)[0];
    var why = Date.now() < manualUntil ? '手動切換' : (s.id === auto.active ? auto.reason : '');
    if (e && soon(e)) why = '會議前 10 分鐘 · 行事曆自動升為大卡';
    $('scene-why').textContent = why;
  }

  // 電腦端切換場景；手動覆寫期間（10 分鐘）不跟
  function applyAuto() {
    if (Date.now() < manualUntil || !auto.active) return;
    for (var i = 0; i < layout.scenes.length; i++) if (layout.scenes[i].id === auto.active) { if (i !== scene) goScene(i); return; }
  }

  // ── 畫面切換：Dashboard ↔ 格狀頁 ↔ 全螢幕詳情 ──
  function setView(v, id) {
    view = v;
    $('dash').hidden = v !== 'dash';
    $('grid').hidden = v !== 'grid';
    $('nav-dash').classList.toggle('on', v === 'dash');
    $('nav-grid').classList.toggle('on', v === 'grid');
    $('nav-cast').classList.toggle('on', v === 'detail' && id === 'cast');
    if (v === 'detail') {
      detailId = id;
      $('detail-title').textContent = WIDGETS[id].name;
      $('detail-sub').textContent = detailSub(id);
      $('detail-body').innerHTML = '';
      $('detail-body').appendChild(card(id, 'detail'));
      $('detail').hidden = false;
      requestAnimationFrame(function () { $('detail').classList.add('show'); });
    } else {
      detailId = null;
      $('detail').classList.remove('show');
      $('detail').hidden = true;
    }
    navMark(260);
  }
  function detailSub(id) {
    var d = data[id];
    if (id === 'sysmon') return (d && d.host ? d.host + ' · ' : '') + '每秒更新';
    if (id === 'weather') return '資料來源：中央氣象署';
    if (id === 'stocks') return '資料來源：臺灣證券交易所';
    return '';
  }

  // ── 長按卡片：換 Widget（D-25 b）。只換這一格，送回電腦存檔 ──
  var pickTarget = null, pickOpenedAt = 0;
  function openPicker(sceneIdx, slot) {
    pickTarget = { scene: sceneIdx, slot: slot };
    pickOpenedAt = Date.now();
    var cur = layout.scenes[sceneIdx].slots[slot];
    $('picker-title').textContent = layout.scenes[sceneIdx].name + ' · ' + (slot === 0 ? '大卡' : '小卡 ' + slot) + ' 換成：';
    $('picker-list').innerHTML = ORDER.map(function (id) {
      return '<button class="tile' + (id === cur ? ' cur' : '') + '" data-pick="' + id + '">' + icon(GRID_ICON[id]) + '<span>' + esc(WIDGETS[id].name) + '</span></button>';
    }).join('');
    $('picker').hidden = false;
  }
  function pick(id) {
    var t = pickTarget;
    $('picker').hidden = true;
    pickTarget = null;
    if (!t || !id || layout.scenes[t.scene].slots[t.slot] === id) return;
    var sc = layout.scenes[t.scene];
    sc.slots[t.slot] = id;
    save('withmi.layout', layout);
    renderScenes(true);
    post({ type: 'widget_action', widget: 'layout', action: 'set_slot', args: { scene: sc.id, slot: t.slot, widget: id } });
  }

  // ── 手勢：點卡片＝全螢幕詳情、長按＝換 Widget、左右滑＝切場景（手動覆寫） ──
  (function gestures() {
    var st = $('stage'), t = $('track');
    var x0 = 0, y0 = 0, dx = 0, drag = false, down = false, pressEl = null, lp = null, longFired = false;
    st.addEventListener('pointerdown', function (e) {
      down = true; drag = false; longFired = false; dx = 0; x0 = e.clientX; y0 = e.clientY;
      var c = e.target.closest('.card');
      if (c && !e.target.closest('.cb')) {
        pressEl = c; c.classList.add('press');
        clearTimeout(lp);
        if (c.dataset.slot != null) lp = setTimeout(function () {
          longFired = true;
          c.classList.remove('press');
          openPicker(+c.parentNode.dataset.scene, +c.dataset.slot);
        }, 600);
      }
    });
    st.addEventListener('pointermove', function (e) {
      if (!down) return;
      dx = e.clientX - x0;
      if (!drag && Math.abs(dx) > 12 && Math.abs(dx) > Math.abs(e.clientY - y0)) {
        drag = true; t.classList.remove('anim'); clearTimeout(lp);
        if (pressEl) { pressEl.classList.remove('press'); pressEl = null; }
      }
      if (drag) {
        var edge = (scene === 0 && dx > 0) || (scene === layout.scenes.length - 1 && dx < 0) ? 0.3 : 1; // 邊界阻尼
        t.style.transform = 'translateX(' + (-scene * st.clientWidth + dx * edge) + 'px)';
        navMark(100);
      }
    });
    function end(e) {
      if (!down) return;
      down = false;
      clearTimeout(lp);
      if (longFired) {
        // 長按已開選單，放開手指不算點擊
      } else if (drag) {
        var w = st.clientWidth, to = scene + (dx < -w * 0.18 ? 1 : dx > w * 0.18 ? -1 : 0);
        if (to !== scene) manualUntil = Date.now() + 10 * 6e4;
        goScene(to);
      } else if (e.type === 'pointerup') {
        var b = e.target.closest('.cb');
        if (b) mediaAction(b.dataset.act);
        else if (pressEl && pressEl === e.target.closest('.card')) setView('detail', pressEl.dataset.w);
      }
      if (pressEl) pressEl.classList.remove('press');
      pressEl = null;
    }
    st.addEventListener('pointerup', end);
    st.addEventListener('pointercancel', end);
    st.addEventListener('contextmenu', function (e) { e.preventDefault(); });
  })();

  function mediaAction(act) {
    if (!act) return;
    post({ type: 'widget_action', widget: 'media', action: act });
    if (DEMO && act === 'toggle') { data.media.playing = !data.media.playing; refresh('media'); }
  }

  $('nav-dash').innerHTML = icon('home');
  $('nav-grid').innerHTML = icon('grid');
  $('nav-cast').innerHTML = icon('cast');
  $('back').innerHTML = icon('back');
  $('tiles').innerHTML = ORDER.map(function (id) {
    return '<button class="tile" data-open="' + id + '">' + icon(GRID_ICON[id]) + '<span>' + esc(WIDGETS[id].name) + '</span></button>';
  }).join('');
  $('nav-dash').addEventListener('click', function () { setView('dash'); });
  $('nav-grid').addEventListener('click', function () { setView('grid'); });
  $('nav-cast').addEventListener('click', function () { setView('detail', 'cast'); });
  $('back').addEventListener('click', function () { setView('dash'); });
  document.addEventListener('click', function (e) {
    var o = e.target.closest('[data-open]');
    if (o) return setView('detail', o.dataset.open);
    var b = e.target.closest('#detail .cb');
    if (b) return mediaAction(b.dataset.act);
    var p = e.target.closest('[data-pick]');
    // 長按放開的那一下會落在剛彈出的選單上，不能當成選擇
    if (p && Date.now() - pickOpenedAt > 400) return pick(p.dataset.pick);
  });
  $('picker-cancel').addEventListener('click', function () { pick(null); });
  $('picker').addEventListener('click', function (e) { if (e.target === $('picker')) pick(null); });

  // ── 連線狀態 ──
  var STATE_TEXT = {
    idle: '準備中', offline: '沒有網路', connecting: '連線中', connected: '已連線',
    waiting: '重試中', discovering: '尋找電腦', stopped: '已停止', pairing: '配對中'
  };
  var GUIDES = {
    no_network: { title: '手機沒有連上網路', steps: ['確認手機已連上與電腦相同的 Wi-Fi'] },
    unreachable: { title: '找不到電腦', steps: [
      '確認電腦已開機，而且 With Mi 正在執行',
      '確認手機與電腦連在同一個 Wi-Fi',
      '到「設定 → With Mi」確認「本機網路」已開啟'
    ] },
    ap_isolation: { title: '這個 Wi-Fi 可能擋住了裝置互連', steps: [
      '訪客網路或公共 Wi-Fi 常會開啟「AP 隔離」，手機看不到同網路的電腦',
      '請改連家裡的主要 Wi-Fi，或在路由器關閉 AP 隔離／訪客模式',
      '到「設定 → With Mi」確認「本機網路」已開啟'
    ] },
    needs_update: { title: '版本不相容', steps: ['請把手機 App 與電腦端 With Mi 都更新到最新版'] }
  };

  function render(s) {
    last = s;
    var unpaired = s.state === 'unpaired' || s.state === 'pairing';
    $('unpaired').hidden = !unpaired;
    $('app').hidden = unpaired;
    $('scan').hidden = s.state === 'pairing';
    $('pair-error').hidden = s.hint !== 'pair_failed';
    if (s.hint === 'pair_failed') $('pair-error').textContent = '配對失敗：' + (s.detail || '');
    var cls = 'dot ' + (s.state === 'connected' ? 'connected' : (s.state === 'stopped' ? '' : 'trying'));
    $('dot').className = cls;
    $('night-dot').className = cls;
    $('conn-text').textContent = STATE_TEXT[s.state] || s.state;
    $('night-conn').textContent = STATE_TEXT[s.state] || s.state;
    $('state-text').textContent = (s.agentName ? s.agentName + '：' : '') + (STATE_TEXT[s.state] || s.state);

    var g = GUIDES[s.hint];
    $('guide').hidden = !g || unpaired;
    if (g) {
      $('guide-title').textContent = g.title;
      $('guide-steps').innerHTML = '';
      g.steps.forEach(function (t) {
        // 「本機網路」權限只有 iOS 有；Android 不顯示這一步
        if (window.WithMiAndroid && t.indexOf('本機網路') >= 0) return;
        var li = document.createElement('li'); li.textContent = t; $('guide-steps').appendChild(li);
      });
    }
    $('debug-status').textContent = JSON.stringify(s, null, 2);
  }

  function onMessage(m) {
    if (!m) return;
    if (m.type === 'layout') {
      var l = validLayout(m.layout);
      if (!l) return;
      layout = l;
      save('withmi.layout', layout);
      renderScenes(true);
      applyAuto();
    } else if (m.type === 'scene') {
      auto = { active: m.active, reason: m.reason || '' };
      applyAuto();
      header();
    } else if (m.type === 'cast' && m.data) {
      castSignal(m.data);
    } else if (m.type === 'widget_data' && WIDGETS[m.widget]) {
      data[m.widget] = m.data;
      if (m.widget === 'sysmon' && m.data && m.data.cpu != null) { cpuHist.push(m.data.cpu); if (cpuHist.length > 150) cpuHist.shift(); }
      if (m.widget === 'calendar') renderScenes();
      refresh(m.widget);
    }
  }

  // ── 投射（M3）：整頁一個 <video>，放進看得到的投射畫面（大卡或詳情）；看不到超過 5 秒就送 stop ──
  var cast = { pc: null, state: '', error: '', retryAt: 0, hiddenSince: 0, activeAt: 0, stats: null, video: document.createElement('video') };
  cast.video.muted = true; cast.video.autoplay = true; cast.video.playsInline = true; cast.video.setAttribute('playsinline', '');
  function castText() {
    if (!cast) return '電腦視窗即時畫面'; // 初次繪製時 cast 還沒建立
    return cast.state === 'live' ? '' : cast.state === 'idle' ? '電腦端還沒選擇要投射的視窗' : cast.state === 'error' ? '投射中斷：' + cast.error + '，稍後自動重試' : cast.pc ? '連線中…' : '電腦視窗即時畫面';
  }
  function castShowText() {
    var t = castText(), els = document.querySelectorAll('.screen[data-cast]');
    for (var i = 0; i < els.length; i++) { els[i].classList.toggle('live', cast.state === 'live'); els[i].querySelector('.cmsg').textContent = t; }
  }
  function castVisible() {
    var els = document.querySelectorAll('.screen[data-cast]');
    for (var i = 0; i < els.length; i++) {
      var r = els[i].getBoundingClientRect();
      if (r.width > 0 && r.right > 0 && r.left < innerWidth && r.bottom > 0 && r.top < innerHeight) return els[i];
    }
    return null;
  }
  function castStart() {
    var pc = new RTCPeerConnection({ iceServers: [] });
    cast.pc = pc; cast.state = ''; cast.stats = null;
    pc.ontrack = function (e) { cast.video.srcObject = e.streams[0] || new MediaStream([e.track]); cast.video.play().catch(function () {}); };
    pc.onicecandidate = function (e) { if (e.candidate && pc === cast.pc) post({ type: 'cast', data: { type: 'candidate', candidate: e.candidate.candidate } }); };
    pc.onconnectionstatechange = function () {
      if (pc === cast.pc && (pc.connectionState === 'failed' || pc.connectionState === 'disconnected')) { cast.state = 'error'; cast.error = 'WebRTC ' + pc.connectionState; castStop(); }
    };
    post({ type: 'cast', data: { type: 'start' } });
    castShowText();
  }
  function castStop(quiet) {
    if (!cast.pc) return;
    cast.pc.close(); cast.pc = null; cast.video.srcObject = null;
    // reason：Agent log 用來分辨是看不到畫面、WebRTC 斷線還是信令錯誤
    if (!quiet) post({ type: 'cast', data: { type: 'stop', reason: cast.state === 'error' ? cast.error : 'hidden' } });
    if (cast.state === 'error') cast.retryAt = Date.now() + 3000; else cast.state = '';
    castShowText();
  }
  function castSignal(d) {
    var pc = cast.pc;
    if (d.type === 'offer' && pc) {
      pc.setRemoteDescription({ type: 'offer', sdp: d.sdp })
        .then(function () { return pc.createAnswer(); })
        .then(function (a) { return pc.setLocalDescription(a); })
        .then(function () { if (pc === cast.pc) post({ type: 'cast', data: { type: 'answer', sdp: pc.localDescription.sdp } }); })
        .catch(function (e) { cast.state = 'error'; cast.error = String(e && e.message || e); castStop(); });
    } else if (d.type === 'state') {
      cast.state = d.state; cast.error = d.error || '';
      if (d.state === 'error') castStop(true);
      castShowText();
    }
  }
  setInterval(function () {
    var el = castVisible(), now = Date.now();
    // 斷線（Agent 重啟、Wi-Fi 掉）時 pc 會關掉；記住最後在看的時間，讓夜間時鐘 60 秒內不蓋上來，重連後才能自動恢復
    if (cast.pc && !cast.hiddenSince) cast.activeAt = now;
    if (el && last.state === 'connected') {
      cast.hiddenSince = 0;
      if (cast.video.parentNode !== el) { el.insertBefore(cast.video, el.firstChild); castShowText(); if (cast.video.srcObject) cast.video.play().catch(function () {}); }
      if (!cast.pc && now >= cast.retryAt) castStart();
    } else if (cast.pc) {
      if (last.state !== 'connected') castStop(true);
      else if (!cast.hiddenSince) cast.hiddenSince = now;
      else if (now - cast.hiddenSince > 5000) castStop();
    }
  }, 500);
  // 投射統計，給遙測用（getStats 是非同步的，先存起來）
  setInterval(function () {
    if (!cast.pc) return;
    cast.pc.getStats().then(function (r) {
      r.forEach(function (s) {
        if (s.type === 'inbound-rtp' && s.kind === 'video') cast.stats = { fps: s.framesPerSecond, decoded: s.framesDecoded, dropped: s.framesDropped, lost: s.packetsLost, jitterMs: s.jitter != null ? Math.round(s.jitter * 1000) : null, w: s.frameWidth, h: s.frameHeight };
      });
    }).catch(function () {});
  }, 5000);

  // 原生呼叫入口
  window.WithMi = { onStatus: render, onMessage: onMessage };

  $('scan').addEventListener('click', function () { post({ type: 'scan' }); });
  $('unpair').addEventListener('click', function () { post({ type: 'unpair' }); });
  $('debug-toggle').addEventListener('click', function () { $('debug').hidden = !$('debug').hidden; });

  // ── 每秒：時鐘、會議倒數、事件升級、夜間場景（22:00–06:00，點一下喚醒 2 分鐘） ──
  function second() {
    var n = new Date();
    $('night-clock').textContent = hhmm(n);
    $('night-date').textContent = dateText(n) + (data.weather && data.weather.temp != null ? ' · ' + num(data.weather.temp, 0) + '°' : '');
    var h = n.getHours();
    // 正在看投射（或剛斷線 60 秒內）不蓋夜間時鐘：蓋住會讓投射頁「看不到」→ 停止投射、斷線後也不會自動恢復
    var night = (h >= 22 || h < 6 || /[?&]night\b/.test(location.search)) && Date.now() > nightWakeUntil && !$('app').hidden && !cast.pc && Date.now() - cast.activeAt > 6e4;
    $('night').classList.toggle('off', !night);
    renderScenes();
    header();
    refresh('clock');
    var e = upcoming(data.calendar)[0];
    if (e && soon(e)) refresh('calendar');
  }
  $('night').addEventListener('click', function () { nightWakeUntil = Date.now() + 2 * 6e4; second(); });
  setInterval(second, 1000);

  // ── 遙測（1.8＋M2）：每 5 秒回報整體 fps 與「切頁／滑動期間」的 fps ──
  var frames = 0, navUntil = 0, navFrames = 0, navMs = 0, navPrev = 0, navMin = null;
  function navMark(ms) { navUntil = Math.max(navUntil, performance.now() + ms); }
  (function tick(ts) {
    frames++;
    if (ts < navUntil) {
      if (navPrev) { var dt = ts - navPrev; navMs += dt; navFrames++; var f = 1000 / dt; if (navMin == null || f < navMin) navMin = f; }
      navPrev = ts;
    } else navPrev = 0;
    requestAnimationFrame(tick);
  })(0);
  setInterval(function () {
    var d = { kind: 'page', fps: frames / 5, uptimeMs: Math.round(performance.now()), scene: layout.scenes[scene].id, view: detailId || view };
    if (navMs > 0) { d.navFps = Math.round(navFrames / navMs * 10000) / 10; d.navMinFps = Math.round(navMin); d.navMs = Math.round(navMs); }
    if (performance.memory) d.jsHeapUsed = performance.memory.usedJSHeapSize;
    if (cast.pc && cast.stats) d.cast = cast.stats;
    frames = 0; navFrames = 0; navMs = 0; navMin = null;
    if (last.state === 'connected') post({ type: 'telemetry', data: d });
  }, 5000);

  // ── 假資料（瀏覽器開發與介面審查截圖）。?demo&scene=compute&meeting&premarket&view=grid|sysmon 可指定畫面 ──
  function demo() {
    var q = location.search, now = Date.now();
    function arg(k) { var m = new RegExp('[?&]' + k + '=([^&]*)').exec(q); return m ? decodeURIComponent(m[1]) : null; }
    var meetAt = /[?&]meeting\b/.test(q) ? now + 539e3 : now + 42 * 6e4;
    var t0 = new Date(); t0.setHours(0, 0, 0, 0);
    var compute = arg('scene') === 'compute';
    function send(w, d) { onMessage({ type: 'widget_data', widget: w, data: d }); }
    onMessage({ type: 'layout', layout: DEFAULT_LAYOUT });
    send('weather', { location: '桃園', temp: 24, desc: '多雲', pop: 20, high: 27, low: 21, updatedAt: now - 6e5 });
    send('calendar', { events: [
      { title: '設計審查', start: meetAt, end: meetAt + 30 * 6e4, location: '會議室 B' },
      { title: '專案週會', start: t0.getTime() + 864e5 + 10 * 36e5 },
      { title: '家庭日', start: t0.getTime() + 2 * 864e5, allDay: true }
    ] });
    send('stocks', { session: /[?&]premarket\b/.test(location.search) ? 'pre' : 'closed', marketOpen: false, index: { value: 23456, change: 128.5, changePct: 0.55 }, quotes: [
      { code: '2330', name: '台積電', price: 1085, change: 15, changePct: 1.4 },
      { code: '0050', name: '元大台灣50', price: 198.35, change: -0.65, changePct: -0.33 },
      { code: '2454', name: '聯發科', price: 1390, change: -25, changePct: -1.77 }
    ] });
    send('media', { app: 'Spotify', title: '[曲名]', artist: '[演出者]', playing: true, position: 84, duration: 221 });
    send('cast', { window: 'Slack', fmt: '720p · 30 fps' });
    send('photos', { src: 'data:image/svg+xml,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 9"><rect width="16" height="9" fill="#1d2a3a"/><circle cx="11" cy="4" r="1.3" fill="#8a8a8a"/><path d="M0 9 4 5.5 7 7.5 10 6 16 9z" fill="#2a2a2a"/></svg>') });
    for (var i = 0; i < 60; i++) cpuHist.push(compute ? 35 + i * 0.9 + Math.random() * 6 : 15 + Math.random() * 10);
    function sys() {
      send('sysmon', { host: 'Mac mini', cpu: compute ? 85 + Math.random() * 4 : 20 + Math.random() * 6, cores: 10, temp: compute ? 78 : 62,
        gpu: compute ? 64 : 41, gpuTemp: 58, gpuWatts: 6.2, ramUsed: 11.4e9, ramTotal: 16e9, netRx: 3.2e6, netTx: 4e5 });
    }
    sys(); setInterval(sys, 2000);
    setInterval(function () { var m = data.media; if (m.playing) { m.position = (m.position + 1) % m.duration; refresh('media'); } }, 1000);
    var reasons = { work: '自動切換 · 平日 09:00–18:00', leisure: '自動切換 · 偵測到音樂播放', compute: '自動切換 · CPU 持續 > 70% 超過 1 分鐘' };
    var sc = arg('scene') || 'work';
    onMessage({ type: 'scene', active: sc, reason: reasons[sc] || '' });
    render({ state: 'connected', hint: 'none', agentName: 'Mac mini' });
    var v = arg('view');
    if (v === 'grid') setView('grid'); else if (v && WIDGETS[v]) setView('detail', v);
  }

  render({ state: 'idle', hint: 'none' });
  renderScenes(true);
  if (DEMO) demo();
  second();
})();
