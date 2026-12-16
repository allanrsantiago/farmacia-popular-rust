//! Robô do Gerador FP.
//!
//! Recebe o relatório do Big (já lido pela página, célula por célula, como aparece no
//! Excel) e o acompanhamento (uma linha por transação) e produz:
//!   * `planilha_sem_stu`: o próprio .xlsx do relatório sem as colunas S, T e U, com as
//!     colunas na largura do conteúdo e pronto para imprimir: folha deitada, todas as
//!     colunas na largura de uma folha (as linhas continuam nas folhas seguintes) e o
//!     cabeçalho repetido no topo de cada folha;
//!   * `pdf_para_imprimir`: um PDF só com tudo o que vai para a impressora — primeiro a
//!     planilha de acompanhamento (igual ao Word), depois o relatório do jeito acima.
//!
//! Não depende do Tauri: dá para testar em qualquer computador com `cargo test`.

pub mod formatacao;
mod metricas;
pub mod pdf;
pub mod xls;

use formatacao::{Formatacao, Vertical};

use pdf::{Alinhamento, Documento, Fonte, Pagina, A4_ALTURA, A4_LARGURA};
use serde::Deserialize;

/// Colunas tiradas do relatório: S, T e U (contando de zero: A = 0).
pub const COLUNAS_REMOVIDAS: [usize; 3] = [18, 19, 20];

/// Logo da Francy (o mesmo do modelo do Word).
pub const LOGO: &[u8] = include_bytes!("../assets/logo.jpg");

// ---------------------------------------------------------------------------
// Dados recebidos da página
// ---------------------------------------------------------------------------

/// Uma célula como o Excel mostra: o texto e se é número (número fica à direita).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Celula {
    #[serde(default)]
    pub t: String,
    #[serde(default)]
    pub n: bool,
    /// Valor do número (para a planilha recriada a partir de um .xls continuar com números).
    #[serde(default)]
    pub v: Option<f64>,
}

/// Células mescladas numa linha (de `c0` até `c1`).
#[derive(Debug, Clone, Deserialize)]
pub struct Mescla {
    pub r: usize,
    pub c0: usize,
    pub c1: usize,
}

