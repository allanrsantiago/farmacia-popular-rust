//! Formatação das células do relatório, lida do .xlsx original: negrito, itálico,
//! tamanho e cor da letra, cor de fundo, bordas, alinhamento e altura das linhas.
//! É o que o PDF usa para ficar parecido com o Excel.

use crate::pdf::Alinhamento;
use umya_spreadsheet::{BorderStyleValues, HorizontalAlignmentValues, PatternValues, VerticalAlignmentValues};

/// O PDF usa Arial 10 onde o Excel usa Calibri 11 (a Arial é mais larga): os tamanhos
/// das fontes estreitas como a Calibri são multiplicados por isto, mantendo as proporções.
pub const K: f64 = 10.0 / 11.0;

/// Fator do tamanho da letra para o PDF (que desenha tudo em Arial): fontes estreitas
/// (Calibri, Cambria) ficam um pouco menores; Arial, Tahoma, Verdana… ficam como estão.
pub fn fator_fonte(nome: &str) -> f64 {
    let n = nome.to_ascii_lowercase();
    if n.contains("calibri") || n.contains("cambria") || n.contains("aptos") { K } else { 1.0 }
}
/// Altura padrão de uma linha do Excel (Calibri 11), em pontos.
const ALTURA_PADRAO: f64 = 15.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Borda {
    pub largura: f64,
    pub cor: [f64; 3],
    pub tracejada: bool,
    pub dupla: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vertical {
    Cima,
    Meio,
    Baixo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Estilo {
    pub negrito: bool,
    pub italico: bool,
    /// Tamanho da letra no PDF (já multiplicado por `K`).
    pub tamanho: f64,
    /// Cor da letra (`None` = automática/preta).
    pub cor: Option<[f64; 3]>,
    pub fundo: Option<[f64; 3]>,
    /// Esquerda, direita, cima, baixo.
    pub bordas: [Option<Borda>; 4],
    /// `None` = "Geral" (número à direita, texto à esquerda).
    pub horizontal: Option<Alinhamento>,
    pub vertical: Vertical,
    pub quebrar: bool,
    /// Nome da fonte no Excel (para recriar a planilha a partir de um .xls).
    pub fonte_nome: Option<String>,
    /// Formato de número do Excel ("#,##0.00", "@"…).
    pub formato_num: Option<String>,
}

impl Default for Estilo {
    fn default() -> Self {
        Self {
            negrito: false,
            italico: false,
            tamanho: 11.0 * K,
            cor: None,
            fundo: None,
            bordas: [None; 4],
            horizontal: None,
            vertical: Vertical::Baixo,
            quebrar: false,
            fonte_nome: None,
            formato_num: None,
        }
    }
}

/// Formatação da grade inteira (mesmas linhas e colunas da grade).
#[derive(Debug, Clone, Default)]
pub struct Formatacao {
    pub celulas: Vec<Vec<Estilo>>,
    /// Altura de cada linha no PDF (pontos).
    pub alturas: Vec<f64>,
    /// Largura de cada coluna no arquivo original (pontos). `None` = calcular pelo conteúdo.
    pub larguras: Option<Vec<f64>>,
}

impl Formatacao {
    pub fn estilo(&self, r: usize, c: usize) -> Option<&Estilo> {
        self.celulas.get(r).and_then(|l| l.get(c))
    }
}

/// "FFRRGGBB" ou "RRGGBB" → RGB de 0 a 1. Totalmente transparente ("00000000") = sem cor.
fn hex_rgb(s: &str) -> Option<[f64; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() == 8 && s.starts_with("00") && s != "00000000" {
        // alfa zero com cor: o Excel ignora o alfa
    } else if s == "00000000" || s.is_empty() {
        return None;
    }
    let h = &s[s.len().saturating_sub(6)..];
    if h.len() != 6 {
        return None;
    }
    let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|x| x as f64 / 255.0);
    Some([v(0)?, v(2)?, v(4)?])
}

fn cor(c: &umya_spreadsheet::Color, tema: &umya_spreadsheet::drawing::Theme) -> Option<[f64; 3]> {
    if c.automatic() {
        return None;
    }
    hex_rgb(&c.argb_with_theme(tema))
}

fn borda(b: &umya_spreadsheet::Border, tema: &umya_spreadsheet::drawing::Theme) -> Option<Borda> {
    use BorderStyleValues as B;
    let (largura, tracejada, dupla) = match b.style() {
        B::None => return None,
        B::Hair => (0.25, false, false),
        B::Thin => (0.5, false, false),
        B::Dotted | B::Dashed | B::DashDot | B::DashDotDot | B::SlantDashDot => (0.5, true, false),
        B::Medium => (1.0, false, false),
        B::MediumDashed | B::MediumDashDot | B::MediumDashDotDot => (1.0, true, false),
        B::Thick => (1.5, false, false),
        B::Double => (0.5, false, true),
    };
    let cor = b.color().and_then(|c| cor(&c, tema)).unwrap_or([0.0; 3]);
    Some(Borda { largura, cor, tracejada, dupla })
}

fn estilo(s: &umya_spreadsheet::Style, tema: &umya_spreadsheet::drawing::Theme) -> Estilo {
    let mut e = Estilo::default();
    if let Some(f) = s.font() {
        e.negrito = f.bold();
        e.italico = f.italic();
        let fator = fator_fonte(f.name());
        e.tamanho = if f.size() > 0.0 { f.size() * fator } else { 11.0 * fator };
        e.fonte_nome = Some(f.name().to_string());
        e.cor = cor(f.color(), tema).filter(|c| *c != [0.0; 3]);
    }
    if let Some(p) = s.fill().and_then(|f| f.pattern_fill()) {
        if *p.pattern_type() == PatternValues::Solid {
            e.fundo = p.foreground_color().and_then(|c| cor(c, tema)).filter(|c| *c != [1.0; 3]);
        }
    }
    if let Some(b) = s.borders() {
        e.bordas = [borda(b.left(), tema), borda(b.right(), tema), borda(b.top(), tema), borda(b.bottom(), tema)];
    }
    if let Some(a) = s.alignment() {
        e.horizontal = match a.horizontal() {
            HorizontalAlignmentValues::Left => Some(Alinhamento::Esquerda),
            HorizontalAlignmentValues::Right => Some(Alinhamento::Direita),
            HorizontalAlignmentValues::Center | HorizontalAlignmentValues::CenterContinuous => Some(Alinhamento::Centro),
            _ => None,
        };
        e.vertical = match a.vertical() {
            VerticalAlignmentValues::Top => Vertical::Cima,
            VerticalAlignmentValues::Center | VerticalAlignmentValues::Distributed | VerticalAlignmentValues::Justify => Vertical::Meio,
            VerticalAlignmentValues::Bottom => Vertical::Baixo,
        };
        e.quebrar = a.wrap_text();
    }
    let codigo = s.number_format().map(|n| n.format_code().to_string()).unwrap_or_default();
    if !codigo.is_empty() {
        e.formato_num = Some(codigo);
    }
    e
}

/// Lê a formatação da aba `aba` do .xlsx original, para `linhas` × `colunas` células a
/// partir de A1. `None` se o arquivo não for um .xlsx legível (ex.: .xls antigo ou .csv).
pub fn ler(original: &[u8], aba: usize, linhas: usize, colunas: usize) -> Option<Formatacao> {
    let livro = umya_spreadsheet::reader::xlsx::read_reader(std::io::Cursor::new(original.to_vec()), true).ok()?;
    let tema = livro.theme();
    let ws = livro.sheet(aba).ok()?;
    let padrao = {
        let p = ws.sheet_format_properties();
        if p.default_row_height() > 0.0 { p.default_row_height() } else { ALTURA_PADRAO }
    };
    let mut f = Formatacao::default();
    for r in 0..linhas {
        let linha: Vec<Estilo> = (0..colunas).map(|c| estilo(ws.style((c as u32 + 1, r as u32 + 1)), tema)).collect();
        // altura: a escolhida no Excel ou, se automática, a da maior letra da linha
        let maior = linha.iter().map(|e| e.tamanho).fold(0.0_f64, f64::max);
        let auto = padrao.max(maior * 1.36);
        let altura = match ws.row_dimension(r as u32 + 1) {
            Some(row) if row.custom_height() && row.height() > 0.0 => row.height(),
            _ => auto,
        };
        f.alturas.push(altura);
        f.celulas.push(linha);
    }
    // larguras das colunas como estão no arquivo (Excel: caracteres de 7 pixels → pontos)
    let padrao_col = {
        let w = ws.sheet_format_properties().default_column_width();
        if w > 0.0 { w } else { 8.43 }
    };
    let mut larg = vec![padrao_col; colunas];
    let mut alguma = false;
    for col in ws.column_dimensions() {
        let c = col.col_num() as usize;
        if c >= 1 && c <= colunas {
            larg[c - 1] = if col.hidden() { 0.0 } else { col.width() };
            alguma = true;
        }
    }
    if alguma {
        f.larguras = Some(larg.iter().map(|w| (w * 7.0 + 0.5).floor() * 0.75).collect());
    }
    Some(f)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cores_em_hex() {
        assert_eq!(hex_rgb("FFFF0000"), Some([1.0, 0.0, 0.0]));
        assert_eq!(hex_rgb("00FF00"), Some([0.0, 1.0, 0.0]));
        assert_eq!(hex_rgb("00000000"), None);
        assert_eq!(hex_rgb(""), None);
    }
}
