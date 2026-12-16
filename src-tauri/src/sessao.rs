//! Robô da pasta FP.
//!
//! * Vigia a pasta **Documentos\FP**: quando um relatório (.xlsx) cai lá, avisa a página,
//!   que abre o relatório sozinha.
//! * Guarda a "sessão": o relatório original, o .docx do acompanhamento, o .xlsx sem as
//!   colunas S, T e U (pronto para imprimir) e o PDF com tudo para imprimir.
//! * **Finalizar sessão**: salva os três arquivos na pasta escolhida e manda o relatório
//!   baixado da pasta FP para a Lixeira.
//! * Rede da Central de apps (apps.allansantiago.com): tabela de códigos de barras da
//!   Anvisa (com cópia no computador para funcionar sem internet) e os códigos escolhidos,
//!   que valem para todas as filiais.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, Emitter, Manager, State,
};

/// Tipos de relatório que o robô pega na pasta FP.
const EXTENSOES: [&str; 4] = ["xlsx", "xlsm", "xls", "csv"];
/// De quanto em quanto tempo a pasta FP é conferida.
const INTERVALO: Duration = Duration::from_millis(1200);
/// Tamanho máximo aceito (relatório, .docx).
const MAX_BYTES: usize = 64 * 1024 * 1024;
/// Endereço da Central de apps (tabela da Anvisa e códigos escolhidos).
const CENTRAL: &str = "https://apps.allansantiago.com";

// ---------------------------------------------------------------------------
// Pasta FP
// ---------------------------------------------------------------------------

fn pasta_fp(app: &AppHandle) -> Result<PathBuf, String> {
    let docs = app.path().document_dir().map_err(|e| format!("Não achei a pasta Documentos: {e}"))?;
    let pasta = docs.join("FP");
    std::fs::create_dir_all(&pasta).map_err(|e| format!("Não consegui criar a pasta {}: {e}", pasta.display()))?;
    Ok(pasta)
}

fn dentro_da_pasta(pasta: &Path, arquivo: &Path) -> bool {
    match (pasta.canonicalize(), arquivo.canonicalize()) {
        (Ok(p), Ok(a)) => a.starts_with(p),
        _ => false,
    }
}

/// Um relatório encontrado na pasta FP.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Arquivo {
    caminho: String,
    nome: String,
    tamanho: u64,
    modificado: u64,
}

fn relatorio_mais_novo(pasta: &Path) -> Option<Arquivo> {
    let mut melhor: Option<Arquivo> = None;
    for item in std::fs::read_dir(pasta).ok()?.flatten() {
        let caminho = item.path();
        let nome = item.file_name().to_string_lossy().to_string();
        // "~$arquivo.xlsx" é o arquivo temporário do Excel aberto; ".crdownload" etc. não passam no filtro
        if nome.starts_with("~$") || nome.starts_with('.') {
            continue;
        }
        let ext = caminho.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if !EXTENSOES.contains(&ext.as_str()) {
            continue;
        }
        let Ok(meta) = item.metadata() else { continue };
        if !meta.is_file() || meta.len() == 0 {
            continue;
        }
        let modificado = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
        if melhor.as_ref().is_none_or(|m| modificado > m.modificado) {
            melhor = Some(Arquivo { caminho: caminho.to_string_lossy().to_string(), nome, tamanho: meta.len(), modificado });
        }
    }
    melhor
}

/// Fica de olho na pasta FP e avisa a página (`fp:relatorio`) quando aparece um relatório
/// novo ou ele muda. Só avisa quando o arquivo para de crescer (download terminado).
pub fn vigiar(app: AppHandle) {
    std::thread::spawn(move || {
        let mut visto: Option<Arquivo> = None; // última leitura
        let mut avisado: Option<Arquivo> = None; // último aviso enviado
        loop {
            std::thread::sleep(INTERVALO);
            let Ok(pasta) = pasta_fp(&app) else { continue };
            let agora = relatorio_mais_novo(&pasta);
            let estavel = agora.is_some() && agora == visto;
            if estavel && agora != avisado {
                let _ = app.emit("fp:relatorio", agora.clone());
                avisado = agora.clone();
            }
            if agora.is_none() {
                avisado = None;
            }
            visto = agora;
        }
    });
}

