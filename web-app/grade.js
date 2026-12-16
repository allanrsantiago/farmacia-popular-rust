// Monta a "grade" do relatório (a partir de A1) com o texto de cada célula como o Excel mostra.
(function (root) {
  function geral(v) {
    var n = Number(Number(v).toPrecision(11));
    return n.toLocaleString('pt-BR', { useGrouping: false, maximumFractionDigits: 10 });
  }
  function textoCelula(XLSX, c) {
    if (!c || c.v == null || c.v === '') return { t: '' };
    if (c.t === 'n') {
      var fmt = c.z || 'General';
      if (fmt !== 'General' && XLSX.SSF.is_date(fmt)) {
        var hora = /[hs]/i.test(String(fmt).replace(/\[[^\]]*\]|"[^"]*"/g, ''));
        return { t: XLSX.SSF.format(hora ? 'dd/mm/yyyy hh:mm:ss' : 'dd/mm/yyyy', c.v) };
      }
      if (fmt === 'General' || fmt === '@') return { t: geral(c.v), n: true, v: c.v };
      var w;
      try { w = XLSX.SSF.format(fmt, c.v); } catch (e) { w = geral(c.v); }
      // formatos do Excel em inglês (1,234.50) → como no Brasil (1.234,50)
      return { t: String(w).replace(/[.,]/g, function (m) { return m === '.' ? ',' : '.'; }).trim(), n: true, v: c.v };
    }
    if (c.t === 'd') {
      var d = c.v instanceof Date ? c.v : new Date(c.v), p = function (x) { return String(x).padStart(2, '0'); };
      return { t: p(d.getDate()) + '/' + p(d.getMonth() + 1) + '/' + d.getFullYear() };
    }
    if (c.t === 'b') return { t: c.v ? 'VERDADEIRO' : 'FALSO' };
    if (c.t === 'e') return { t: c.w || '#ERRO' };
    return { t: String(c.v) };
  }
  // linhaCabecalho: linha do cabeçalho contando de zero a partir da 1ª linha da planilha (A1)
  function montarGrade(XLSX, ws, linhaCabecalho, aba) {
    var grade = { linhas: [], cabecalho: linhaCabecalho, mescladas: [], aba: aba || 0 };
    if (!ws || !ws['!ref']) return grade;
    var R = XLSX.utils.decode_range(ws['!ref']);
    for (var r = 0; r <= R.e.r; r++) {
      var linha = [];
      for (var c = 0; c <= R.e.c; c++) linha.push(textoCelula(XLSX, ws[XLSX.utils.encode_cell({ r: r, c: c })]));
      while (linha.length && !linha[linha.length - 1].t) linha.pop();
      grade.linhas.push(linha);
    }
    (ws['!merges'] || []).forEach(function (m) {
      if (m.e.c > m.s.c) grade.mescladas.push({ r: m.s.r, c0: m.s.c, c1: m.e.c });
    });
    return grade;
  }
  var api = { montarGrade: montarGrade, textoCelula: textoCelula };
  if (typeof module !== 'undefined' && module.exports) module.exports = api; else root.FPGrade = api;
})(typeof window !== 'undefined' ? window : this);