/// O relatório inteiro, a partir da célula A1.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Grade {
    pub linhas: Vec<Vec<Celula>>,
    /// Linha do cabeçalho ("Descrição do Produto"…), contando de zero.
    pub cabecalho: usize,
    #[serde(default)]
    pub mescladas: Vec<Mescla>,
    /// Aba do relatório usada (contando de zero).
    #[serde(default)]
    pub aba: usize,
    /// Formatação lida do .xlsx original (cores, negrito, bordas…); `None` = sem formatação.
    #[serde(skip)]
    pub formato: Option<Formatacao>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LinhaAcompanhamento {
    #[serde(default)]
    pub colab: String,
    #[serde(default)]
    pub pac: String,
    #[serde(default)]
    pub valor: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Acompanhamento {
    pub filial: String,
    /// "dd/mm/aaaa"
    pub data: String,
    pub linhas: Vec<LinhaAcompanhamento>,
}

// ---------------------------------------------------------------------------
// Relatório sem S, T e U + largura das colunas
// ---------------------------------------------------------------------------

/// Nova posição de uma coluna depois de tirar S, T e U (`None` = foi removida).
fn nova_coluna(c: usize) -> Option<usize> {
    if COLUNAS_REMOVIDAS.contains(&c) {
        return None;
    }
    Some(c - COLUNAS_REMOVIDAS.iter().filter(|&&r| r < c).count())
}

impl Grade {
    /// A mesma grade sem as colunas S, T e U, e sem as linhas vazias do fim.
    pub fn sem_stu(&self) -> Grade {
        let mut linhas: Vec<Vec<Celula>> = self
            .linhas
            .iter()
            .map(|l| {
                let mut nova: Vec<Celula> = l.iter().enumerate().filter(|(c, _)| nova_coluna(*c).is_some()).map(|(_, x)| x.clone()).collect();
                while nova.last().is_some_and(|x| x.t.trim().is_empty()) {
                    nova.pop();
                }
                nova
            })
            .collect();
        while linhas.len() > self.cabecalho + 1 && linhas.last().is_some_and(|l| l.is_empty()) {
            linhas.pop();
        }
        let mescladas = self
            .mescladas
            .iter()
            .filter_map(|m| {
                let cols: Vec<usize> = (m.c0..=m.c1).filter_map(nova_coluna).collect();
                Some(Mescla { r: m.r, c0: *cols.first()?, c1: *cols.last()? })
            })
            .filter(|m| m.c1 > m.c0)
            .collect();
        let formato = self.formato.as_ref().map(|f| Formatacao {
            celulas: f.celulas.iter().map(|l| l.iter().enumerate().filter(|(c, _)| nova_coluna(*c).is_some()).map(|(_, e)| e.clone()).collect()).collect(),
            alturas: f.alturas.clone(),
            larguras: f.larguras.as_ref().map(|l| l.iter().enumerate().filter(|(c, _)| nova_coluna(*c).is_some()).map(|(_, w)| *w).collect()),
        });
        Grade { linhas, cabecalho: self.cabecalho, mescladas, aba: self.aba, formato }
    }

    /// A mesma grade com a formatação do .xlsx original (se der para ler).
    pub fn com_formatacao(&self, original: Option<&[u8]>) -> Grade {
        let mut g = self.clone();
        // .xlsx (Excel novo) ou .xls (Excel 97-2003, como o Big exporta)
        g.formato = original.and_then(|o| {
            formatacao::ler(o, self.aba, self.linhas.len(), self.colunas()).or_else(|| xls::ler(o, self.aba, self.linhas.len(), self.colunas()))
        });
        g
    }

    pub fn colunas(&self) -> usize {
        self.linhas.iter().map(|l| l.len()).max().unwrap_or(0)
    }

    fn texto(&self, r: usize, c: usize) -> &str {
        self.linhas.get(r).and_then(|l| l.get(c)).map(|x| x.t.trim()).unwrap_or("")
    }

    fn mescla_em(&self, r: usize, c: usize) -> Option<&Mescla> {
        self.mescladas.iter().find(|m| m.r == r && m.c0 <= c && c <= m.c1)
    }

    /// Até que coluna o texto da célula pode ocupar: as vizinhas da direita vazias (como no
    /// Excel, o texto "passa por cima" delas) ou o fim da mescla.
    fn alcance(&self, r: usize, c: usize, ncols: usize) -> usize {
        if let Some(m) = self.mescla_em(r, c) {
            return m.c1;
        }
        let cel = &self.linhas[r][c];
        if cel.n {
            return c;
        }
        let mut k = c;
        while k + 1 < ncols && self.texto(r, k + 1).is_empty() && self.mescla_em(r, k + 1).is_none() {
            k += 1;
        }
        k
    }
}

/// Tamanho da letra do relatório antes de reduzir para caber (Arial 10, parecido com a Calibri 11 do Excel).
const FONTE_PLANILHA: f64 = 10.0;
/// Folga de cada lado do texto dentro da coluna.
const FOLGA: f64 = 3.0;
/// Coluna vazia fica estreitinha (só um respiro).
const COLUNA_MINIMA: f64 = 6.0;

/// Fonte e tamanho (no PDF) de uma célula: os do Excel, ou, sem formatação, Arial 10
/// com o cabeçalho em negrito.
fn fonte_celula(g: &Grade, r: usize, c: usize) -> (Fonte, f64) {
    match &g.formato {
        Some(f) => {
            let e = f.estilo(r, c).cloned().unwrap_or_default();
            let fonte = match (e.negrito, e.italico) {
                (true, true) => Fonte::NegritoItalico,
                (true, false) => Fonte::Negrito,
                (false, true) => Fonte::Italico,
                (false, false) => Fonte::Normal,
            };
            (fonte, e.tamanho)
        }
        None => (if r == g.cabecalho { Fonte::Negrito } else { Fonte::Normal }, FONTE_PLANILHA),
    }
}

fn quebra_texto(g: &Grade, r: usize, c: usize) -> bool {
    g.formato.as_ref().and_then(|f| f.estilo(r, c)).is_some_and(|e| e.quebrar)
}

/// Altura da linha no PDF (antes da escala).
fn altura_linha(g: &Grade, r: usize) -> f64 {
    g.formato.as_ref().and_then(|f| f.alturas.get(r).copied()).unwrap_or(R_ALTURA_LINHA)
}

/// Largura de cada coluna (em pontos, no tamanho normal da letra), do tamanho do conteúdo,
/// como o "auto ajuste" do Excel. Texto que passa por cima das vizinhas vazias não alarga a coluna.
pub fn larguras(g: &Grade) -> Vec<f64> {
    let ncols = g.colunas();
    // com o arquivo original: as larguras dele, como o Excel imprime
    if let Some(orig) = g.formato.as_ref().and_then(|f| f.larguras.as_ref()) {
        return (0..ncols).map(|c| orig.get(c).copied().unwrap_or(48.75)).collect();
    }
    let mut w = vec![COLUNA_MINIMA; ncols];
    let mut largos: Vec<(usize, usize, f64)> = Vec::new();
    for (r, linha) in g.linhas.iter().enumerate() {
        for (c, cel) in linha.iter().enumerate() {
            let t = cel.t.trim();
            if t.is_empty() || g.mescla_em(r, c).is_some_and(|m| m.c0 != c) {
                continue;
            }
            let (fonte, tam) = fonte_celula(g, r, c);
            // texto com "quebrar texto automaticamente": basta caber a palavra maior
            let medida = if quebra_texto(g, r, c) {
                t.split_whitespace().map(|p| pdf::largura(p, fonte, tam)).fold(0.0, f64::max)
            } else {
                pdf::largura(t, fonte, tam)
            };
            let precisa = medida + 2.0 * FOLGA;
            let ate = g.alcance(r, c, ncols);
            if ate == c {
                w[c] = w[c].max(precisa);
            } else {
                largos.push((c, ate, precisa));
            }
        }
    }
    // primeiro os que ocupam menos colunas (ex.: a data que só invade a vizinha) e depois os
    // mais largos (títulos), para um título não alargar uma coluna que a data já alargaria
    largos.sort_by_key(|&(c, ate, _)| ate - c);
    for (c, ate, precisa) in largos {
        let tem: f64 = w[c..=ate].iter().sum();
        if tem < precisa {
            w[c] += precisa - tem;
        }
    }
    w
}

/// Largura em pontos → largura do Excel (em "caracteres", 7 pixels cada).
pub fn largura_excel(pontos: f64) -> f64 {
    ((pontos / 0.75) / 7.0 * 100.0).round() / 100.0
}

// ---------------------------------------------------------------------------
// .xlsx sem S, T e U, pronto para imprimir
// ---------------------------------------------------------------------------

fn letra(c: usize) -> String {
    let mut n = c + 1;
    let mut s = String::new();
    while n > 0 {
        let m = (n - 1) % 26;
        s.insert(0, (b'A' + m as u8) as char);
        n = (n - 1) / 26;
    }
    s
}

fn preparar_impressao(ws: &mut umya_spreadsheet::Worksheet, aba: usize, linha_cabecalho: usize, larg: &[f64]) {
    use umya_spreadsheet::{DefinedName, OrientationValues};
    for (c, p) in larg.iter().enumerate() {
        ws.column_dimension_mut(&letra(c)).set_width(largura_excel(*p));
    }
    let ps = ws.page_setup_mut();
    ps.set_orientation(OrientationValues::Landscape);
    ps.set_paper_size(9); // A4
    ps.set_fit_to_page(true);
    ps.set_fit_to_width(1); // todas as colunas na largura de uma folha
    ps.set_fit_to_height(0); // quantas folhas forem precisas para as linhas
    let pm = ws.page_margins_mut();
    pm.set_left(0.25);
    pm.set_right(0.25);
    pm.set_top(0.75);
    pm.set_bottom(0.75);
    pm.set_header(0.3);
    pm.set_footer(0.3);
    // cabeçalho repetido no topo de cada folha
    let nome = ws.name().replace('\'', "''");
    ws.defined_names_mut().retain(|d| d.name() != "_xlnm.Print_Titles");
    let mut titulos = DefinedName::default();
    titulos.set_name("_xlnm.Print_Titles");
    titulos.set_address(format!("'{nome}'!${0}:${0}", linha_cabecalho + 1));
    titulos.set_local_sheet_id(aba as u32);
    ws.add_defined_names(titulos);
}

/// Gera o .xlsx do relatório sem as colunas S, T e U, pronto para imprimir.
///
/// Usa o arquivo original (mantém formatação, números e datas). Se não der para abri-lo
/// (ex.: relatório em .xls antigo ou .csv), monta uma planilha nova com o que a página leu.
pub fn planilha_sem_stu(original: Option<&[u8]>, grade: &Grade) -> Result<Vec<u8>, String> {
    let limpa = grade.com_formatacao(original).sem_stu();
    let larg = larguras(&limpa);
    let livro = original.and_then(|bytes| umya_spreadsheet::reader::xlsx::read_reader(std::io::Cursor::new(bytes.to_vec()), true).ok());
    let (mut livro, aba) = match livro {
        Some(mut l) if l.sheet(grade.aba).is_ok() => {
            let ws = l.sheet_mut(grade.aba).unwrap();
            ws.remove_column("S", 3);
            (l, grade.aba)
        }
        _ => {
            // .xls (ou .csv): planilha nova com os valores lidos e, se houver, a formatação original
            let mut l = umya_spreadsheet::new_file();
            let ws = l.sheet_mut(0).unwrap();
            let _ = ws.set_name("Relatório");
            recriar_planilha(ws, &limpa);
            (l, 0)
        }
    };
    let ws = livro.sheet_mut(aba).map_err(|e| format!("aba do relatório não encontrada: {e}"))?;
    preparar_impressao(ws, aba, limpa.cabecalho, &larg);
    let mut saida = std::io::Cursor::new(Vec::new());
    umya_spreadsheet::writer::xlsx::write_writer(&livro, &mut saida).map_err(|e| format!("não consegui montar a planilha: {e}"))?;
    Ok(saida.into_inner())
}

fn argb([r, g, b]: [f64; 3]) -> String {
    let v = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("FF{:02X}{:02X}{:02X}", v(r), v(g), v(b))
}

/// Escreve valores e formatação da grade numa aba nova (relatório que veio em .xls).
fn recriar_planilha(ws: &mut umya_spreadsheet::Worksheet, g: &Grade) {
    use umya_spreadsheet::{Border, HorizontalAlignmentValues as H, VerticalAlignmentValues as V};
    let f = g.formato.as_ref();
    let ncols = g.colunas();
    for r in 0..g.linhas.len() {
        for c in 0..ncols {
            let cel = g.linhas[r].get(c);
            let est = f.and_then(|f| f.estilo(r, c));
            let t = cel.map(|x| x.t.trim()).unwrap_or("");
            if t.is_empty() && est.is_none() {
                continue;
            }
            let celula = ws.cell_mut((c as u32 + 1, r as u32 + 1));
            match cel {
                Some(x) if x.n && x.v.is_some() => {
                    celula.set_value_number(x.v.unwrap());
                }
                _ if !t.is_empty() => {
                    celula.set_value_string(t);
                }
                _ => {}
            }
            let Some(e) = est else { continue };
            let st = celula.style_mut();
            {
                let fonte = st.font_mut();
                fonte.set_name(e.fonte_nome.clone().unwrap_or_else(|| "Arial".into()));
                fonte.set_size(e.tamanho / formatacao::fator_fonte(e.fonte_nome.as_deref().unwrap_or("Arial")));
                fonte.set_bold(e.negrito);
                fonte.set_italic(e.italico);
                if let Some(cor) = e.cor {
                    fonte.color_mut().set_argb_str(argb(cor));
                }
            }
            if let Some(fundo) = e.fundo {
                st.set_background_color_solid(argb(fundo));
            }
            let bordas = st.borders_mut();
            for (k, b) in e.bordas.iter().enumerate() {
                let Some(b) = b else { continue };
                let estilo = if b.dupla {
                    Border::BORDER_DOUBLE
                } else if b.tracejada {
                    if b.largura >= 1.0 { Border::BORDER_MEDIUMDASHED } else { Border::BORDER_DASHED }
                } else if b.largura >= 1.5 {
                    Border::BORDER_THICK
                } else if b.largura >= 1.0 {
                    Border::BORDER_MEDIUM
                } else if b.largura < 0.5 {
                    Border::BORDER_HAIR
                } else {
                    Border::BORDER_THIN
                };
                let lado = match k {
                    0 => bordas.left_mut(),
                    1 => bordas.right_mut(),
                    2 => bordas.top_mut(),
                    _ => bordas.bottom_mut(),
                };
                lado.set_border_style(estilo);
                let mut cor = umya_spreadsheet::Color::default();
                cor.set_argb_str(argb(b.cor));
                lado.set_color(cor);
            }
            let al = st.alignment_mut();
            if let Some(h) = e.horizontal {
                al.set_horizontal(match h {
                    Alinhamento::Esquerda => H::Left,
                    Alinhamento::Centro => H::Center,
                    Alinhamento::Direita => H::Right,
                });
            }
            al.set_vertical(match e.vertical {
                Vertical::Cima => V::Top,
                Vertical::Meio => V::Center,
                Vertical::Baixo => V::Bottom,
            });
            al.set_wrap_text(e.quebrar);
            if let Some(fmt) = e.formato_num.as_deref().filter(|f| *f != "General") {
                st.number_format_mut().set_format_code(fmt);
            }
        }
    }
    if let Some(f) = f {
        for (r, h) in f.alturas.iter().enumerate().take(g.linhas.len()) {
            ws.row_dimension_mut(r as u32 + 1).set_height(*h).set_custom_height(true);
        }
    }
    for m in &g.mescladas {
        ws.add_merge_cells(format!("{}{}:{}{}", letra(m.c0), m.r + 1, letra(m.c1), m.r + 1));
    }
}

// ---------------------------------------------------------------------------
// PDF: acompanhamento (igual ao Word) + relatório
// ---------------------------------------------------------------------------

/// Quantas páginas de cada parte o PDF tem.
#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct Paginas {
    pub acompanhamento: usize,
    pub relatorio: usize,
}

