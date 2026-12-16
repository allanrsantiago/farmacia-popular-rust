#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod sessao;
mod updater;

use std::{path::PathBuf, time::Duration};

use tauri::{
    ipc::{InvokeBody, Request},
    window::Color,
    Manager, Theme, WebviewWindow,
};

/// Interface da atualização automática (anel de progresso etc.).
/// É injetada em toda página pelo próprio app, então continua funcionando mesmo que
/// o `web/index.html` seja substituído por uma versão nova.
const UPDATER_UI: &str = include_str!("updater_ui.js");

/// Se a página não avisar que está pronta, a janela é mostrada mesmo assim.
const SHOW_WINDOW_FALLBACK: Duration = Duration::from_secs(3);

/// Tamanho máximo aceito para o .docx (proteção contra dados absurdos).
const MAX_DOCX_BYTES: usize = 64 * 1024 * 1024;

/// A página chama isto quando terminou de carregar. A janela nasce oculta para o
/// usuário nunca ver um retângulo branco/vazio enquanto o WebView2 inicia.
#[tauri::command]
async fn app_ready(window: WebviewWindow) {
    let _ = window.show();
}

/// Grava o .docx no caminho escolhido na caixa de diálogo do Windows.
///
/// - Recebe os bytes direto (corpo binário do IPC), sem converter para lista de números.
/// - O caminho vem no cabeçalho `x-save-path`, codificado com `encodeURIComponent`.
/// - A escrita roda em thread separada, para não travar a janela.
#[tauri::command]
async fn save_docx(request: Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(data) = request.body() else {
        return Err("Conteúdo do documento não recebido.".into());
    };
    let encoded = request
        .headers()
        .get("x-save-path")
        .and_then(|value| value.to_str().ok())
        .ok_or("Caminho do arquivo não informado.")?;
    let path = PathBuf::from(percent_decode(encoded).ok_or("Caminho do arquivo inválido.")?);

    let is_docx = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"));
    if !is_docx {
        return Err("O arquivo precisa ter a extensão .docx.".into());
    }
    if data.is_empty() || data.len() > MAX_DOCX_BYTES {
        return Err("O documento gerado está vazio ou grande demais.".into());
    }

    let data = data.clone();
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::write(&path, data)
            .map_err(|error| format!("Não foi possível salvar o documento: {error}"))
    })
    .await
    .map_err(|error| format!("Falha interna ao salvar o documento: {error}"))?
}

/// Decodifica texto em "percent-encoding" (resultado de `encodeURIComponent`).
pub(crate) fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = input.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("fp-updater-ui")
                .js_init_script(UPDATER_UI)
                .build(),
        )
        .manage(updater::PendingUpdate::default())
        .manage(sessao::Sessao::default())
        .invoke_handler(tauri::generate_handler![
            app_ready,
            save_docx,
            updater::app_version,
            updater::check_update,
            updater::install_update,
            sessao::fp_pasta,
            sessao::fp_ler,
            sessao::fp_abrir_pasta,
            sessao::fp_sessao_arquivo,
            sessao::fp_gerar,
            sessao::fp_abrir_pdf,
            sessao::fp_finalizar,
            sessao::fp_sessao_limpar,
            sessao::fp_cmed,
            sessao::fp_api,
        ])
        .setup(|app| {
            // robô: vigia a pasta Documentos\FP
            sessao::vigiar(app.handle().clone());
            if let Some(window) = app.get_webview_window("main") {
                // Cor de fundo nativa igual à do tema do Windows (mesma do app):
                // sem "flash" branco ao abrir ou ao redimensionar a janela.
                let background = match window.theme() {
                    Ok(Theme::Dark) => Color(0, 0, 0, 255),
                    _ => Color(242, 242, 247, 255),
                };
                let _ = window.set_background_color(Some(background));

                // Rede de segurança: nunca deixa a janela oculta para sempre.
                let fallback = window.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(SHOW_WINDOW_FALLBACK);
                    let _ = fallback.show();
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Não foi possível iniciar o Gerador de Relatório - Farmácia Popular");
}

#[cfg(test)]
mod tests {
    use super::percent_decode;

    #[test]
    fn decodifica_caminho_do_windows_com_acentos_e_espacos() {
        let original = r"C:\Users\Allan Santiago\Área de Trabalho\PLANILHA 07-11-2026.docx";
        // equivalente ao encodeURIComponent do JavaScript
        let encoded = "C%3A%5CUsers%5CAllan%20Santiago%5C%C3%81rea%20de%20Trabalho%5CPLANILHA%2007-11-2026.docx";
        assert_eq!(percent_decode(encoded).as_deref(), Some(original));
    }

    #[test]
    fn mantem_o_sinal_de_mais_e_rejeita_entradas_invalidas() {
        assert_eq!(percent_decode("a+b").as_deref(), Some("a+b"));
        assert_eq!(percent_decode("a%2Bb").as_deref(), Some("a+b"));
        assert_eq!(percent_decode("%"), None); // truncado
        assert_eq!(percent_decode("%ZZ"), None); // hexadecimal inválido
        assert_eq!(percent_decode("%C3%28"), None); // UTF-8 inválido
        assert_eq!(percent_decode("%é"), None); // limite de caractere
    }
}
