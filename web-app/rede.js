/* Rede do FP. No app do Windows, a parte nativa conversa com a Central de apps
   (apps.allansantiago.com): tabela da Anvisa (com cópia no computador), códigos escolhidos
   e o acesso da filial (o mesmo "passe" da Parcial e do Scripts). No navegador, usa o
   próprio endereço, como na Central. */
(function () {
  'use strict';
  var T = window.__TAURI__ && window.__TAURI__.core;
  var app = !!(T && typeof T.invoke === 'function');

  function resposta(status, corpo) {
    return {
      ok: status >= 200 && status < 300, status: status,
      json: function () { return Promise.resolve().then(function () { return corpo ? JSON.parse(corpo) : null; }); }
    };
  }

  // caminho: '/fp/api/codigos', '/fp/api/pendentes', '/parcial/api/f/F12/acesso'…
  function api(metodo, caminho, corpo, passe) {
    if (app) {
      return T.invoke('fp_api', { metodo: metodo, caminho: caminho, corpo: corpo == null ? null : corpo, passe: passe || null })
        .then(function (r) { return resposta(r.status, r.corpo); });
    }
    var h = { 'Content-Type': 'text/plain' };
    if (passe) h.Authorization = 'Bearer ' + passe;
    var opc = { method: metodo, headers: h, cache: 'no-store' };
    if (corpo != null) opc.body = corpo;
    return fetch(new URL(caminho, location.origin).href, opc);
  }

  function cmed() {
    if (app) return T.invoke('fp_cmed').then(function (buf) { return JSON.parse(new TextDecoder().decode(new Uint8Array(buf))); });
    return fetch(new URL('cmed.json', location.href).href, { cache: 'no-cache' })
      .then(function (r) { if (!r.ok) throw new Error(r.status); return r.json(); });
  }

  // ---------- acesso da filial ----------
  var chave = function (f) { return 'parcial:passe:' + f; };
  function passe(f) { try { return localStorage.getItem(chave(f)) || ''; } catch (e) { return ''; } }
  function guardar(f, p) { try { localStorage.setItem(chave(f), p); } catch (e) {} }
  function esquecer(f) { try { localStorage.removeItem(chave(f)); } catch (e) {} }

  // Entra na filial: aberta → entra direto; com senha → pede a senha (se não for silencioso).
  // Devolve o passe, ou null se não deu.
  var pedido = null;
  function entrar(f, silencioso) {
    if (!app || !f) return Promise.resolve(null);
    if (passe(f)) return Promise.resolve(passe(f));
    if (pedido && pedido.f === f) return pedido.p;
    var p = api('POST', '/parcial/api/f/' + f + '/acesso', '{}').then(function (r) {
      if (r.ok) return r.json().then(function (j) { if (j && j.passe) { guardar(f, j.passe); return j.passe; } return null; });
      if (r.status === 401 && !silencioso) return pedirSenha(f);
      return null;
    }).catch(function () { return null; }).then(function (x) { pedido = null; return x; });
    pedido = { f: f, p: p };
    return p;
  }

  function pedirSenha(f) {
    return new Promise(function (ok) {
      var ov = document.getElementById('ovSenha');
      if (!ov) return ok(null);
      var campo = document.getElementById('seCampo'), erro = document.getElementById('seErro');
      var entrarBtn = document.getElementById('seEntrar'), cancelar = document.getElementById('seCancelar');
      document.getElementById('seTit').textContent = 'Senha da ' + f;
      campo.value = ''; erro.textContent = '';
      ov.classList.add('open'); ov.setAttribute('aria-hidden', 'false');
      setTimeout(function () { campo.focus(); }, 60);
      function fechar(v) {
        ov.classList.remove('open'); ov.setAttribute('aria-hidden', 'true');
        entrarBtn.onclick = cancelar.onclick = campo.onkeydown = ov.onclick = null;
        ok(v);
      }
      entrarBtn.onclick = function () {
        var senha = campo.value;
        if (!senha) { campo.focus(); return; }
        entrarBtn.disabled = true;
        api('POST', '/parcial/api/f/' + f + '/entrar', JSON.stringify({ senha: senha, autor: 'Gerador FP (Windows)' }))
          .then(function (r) {
            return r.json().catch(function () { return null; }).then(function (j) {
              if (r.ok && j && j.passe) { guardar(f, j.passe); fechar(j.passe); return; }
              erro.textContent = r.status === 401 || r.status === 403 ? 'Senha incorreta.' : (j && j.erro) || 'Não consegui entrar agora.';
            });
          }, function () { erro.textContent = 'Sem conexão com a Central.'; })
          .then(function () { entrarBtn.disabled = false; });
      };
      cancelar.onclick = function () { fechar(null); };
      campo.onkeydown = function (e) { if (e.key === 'Enter') entrarBtn.click(); if (e.key === 'Escape') fechar(null); };
      ov.onclick = function (e) { if (e.target === ov) fechar(null); };
    });
  }

  window.FPRede = { app: app, api: api, cmed: cmed, passe: passe, entrar: entrar, esquecer: esquecer };
})();