/// PDF com tudo para imprimir: o acompanhamento e, em seguida, o relatório sem S, T e U,
/// com a formatação do Excel (`original` = o .xlsx do relatório).
pub fn pdf_para_imprimir(ac: &Acompanhamento, grade: &Grade, original: Option<&[u8]>) -> (Vec<u8>, Paginas) {
    let mut doc = Documento::default();
    desenhar_acompanhamento(&mut doc, ac);
    let a = doc.total_paginas();
    desenhar_relatorio(&mut doc, &grade.com_formatacao(original).sem_stu());
    let total = doc.total_paginas();
    (doc.montar(Some(LOGO)), Paginas { acompanhamento: a, relatorio: total - a })
}

// Medidas do modelo do Word (A4 deitada; margens 3 cm em cima/embaixo e 2,5 cm nos lados).
const W_ESQ: f64 = 70.85;
const W_TOPO: f64 = 85.05;
const W_BASE: f64 = A4_ALTURA - 85.05;
const W_LARGURA: f64 = 699.7;
const W_COLUNAS: [f64; 4] = [84.15, 185.0, 335.0, 95.55]; // QUANTIDADE | VENDEDOR | CLIENTE | VALOR
const W_LINHA: f64 = 12.65; // Arial 11, espaçamento simples
const W_LETRA: f64 = 11.0;
const BORDA: f64 = 0.5;

