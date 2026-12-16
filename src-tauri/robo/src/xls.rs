//! Formatação de relatórios no formato antigo do Excel (.xls, BIFF8), que é como o Big
//! exporta o relatório da Farmácia Popular. Lê só o visual: fonte de cada célula, cores,
//! bordas, alinhamento, formato de número, altura das linhas e largura das colunas. Os
//! valores das células vêm da página (já lidos pelo SheetJS).

use crate::formatacao::{fator_fonte, Borda, Estilo, Formatacao, Vertical};
use crate::pdf::Alinhamento;
use std::io::Read;

/// Paleta padrão do Excel 97-2003 (cores 8 a 63); o arquivo pode trocar com o registro PALETTE.
const PALETA_PADRAO: [[u8; 3]; 56] = [
    [0, 0, 0], [255, 255, 255], [255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0], [255, 0, 255], [0, 255, 255],
    [128, 0, 0], [0, 128, 0], [0, 0, 128], [128, 128, 0], [128, 0, 128], [0, 128, 128], [192, 192, 192], [128, 128, 128],
    [153, 153, 255], [153, 51, 102], [255, 255, 204], [204, 255, 255], [102, 0, 102], [255, 128, 128], [0, 102, 204], [204, 204, 255],
    [0, 0, 128], [255, 0, 255], [255, 255, 0], [0, 255, 255], [128, 0, 128], [128, 0, 0], [0, 128, 128], [0, 0, 255],
    [0, 204, 255], [204, 255, 255], [204, 255, 204], [255, 255, 153], [153, 204, 255], [255, 153, 204], [204, 153, 255], [255, 204, 153],
    [51, 102, 255], [51, 204, 204], [153, 204, 0], [255, 204, 0], [255, 153, 0], [255, 102, 0], [102, 102, 153], [150, 150, 150],
    [0, 51, 102], [51, 153, 102], [0, 51, 0], [51, 51, 0], [153, 51, 0], [153, 51, 102], [51, 51, 153], [51, 51, 51],
];

/// Formatos de número embutidos do Excel (os que não vêm escritos no arquivo).
fn formato_embutido(id: u16) -> Option<&'static str> {
    Some(match id {
        0 => "General",
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 => "# ?/?",
        13 => "# ??/??",
        14 => "dd/mm/yyyy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "dd/mm/yyyy hh:mm",
        37 => "#,##0 ;(#,##0)",
        38 => "#,##0 ;[Red](#,##0)",
        39 => "#,##0.00;(#,##0.00)",
        40 => "#,##0.00;[Red](#,##0.00)",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mmss.0",
        48 => "##0.0E+0",
        49 => "@",
        _ => return None,
    })
}

struct Fonte {
    altura: f64, // pontos
    negrito: bool,
    italico: bool,
    cor: u16,
    nome: String,
}

struct Xf {
    fonte: u16,
    formato: u16,
    horizontal: u8,
    vertical: u8,
    quebrar: bool,
    linhas: [u8; 4], // esquerda, direita, cima, baixo
    cores_linhas: [u16; 4],
    padrao: u8,
    cor_frente: u16,
}

fn u16le(b: &[u8], i: usize) -> u16 {
    b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]])).unwrap_or(0)
}
fn u32le(b: &[u8], i: usize) -> u32 {
    b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])).unwrap_or(0)
}

/// Texto Unicode do BIFF8 (1 ou 2 bytes por letra, conforme a marca).
fn texto(b: &[u8], i: usize, n: usize, largo: bool) -> String {
    if largo {
        let v: Vec<u16> = (0..n).map(|k| u16le(b, i + 2 * k)).collect();
        String::from_utf16_lossy(&v)
    } else {
        b.get(i..(i + n).min(b.len())).unwrap_or(&[]).iter().map(|&c| c as char).collect()
    }
}

