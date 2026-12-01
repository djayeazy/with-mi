// With Mi 設定視窗。透過 Tauri invoke 呼叫 Rust 端的 status／start_pairing／remove_device。
'use strict';
(function () {
  var invoke = window.__TAURI__.core.invoke;
  var listen = window.__TAURI__.event.listen;
  var $ = function (id) { return document.getElementById(id); };
  var timer = null;

  function renderDevices(list) {
    var ul = $('devices');
    ul.innerHTML = '';
    if (!list.length) { ul.innerHTML = '<li class="dim">尚未配對任何手機</li>'; return; }
    list.forEach(function (d) {
      var li = document.createElement('li');
      li.innerHTML = '<span class="dot"></span><span class="name"></span><button>移除</button>';
      li.querySelector('.dot').className = 'dot' + (d.connected ? ' on' : '');
      li.querySelector('.name').textContent = d.device_name + '（' + d.platform + (d.connected ? '・已連線' : '') + '）';
      li.querySelector('button').onclick = function () {
        invoke('remove_device', { deviceId: d.device_id }).then(refresh);
      };
      ul.appendChild(li);
    });
  }

  function refresh() {
    invoke('status').then(function (s) {
      $('name').textContent = s.agent_name;
      $('port').textContent = s.port;
      $('fp').textContent = s.fingerprint.slice(0, 16) + '…';
      renderDevices(s.devices);
    });
  }

  function startPairing() {
    invoke('start_pairing').then(function (p) {
      $('qr').innerHTML = p.svg;
      $('pairing').hidden = false;
      var left = p.ttl_secs;
      $('countdown').textContent = left;
      clearInterval(timer);
      timer = setInterval(function () {
        left -= 1;
        $('countdown').textContent = Math.max(left, 0);
        if (left <= 0) { clearInterval(timer); $('qr').innerHTML = '<p>QR 已失效，請重新產生。</p>'; }
      }, 1000);
    });
  }

  // M3 3.1 視窗投射：選取視窗要使用者按按鈕（系統規定），選完後 Agent 回報視窗名稱
  function refreshCast() {
    invoke('cast_status').then(function (w) {
      $('cast-now').textContent = w || '沒有投射';
      $('cast-now').className = w ? '' : 'dim';
      $('cast-pick').textContent = w ? '換一個視窗…' : '選擇視窗…';
      $('cast-stop').hidden = !w;
    });
  }
  $('cast-pick').onclick = function () {
    invoke('cast_pick').catch(function (e) { $('cast-now').textContent = String(e); });
  };
  $('cast-stop').onclick = function () { invoke('cast_stop').then(refreshCast); };
  setInterval(function () { if (!document.hidden) refreshCast(); }, 2000);
  refreshCast();

  $('pair').onclick = startPairing;
  $('close-pair').onclick = function () { $('pairing').hidden = true; clearInterval(timer); refresh(); };

  var autostart = window.__TAURI__.autostart;
  if (autostart) {
    autostart.isEnabled().then(function (on) { $('autostart').checked = on; });
    $('autostart').onchange = function (e) { (e.target.checked ? autostart.enable() : autostart.disable()); };
  } else {
    invoke('plugin:autostart|is_enabled').then(function (on) { $('autostart').checked = on; });
    $('autostart').onchange = function (e) { invoke(e.target.checked ? 'plugin:autostart|enable' : 'plugin:autostart|disable'); };
  }

  // ── M2 2.3：版面與資料來源設定 ──
  var WIDGETS = [['clock', '時鐘'], ['weather', '天氣'], ['sysmon', '系統監控'], ['media', '媒體控制'],
    ['calendar', '行事曆'], ['stocks', '台股'], ['photos', '相簿'], ['cast', '視窗投射']];
  var COUNTIES = ['臺北市', '新北市', '桃園市', '臺中市', '臺南市', '高雄市', '基隆市', '新竹市', '新竹縣', '苗栗縣', '彰化縣',
    '南投縣', '雲林縣', '嘉義市', '嘉義縣', '屏東縣', '宜蘭縣', '花蓮縣', '臺東縣', '澎湖縣', '金門縣', '連江縣'];
  var widgets = null;

  function select(options, value) {
    var el = document.createElement('select');
    options.forEach(function (o) { var op = document.createElement('option'); op.value = o[0]; op.textContent = o[1]; el.appendChild(op); });
    el.value = value;
    return el;
  }

  function renderWidgets(w) {
    widgets = w;
    var tb = $('scenes').querySelector('tbody');
    tb.innerHTML = '';
    w.scenes.forEach(function (sc) {
      var tr = document.createElement('tr');
      var name = document.createElement('input');
      name.value = sc.name;
      name.oninput = function () { sc.name = name.value; };
      var td = document.createElement('td'); td.appendChild(name); tr.appendChild(td);
      sc.slots.forEach(function (id, i) {
        var sel = select(WIDGETS, id);
        sel.onchange = function () { sc.slots[i] = sel.value; };
        var c = document.createElement('td'); c.appendChild(sel); tr.appendChild(c);
      });
      tb.appendChild(tr);
    });
    var county = $('county');
    if (!county.options.length) COUNTIES.forEach(function (c) { var op = document.createElement('option'); op.value = op.textContent = c; county.appendChild(op); });
    county.value = w.weather_county;
    $('cwa').value = w.cwa_api_key;
    $('ics').value = w.ics_urls.join('\n');
    $('eventkit').checked = w.eventkit;
    $('stocks').value = w.stocks.join(', ');
    $('photos').value = w.photos_dir;
    $('interval').value = w.photos_interval_s;
  }

  $('save').onclick = function () {
    var w = widgets;
    w.cwa_api_key = $('cwa').value.trim();
    w.weather_county = $('county').value;
    w.ics_urls = $('ics').value.split('\n').map(function (s) { return s.trim(); }).filter(Boolean);
    w.eventkit = $('eventkit').checked;
    w.stocks = $('stocks').value.split(/[,，\s]+/).filter(Boolean);
    w.photos_dir = $('photos').value.trim();
    w.photos_interval_s = Math.max(5, parseInt($('interval').value, 10) || 30);
    invoke('set_widgets', { widgets: w }).then(function () {
      $('saved').textContent = '已儲存，手機畫面會自動更新';
    }, function (e) { $('saved').textContent = '儲存失敗：' + e; });
  };
  invoke('get_widgets').then(renderWidgets);

  listen('withmi://pair', startPairing);
  refresh();
  setInterval(refresh, 3000);
})();