fn desenhar_acompanhamento(doc: &mut Documento, ac: &Acompanhamento) {
    let p = doc.nova_pagina();
    // 1ª tabela: logo + título, e a linha da filial e data
    let (x0, y0) = (W_ESQ, W_TOPO);
    let h1 = 49.0;
    let h2 = 19.3;
    p.logo(x0, y0, 77.25, 48.75);
    let livre = x0 + 77.25;
    p.texto_alinhado(livre, x0 + W_LARGURA - livre, y0 + 34.0, 16.0, Fonte::NegritoItalico, Alinhamento::Centro, "PLANILHA DE ACOMPANHAMENTO DE FARMÁCIA POPULAR");
    let sub = format!("FARMÁCIA POPULAR ({}) – {}", ac.filial, ac.data);
    p.texto_alinhado(x0, W_LARGURA, y0 + h1 + 15.3, 16.0, Fonte::Negrito, Alinhamento::Centro, &sub);
    p.retangulo(x0, y0, W_LARGURA, h1 + h2, BORDA);
    p.linha(x0, y0 + h1, x0 + W_LARGURA, y0 + h1, BORDA, 0.0);

    // 2ª tabela: uma linha por transação (no mínimo 19 linhas, como o modelo)
    let mut y = y0 + h1 + h2 + 22.0;
    let cabecalho = ["QUANTIDADE", "VENDEDOR", "CLIENTE", "VALOR"].map(String::from);
    y = linha_acompanhamento(p, y, &cabecalho, true);
    let n = ac.linhas.len().max(19);
    for i in 0..n {
        let l = ac.linhas.get(i);
        let vals = [
            (i + 1).to_string(),
            l.map(|l| l.colab.clone()).unwrap_or_default(),
            l.map(|l| l.pac.clone()).unwrap_or_default(),
            l.map(|l| l.valor.clone()).unwrap_or_default(),
        ];
        let h = altura_acompanhamento(&vals);
        if y + h > W_BASE {
            // continua na folha seguinte, repetindo o cabeçalho da tabela
            let p2 = doc.nova_pagina();
            y = linha_acompanhamento(p2, W_TOPO, &cabecalho, true);
        }
        y = linha_acompanhamento(doc.pagina_atual(), y, &vals, false);
    }

    // assinatura: as três linhas ficam sempre juntas na mesma folha
    let passo = W_LETRA * 1.15 * 1.079; // linha do parágrafo do Word (1,08)
    let bloco = 12.0 + 3.0 * passo + 2.0 * 8.0;
    if y + bloco > W_BASE {
        doc.nova_pagina();
        y = W_TOPO - 12.0;
    }
    let p = doc.pagina_atual();
    let direita = W_ESQ + W_LARGURA - 5.4;
    let mut base = y + 12.0 + 10.2;
    for t in [
        "ASSINATURA DO RESPONSAVEL QUE CONFERIU E ORGANIZOU O RELATORIO.",
        "________________________________________________________________",
        "IMPRIMIR NO VERSO O RELATORIO DO BIG.",
    ] {
        let w = pdf::largura(t, Fonte::Italico, W_LETRA);
        p.texto(direita - w, base, W_LETRA, Fonte::Italico, t);
        base += passo + 8.0;
    }
}