/// Lista de registros (tipo, dados) a partir de `inicio`, até o EOF do bloco.
fn registros(fluxo: &[u8], inicio: usize) -> Vec<(u16, &[u8])> {
    let mut out = Vec::new();
    let mut i = inicio;
    while i + 4 <= fluxo.len() {
        let tipo = u16le(fluxo, i);
        let tam = u16le(fluxo, i + 2) as usize;
        let dados = &fluxo[(i + 4).min(fluxo.len())..(i + 4 + tam).min(fluxo.len())];
        out.push((tipo, dados));
        i += 4 + tam;
        if tipo == 0x000A {
            break; // EOF
        }
    }
    out
}

fn estilo_de(xf: &Xf, fontes: &[Fonte], formatos: &std::collections::HashMap<u16, String>, cor: &dyn Fn(u16) -> Option<[f64; 3]>) -> Estilo {
    let mut e = Estilo::default();
    // a fonte 4 não existe no BIFF: os índices acima dela são deslocados
    let idx = if xf.fonte >= 4 { xf.fonte as usize - 1 } else { xf.fonte as usize };
    if let Some(f) = fontes.get(idx) {
        e.negrito = f.negrito;
        e.italico = f.italico;
        e.tamanho = f.altura * fator_fonte(&f.nome);
        e.cor = cor(f.cor).filter(|c| *c != [0.0; 3]);
        e.fonte_nome = Some(f.nome.clone());
    }
    e.horizontal = match xf.horizontal {
        1 | 4 | 5 => Some(Alinhamento::Esquerda),
        2 | 6 | 7 => Some(Alinhamento::Centro),
        3 => Some(Alinhamento::Direita),
        _ => None,
    };
    e.vertical = match xf.vertical {
        0 => Vertical::Cima,
        1 | 3 | 4 => Vertical::Meio,
        _ => Vertical::Baixo,
    };
    e.quebrar = xf.quebrar;
    if xf.padrao != 0 {
        e.fundo = cor(xf.cor_frente).filter(|c| *c != [1.0; 3]);
    }
    for k in 0..4 {
        let (largura, tracejada, dupla) = match xf.linhas[k] {
            0 => continue,
            7 => (0.25, false, false),                  // fina (hair)
            1 => (0.5, false, false),                   // fina
            3 | 4 | 9 | 11 | 13 => (0.5, true, false),  // tracejada / pontilhada
            2 => (1.0, false, false),                   // média
            8 | 10 | 12 => (1.0, true, false),          // média tracejada
            5 => (1.5, false, false),                   // grossa
            6 => (0.5, false, true),                    // dupla
            _ => (0.5, false, false),
        };
        e.bordas[k] = Some(Borda { largura, cor: cor(xf.cores_linhas[k]).unwrap_or([0.0; 3]), tracejada, dupla });
    }
    e.formato_num = formatos.get(&xf.formato).cloned().or_else(|| formato_embutido(xf.formato).map(String::from));
    e
}

