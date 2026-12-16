//! Gerador de PDF mínimo, sem dependências: páginas A4 deitadas, texto em Arial
//! (as fontes Helvetica padrão do PDF, que os leitores mostram com a Arial), linhas,
//! retângulos e uma imagem JPEG (o logo). As coordenadas são em pontos, a partir
//! do canto de CIMA à esquerda (como numa folha), e convertidas aqui para o PDF.

use crate::metricas;

pub const A4_LARGURA: f64 = 841.89;
pub const A4_ALTURA: f64 = 595.28;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fonte {
    Normal,
    Negrito,
    Italico,
    NegritoItalico,
}

impl Fonte {
    fn nome(self) -> &'static str {
        match self {
            Fonte::Normal => "F1",
            Fonte::Negrito => "F2",
            Fonte::Italico => "F3",
            Fonte::NegritoItalico => "F4",
        }
    }
    fn larguras(self) -> &'static [u16; 256] {
        match self {
            Fonte::Normal | Fonte::Italico => &metricas::REGULAR,
            Fonte::Negrito | Fonte::NegritoItalico => &metricas::BOLD,
        }
    }
}

/// Converte o texto para a codificação WinAnsi (cp1252), a das fontes padrão do PDF.
/// Acentos do português, "º", "ª" e "–" estão todos nela; o que não estiver vira "?".
pub fn winansi(texto: &str) -> Vec<u8> {
    texto
        .chars()
        .map(|c| {
            let u = c as u32;
            match u {
                0x20..=0x7E | 0xA0..=0xFF => u as u8,
                0x09 | 0x0A | 0x0D => b' ',
                _ => match c {
                    '€' => 0x80, '‚' => 0x82, 'ƒ' => 0x83, '„' => 0x84, '…' => 0x85, '†' => 0x86,
                    '‡' => 0x87, 'ˆ' => 0x88, '‰' => 0x89, 'Š' => 0x8A, '‹' => 0x8B, 'Œ' => 0x8C,
                    'Ž' => 0x8E, '‘' => 0x91, '’' => 0x92, '“' => 0x93, '”' => 0x94, '•' => 0x95,
                    '–' => 0x96, '—' => 0x97, '˜' => 0x98, '™' => 0x99, 'š' => 0x9A, '›' => 0x9B,
                    'œ' => 0x9C, 'ž' => 0x9E, 'Ÿ' => 0x9F,
                    _ => b'?',
                },
            }
        })
        .collect()
}

/// Largura do texto, em pontos.
pub fn largura(texto: &str, fonte: Fonte, tamanho: f64) -> f64 {
    let w = fonte.larguras();
    winansi(texto).iter().map(|&b| w[b as usize] as f64).sum::<f64>() * tamanho / 1000.0
}

/// Corta o texto (com "…") para caber na largura dada.
pub fn encurtar(texto: &str, fonte: Fonte, tamanho: f64, max: f64) -> String {
    if largura(texto, fonte, tamanho) <= max {
        return texto.to_string();
    }
    let mut s: Vec<char> = texto.chars().collect();
    while !s.is_empty() {
        s.pop();
        let t: String = s.iter().collect::<String>().trim_end().to_string() + "…";
        if largura(&t, fonte, tamanho) <= max {
            return t;
        }
    }
    String::new()
}

/// Quebra o texto em linhas que caibam na largura (quebra entre palavras; palavra
/// maior que a linha é cortada por letra).
pub fn quebrar(texto: &str, fonte: Fonte, tamanho: f64, max: f64) -> Vec<String> {
    let mut linhas = Vec::new();
    let mut atual = String::new();
    for palavra in texto.split_whitespace() {
        let tentativa = if atual.is_empty() { palavra.to_string() } else { format!("{atual} {palavra}") };
        if largura(&tentativa, fonte, tamanho) <= max {
            atual = tentativa;
            continue;
        }
        if !atual.is_empty() {
            linhas.push(std::mem::take(&mut atual));
        }
        if largura(palavra, fonte, tamanho) <= max {
            atual = palavra.to_string();
        } else {
            for ch in palavra.chars() {
                let t = format!("{atual}{ch}");
                if largura(&t, fonte, tamanho) > max && !atual.is_empty() {
                    linhas.push(std::mem::take(&mut atual));
                }
                atual.push(ch);
            }
        }
    }
    if !atual.is_empty() || linhas.is_empty() {
        linhas.push(atual);
    }
    linhas
}

fn num(v: f64) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