fn linhas_celula(texto: &str, coluna: usize, negrito: bool) -> Vec<String> {
    let fonte = if negrito { Fonte::Negrito } else { Fonte::Normal };
    pdf::quebrar(texto, fonte, W_LETRA, W_COLUNAS[coluna] - 10.8)
}

fn altura_acompanhamento(vals: &[String; 4]) -> f64 {
    let n = (0..4).map(|c| linhas_celula(&vals[c], c, c == 0).len()).max().unwrap_or(1);
    n as f64 * W_LINHA + 0.35
}

/// Desenha uma linha da tabela do acompanhamento a partir de `y` e devolve onde ela termina.
fn linha_acompanhamento(p: &mut Pagina, y: f64, vals: &[String; 4], cabecalho: bool) -> f64 {
    let h = altura_acompanhamento(vals);
    let mut x = W_ESQ;
    for (c, w) in W_COLUNAS.iter().enumerate() {
        let negrito = cabecalho || c == 0;
        let fonte = if negrito { Fonte::Negrito } else { Fonte::Normal };
        for (i, l) in linhas_celula(&vals[c], c, negrito).iter().enumerate() {
            p.texto_alinhado(x, *w, y + 10.5 + i as f64 * W_LINHA, W_LETRA, fonte, Alinhamento::Centro, l);
        }
        p.retangulo(x, y, *w, h, BORDA);
        x += w;
    }
    y + h
}