#[derive(Serialize)]
pub struct InfoPasta {
    pasta: String,
    documentos: String,
    relatorio: Option<Arquivo>,
}

/// Caminho da pasta FP (criada se não existir), da pasta Documentos e o relatório mais novo.
#[tauri::command]
pub fn fp_pasta(app: AppHandle) -> Result<InfoPasta, String> {
    let pasta = pasta_fp(&app)?;
    let documentos = app.path().document_dir().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
    Ok(InfoPasta { relatorio: relatorio_mais_novo(&pasta), pasta: pasta.to_string_lossy().to_string(), documentos })
}

/// Bytes de um relatório da pasta FP (só dessa pasta).
#[tauri::command]
pub async fn fp_ler(app: AppHandle, caminho: String) -> Result<Response, String> {
    let pasta = pasta_fp(&app)?;
    let arquivo = PathBuf::from(&caminho);
    if !dentro_da_pasta(&pasta, &arquivo) {
        return Err("Só leio relatórios da pasta Documentos\\FP.".into());
    }
    let dados = tauri::async_runtime::spawn_blocking(move || std::fs::read(&arquivo))
        .await
        .map_err(|e| format!("Falha interna ao ler o relatório: {e}"))?
        .map_err(|e| format!("Não consegui abrir o relatório: {e}"))?;
    if dados.len() > MAX_BYTES {
        return Err("O relatório é grande demais.".into());
    }
    Ok(Response::new(dados))
}

/// Abre a pasta FP no Explorador de Arquivos.
#[tauri::command]
pub fn fp_abrir_pasta(app: AppHandle) -> Result<(), String> {
    abrir_no_sistema(&pasta_fp(&app)?)
}

// ---------------------------------------------------------------------------
// Sessão
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Dados {
    original: Option<Vec<u8>>,
    /// Caminho do relatório, quando ele veio da pasta FP (é o que "Finalizar" apaga).
    relatorio: Option<PathBuf>,
    docx: Option<Vec<u8>>,
    xlsx: Option<Vec<u8>>,
    pdf: Option<PathBuf>,
    nomes: Option<Nomes>,
}

#[derive(Clone)]
struct Nomes {
    pdf: String,
    docx: String,
    xlsx: String,
}

#[derive(Default)]
pub struct Sessao(Mutex<Dados>);

impl Sessao {
    fn dados(&self) -> std::sync::MutexGuard<'_, Dados> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn decodificar(input: &str) -> Option<String> {
    crate::percent_decode(input)
}