/// Lê a formatação da aba `aba` de um .xls, para `linhas` × `colunas` células a partir de A1.
/// `None` se não for um .xls (BIFF8) legível.
pub fn ler(original: &[u8], aba: usize, linhas: usize, colunas: usize) -> Option<Formatacao> {
    let mut arq = cfb::CompoundFile::open(std::io::Cursor::new(original)).ok()?;
    let mut fluxo = Vec::new();
    {
        let nome = if arq.exists("/Workbook") { "/Workbook" } else { "/Book" };
        arq.open_stream(nome).ok()?.read_to_end(&mut fluxo).ok()?;
    }
    // BOF do BIFF8
    if u16le(&fluxo, 0) != 0x0809 || u16le(&fluxo, 4) != 0x0600 {
        return None;
    }

    // ----- parte geral do arquivo -----
    let mut fontes = Vec::new();
    let mut xfs = Vec::new();
    let mut formatos = std::collections::HashMap::new();
    let mut paleta: Vec<[u8; 3]> = PALETA_PADRAO.to_vec();
    let mut abas: Vec<usize> = Vec::new();
    for (tipo, d) in registros(&fluxo, 0) {
        match tipo {
            0x0031 => {
                let cch = *d.get(14).unwrap_or(&0) as usize;
                let largo = d.get(15).is_some_and(|f| f & 1 == 1);
                fontes.push(Fonte {
                    altura: u16le(d, 0) as f64 / 20.0,
                    italico: u16le(d, 2) & 0x02 != 0,
                    cor: u16le(d, 4),
                    negrito: u16le(d, 6) >= 700,
                    nome: texto(d, 16, cch, largo),
                });
            }
            0x041E => {
                let id = u16le(d, 0);
                let cch = u16le(d, 2) as usize;
                let largo = d.get(4).is_some_and(|f| f & 1 == 1);
                formatos.insert(id, texto(d, 5, cch, largo));
            }
            0x00E0 if d.len() >= 20 => {
                let alc = d[6];
                let b1 = u32le(d, 10);
                let b2 = u32le(d, 14);
                let cores = u16le(d, 18);
                xfs.push(Xf {
                    fonte: u16le(d, 0),
                    formato: u16le(d, 2),
                    horizontal: alc & 0x07,
                    quebrar: alc & 0x08 != 0,
                    vertical: (alc >> 4) & 0x07,
                    linhas: [(b1 & 0xF) as u8, ((b1 >> 4) & 0xF) as u8, ((b1 >> 8) & 0xF) as u8, ((b1 >> 12) & 0xF) as u8],
                    cores_linhas: [((b1 >> 16) & 0x7F) as u16, ((b1 >> 23) & 0x7F) as u16, (b2 & 0x7F) as u16, ((b2 >> 7) & 0x7F) as u16],
                    padrao: ((b2 >> 26) & 0x3F) as u8,
                    cor_frente: cores & 0x7F,
                });
            }
            0x0092 => {
                let n = u16le(d, 0) as usize;
                for k in 0..n.min(56) {
                    if let Some(c) = d.get(2 + 4 * k..2 + 4 * k + 3) {
                        paleta[k] = [c[0], c[1], c[2]];
                    }
                }
            }
            0x0085 => abas.push(u32le(d, 0) as usize),
            _ => {}
        }
    }
    let cor = |i: u16| -> Option<[f64; 3]> {
        let rgb = match i {
            0..=7 => PALETA_PADRAO[i as usize],
            8..=63 => paleta[i as usize - 8],
            _ => return None, // 64, 65, 0x7FFF: automática
        };
        Some([rgb[0] as f64 / 255.0, rgb[1] as f64 / 255.0, rgb[2] as f64 / 255.0])
    };
    let estilos: Vec<Estilo> = xfs.iter().map(|x| estilo_de(x, &fontes, &formatos, &cor)).collect();

    // ----- a aba -----
    let inicio = *abas.get(aba)?;
    let mut xf_celula = vec![vec![None::<u16>; colunas]; linhas];
    let mut alturas: Vec<Option<f64>> = vec![None; linhas];
    let mut xf_linha: Vec<Option<u16>> = vec![None; linhas];
    let mut largura_coluna: Vec<Option<f64>> = vec![None; colunas];
    let mut xf_coluna: Vec<Option<u16>> = vec![None; colunas];
    let mut altura_padrao = 15.0;
    let mut largura_padrao = 8.0;
    let mut pos = |r: usize, c: usize, x: u16| {
        if r < linhas && c < colunas {
            xf_celula[r][c] = Some(x);
        }
    };
    for (tipo, d) in registros(&fluxo, inicio) {
        let (r, c, x) = (u16le(d, 0) as usize, u16le(d, 2) as usize, u16le(d, 4));
        match tipo {
            0x00FD | 0x0204 | 0x0203 | 0x027E | 0x0201 | 0x0205 | 0x0006 | 0x00D6 => pos(r, c, x),
            0x00BD => {
                // MULRK: (xf, rk) de 6 bytes cada
                let n = (d.len().saturating_sub(6)) / 6;
                for k in 0..n {
                    pos(r, c + k, u16le(d, 4 + 6 * k));
                }
            }
            0x00BE => {
                // MULBLANK: xf de 2 bytes cada
                let n = (d.len().saturating_sub(6)) / 2;
                for k in 0..n {
                    pos(r, c + k, u16le(d, 4 + 2 * k));
                }
            }
            0x0208 => {
                // ROW: altura (twips) e formato padrão da linha
                if r < linhas {
                    alturas[r] = Some((u16le(d, 6) & 0x7FFF) as f64 / 20.0);
                    let flags = u32le(d, 12);
                    if flags & 0x80 != 0 {
                        xf_linha[r] = Some(((flags >> 16) & 0x0FFF) as u16);
                    }
                    if flags & 0x20 != 0 {
                        alturas[r] = Some(0.0); // linha oculta
                    }
                }
            }
            0x007D => {
                // COLINFO: largura (1/256 de caractere), formato, oculta
                let (c0, c1, w, xfc, op) = (u16le(d, 0) as usize, u16le(d, 2) as usize, u16le(d, 4) as f64 / 256.0, u16le(d, 6), u16le(d, 8));
                for k in c0..=c1.min(colunas.saturating_sub(1)) {
                    largura_coluna[k] = Some(if op & 1 != 0 { 0.0 } else { w });
                    xf_coluna[k] = Some(xfc);
                }
            }
            0x0225 => altura_padrao = u16le(d, 2) as f64 / 20.0,
            0x0055 => largura_padrao = u16le(d, 0) as f64 + 5.0 / 7.0,
            _ => {}
        }
    }

    let mut f = Formatacao::default();
    for r in 0..linhas {
        let linha: Vec<Estilo> = (0..colunas)
            .map(|c| {
                let x = xf_celula[r][c].or(xf_linha[r]).or(xf_coluna[c]);
                x.and_then(|x| estilos.get(x as usize).cloned()).unwrap_or_default()
            })
            .collect();
        f.alturas.push(alturas[r].unwrap_or(altura_padrao));
        f.celulas.push(linha);
    }
    // largura do Excel (caracteres de 7 pixels, já com a folga) → pontos
    f.larguras = Some(
        largura_coluna
            .iter()
            .map(|w| {
                let w = w.unwrap_or(largura_padrao);
                (((256.0 * w + (128.0f64 / 7.0).floor()) / 256.0) * 7.0).floor() * 0.75
            })
            .collect(),
    );
    Some(f)
}

