/* Atualização automática: interface + agendamento.
 *
 * Injetado pelo app (Rust) em toda página, antes do index.html. Por isso funciona
 * mesmo que o index.html seja trocado por outra versão. Sem cliques do usuário:
 *   abrir o app → procura versão nova → baixa → instala em modo silencioso → reabre.
 * O visual segue o do app (estilo iOS, claro/escuro conforme o Windows).
 */
(function () {
  'use strict';
  if (window.__fpUpdaterUI) return;
  window.__fpUpdaterUI = true;

  var CHECK_EVERY = 30 * 60 * 1000;   // checa de novo a cada 30 min (PC que fica ligado o dia todo)
  var FOCUS_RECHECK = 15 * 60 * 1000; // e ao voltar para a janela, se a última checagem for antiga
  var RETRY_WHEN_BUSY = 30 * 1000;    // atualização achada com o usuário trabalhando: espera
  var IDLE_AFTER = 2 * 60 * 1000;     // ... até ficar 2 min sem mexer (ou fechar o relatório)
  var KEY = 'fp_updating_to';

  var lastActivity = Date.now(), lastCheck = 0, running = false;
  ['pointerdown', 'keydown', 'wheel', 'touchstart'].forEach(function (ev) {
    window.addEventListener(ev, function () { lastActivity = Date.now(); }, { passive: true, capture: true });
  });

  function log() { try { console.log.apply(console, ['[atualizador]'].concat([].slice.call(arguments))); } catch (e) {} }
  function core() { return (window.__TAURI__ && window.__TAURI__.core) || null; }
  function invoke(cmd, args, opts) {
    var c = core();
    if (c) return c.invoke(cmd, args, opts);
    if (window.__TAURI_INTERNALS__) return window.__TAURI_INTERNALS__.invoke(cmd, args, opts);
    return Promise.reject(new Error('Tauri indisponível'));
  }

  /* ---------------------------------------------------------------- interface */

  var CSS =
    ':host{all:initial;display:block;' +
    '--bg:#f2f2f7;--label:#000;--label2:rgba(60,60,67,.68);--label3:rgba(60,60,67,.30);--fill:rgba(120,120,128,.12);--fill2:rgba(120,120,128,.22);--orange:#ff9500;' +
    '--ease:cubic-bezier(.32,.72,0,1);' +
    '--ui:-apple-system,BlinkMacSystemFont,"SF Pro Text","SF Pro Display","Segoe UI Variable Text","Segoe UI",system-ui,Roboto,"Helvetica Neue",sans-serif;' +
    '--num:ui-rounded,"SF Pro Rounded",-apple-system,BlinkMacSystemFont,"Segoe UI Variable Display","Segoe UI",system-ui,sans-serif}' +
    '@media (prefers-color-scheme:dark){:host{--bg:#000;--label:#fff;--label2:rgba(235,235,245,.62);--label3:rgba(235,235,245,.30);--fill:rgba(118,118,128,.24);--fill2:rgba(118,118,128,.36);--orange:#ff9f0a}}' +
    '*{box-sizing:border-box}' +

    '.ov{position:fixed;inset:0;display:grid;place-items:center;background:var(--bg);color:var(--label);' +
    'font:17px/1.29 var(--ui);letter-spacing:-.022em;-webkit-font-smoothing:antialiased;user-select:none;-webkit-user-select:none;cursor:default;' +
    'opacity:0;visibility:hidden;pointer-events:none;transition:opacity .55s var(--ease),visibility 0s linear .55s}' +
    '.ov.on{opacity:1;visibility:visible;pointer-events:auto;transition:opacity .55s var(--ease)}' +
    '.stack{display:grid;justify-items:center;transform:translateY(12px) scale(.97);transition:transform .85s var(--ease)}' +
    '.on .stack{transform:none}' +

    '.badge{position:relative;width:168px;height:168px;display:grid;place-items:center}' +
    '.spinbox{position:absolute;inset:0}' +
    '.ring{position:absolute;inset:0;width:100%;height:100%;transform:rotate(-90deg)}' +
    '.ring circle{fill:none;stroke-width:5;stroke-linecap:round}' +
    '.trk{stroke:var(--fill2)}' +
    '.bar{stroke:url(#g);stroke-dasharray:100 100;stroke-dashoffset:100;opacity:0;transition:stroke-dashoffset .35s linear,opacity .3s}' +
    '.spin .spinbox{animation:rot 1.15s linear infinite}' +
    '.err .bar{stroke:var(--orange)}' +
    '@keyframes rot{to{transform:rotate(360deg)}}' +

    '.logo{position:relative;width:112px;height:112px;border-radius:22.37%;overflow:hidden;' +
    'background:linear-gradient(160deg,#5be8a9,#0c9c73);box-shadow:0 14px 30px -12px rgba(12,156,115,.6),inset 0 1px 0 rgba(255,255,255,.4)}' +
    '.logo svg{display:block;width:100%;height:100%}' +
    '.logo::after{content:"";position:absolute;inset:0;transform:translateX(-130%);' +
    'background:linear-gradient(105deg,transparent 38%,rgba(255,255,255,.5) 50%,transparent 62%);animation:sheen 3.4s var(--ease) 1.1s infinite}' +
    '@keyframes sheen{0%{transform:translateX(-130%)}32%,100%{transform:translateX(130%)}}' +

    '.t{margin:26px 0 0;max-width:30ch;text-align:center;font-size:26px;line-height:32px;font-weight:700;letter-spacing:.35px}' +
    '.st{margin:8px 0 0;min-height:22px;max-width:36ch;text-align:center;color:var(--label2);font-size:17px;line-height:22px;font-variant-numeric:tabular-nums}' +
    '.ver{margin-top:18px;padding:5px 12px;border-radius:999px;background:var(--fill);color:var(--label2);font-size:13px;line-height:18px;letter-spacing:-.08px;font-variant-numeric:tabular-nums}' +
    '.ver:empty{display:none}' +
    '.note{position:absolute;left:16px;right:16px;bottom:28px;margin:0;text-align:center;color:var(--label3);font-size:13px;line-height:18px}' +

    '.toast{position:fixed;left:50%;bottom:24px;display:flex;align-items:center;gap:10px;padding:11px 20px 11px 12px;border-radius:999px;' +
    'background:rgba(40,40,42,.88);color:#fff;font:500 15px/20px var(--ui);letter-spacing:-.01em;border:.5px solid rgba(255,255,255,.12);' +
    '-webkit-backdrop-filter:blur(20px) saturate(180%);backdrop-filter:blur(20px) saturate(180%);' +
    'transform:translate(-50%,24px) scale(.96);opacity:0;visibility:hidden;pointer-events:none;' +
    'transition:opacity .25s,transform .45s cubic-bezier(.34,1.56,.64,1),visibility 0s linear .45s}' +
    '.toast.on{opacity:1;visibility:visible;transform:translate(-50%,0) scale(1);transition:opacity .25s,transform .45s cubic-bezier(.34,1.56,.64,1)}' +
    '.toast i{display:grid;place-items:center;flex:none;width:22px;height:22px;border-radius:50%;background:#34c759}' +
    '.toast svg{width:13px;height:13px;fill:none;stroke:#fff;stroke-width:2.6;stroke-linecap:round;stroke-linejoin:round}' +

    '@media (prefers-reduced-motion:reduce){.stack,.logo::after{transition:none;animation:none}.ov,.toast{transition-duration:.01ms!important}}';

  var HTML =
    '<div class="ov" id="ov" role="alertdialog" aria-live="polite" aria-labelledby="t" aria-hidden="true">' +
      '<div class="stack">' +
        '<div class="badge">' +
          '<div class="spinbox"><svg class="ring" viewBox="0 0 168 168" aria-hidden="true">' +
            '<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#5be8a9"/><stop offset="1" stop-color="#0c9c73"/></linearGradient></defs>' +
            '<circle class="trk" cx="84" cy="84" r="74" pathLength="100"/>' +
            '<circle class="bar" id="bar" cx="84" cy="84" r="74" pathLength="100"/>' +
          '</svg></div>' +
          '<div class="logo"><svg viewBox="-0.67 -1.67 133.33 133.33" aria-hidden="true">' +
            '<defs><filter id="ds" x="-30%" y="-30%" width="170%" height="180%"><feDropShadow dx="0" dy="2.5" stdDeviation="2.6" flood-color="#04442f" flood-opacity=".38"/></filter></defs>' +
            '<path d="M30 16H62L80 34V84A8 8 0 0 1 72 92H30A8 8 0 0 1 22 84V24A8 8 0 0 1 30 16Z" fill="#fff"/>' +
            '<path d="M62 16V30A4 4 0 0 0 66 34H80Z" fill="#cdf5e5"/>' +
            '<rect x="32" y="26" width="22" height="6" rx="3" fill="#0c9c73"/>' +
            '<g fill="#0c9c73"><circle cx="35" cy="46.5" r="2.4"/><circle cx="35" cy="57.5" r="2.4"/><circle cx="35" cy="68.5" r="2.4"/></g>' +
            '<g fill="#0c9c73" opacity=".3"><rect x="43" y="44" width="24" height="5" rx="2.5"/><rect x="43" y="55" width="17" height="5" rx="2.5"/><rect x="43" y="66" width="13" height="5" rx="2.5"/></g>' +
            '<g filter="url(#ds)"><g transform="translate(82 88) rotate(-40)">' +
              '<rect x="-27" y="-11.5" width="54" height="23" rx="11.5" fill="#fff"/>' +
              '<path d="M-15.5 -11.5H0V11.5H-15.5A11.5 11.5 0 0 1 -15.5 -11.5Z" fill="#ff4d4d"/>' +
              '<path d="M0 -11.5H15.5A11.5 11.5 0 0 1 15.5 11.5H0Z" fill="#e6f1ec"/>' +
              '<rect x="-22" y="-7.2" width="13" height="3.2" rx="1.6" fill="#fff" opacity=".55"/>' +
            '</g></g>' +
          '</svg></div>' +
        '</div>' +
        '<h1 class="t" id="t">Atualizando o aplicativo</h1>' +
        '<p class="st" id="st">Preparando…</p>' +
        '<span class="ver" id="ver"></span>' +
      '</div>' +
      '<p class="note" id="note">Isso leva só alguns instantes. O aplicativo reabre sozinho.</p>' +
    '</div>' +
    '<div class="toast" id="toast" role="status"><i><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg></i><span id="toastTx"></span></div>';

  var host, root, el = {}, hideTimer, toastTimer, raf = 0, shownPct = 0;

  function ensure() {
    if (host) return;
    host = document.createElement('div');
    host.id = 'fp-update-host';
    host.style.cssText = 'position:fixed;inset:0;z-index:2147483647;pointer-events:none;display:block';
    root = host.attachShadow({ mode: 'open' });
    root.innerHTML = '<style>' + CSS + '</style>' + HTML;
    ['ov', 'bar', 't', 'st', 'ver', 'note', 'toast', 'toastTx'].forEach(function (id) { el[id] = root.getElementById(id); });
    document.documentElement.appendChild(host);
  }

  function mb(n) { return (n / 1048576).toLocaleString('pt-BR', { minimumFractionDigits: 1, maximumFractionDigits: 1 }) + ' MB'; }

  function setRing(pct, visible) {
    shownPct = pct;
    el.bar.style.strokeDashoffset = String(100 - Math.max(0, Math.min(100, pct)));
    el.bar.style.opacity = visible ? '1' : '0';
  }
  function setSpin(on) {
    el.ov.classList.toggle('spin', on);
    if (on) setRing(25, true);
  }
  function inert(on) { try { if (document.body) document.body.inert = on; } catch (e) {} }

  function showOverlay(version) {
    ensure();
    clearTimeout(hideTimer);
    el.ov.classList.remove('err', 'spin');
    el.t.textContent = 'Atualizando o aplicativo';
    el.st.textContent = 'Preparando…';
    el.ver.textContent = version ? 'Versão ' + version : '';
    el.note.textContent = 'Isso leva só alguns instantes. O aplicativo reabre sozinho.';
    setRing(0, false);
    el.ov.setAttribute('aria-hidden', 'false');
    inert(true);
    // dois quadros: garante que a transição de entrada aconteça
    requestAnimationFrame(function () { requestAnimationFrame(function () { el.ov.classList.add('on'); }); });
  }

  function hideOverlay() {
    if (!el.ov) return;
    el.ov.classList.remove('on');
    el.ov.setAttribute('aria-hidden', 'true');
    inert(false);
  }

  function showToast(text) {
    ensure();
    el.toastTx.textContent = text;
    el.toast.classList.add('on');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { el.toast.classList.remove('on'); }, 4200);
  }

  /* ---------------------------------------------------------------- atualização */

  function userBusy() {
    // "app" só aparece quando há um relatório aberto; sem relatório, é seguro atualizar já.
    var app = document.getElementById('app');
    var hasReport = !!(app && !app.classList.contains('hidden'));
    return hasReport && (Date.now() - lastActivity) < IDLE_AFTER;
  }
  function whenSafe() {
    return new Promise(function (resolve) {
      (function poll() { if (!userBusy()) resolve(); else setTimeout(poll, RETRY_WHEN_BUSY); })();
    });
  }

  function apply(info) {
    var total = null, version = info.version;
    showOverlay(version);
    try { localStorage.setItem(KEY, version); } catch (e) {}

    function onEvent(m) {
      if (!m) return;
      if (m.event === 'started') {
        total = (m.data && m.data.contentLength) || null;
        el.st.textContent = 'Baixando…';
        if (total) el.ver.textContent = 'Versão ' + version + ' · ' + mb(total);
        else setSpin(true);
      } else if (m.event === 'progress') {
        if (!total) return;
        var done = m.data.downloaded, pct = Math.min(100, Math.floor(done / total * 100));
        if (raf) return;                      // no máximo uma atualização visual por quadro
        raf = requestAnimationFrame(function () {
          raf = 0;
          setRing(pct, true);
          el.st.textContent = 'Baixando · ' + pct + '%';
        });
      } else if (m.event === 'finished') {
        if (raf) { cancelAnimationFrame(raf); raf = 0; }
        el.st.textContent = 'Instalando…';
        setSpin(true);
      }
    }

    var C = core() && core().Channel;
    if (!C) return Promise.reject(new Error('Channel indisponível'));
    var channel = new C();
    channel.onmessage = onEvent;
    return invoke('install_update', { onEvent: channel }).then(function () {
      // Só chega aqui se o app não foi encerrado pelo instalador.
      el.st.textContent = 'Reiniciando…';
    });
  }

  function fail(err) {
    log('falha ao atualizar:', err);
    try { localStorage.removeItem(KEY); } catch (e) {}
    if (!el.ov) return;
    if (raf) { cancelAnimationFrame(raf); raf = 0; }
    el.ov.classList.remove('spin');
    el.ov.classList.add('err');
    setRing(100, true);
    el.t.textContent = 'Não foi possível atualizar agora';
    el.st.textContent = 'Você pode continuar usando o aplicativo. Tentaremos de novo em breve.';
    el.note.textContent = '';
    hideTimer = setTimeout(hideOverlay, 5200);
  }

  // manual = a pessoa clicou em "Verificar atualizações": instala na hora (sem esperar
  // a pessoa parar de usar) e devolve o resultado para a tela avisar.
  function check(manual) {
    if (running) return Promise.resolve({ estado: 'verificando' });
    running = true;
    return invoke('check_update')
      .then(function (info) {
        lastCheck = Date.now();
        if (!info) return { estado: 'atualizado' };
        log('versão nova encontrada:', info.version, '(atual ' + info.currentVersion + ')');
        var instalar = manual ? apply(info) : whenSafe().then(function () { return apply(info); });
        return instalar.then(function () { return { estado: 'nova', versao: info.version }; },
          function (e) { fail(e); return { estado: 'erro', erro: String(e) }; });
      })
      .catch(function (e) { lastCheck = Date.now(); log('sem atualização agora:', e); return { estado: 'erro', erro: String(e) }; })
      .then(function (r) { running = false; return r; });
  }

  window.FPAtualizador = {
    verificar: function () { return check(true); },
    versao: function () { return invoke('app_version'); }
  };

  /* ---------------------------------------------------------------- inicialização */

  function afterUpdateNotice() {
    var to = null;
    try { to = localStorage.getItem(KEY); } catch (e) {}
    if (!to) return;
    try { localStorage.removeItem(KEY); } catch (e) {}
    invoke('app_version').then(function (v) {
      if (v === to) setTimeout(function () { showToast('Aplicativo atualizado para a versão ' + v); }, 3300);
    }, function () {});
  }

  function ready() {
    invoke('app_ready').catch(function () {});   // mostra a janela (ela nasce oculta)
    afterUpdateNotice();
    check(false);
    setInterval(function () { check(false); }, CHECK_EVERY);
    window.addEventListener('focus', function () {
      if (Date.now() - lastCheck > FOCUS_RECHECK) check(false);
    });
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', ready, { once: true });
  else ready();
})();