/// Recebe um arquivo da página (corpo binário). Cabeçalhos:
/// `x-tipo`: "original" (o relatório) ou "docx" (o acompanhamento);
/// `x-caminho`: caminho do relatório na pasta FP (opcional, codificado com encodeURIComponent).
#[tauri::command]
pub async fn fp_sessao_arquivo(app: AppHandle, sessao: State<'_, Sessao>, request: Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("Arquivo não recebido.".into());
    };
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err("Arquivo vazio ou grande demais.".into());
    }
    let cab = |nome: &str| request.headers().get(nome).and_then(|v| v.to_str().ok()).map(str::to_string);
    let tipo = cab("x-tipo").unwrap_or_default();
    let mut d = sessao.dados();
    match tipo.as_str() {
        "original" => {
            let caminho = cab("x-caminho").and_then(|c| decodificar(&c)).map(PathBuf::from);
            let pasta = pasta_fp(&app)?;
            d.relatorio = caminho.filter(|c| dentro_da_pasta(&pasta, c));
            d.original = Some(bytes.clone());
            // relatório novo: o que foi gerado antes não vale mais
            d.docx = None;
            d.xlsx = None;
            d.nomes = None;
        }
        "docx" => d.docx = Some(bytes.clone()),
        _ => return Err("Tipo de arquivo desconhecido.".into()),
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct PedidoGerar {
    grade: robo::Grade,
    ac: robo::Acompanhamento,
    /// "F12 16-12-2026": vai no nome dos arquivos
    sufixo: String,
}

#[derive(Serialize)]
pub struct Gerado {
    paginas: robo::Paginas,
    pdf: String,
    docx: String,
    xlsx: String,
}

fn nome_seguro(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.')).collect::<String>().trim().to_string()
}

/// Gera a planilha sem S, T e U e o PDF para imprimir (o .docx vem pronto da página).
#[tauri::command]
pub async fn fp_gerar(app: AppHandle, sessao: State<'_, Sessao>, pedido: PedidoGerar) -> Result<Gerado, String> {
    let original = sessao.dados().original.clone();
    let sufixo = nome_seguro(&pedido.sufixo);
    let nomes = Nomes {
        pdf: format!("IMPRIMIR FARMACIA POPULAR {sufixo}.pdf"),
        docx: format!("PLANILHA DE ACOMPANHAMENTO DE FARMACIA POPULAR {sufixo}.docx"),
        xlsx: format!("RELATORIO FARMACIA POPULAR {sufixo}.xlsx"),
    };
    let temp = app.path().app_cache_dir().map_err(|e| format!("Pasta temporária indisponível: {e}"))?.join("sessao");
    let nome_pdf = nomes.pdf.clone();
    let (xlsx, pdf_path, paginas) = tauri::async_runtime::spawn_blocking(move || -> Result<_, String> {
        let xlsx = robo::planilha_sem_stu(original.as_deref(), &pedido.grade)?;
        let (pdf, paginas) = robo::pdf_para_imprimir(&pedido.ac, &pedido.grade, original.as_deref());
        // cada geração numa subpasta própria: se o PDF anterior ainda estiver aberto no leitor
        // (alguns travam o arquivo), não atrapalha; as antigas são apagadas quando der
        if let Ok(itens) = std::fs::read_dir(&temp) {
            for item in itens.flatten() {
                let _ = std::fs::remove_dir_all(item.path());
            }
        }
        let carimbo = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let pasta = temp.join(carimbo.to_string());
        std::fs::create_dir_all(&pasta).map_err(|e| format!("Não consegui preparar o PDF: {e}"))?;
        let caminho = pasta.join(nome_pdf);
        std::fs::write(&caminho, pdf).map_err(|e| format!("Não consegui gravar o PDF: {e}"))?;
        Ok((xlsx, caminho, paginas))
    })
    .await
    .map_err(|e| format!("Falha interna ao gerar: {e}"))??;

    let mut d = sessao.dados();
    d.xlsx = Some(xlsx);
    d.pdf = Some(pdf_path);
    d.nomes = Some(nomes.clone());
    Ok(Gerado { paginas, pdf: nomes.pdf, docx: nomes.docx, xlsx: nomes.xlsx })
}

fn abrir_no_sistema(caminho: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("explorer").arg(caminho).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(caminho).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(caminho).spawn();
    r.map(|_| ()).map_err(|e| format!("Não consegui abrir: {e}"))
}

/// Abre o PDF no leitor padrão do Windows (para imprimir).
#[tauri::command]
pub fn fp_abrir_pdf(sessao: State<'_, Sessao>) -> Result<(), String> {
    let pdf = sessao.dados().pdf.clone().ok_or("O PDF ainda não foi gerado.")?;
    if !pdf.exists() {
        return Err("O PDF não está mais disponível. Gere de novo.".into());
    }
    abrir_no_sistema(&pdf)
}

/// Caminho livre na pasta: "nome.pdf", "nome (2).pdf", "nome (3).pdf"…
fn caminho_livre(pasta: &Path, nome: &str) -> PathBuf {
    let p = pasta.join(nome);
    if !p.exists() {
        return p;
    }
    let (base, ext) = match nome.rsplit_once('.') {
        Some((b, e)) => (b.to_string(), format!(".{e}")),
        None => (nome.to_string(), String::new()),
    };
    (2..).map(|i| pasta.join(format!("{base} ({i}){ext}"))).find(|c| !c.exists()).unwrap()
}

#[derive(Serialize)]
pub struct Finalizado {
    salvos: Vec<String>,
    apagado: Option<String>,
    /// Quando não deu para mandar o relatório para a Lixeira.
    aviso: Option<String>,
}

/// Finaliza a sessão: salva PDF, Word e Excel em `destino` e manda o relatório baixado
/// da pasta FP para a Lixeira. A sessão fica limpa para o próximo relatório.
#[tauri::command]
pub async fn fp_finalizar(app: AppHandle, sessao: State<'_, Sessao>, destino: String) -> Result<Finalizado, String> {
    let destino = PathBuf::from(destino);
    if !destino.is_dir() {
        return Err("A pasta escolhida não existe.".into());
    }
    let (nomes, docx, xlsx, pdf, relatorio) = {
        let d = sessao.dados();
        let nomes = d.nomes.clone().ok_or("Ainda não há nada gerado para salvar.")?;
        (nomes, d.docx.clone(), d.xlsx.clone(), d.pdf.clone(), d.relatorio.clone())
    };
    let pasta = pasta_fp(&app)?;
    let resultado = tauri::async_runtime::spawn_blocking(move || -> Result<Finalizado, String> {
        let mut salvos = Vec::new();
        if let Some(pdf) = &pdf {
            let alvo = caminho_livre(&destino, &nomes.pdf);
            std::fs::copy(pdf, &alvo).map_err(|e| format!("Não consegui salvar o PDF: {e}"))?;
            salvos.push(alvo.to_string_lossy().to_string());
        }
        for (bytes, nome) in [(docx, &nomes.docx), (xlsx, &nomes.xlsx)] {
            if let Some(b) = bytes {
                let alvo = caminho_livre(&destino, nome);
                std::fs::write(&alvo, b).map_err(|e| format!("Não consegui salvar {nome}: {e}"))?;
                salvos.push(alvo.to_string_lossy().to_string());
            }
        }
        // só depois de tudo salvo: o relatório baixado sai da pasta FP (vai para a Lixeira)
        let (mut apagado, mut aviso) = (None, None);
        if let Some(rel) = relatorio.filter(|r| r.exists() && dentro_da_pasta(&pasta, r)) {
            match trash::delete(&rel) {
                Ok(()) => apagado = Some(rel.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
                Err(e) => match std::fs::remove_file(&rel) {
                    Ok(()) => apagado = Some(rel.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
                    Err(e2) => aviso = Some(format!("Os arquivos foram salvos, mas não consegui apagar o relatório da pasta FP ({e}; {e2}). Ele pode estar aberto no Excel.")),
                },
            }
        }
        if let Some(pdf) = &pdf {
            let _ = std::fs::remove_file(pdf);
        }
        Ok(Finalizado { salvos, apagado, aviso })
    })
    .await
    .map_err(|e| format!("Falha interna ao finalizar: {e}"))??;

    *sessao.dados() = Dados::default();
    Ok(resultado)
}

/// Esquece a sessão atual sem salvar nem apagar nada (ex.: abriu outro relatório).
#[tauri::command]
pub fn fp_sessao_limpar(sessao: State<'_, Sessao>) {
    let mut d = sessao.dados();
    if let Some(pdf) = d.pdf.take() {
        let _ = std::fs::remove_file(pdf);
    }
    *d = Dados::default();
}

// ---------------------------------------------------------------------------
// Rede da Central de apps
// ---------------------------------------------------------------------------

fn cliente(tempo: Duration) -> Result<reqwest::Client, String> {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    reqwest::Client::builder()
        .timeout(tempo)
        .user_agent(concat!("GeradorFP/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("Rede indisponível: {e}"))
}

/// Tabela da Anvisa (CMED) usada para achar o código de barras. Baixa da Central e guarda
/// uma cópia no computador; sem internet, usa a cópia.
#[tauri::command]
pub async fn fp_cmed(app: AppHandle) -> Result<Response, String> {
    let copia = app.path().app_data_dir().map_err(|e| e.to_string())?.join("cmed.json");
    let baixar = async {
        let r = cliente(Duration::from_secs(25))?
            .get(format!("{CENTRAL}/fp/cmed.json"))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(format!("erro {}", r.status()));
        }
        let b = r.bytes().await.map_err(|e| e.to_string())?;
        if b.first() != Some(&b'{') {
            return Err("resposta inesperada".into());
        }
        Ok::<_, String>(b.to_vec())
    };
    match baixar.await {
        Ok(b) => {
            if let Some(p) = copia.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            let _ = std::fs::write(&copia, &b);
            Ok(Response::new(b))
        }
        Err(e) => std::fs::read(&copia)
            .map(Response::new)
            .map_err(|_| format!("Sem a tabela da Anvisa ({e}). Conecte à internet uma vez para baixá-la.")),
    }
}

#[derive(Serialize)]
pub struct RespostaRede {
    status: u16,
    corpo: String,
}

/// Chamadas à API da Central (só os caminhos usados pelo FP).
/// `passe`: acesso da filial (o mesmo da Parcial/Scripts).
#[tauri::command]
pub async fn fp_api(metodo: String, caminho: String, corpo: Option<String>, passe: Option<String>) -> Result<RespostaRede, String> {
    let permitido = caminho == "/fp/api/codigos"
        || caminho == "/fp/api/pendentes"
        || (caminho.starts_with("/parcial/api/f/") && (caminho.ends_with("/acesso") || caminho.ends_with("/entrar")) && caminho.len() < 40);
    if !permitido || caminho.contains("..") {
        return Err("Endereço não permitido.".into());
    }
    let c = cliente(Duration::from_secs(15))?;
    let url = format!("{CENTRAL}{caminho}");
    let mut req = match metodo.as_str() {
        "GET" => c.get(url),
        "POST" => c.post(url).header("Content-Type", "text/plain;charset=UTF-8").body(corpo.unwrap_or_default()),
        _ => return Err("Método não permitido.".into()),
    };
    if let Some(p) = passe.filter(|p| !p.is_empty()) {
        req = req.header("Authorization", format!("Bearer {p}"));
    }
    let r = req.send().await.map_err(|e| format!("Sem conexão com a Central: {e}"))?;
    let status = r.status().as_u16();
    let corpo = r.text().await.unwrap_or_default();
    Ok(RespostaRede { status, corpo })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nomes_de_arquivo_sem_caracteres_estranhos() {
        assert_eq!(nome_seguro("F12 16-12-2026"), "F12 16-12-2026");
        assert_eq!(nome_seguro("F12/16:12\\2026"), "F1216122026");
    }

    #[test]
    fn nao_sobrescreve_arquivo_existente() {
        let dir = std::env::temp_dir().join(format!("fp-teste-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.pdf"), b"x").unwrap();
        assert_eq!(caminho_livre(&dir, "a.pdf"), dir.join("a (2).pdf"));
        assert_eq!(caminho_livre(&dir, "b.pdf"), dir.join("b.pdf"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn acha_o_relatorio_mais_novo_e_ignora_temporarios() {
        let dir = std::env::temp_dir().join(format!("fp-pasta-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("~$aberto.xlsx"), b"x").unwrap();
        std::fs::write(dir.join("download.crdownload"), b"x").unwrap();
        std::fs::write(dir.join("relatorio.xlsx"), b"x").unwrap();
        assert_eq!(relatorio_mais_novo(&dir).map(|a| a.nome), Some("relatorio.xlsx".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
