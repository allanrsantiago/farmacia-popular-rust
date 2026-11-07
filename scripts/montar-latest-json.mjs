#!/usr/bin/env node
// Usado pelo GitHub Actions, depois de compilar: junta o instalador assinado e o latest.json
// (o arquivo que os aplicativos instalados consultam para saber se há versão nova).
// Saída em release-files/:  FarmaciaPopular_<versão>_x64-setup.exe, .sig e latest.json
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const raiz = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const pasta = process.env.BUNDLE_DIR || join(raiz, 'src-tauri', 'target', 'release', 'bundle', 'nsis');
const saida = process.env.OUT_DIR || join(raiz, 'release-files');
const { TAG, GITHUB_REPOSITORY: repo, NOTES } = process.env;

function erro(msg) { console.error('::error::' + msg); process.exit(1); }

const m = /^v?(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/.exec(TAG || '');
if (!m || !repo) erro('Defina TAG e GITHUB_REPOSITORY.');
const versao = m[1];

const instaladores = existsSync(pasta) ? readdirSync(pasta).filter((f) => f.endsWith('-setup.exe')) : [];
if (instaladores.length !== 1) erro(`Esperava 1 instalador *-setup.exe em ${pasta}, achei ${instaladores.length}.`);
const origem = join(pasta, instaladores[0]);
if (!existsSync(origem + '.sig')) erro('Instalador sem assinatura (.sig). A compilação rodou com TAURI_SIGNING_PRIVATE_KEY?');

// Nome só com caracteres simples: o GitHub altera espaços e acentos nos nomes dos anexos,
// o que quebraria o endereço de download gravado no latest.json.
const nome = `FarmaciaPopular_${versao}_x64-setup.exe`;
mkdirSync(saida, { recursive: true });
copyFileSync(origem, join(saida, nome));
copyFileSync(origem + '.sig', join(saida, nome + '.sig'));

const plataforma = {
  signature: readFileSync(origem + '.sig', 'utf8').trim(),
  url: `https://github.com/${repo}/releases/download/${TAG}/${nome}`,
};
const manifesto = {
  version: versao,
  notes: (NOTES || '').trim() || `Versão ${versao}`,
  pub_date: new Date().toISOString(),
  platforms: { 'windows-x86_64': plataforma, 'windows-x86_64-nsis': plataforma },
};
writeFileSync(join(saida, 'latest.json'), JSON.stringify(manifesto, null, 2) + '\n');
console.log(`Pronto: ${nome} + latest.json (versão ${versao})`);