fn texto_pdf(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 2);
    out.push(b'(');
    for &b in bytes {
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out.push(b')');
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alinhamento {
    Esquerda,
    Centro,
    Direita,
}

/// Uma página em construção.
pub struct Pagina {
    conteudo: Vec<u8>,
    usa_logo: bool,
}

impl Pagina {
    fn y(&self, y: f64) -> f64 {
        A4_ALTURA - y
    }

    fn cmd(&mut self, s: &str) {
        self.conteudo.extend_from_slice(s.as_bytes());
        self.conteudo.push(b'\n');
    }

    /// Escreve o texto com a linha de base em `y`.
    pub fn texto(&mut self, x: f64, y: f64, tamanho: f64, fonte: Fonte, texto: &str) {
        if texto.is_empty() {
            return;
        }
        let y = self.y(y);
        let mut linha = format!("BT /{} {} Tf {} {} Td ", fonte.nome(), num(tamanho), num(x), num(y)).into_bytes();
        linha.extend(texto_pdf(&winansi(texto)));
        linha.extend_from_slice(b" Tj ET\n");
        self.conteudo.extend(linha);
    }

    /// Texto alinhado dentro da faixa [x, x + w].
    pub fn texto_alinhado(&mut self, x: f64, w: f64, y: f64, tamanho: f64, fonte: Fonte, alinhamento: Alinhamento, texto: &str) {
        let lw = largura(texto, fonte, tamanho);
        let x = match alinhamento {
            Alinhamento::Esquerda => x,
            Alinhamento::Centro => x + (w - lw) / 2.0,
            Alinhamento::Direita => x + w - lw,
        };
        self.texto(x, y, tamanho, fonte, texto);
    }

    pub fn linha(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, espessura: f64, cinza: f64) {
        let (a, b) = (self.y(y1), self.y(y2));
        self.cmd(&format!("{} G {} w {} {} m {} {} l S", num(cinza), num(espessura), num(x1), num(a), num(x2), num(b)));
    }

    /// Contorno de retângulo (y = topo).
    pub fn retangulo(&mut self, x: f64, y: f64, w: f64, h: f64, espessura: f64) {
        let y = self.y(y + h);
        self.cmd(&format!("0 G {} w {} {} {} {} re S", num(espessura), num(x), num(y), num(w), num(h)));
    }

    /// Retângulo preenchido de cinza (0 = preto, 1 = branco).
    pub fn preencher(&mut self, x: f64, y: f64, w: f64, h: f64, cinza: f64) {
        let y = self.y(y + h);
        self.cmd(&format!("{} g {} {} {} {} re f 0 g", num(cinza), num(x), num(y), num(w), num(h)));
    }

    /// Texto alinhado e colorido (`None` = preto).
    #[allow(clippy::too_many_arguments)]
    pub fn texto_cor(&mut self, x: f64, w: f64, y: f64, tamanho: f64, fonte: Fonte, alinhamento: Alinhamento, texto: &str, cor: Option<[f64; 3]>) {
        if let Some([r, g, b]) = cor {
            self.cmd(&format!("{} {} {} rg", num(r), num(g), num(b)));
        }
        self.texto_alinhado(x, w, y, tamanho, fonte, alinhamento, texto);
        if cor.is_some() {
            self.cmd("0 g");
        }
    }

    /// Retângulo preenchido com uma cor (RGB de 0 a 1).
    pub fn preencher_cor(&mut self, x: f64, y: f64, w: f64, h: f64, [r, g, b]: [f64; 3]) {
        let y = self.y(y + h);
        self.cmd(&format!("{} {} {} rg {} {} {} {} re f 0 g", num(r), num(g), num(b), num(x), num(y), num(w), num(h)));
    }

    /// Linha colorida, cheia ou tracejada.
    #[allow(clippy::too_many_arguments)]
    pub fn linha_cor(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, espessura: f64, [r, g, b]: [f64; 3], tracejado: bool) {
        let (a, c) = (self.y(y1), self.y(y2));
        let traco = if tracejado { format!("[{} {}] 0 d ", num(espessura * 4.0 + 1.0), num(espessura * 2.0 + 1.0)) } else { String::new() };
        self.cmd(&format!(
            "{} {} {} RG {} w {traco}{} {} m {} {} l S{} 0 G",
            num(r), num(g), num(b), num(espessura), num(x1), num(a), num(x2), num(c),
            if tracejado { " [] 0 d" } else { "" }
        ));
    }

    /// Tudo o que for desenhado até `fim_recorte` fica só dentro deste retângulo.
    pub fn recortar(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let y = self.y(y + h);
        self.cmd(&format!("q {} {} {} {} re W n", num(x), num(y), num(w), num(h)));
    }

    pub fn fim_recorte(&mut self) {
        self.cmd("Q");
    }

    /// Desenha o logo (JPEG do documento) no retângulo dado.
    pub fn logo(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.usa_logo = true;
        let y = self.y(y + h);
        self.cmd(&format!("q {} 0 0 {} {} {} cm /Logo Do Q", num(w), num(h), num(x), num(y)));
    }
}

/// Documento PDF: junta as páginas e monta o arquivo.
#[derive(Default)]
pub struct Documento {
    paginas: Vec<Pagina>,
}

impl Documento {
    pub fn nova_pagina(&mut self) -> &mut Pagina {
        self.paginas.push(Pagina { conteudo: Vec::new(), usa_logo: false });
        self.paginas.last_mut().unwrap()
    }

    pub fn pagina_atual(&mut self) -> &mut Pagina {
        if self.paginas.is_empty() {
            return self.nova_pagina();
        }
        self.paginas.last_mut().unwrap()
    }

    pub fn total_paginas(&self) -> usize {
        self.paginas.len()
    }

    /// Monta o arquivo. `logo`: JPEG usado por `Pagina::logo` (pode ficar de fora se nenhuma página usar).
    pub fn montar(self, logo: Option<&[u8]>) -> Vec<u8> {
        // objetos: 1 catálogo, 2 páginas, 3-6 fontes, 7 logo, 8.. página e conteúdo (aos pares)
        let mut objetos: Vec<Vec<u8>> = Vec::new();
        let n = self.paginas.len().max(1);
        let primeira = 8usize;
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", primeira + i * 2)).collect();
        objetos.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        objetos.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), n).into_bytes());
        for nome in ["Helvetica", "Helvetica-Bold", "Helvetica-Oblique", "Helvetica-BoldOblique"] {
            objetos.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{nome} /Encoding /WinAnsiEncoding >>").into_bytes());
        }
        let logo_ok = logo.and_then(|j| dimensoes_jpeg(j).map(|d| (j, d)));
        match logo_ok {
            Some((jpeg, (w, h, comp))) => {
                let cs = match comp { 1 => "/DeviceGray", 4 => "/DeviceCMYK", _ => "/DeviceRGB" };
                let mut o = format!(
                    "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace {cs} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                    jpeg.len()
                )
                .into_bytes();
                o.extend_from_slice(jpeg);
                o.extend_from_slice(b"\nendstream");
                objetos.push(o);
            }
            None => objetos.push(b"null".to_vec()),
        }
        let recursos_base = "/Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R >>";
        let mut paginas = self.paginas;
        if paginas.is_empty() {
            paginas.push(Pagina { conteudo: Vec::new(), usa_logo: false });
        }
        for (i, p) in paginas.into_iter().enumerate() {
            let conteudo_id = primeira + i * 2 + 1;
            let xobj = if p.usa_logo && logo_ok.is_some() { " /XObject << /Logo 7 0 R >>" } else { "" };
            objetos.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << {recursos_base}{xobj} >> /Contents {conteudo_id} 0 R >>",
                    num(A4_LARGURA),
                    num(A4_ALTURA)
                )
                .into_bytes(),
            );
            let mut c = format!("<< /Length {} >>\nstream\n", p.conteudo.len()).into_bytes();
            c.extend(p.conteudo);
            c.extend_from_slice(b"\nendstream");
            objetos.push(c);
        }

        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut posicoes = Vec::with_capacity(objetos.len());
        for (i, o) in objetos.iter().enumerate() {
            posicoes.push(out.len());
            out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1).into_bytes());
        for p in posicoes {
            out.extend(format!("{:010} 00000 n \n", p).into_bytes());
        }
        out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", objetos.len() + 1, xref).into_bytes());
        out
    }
}

