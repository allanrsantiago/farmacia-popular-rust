#!/usr/bin/env node
// Traz a versão mais nova do Farmácia Popular da Central de apps (repositório "apps",
// arquivo public/fp/index.html) para o app do Windows, com o que só o app tem:
//   - robô da pasta Documentos\FP (abre o relatório sozinho, gera o PDF para imprimir,
//     "Finalizar sessão");
//   - rede pela parte nativa (tabela da Anvisa com cópia no computador, códigos escolhidos
//     e o acesso da filial), já que o app não está no endereço da Central;
//   - "Salvar planilha (.docx)" com a caixa de diálogo do Windows.
//
// Uso (com o repositório apps ao lado deste):
//   node scripts/importar-fp.mjs ../apps
// Gera web/index.html e copia as bibliotecas para web/libs/. Se a Central mudar algum trecho
// que este script altera, ele para com uma mensagem dizendo qual.
import { readFileSync, writeFileSync, mkdirSync, copyFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const raiz = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const apps = resolve(process.argv[2] || join(raiz, '..', 'apps'));
const origem = join(apps, 'public', 'fp');
let html = readFileSync(join(origem, 'index.html'), 'utf8');
const extras = (nome) => readFileSync(join(raiz, 'web-app', nome), 'utf8');

function trocar(antes, depois, rotulo) {
  const n = html.split(antes).length - 1;
  if (n !== 1) {
    console.error(`::error::Trecho "${rotulo}" encontrado ${n} vez(es) no FP da Central (esperado: 1). Atualize scripts/importar-fp.mjs.`);
    process.exit(1);
  }
  html = html.replace(antes, () => (typeof depois === 'function' ? depois(antes) : depois));
}
const antesDe = (alvo, novo, rotulo) => trocar(alvo, (a) => novo + a, rotulo);
const depoisDe = (alvo, novo, rotulo) => trocar(alvo, (a) => a + novo, rotulo);

// ---------- visual do robô ----------
antesDe('  .hidden { display: none !important; }', extras('robo.css'), 'CSS .hidden');

// ---------- textos de abertura ----------
trocar(
  'Escolha o arquivo .xlsx do relatório ou arraste-o para cá. A página soma os produtos e monta a planilha de acompanhamento.',
  'Baixe o relatório do Big na pasta FP, dentro de Documentos, e ele abre sozinho. Ou escolha o arquivo .xlsx, ou arraste-o para cá.',
  'texto da abertura'
);

// ---------- barra da pasta FP + aviso de relatório novo ----------
depoisDe('  <div class="msg" id="msg"></div>\n', extras('pasta.html'), 'mensagem do arquivo');

// ---------- cartão "Impressão" (acima da planilha de acompanhamento) ----------
antesDe('      <section class="gen">', extras('robo.html'), 'seção gen');

// ---------- janela da senha da filial ----------
antesDe('<div class="toast" id="toast" role="status"></div>', extras('senha.html'), 'toast');

// ---------- rodapé ----------
trocar(/<p class="foot">[^<]*<\/p>/.exec(html)[0],
  '<p class="foot"><span id="appVersao">App do Windows</span> · <button class="txt foot-btn" id="btnAtualizar" type="button">Verificar atualizações</button></p>',
  'rodapé');

// ---------- rede pela parte nativa (antes do código principal) ----------
trocar(
  "fetch(new URL('cmed.json', location.href).href, { cache: 'no-cache' })\n      .then(function (r) { if (!r.ok) throw new Error(r.status); return r.json(); })",
  'FPRede.cmed()',
  'download da tabela CMED'
);
trocar(
  "fetch(apiCodigos(), { cache: 'no-store' }).then(function (r) { return r.ok ? r.json() : null; })",
  "FPRede.api('GET', '/fp/api/codigos').then(function (r) { return r.ok ? r.json() : null; })",
  'buscar códigos escolhidos'
);
trocar(
  `  function enviarEscolhido(k, v) {
    var acesso = passeCentral(); if (!acesso) return;
    fetch(apiCodigos(), {
      method: 'POST', headers: { 'Content-Type': 'text/plain', Authorization: 'Bearer ' + acesso.passe },
      body: JSON.stringify({ filial: acesso.filial, chave: k, ean: v ? v.ean : '', desc: v ? v.desc : '', t: v ? v.t : Date.now() })
    }).catch(function () {});
  }`,
  `  function enviarEscolhido(k, v, tentou) {
    var acesso = passeCentral();
    if (!acesso) {
      // no app: entra na filial (pede a senha só se ela tiver) e envia
      if (FPRede.app && !tentou) FPRede.entrar($('selFilial').value, false).then(function (p) {
        if (p) enviarEscolhido(k, v, true); else toast('Código salvo só neste computador');
      });
      return;
    }
    FPRede.api('POST', '/fp/api/codigos',
      JSON.stringify({ filial: acesso.filial, chave: k, ean: v ? v.ean : '', desc: v ? v.desc : '', t: v ? v.t : Date.now() }), acesso.passe)
      .then(function (r) {
        if (r.status === 401 && FPRede.app) { FPRede.esquecer(acesso.filial); if (!tentou) enviarEscolhido(k, v, true); }
      }).catch(function () {});
  }`,
  'enviar código escolhido'
);
trocar(
  `    var acesso = passeCentral(); if (!acesso) return;
    var itens = state.result.products`,
  `    var acesso = passeCentral();
    if (!acesso) {
      if (FPRede.app && !state.pendTentou) {
        state.pendTentou = true;
        FPRede.entrar($('selFilial').value, true).then(function (p) { if (p) enviarPendentes(); });
      }
      return;
    }
    var itens = state.result.products`,
  'pendentes: acesso'
);
trocar(
  `    fetch(new URL('api/pendentes', location.href).href, {
      method: 'POST', headers: { 'Content-Type': 'text/plain', Authorization: 'Bearer ' + acesso.passe },
      body: JSON.stringify({ filial: acesso.filial, itens: itens })
    }).catch(function () { state.pendEnviado = null; });`,
  `    FPRede.api('POST', '/fp/api/pendentes', JSON.stringify({ filial: acesso.filial, itens: itens }), acesso.passe)
      .catch(function () { state.pendEnviado = null; });`,
  'pendentes: envio'
);

// ---------- leitura do relatório: guarda o que o robô precisa ----------
trocar("    $('fname').textContent = file.name;\n", "    $('fname').textContent = file.name;\n    state.origem = null; // escolhido à mão (fora da pasta FP)\n", 'nome do arquivo');
trocar("var wb = XLSX.read(new Uint8Array(dados), { type: 'array' });", "var wb = XLSX.read(new Uint8Array(dados), { type: 'array', cellNF: true });", 'XLSX.read');
trocar('if (lay.found) best = { rows: rows, layout: lay };', 'if (lay.found) best = { rows: rows, layout: lay, aba: i };', 'aba encontrada');
trocar('else if (i === 0) best = { rows: rows, layout: lay, weak: true };', 'else if (i === 0) best = { rows: rows, layout: lay, weak: true, aba: 0 };', 'aba fraca');
trocar('if (l2.found) { best = { rows: r2, layout: l2 }; break; }', 'if (l2.found) { best = { rows: r2, layout: l2, aba: j }; break; }', 'outra aba');
trocar(
  'state.rows = best.rows; state.layout = best.layout; state.done = {};',
  'state.rows = best.rows; state.layout = best.layout; state.done = {};\n        state.original = dados; state.wb = wb; state.aba = best.aba || 0; state.pendTentou = false;',
  'guardar planilha'
);
trocar('        recompute();\n        retomarFeitos();\n', '        recompute();\n        retomarFeitos();\n        if (window.FPRobo) FPRobo.relatorioLido();\n', 'avisar o robô');
trocar('    renderTable();\n    renderPreview();\n  }\n', '    renderTable();\n    renderPreview();\n    if (window.FPRobo) FPRobo.agendar();\n  }\n', 'recalcular');

// ---------- "Salvar planilha (.docx)" com a caixa de diálogo do Windows ----------
trocar(
  `    }).then(function (blob) {
      var p = iso.split('-');
      var a = document.createElement('a');`,
  `    }).then(async function (blob) {
      var p = iso.split('-');
      var tauri = window.__TAURI__;
      if (tauri && tauri.dialog && tauri.core) {
        var nome = 'PLANILHA DE ACOMPANHAMENTO DE FARMACIA POPULAR ' + filial + ' ' + p[2] + '-' + p[1] + '-' + p[0] + '.docx';
        var path = await tauri.dialog.save({ title: 'Salvar planilha do Farmácia Popular', defaultPath: nome, filters: [{ name: 'Documento Word', extensions: ['docx'] }] });
        if (!path) return;
        await tauri.core.invoke('save_docx', new Uint8Array(await blob.arrayBuffer()), { headers: { 'x-save-path': encodeURIComponent(path) } });
        toast('Planilha salva');
        return;
      }
      var a = document.createElement('a');`,
  'salvar docx'
);
trocar('>Baixar planilha (.docx)</button>', '>Salvar planilha (.docx)</button>', 'botão salvar');

// rede e leitura da grade: entram por último, para nenhuma troca acima mexer nelas
trocar(
  '</script>\n<script>\n(function () {\n  \'use strict\';',
  '</script>\n<script>\n' + extras('rede.js') + '</script>\n<script>\n' + extras('grade.js') + '</script>\n<script>\n(function () {\n  \'use strict\';',
  'início do código principal'
);

// ---------- o robô enxerga o que precisa do código principal ----------
trocar(
  `    d.addEventListener('dragenter', adiantarXLSX, { once: true });
  });
})();
</script>`,
  `    d.addEventListener('dragenter', adiantarXLSX, { once: true });
  });

  // para o robô da pasta FP (script abaixo)
  window.FPApp = {
    state: state, C: C, lib: lib, modelo: modelo, showMsg: showMsg, toast: toast, todayISO: todayISO,
    abrir: function (buf, nome, origem) {
      showMsg($('msg'), '', '');
      $('fname').textContent = nome;
      state.origem = origem || null;
      return lib('xlsx', 'XLSX').then(function (XLSX) { lerPlanilha(XLSX, buf); },
        function (e) { showMsg($('msg'), 'err', 'Erro ao ler a planilha: ' + e.message); });
    },
    limpar: function () {
      state.rows = []; state.result = null; state.original = null; state.wb = null; state.origem = null; state.done = {};
      $('app').classList.add('hidden'); $('drop').classList.remove('compact'); $('fname').textContent = ''; $('file').value = '';
      showMsg($('msg'), '', '');
    }
  };
})();
</script>
<script>
` + extras('robo.js') + `</script>`,
  'fim do código principal'
);

writeFileSync(join(raiz, 'web', 'index.html'), html);
mkdirSync(join(raiz, 'web', 'libs'), { recursive: true });
for (const lib of ['xlsx.full.min.js', 'jszip.min.js']) copyFileSync(join(origem, 'libs', lib), join(raiz, 'web', 'libs', lib));
console.log('web/index.html atualizado a partir de ' + join(origem, 'index.html'));
