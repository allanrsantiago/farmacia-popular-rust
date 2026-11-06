# Gerador de Relatório — Farmácia Popular (Windows)

Aplicativo desktop para Windows feito em Rust + Tauri, usando o HTML original como interface.
A lógica do relatório e o visual do HTML foram preservados; o Tauri apenas abre a aplicação em uma janela nativa do Windows.

## Gerar o instalador no Windows

### Pré-requisitos
1. Windows 10/11 (64 bits).
2. [Rust](https://www.rust-lang.org/tools/install) com a toolchain MSVC.
3. [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (Desktop development with C++).
4. [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) — normalmente já vem no Windows 10/11.
5. Node.js não é necessário para este projeto.

### Compilar
Abra o PowerShell na pasta do projeto e execute:

```powershell
cargo install tauri-cli --version "^2"
cd src-tauri
cargo tauri build
```

O instalador NSIS será gerado em:

`src-tauri/target/release/bundle/nsis/`

O executável portátil ficará em:

`src-tauri/target/release/`

## Gerar automaticamente pelo GitHub Actions
Envie esta pasta para um repositório GitHub. O workflow `.github/workflows/build-windows.yml` compila no Windows e publica os instaladores como artefatos da execução (Actions → execução mais recente → Artifacts).

## Observações
- O app usa WebView2 do Windows; não embute um navegador completo.
- A planilha Excel é processada localmente pelo HTML no computador. Não há servidor ou envio automático dos arquivos.
- O documento DOCX é gerado localmente. No aplicativo Windows, o botão **Salvar planilha (.docx)** abre a caixa de diálogo nativa para escolher nome e pasta; no navegador comum, mantém o download padrão.
- A preferência da filial continua salva no armazenamento local do WebView.
- O projeto está preparado para gerar o instalador; este ambiente não produz um instalador Windows executável. Use o build local ou o GitHub Actions acima.