/// Largura, altura e número de componentes de cor de um JPEG (lidos do cabeçalho SOF).
fn dimensoes_jpeg(j: &[u8]) -> Option<(u32, u32, u8)> {
    if j.len() < 4 || j[0] != 0xFF || j[1] != 0xD8 {
        return None;
    }
    let mut i = 2;
    while i + 9 < j.len() {
        if j[i] != 0xFF {
            i += 1;
            continue;
        }
        let marca = j[i + 1];
        if marca == 0xD8 || marca == 0x01 || (0xD0..=0xD7).contains(&marca) || marca == 0xFF {
            i += if marca == 0xFF { 1 } else { 2 };
            continue;
        }
        let tam = u16::from_be_bytes([j[i + 2], j[i + 3]]) as usize;
        if matches!(marca, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            let h = u16::from_be_bytes([j[i + 5], j[i + 6]]) as u32;
            let w = u16::from_be_bytes([j[i + 7], j[i + 8]]) as u32;
            return Some((w, h, j[i + 9]));
        }
        i += 2 + tam;
    }
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acentos_viram_winansi() {
        assert_eq!(winansi("FARMÁCIA – Nº"), vec![b'F', b'A', b'R', b'M', 0xC1, b'C', b'I', b'A', b' ', 0x96, b' ', b'N', 0xBA]);
        assert_eq!(winansi("✓"), vec![b'?']);
    }

    #[test]
    fn mede_e_quebra() {
        let w = largura("ABC", Fonte::Normal, 10.0);
        assert!((w - 20.56).abs() < 0.01, "{w}");
        assert_eq!(quebrar("UM DOIS TRES", Fonte::Normal, 10.0, 45.0), vec!["UM DOIS", "TRES"]);
        assert!(largura(&encurtar("TEXTO MUITO COMPRIDO", Fonte::Normal, 10.0, 40.0), Fonte::Normal, 10.0) <= 40.0);
    }

    #[test]
    fn le_o_tamanho_do_logo() {
        let logo = include_bytes!("../assets/logo.jpg");
        assert_eq!(dimensoes_jpeg(logo), Some((296, 145, 3)));
    }
}
