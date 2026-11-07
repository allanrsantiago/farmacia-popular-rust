//! Atualização automática pelo GitHub Releases.
//!
//! Fluxo (tudo sem clique do usuário):
//!   1. `check_update`   → consulta o `latest.json` da última release publicada.
//!   2. `install_update` → baixa o instalador, confere a assinatura, executa em modo
//!      silencioso e o instalador reabre o aplicativo sozinho.
//!
//! A interface (anel de progresso etc.) fica em `updater_ui.js` e conversa com estes
//! comandos; aqui só existe a parte nativa.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;
use tauri::{ipc::Channel, AppHandle, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Tempo máximo para consultar a release. Sem internet o app abre normalmente.
const CHECK_TIMEOUT: Duration = Duration::from_secs(8);
/// Tempo máximo para baixar o instalador inteiro (conexões lentas).
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// Intervalo mínimo entre mensagens de progresso enviadas à interface.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(60);

/// Atualização encontrada e ainda não instalada.
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

impl PendingUpdate {
    fn set(&self, update: Option<Update>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = update;
    }

    fn take(&self) -> Option<Update> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
}

/// Eventos de progresso enviados à interface durante o download.
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "event",
    content = "data",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DownloadEvent {
    /// Download iniciado. `content_length` é o tamanho total, quando o servidor informa.
    Started { content_length: Option<u64> },
    /// Bytes recebidos até agora (valor acumulado).
    Progress { downloaded: u64 },
    /// Download concluído e assinatura verificada; o instalador vai abrir.
    Finished,
}

/// Versão instalada no momento.
#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Procura uma versão mais nova na última release do GitHub.
/// Retorna `None` quando já está na versão mais recente.
#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<Option<UpdateInfo>, String> {
    let updater = app
        .updater_builder()
        .timeout(CHECK_TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;

    match updater.check().await.map_err(|e| e.to_string())? {
        Some(mut update) => {
            // O timeout da checagem é curto; o do download precisa ser bem maior,
            // pois ele vale para a requisição inteira, incluindo o corpo.
            update.timeout = Some(DOWNLOAD_TIMEOUT);
            let info = UpdateInfo {
                version: update.version.clone(),
                current_version: update.current_version.clone(),
            };
            pending.set(Some(update));
            Ok(Some(info))
        }
        None => {
            pending.set(None);
            Ok(None)
        }
    }
}

/// Baixa e instala a atualização encontrada por `check_update`.
///
/// No Windows o instalador (NSIS, modo silencioso) encerra o aplicativo e o reabre ao
/// terminar, então esta função só "retorna" se algo falhar.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
    on_event: Channel<DownloadEvent>,
) -> Result<(), String> {
    let update = pending
        .take()
        .ok_or_else(|| "Nenhuma atualização pendente.".to_string())?;

    let mut started = false;
    let mut downloaded: u64 = 0;
    let mut last_sent = Instant::now();

    update
        .download_and_install(
            |chunk, total| {
                if !started {
                    started = true;
                    let _ = on_event.send(DownloadEvent::Started {
                        content_length: total,
                    });
                }
                downloaded += chunk as u64;
                // Limita a frequência das mensagens: a interface não precisa de mais.
                if last_sent.elapsed() >= PROGRESS_INTERVAL {
                    last_sent = Instant::now();
                    let _ = on_event.send(DownloadEvent::Progress { downloaded });
                }
            },
            || {
                let _ = on_event.send(DownloadEvent::Finished);
            },
        )
        .await
        .map_err(|e| e.to_string())?;

    // Windows: nunca chega aqui (o instalador já encerrou o processo).
    // Outros sistemas: reinicia para carregar a versão nova.
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eventos_de_download_vao_em_camel_case() {
        let started = serde_json::to_value(DownloadEvent::Started {
            content_length: Some(1234),
        })
        .unwrap();
        assert_eq!(
            started,
            serde_json::json!({ "event": "started", "data": { "contentLength": 1234 } })
        );

        let progress = serde_json::to_value(DownloadEvent::Progress { downloaded: 99 }).unwrap();
        assert_eq!(
            progress,
            serde_json::json!({ "event": "progress", "data": { "downloaded": 99 } })
        );

        let finished = serde_json::to_value(DownloadEvent::Finished).unwrap();
        assert_eq!(finished, serde_json::json!({ "event": "finished" }));
    }

    #[test]
    fn info_da_atualizacao_vai_em_camel_case() {
        let info = UpdateInfo {
            version: "1.2.0".into(),
            current_version: "1.1.0".into(),
        };
        assert_eq!(
            serde_json::to_value(info).unwrap(),
            serde_json::json!({ "version": "1.2.0", "currentVersion": "1.1.0" })
        );
    }
}
