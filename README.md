# Gerador de Relatório — Farmácia Popular (Windows)

Aplicativo desktop para Windows feito em Rust + Tauri, usando o HTML como interface.
A lógica do relatório e o visual foram preservados; o Tauri abre a aplicação em uma janela nativa (WebView2).

## Atualização automática

Quando você publica uma versão nova no GitHub, os computadores com o app instalado se atualizam **sozinhos, sem ninguém clicar em nada**:

1. O app consulta o GitHub ao abrir, a cada 30 minutos e ao voltar para a janela.
2. Achou versão nova → mostra uma tela elegante com o progresso do download.
3. Baixa, confere a assinatura digital, instala em modo silencioso e **reabre sozinho**.
4. Na abertura seguinte aparece um aviso discreto: "Aplicativo atualizado para a versão X".

Cuidados embutidos:
- Se houver um relatório aberto e a pessoa estiver trabalhando, a atualização espera 2 minutos sem uso (ninguém perde o que está fazendo).
- Sem internet, ou se algo falhar, o app abre e funciona normalmente e tenta de novo depois.
- Só instala atualizações assinadas com a **sua** chave (ninguém consegue empurrar um instalador falso).
- Instalação por usuário (`currentUser`): não pede senha de administrador, nem na instalação nem nas atualizações.

### Configuração inicial (uma vez só)

> O repositório precisa ser **público**: o app baixa a atualização do endereço público das Releases.

1. **Crie o repositório** no GitHub e envie esta pasta (branch `main`).
2. **Gere a chave de assinatura** (precisa de Node.js só nesta etapa). No PowerShell, na pasta do projeto:
   ```powershell
   node scripts/gerar-chave.mjs
   ```
   Isso grava a chave **pública** em `src-tauri/tauri.conf.json` e copia a chave **privada** para a área de transferência.
3. **Cadastre a chave privada no GitHub**: repositório → *Settings → Secrets and variables → Actions → New repository secret*
   - Name: `TAURI_SIGNING_PRIVATE_KEY`
   - Secret: cole (Ctrl+V)
4. Faça **commit e push** do `tauri.conf.json` (agora com a chave pública).
5. **Guarde uma cópia** do arquivo `~/.tauri/farmacia-popular.key` em lugar seguro. Se perdê-lo, os apps já instalados não aceitarão atualizações assinadas por uma chave nova.
6. **Publique a primeira release** (veja abaixo) e **instale o `.exe` dela** nos computadores. Esta é a última instalação manual: dali em diante tudo se atualiza sozinho. (Versões instaladas antes disso não têm o atualizador.)

### Lançar uma versão nova

```powershell
git tag v1.1.0
git push origin v1.1.0
```

Só isso. O workflow **Publicar release** (`.github/workflows/release.yml`) compila no Windows, assina, cria a release e anexa o instalador e o `latest.json`. Quando a release aparecer no GitHub (alguns minutos), os computadores começam a se atualizar. A **tag é a única fonte da versão** (`v1.1.0` → `1.1.0`); não precisa editar número de versão em nenhum arquivo. A versão da tag precisa ser **maior** que a anterior.

Acompanhe em *Actions → Publicar release*. Se der erro de assinatura, confira o segredo do passo 3.

## Desempenho

- Executável otimizado (LTO, `panic = "abort"`, símbolos removidos): menor, abre mais rápido e a atualização baixa mais depressa.
- A janela nasce oculta e só aparece quando a página está pronta, já com a cor de fundo do tema do Windows: sem "flash" branco.
- SheetJS e JSZip (as partes pesadas) carregam em segundo plano depois da tela de abertura, ou na hora, se a pessoa escolher o arquivo antes.
- Tabelas montadas em uma única passada, com um só ouvinte de cliques; a pré-visualização só é desenhada quando aberta; a busca espera a pessoa parar de digitar.
- O `.docx` é enviado ao Windows direto em binário (sem converter para lista de números) e gravado fora da thread da interface.
- Arrastar e soltar a planilha na janela funciona (o arrastar nativo do Tauri foi desativado para isso).

## Gerar o instalador manualmente (sem publicar)

Pré-requisitos: Windows 10/11 (64 bits), [Rust](https://www.rust-lang.org/tools/install) com toolchain MSVC e [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (Desktop development with C++). O WebView2 já vem no Windows 10/11.

```powershell
cargo install tauri-cli --version "^2" --locked
cd src-tauri
cargo tauri build
```

O instalador NSIS fica em `src-tauri/target/release/bundle/nsis/`. Para testar sem lançar release, também dá para rodar o workflow **Build de teste (Windows)** em *Actions → Run workflow*; ele gera o instalador como artefato, mas sem atualização automática.

## Observações

- A planilha Excel é processada localmente. Não há servidor nem envio dos arquivos.
- O botão **Salvar planilha (.docx)** abre a caixa de diálogo nativa do Windows; no navegador comum, mantém o download.
- A preferência da filial continua salva no armazenamento local do WebView.
- Os testes do código Rust: `cd src-tauri && cargo test`.
