//! O robô do app do Windows, compilado para WebAssembly: a versão web do FP
//! (apps.allansantiago.com/fp) gera o mesmo PDF e o mesmo Excel, no próprio navegador.
use wasm_bindgen::prelude::*;

#[derive(serde::Deserialize)]
struct Pedido {
    grade: robo::Grade,
    ac: robo::Acompanhamento,
}

/// Resultado de `gerar`: o PDF para imprimir, o Excel sem S, T e U e quantas folhas.
#[wasm_bindgen(getter_with_clone)]
pub struct Gerado {
    pub pdf: Vec<u8>,
    pub xlsx: Vec<u8>,
    pub folhas_acompanhamento: usize,
    pub folhas_relatorio: usize,
}

/// `pedido`: JSON `{grade, ac}` (o mesmo que o app do Windows usa); `original`: o relatório (.xls/.xlsx).
#[wasm_bindgen]
pub fn gerar(pedido: &str, original: &[u8]) -> Result<Gerado, JsError> {
    let p: Pedido = serde_json::from_str(pedido).map_err(|e| JsError::new(&format!("dados inválidos: {e}")))?;
    let orig = if original.is_empty() { None } else { Some(original) };
    let xlsx = robo::planilha_sem_stu(orig, &p.grade).map_err(|e| JsError::new(&e))?;
    let (pdf, pags) = robo::pdf_para_imprimir(&p.ac, &p.grade, orig);
    Ok(Gerado { pdf, xlsx, folhas_acompanhamento: pags.acompanhamento, folhas_relatorio: pags.relatorio })
}