// Relatório: margens "estreitas" do Excel (0,25" nos lados, 0,75" em cima e embaixo).
const R_ESQ: f64 = 18.0;
const R_TOPO: f64 = 54.0;
const R_BASE: f64 = A4_ALTURA - 54.0;
const R_LARGURA: f64 = A4_LARGURA - 36.0;
const R_ALTURA_LINHA: f64 = 13.5;

/// Escala para todas as colunas caberem na largura da folha (como o "ajustar a 1 página
/// de largura" do Excel, que usa porcentagem inteira).
pub fn escala(larg: &[f64]) -> f64 {
    let total: f64 = larg.iter().sum();
    if total <= R_LARGURA {
        return 1.0;
    }
    ((R_LARGURA / total * 100.0).floor() / 100.0).max(0.1)
}

fn desenhar_relatorio(doc: &mut Documento, g: &Grade) {
    if g.linhas.iter().all(|l| l.iter().all(|c| c.t.trim().is_empty())) {
        return;
    }
    let larg = larguras(g);
    let s = escala(&larg);
    let xs: Vec<f64> = larg.iter().scan(R_ESQ, |x, w| { let a = *x; *x += w * s; Some(a) }).collect();
    let largura_total: f64 = larg.iter().sum::<f64>() * s;
    let ncols = g.colunas();

    let mut p = doc.nova_pagina();
    let mut y = R_TOPO;
    for r in 0..g.linhas.len() {
        let h = altura_linha(g, r) * s;
        if y + h > R_BASE {
            p = doc.nova_pagina();
            y = R_TOPO;
            if r > g.cabecalho {
                y = linha_relatorio(p, g, g.cabecalho, y, &xs, &larg, s, ncols, largura_total);
            }
        }
        y = linha_relatorio(p, g, r, y, &xs, &larg, s, ncols, largura_total);
    }
}

