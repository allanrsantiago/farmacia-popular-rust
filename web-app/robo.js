/* Robô do app do Windows.
   1. "Escolher arquivo" abre a janela do Windows (começa na pasta Documentos\FP) para
      escolher o relatório do Big à mão. Arrastar o arquivo para a janela também funciona.
   2. Gera, sem clique: o Word do acompanhamento, o Excel sem as colunas S, T e U (folha
      deitada, todas as colunas numa folha de largura) e um PDF com tudo para imprimir.
      Mudou a filial, a data ou as colunas? Gera de novo.
   3. "Finalizar sessão": pergunta onde salvar o PDF, o Word e o Excel e manda o relatório
      baixado da pasta FP para a Lixeira. */
(function () {
  'use strict';
  var A = window.FPApp, TA = window.__TAURI__, T = TA && TA.core;
  var $ = function (id) { return document.getElementById(id); };
  if (!A || !T || typeof T.invoke !== 'function') return; // navegador: fica como na Central

  $('robo').classList.remove('hidden');

  var info = { pasta: '', documentos: '' };
  var gerado = null;     // resultado da última geração
  var envio = Promise.resolve(), fila = Promise.resolve(), vez = 0, timer = null;

  // ---------- escolher o relatório (janela do Windows) ----------
  T.invoke('fp_pasta').then(function (i) { info = i; }, function () {});

  function escolher() {
    var dlg = TA.dialog;
    if (!dlg || !dlg.open) return false;
    dlg.open({
      title: 'Escolha o relatório do Big', multiple: false, directory: false,
      defaultPath: info.pasta || info.documentos || undefined,
      filters: [{ name: 'Planilha do Excel', extensions: ['xls', 'xlsx', 'xlsm', 'csv'] }]
    }).then(function (caminho) {
      if (!caminho) return; // cancelou
      if (Array.isArray(caminho)) caminho = caminho[0];
      var nome = String(caminho).split(/[\\/]/).pop();
      return T.invoke('fp_ler', { caminho: caminho }).then(function (buf) {
        return A.abrir(buf, nome, { caminho: caminho, nome: nome });
      });
    }).catch(function (e) { A.showMsg($('msg'), 'err', String(e)); });
    return true;
  }
  // o clique em "Escolher arquivo"/"Trocar" abre a janela do Windows no lugar da do navegador
  $('file').addEventListener('click', function (e) { if (escolher()) e.preventDefault(); });

  // ---------- estado do cartão "Impressão" ----------
  function estado(qual, texto) {
    var tit = $('roboTit'), sub = $('roboSub'), gira = $('roboGira'), pronto = qual === 'pronto';
    gira.classList.toggle('hidden', qual !== 'gerando');
    $('roboImprimir').disabled = !pronto;
    $('roboFinalizar').disabled = !pronto;
    if (qual !== 'erro' && qual !== 'pronto') A.showMsg($('msgRobo'), '', '');
    if (qual === 'espera') { tit.textContent = 'Aguardando o relatório'; sub.textContent = 'Escolha o relatório do Big'; }
    else if (qual === 'gerando') { tit.textContent = 'Preparando para imprimir…'; sub.textContent = 'Word, Excel sem S, T e U e o PDF com tudo'; }
    else if (qual === 'pronto') {
      var p = gerado.paginas, total = p.acompanhamento + p.relatorio;
      tit.textContent = 'PDF pronto · ' + total + (total === 1 ? ' folha' : ' folhas');
      sub.textContent = p.acompanhamento + ' do acompanhamento + ' + p.relatorio + ' do relatório (sem S, T e U)';
      A.showMsg($('msgRobo'), '', '');
    } else if (qual === 'erro') {
      tit.textContent = 'Não consegui preparar'; sub.textContent = 'Confira a mensagem abaixo';
      A.showMsg($('msgRobo'), 'err', texto || 'Erro desconhecido.');
    }
  }
  estado('espera');

  // ---------- geração ----------
  function enviar(tipo, bytes, caminho) {
    var h = { 'x-tipo': tipo };
    if (caminho) h['x-caminho'] = encodeURIComponent(caminho);
    return T.invoke('fp_sessao_arquivo', bytes, { headers: h });
  }

  function relatorioLido() {
    var s = A.state;
    gerado = null;
    envio = enviar('original', new Uint8Array(s.original), s.origem && s.origem.caminho);
    agendar();
  }

  function agendar() {
    if (!A.state.result || !A.state.wb) return;
    clearTimeout(timer);
    estado('gerando');
    var minha = ++vez;
    timer = setTimeout(function () { fila = fila.then(function () { return gerar(minha); }); }, 350);
  }

  function gerar(minha) {
    if (minha !== vez) return;
    var s = A.state, XLSX = window.XLSX;
    var iso = $('dt').value || A.todayISO(), d = iso.split('-'), filial = $('selFilial').value;
    var pts = s.result.patients;
    var ws = s.wb.Sheets[s.wb.SheetNames[s.aba]];
    var inicio = ws && ws['!ref'] ? XLSX.utils.decode_range(ws['!ref']).s.r : 0;
    var grade = FPGrade.montarGrade(XLSX, ws, inicio + s.layout.headerRow, s.aba);
    var ac = {
      filial: filial, data: d[2] + '/' + d[1] + '/' + d[0],
      linhas: pts.map(function (p) { return { colab: p.colab || '', pac: p.pac || '', valor: p.val != null ? A.C.fmtBRL(p.val) : '' }; })
    };
    return envio
      .then(function () { return A.lib('jszip', 'JSZip'); })
      .then(function (JSZip) { return A.C.generate(JSZip, A.modelo(), pts, { filial: filial, date: iso }, 'uint8array'); })
      .then(function (docx) { if (minha === vez) return enviar('docx', docx); })
      .then(function () {
        if (minha !== vez) return null;
        return T.invoke('fp_gerar', { pedido: { grade: grade, ac: ac, sufixo: filial + ' ' + d[2] + '-' + d[1] + '-' + d[0] } });
      })
      .then(function (r) { if (r && minha === vez) { gerado = r; estado('pronto'); } })
      .catch(function (e) { if (minha === vez) estado('erro', String(e && e.message || e)); });
  }

  $('selFilial').addEventListener('change', agendar);
  $('dt').addEventListener('change', agendar);

  // ---------- botões ----------
  $('roboImprimir').addEventListener('click', function () {
    T.invoke('fp_abrir_pdf').then(function () { A.toast('Abrindo o PDF… use Ctrl+P para imprimir'); }, function (e) { estado('erro', String(e)); });
  });

  $('roboFinalizar').addEventListener('click', function () {
    var dlg = TA.dialog;
    if (!dlg || !dlg.open) { estado('erro', 'Caixa de diálogo indisponível.'); return; }
    dlg.open({ directory: true, multiple: false, title: 'Onde salvar o PDF, o Word e o Excel?', defaultPath: info.documentos || undefined })
      .then(function (destino) {
        if (!destino) return; // cancelou: nada muda
        if (Array.isArray(destino)) destino = destino[0];
        var b = $('roboFinalizar'); b.disabled = true; b.textContent = 'Salvando…';
        return T.invoke('fp_finalizar', { destino: destino }).then(function (r) {
          vez++; clearTimeout(timer); gerado = null;
          A.limpar();
          estado('espera');
          var box = $('msg'); // o cartão "Impressão" some junto com o relatório: o aviso fica no topo
          box.className = 'msg ok'; box.textContent = '';
          var t = document.createElement('b'); t.textContent = 'Sessão finalizada. '; box.appendChild(t);
          box.appendChild(document.createTextNode(
            r.apagado ? 'O relatório "' + r.apagado + '" foi para a Lixeira.'
              : 'O relatório não estava na pasta FP, então não apaguei nada.'));
          var ul = document.createElement('ul');
          r.salvos.forEach(function (c) { var li = document.createElement('li'); li.textContent = c; ul.appendChild(li); });
          box.appendChild(ul);
          if (r.aviso) { var w = document.createElement('p'); w.className = 'aviso'; w.textContent = r.aviso; box.appendChild(w); }
          A.toast('Arquivos salvos');
        }).catch(function (e) {
          // nada foi apagado: a sessão continua e dá para tentar de novo
          if (gerado) { estado('pronto'); A.showMsg($('msgRobo'), 'err', String(e)); } else estado('erro', String(e));
        }).then(function () { b.textContent = 'Finalizar sessão'; });
      });
  });

  // ---------- versão e "Verificar atualizações" ----------
  var btnAt = $('btnAtualizar');
  T.invoke('app_version').then(function (v) { $('appVersao').textContent = 'Versão ' + v; }, function () {});
  btnAt.addEventListener('click', function () {
    var at = window.FPAtualizador;
    if (!at) { A.toast('Atualizador indisponível'); return; }
    btnAt.disabled = true; btnAt.textContent = 'Verificando…';
    at.verificar().then(function (r) {
      if (r.estado === 'atualizado') A.toast('Você já está na versão mais nova');
      else if (r.estado === 'verificando') A.toast('Já estou verificando, aguarde');
      else if (r.estado === 'erro') A.toast('Não consegui verificar agora. Confira a internet.');
      // 'nova': a tela de atualização já aparece e o app reabre sozinho
    }).then(function () { btnAt.disabled = false; btnAt.textContent = 'Verificar atualizações'; });
  });

  window.FPRobo = { relatorioLido: relatorioLido, agendar: agendar };
})();
