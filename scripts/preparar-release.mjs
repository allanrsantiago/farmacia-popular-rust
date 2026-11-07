#!/usr/bin/env node
// Usado pelo GitHub Actions, antes de compilar: ajusta o tauri.conf.json para a release.
//   - version   ← nome da tag (v1.2.0 → 1.2.0): a tag é a única fonte da versão
//   - endpoints ← última release do próprio repositório (GITHUB_REPOSITORY)
//   - createUpdaterArtifacts ← gera o instalador assinado usado nas atualizações
// Falha cedo, com mensagem clara, se faltar a chave pública ou a chave privada.
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const raiz = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const arquivo = process.env.CONF_PATH || join(raiz, 'src-tauri', 'tauri.conf.json');
const { TAG, GITHUB_REPOSITORY: repo, TAURI_SIGNING_PRIVATE_KEY: privada } = process.env;

function erro(msg) { console.error('::error::' + msg); process.exit(1); }

const m = /^v?(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/.exec(TAG || '');
if (!m) erro(`Tag inválida: "${TAG}". Use o formato v1.2.3 (ex.: v1.1.0).`);
if (!/^[\w.-]+\/[\w.-]+$/.test(repo || '')) erro(`GITHUB_REPOSITORY inválido: "${repo}".`);
if (!privada) erro('Falta o segredo TAURI_SIGNING_PRIVATE_KEY no GitHub (Settings → Secrets and variables → Actions). Rode "node scripts/gerar-chave.mjs" para criá-lo.');

const conf = JSON.parse(readFileSync(arquivo, 'utf8'));
const up = conf.plugins && conf.plugins.updater;
if (!up || !up.pubkey || /COLE_AQUI/.test(up.pubkey)) erro('A chave pública ainda não está no tauri.conf.json. Rode "node scripts/gerar-chave.mjs" e faça commit.');

conf.version = m[1];
up.endpoints = [`https://github.com/${repo}/releases/latest/download/latest.json`];
conf.bundle = conf.bundle || {};
conf.bundle.createUpdaterArtifacts = true;

writeFileSync(arquivo, JSON.stringify(conf, null, 2) + '\n');
console.log(`Versão ${m[1]} · atualizações em ${up.endpoints[0]}`);
