# Gerador de Relatório — Farmácia Popular (Windows)

Aplicativo desktop para Windows feito em Rust + Tauri, usando o HTML como interface.
A lógica do relatório e o visual foram preservados; o Tauri abre a aplicação em uma janela nativa (WebView2).

## Robô de impressão

1. **Escolha o relatório do Big** em "Escolher arquivo": abre a janela do Windows, já na pasta **Documentos\FP**
   (criada sozinha na primeira abertura). Arrastar o arquivo para a janela também funciona. O app é o mesmo FP da
   Central de apps: transferência entre filiais, cópia pela descrição, "até o C/" ou pelo **código de barras** da
   tabela da Anvisa, códigos escolhidos valendo para todas as filiais, "Copiar próximo" com a barra de espaço e
   marcações salvas. Relatório em .xls (como o Big exporta) ou .xlsx.
2. **Sem nenhum clique**, o app prepara:
   - a **planilha de acompanhamento** (Word, no modelo de sempre);
   - o **relatório sem as colunas S, T e U** (Excel): colunas na largura do conteúdo, folha **deitada**,
     todas as colunas na largura de **uma folha** (as linhas continuam nas folhas seguintes) e o cabeçalho
     repetido no topo de cada folha;
   - um **PDF com tudo para imprimir**: primeiro o acompanhamento, depois o relatório.

   Mudou a filial, a data ou as colunas? Ele prepara de novo.
3. **Abrir PDF para imprimir** abre o PDF no leitor do Windows (Ctrl+P).
4. **Finalizar sessão** pergunta onde salvar o PDF, o Word e o Excel e, depois de salvos, se o relatório escolhido
   estiver na pasta FP, manda ele para a **Lixeira** (dá para recuperar). Fora da pasta FP, nada é apagado.

Para salvar um código de barras escolhido para todas as filiais, o app entra na filial como a Parcial e o Scripts:
filial aberta entra direto; filial com senha pede a senha uma vez neste computador.

Onde fica cada parte:
- `src-tauri/robo/`: planilha sem S, T e U e o PDF (Rust puro, testável com `cargo test -p robo`);
- `src-tauri/src/sessao.rs`: leitura do relatório, sessão, "Finalizar", rede da Central (tabela da Anvisa com cópia no computador);
- `web-app/`: o que só o app tem na tela (cartão "Impressão", janela de escolher o relatório, senha da filial, rede, versão);
- `web/index.html`: **gerado** a partir do FP da Central (veja abaixo).

### Versão web

O mesmo robô (`src-tauri/robo`) é compilado para WebAssembly (`src-tauri/robo-web`, workflow **Robô para a web**,
saída em `web-robo/`) e usado pelo FP da Central (apps.allansantiago.com/fp), que gera o mesmo PDF e o mesmo Excel
no navegador. Veja o README do repositório `fp`.

### Trazer as novidades do FP da Central

O FP é o mesmo da Central de apps (repositório `apps`). Para trazer a versão mais nova, com o repositório `apps`
ao lado deste:

```powershell
node scripts/importar-fp.mjs ../apps
```

Isso regrava `web/index.html` (e `web/libs/`) com o FP da Central mais as partes do app. Se a Central mudar algum
trecho que o script ajusta, ele para e diz qual.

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

Além disso, o rodapé do app mostra a versão instalada e o botão **Verificar atualizações**: achou versão nova, instala na hora e reabre; senão avisa que já está na mais nova.

### Como sai uma versão nova

**Toda mudança enviada para a branch `main` vira uma versão nova**, sozinha: o workflow **Publicar release**
(`.github/workflows/release.yml`) testa o robô, compila no Windows, assina, cria a release `v2.0.<número>` e anexa o
instalador e o `latest.json`. Alguns minutos depois os computadores começam a se atualizar.
Também dá para lançar com tag (`git tag v2.1.0 && git push origin v2.1.0`) ou à mão em *Actions → Publicar release → Run workflow*.

Requisitos (já feitos): repositório **público** (o app baixa das Releases sem senha) e a chave pública em
`src-tauri/tauri.conf.json`.

**Segredo no GitHub (uma vez só):** *Settings → Secrets and variables → Actions → New repository secret*,
nome `TAURI_SIGNING_PRIVATE_KEY`, valor = conteúdo do arquivo `farmacia-popular.key` (chave privada, sem senha).
Guarde esse arquivo em lugar seguro e **nunca** o coloque no repositório: sem ele, os apps instalados não aceitam
atualizações assinadas por outra chave. Se um dia precisar de uma chave nova, `node scripts/gerar-chave.mjs`
(e aí todos os computadores precisam instalar o .exe novo à mão uma vez).

A primeira instalação com o atualizador é manual (o .exe da primeira release); dali em diante, tudo sozinho.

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