#[allow(clippy::too_many_arguments)]
fn linha_relatorio(p: &mut Pagina, g: &Grade, r: usize, y: f64, xs: &[f64], larg: &[f64], s: f64, ncols: usize, largura_total: f64) -> f64 {
    let h = altura_linha(g, r) * s;
    let faixa = |c0: usize, c1: usize| larg[c0..=c1.min(larg.len() - 1)].iter().sum::<f64>() * s;
    let mescla = |c: usize| g.mescla_em(r, c).map(|m| (m.c0, m.c1)).unwrap_or((c, c));

    // 1) cor de fundo (célula mesclada usa a da primeira)
    if let Some(f) = &g.formato {
        for c in 0..ncols {
            let (c0, c1) = mescla(c);
            if c != c0 {
                continue;
            }
            if let Some(cor) = f.estilo(r, c0).and_then(|e| e.fundo) {
                p.preencher_cor(xs[c0], y, faixa(c0, c1), h, cor);
            }
        }
    }

    // 2) textos
    for (c, cel) in g.linhas[r].iter().enumerate() {
        let t = cel.t.trim();
        if t.is_empty() || g.mescla_em(r, c).is_some_and(|m| m.c0 != c) {
            continue;
        }
        let est = g.formato.as_ref().and_then(|f| f.estilo(r, c));
        let (fonte, tam0) = fonte_celula(g, r, c);
        let tam = tam0 * s;
        let alinhar = est.and_then(|e| e.horizontal).unwrap_or(if cel.n { Alinhamento::Direita } else { Alinhamento::Esquerda });
        let mesclada = g.mescla_em(r, c).is_some();
        // texto à esquerda "passa por cima" das vizinhas vazias, como no Excel
        let ate = if mesclada || matches!(alinhar, Alinhamento::Esquerda) { g.alcance(r, c, ncols) } else { c };
        let x = xs[c];
        let w = faixa(c, ate);
        let folga = FOLGA * s;
        let cor = est.and_then(|e| e.cor);
        let vertical = est.map(|e| e.vertical).unwrap_or(if g.formato.is_some() { Vertical::Baixo } else { Vertical::Meio });
        let linhas = if est.is_some_and(|e| e.quebrar) { pdf::quebrar(t, fonte, tam, w - 2.0 * folga) } else { vec![t.to_string()] };
        let passo = tam * 1.2;
        let bloco = passo * (linhas.len() as f64 - 1.0);
        let primeira = match vertical {
            Vertical::Cima => y + 1.5 * s + tam * 0.8,
            Vertical::Meio => y + (h - bloco) * 0.5 + tam * 0.35,
            Vertical::Baixo => y + h - bloco - tam * 0.22 - 1.2 * s,
        };
        let corta = linhas.len() > 1 || linhas.iter().any(|l| pdf::largura(l, fonte, tam) > w - 2.0 * folga + 0.01);
        if corta {
            p.recortar(x, y, w, h);
        }
        for (i, l) in linhas.iter().enumerate() {
            p.texto_cor(x + folga, w - 2.0 * folga, primeira + i as f64 * passo, tam, fonte, alinhar, l, cor);
        }
        if corta {
            p.fim_recorte();
        }
    }

    // 3) bordas (as de dentro de uma célula mesclada não aparecem, como no Excel)
    match &g.formato {
        Some(f) => {
            for c in 0..ncols {
                let Some(e) = f.estilo(r, c) else { continue };
                let (c0, c1) = mescla(c);
                let (x0, x1) = (xs[c], xs[c] + larg[c] * s);
                let lados = [
                    (e.bordas[0].filter(|_| c == c0), x0, y, x0, y + h),
                    (e.bordas[1].filter(|_| c == c1), x1, y, x1, y + h),
                    (e.bordas[2], x0, y, x1, y),
                    (e.bordas[3], x0, y + h, x1, y + h),
                ];
                for (b, ax, ay, bx, by) in lados {
                    let Some(b) = b else { continue };
                    let esp = (b.largura * s).max(0.25);
                    if b.dupla {
                        let d = 0.75 * s;
                        let (dx, dy) = if ax == bx { (d, 0.0) } else { (0.0, d) };
                        p.linha_cor(ax - dx, ay - dy, bx - dx, by - dy, esp, b.cor, false);
                        p.linha_cor(ax + dx, ay + dy, bx + dx, by + dy, esp, b.cor, false);
                    } else {
                        p.linha_cor(ax, ay, bx, by, esp, b.cor, b.tracejada);
                    }
                }
            }
        }
        None => {
            if r == g.cabecalho {
                p.linha(R_ESQ, y + h, R_ESQ + largura_total, y + h, 0.6, 0.35);
            }
        }
    }
    y + h
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cel(t: &str) -> Celula {
        Celula { t: t.into(), n: false, v: None }
    }
    fn numc(t: &str) -> Celula {
        Celula { t: t.into(), n: true, v: None }
    }

    fn grade_exemplo() -> Grade {
        let mut cab: Vec<Celula> = (0..21).map(|i| cel(&format!("Coluna {}", letra(i)))).collect();
        cab[0] = cel("Data/Hora da Transação");
        cab[1] = Celula::default(); // como no Big: o título de A passa por cima de B
        let mut l1: Vec<Celula> = vec![Celula::default(); 21];
        l1[1] = cel("Nº do Lançamento da Transação: 1111111");
        let mut l2: Vec<Celula> = (0..21).map(|i| numc(&format!("{},5", i))).collect();
        l2[10] = cel("LOSARTANA 50MG C/30 CPR NEO QUIMICA");
        Grade { linhas: vec![vec![], vec![cel("Relatório")], cab, l1, l2, vec![], vec![]], cabecalho: 2, mescladas: vec![], aba: 0, formato: None }
    }

    #[test]
    fn tira_s_t_e_u() {
        let g = grade_exemplo().sem_stu();
        assert_eq!(g.colunas(), 18);
        assert_eq!(g.linhas[2][17].t, "Coluna R");
        assert_eq!(g.linhas.len(), 5, "linhas vazias do fim saem");
        assert_eq!(nova_coluna(17), Some(17));
        assert_eq!(nova_coluna(18), None);
        assert_eq!(nova_coluna(21), Some(18));
    }

    #[test]
    fn texto_que_passa_por_cima_nao_alarga_a_coluna() {
        let g = grade_exemplo().sem_stu();
        let w = larguras(&g);
        // B só tem o "Nº do Lançamento…", que ocupa as vizinhas vazias
        assert!(w[1] < 40.0, "{}", w[1]);
        // K tem o nome do produto inteiro
        assert!(w[10] >= pdf::largura("LOSARTANA 50MG C/30 CPR NEO QUIMICA", Fonte::Normal, 10.0));
        let s = escala(&w);
        assert!(w.iter().sum::<f64>() * s <= R_LARGURA + 0.01);
    }

    #[test]
    fn letras_das_colunas() {
        assert_eq!(letra(0), "A");
        assert_eq!(letra(17), "R");
        assert_eq!(letra(26), "AA");
    }

    #[test]
    fn pdf_tem_as_duas_partes() {
        let ac = Acompanhamento {
            filial: "F12".into(),
            data: "16/12/2026".into(),
            linhas: (0..30).map(|i| LinhaAcompanhamento { colab: "ATENDENTE".into(), pac: format!("PACIENTE {i}"), valor: "R$ 9,60".into() }).collect(),
        };
        let (bytes, pags) = pdf_para_imprimir(&ac, &grade_exemplo(), None);
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert_eq!(pags.acompanhamento, 2, "30 linhas não cabem numa folha");
        assert_eq!(pags.relatorio, 1);
    }
}