#[cfg(test)]
mod testes {
    use super::*;

    const XLS: &[u8] = include_bytes!("../tests/fixtures/relatorio-formatado.xls");

    #[test]
    fn le_a_formatacao_do_xls() {
        let f = ler(XLS, 0, 5, 21).expect("xls legível");
        let titulo = f.estilo(1, 0).unwrap();
        assert!(titulo.negrito);
        assert_eq!(titulo.tamanho, 12.0);
        let cab = f.estilo(3, 0).unwrap();
        assert_eq!(cab.fonte_nome.as_deref(), Some("Tahoma"));
        assert_eq!(cab.tamanho, 8.0);
        assert_eq!(cab.fundo, Some([211.0 / 255.0; 3]));
        assert!(cab.bordas.iter().all(|b| b.is_some()));
        assert!(matches!(cab.horizontal, Some(Alinhamento::Centro)));
        assert_eq!(cab.vertical, Vertical::Meio);
        // produto em azul
        assert_eq!(f.estilo(4, 10).unwrap().cor, Some([0.0, 0.0, 1.0]));
        // número com duas casas, à direita
        let n = f.estilo(4, 17).unwrap();
        assert_eq!(n.formato_num.as_deref(), Some("#,##0.00"));
        assert!(matches!(n.horizontal, Some(Alinhamento::Direita)));
        assert_eq!(f.alturas[4], 17.25);
        let l = f.larguras.as_ref().unwrap();
        assert!((l[10] - 47.0 * 7.0 * 0.75).abs() < 5.0, "{}", l[10]);
    }

    #[test]
    fn xlsx_nao_passa_por_xls() {
        assert!(ler(b"PK\x03\x04 nao e xls", 0, 1, 1).is_none());
    }
}
