#!/usr/bin/env node
// Gera UMA VEZ o par de chaves que assina as atualizações do aplicativo.
//
//   node scripts/gerar-chave.mjs
//
// - A chave PÚBLICA é gravada em src-tauri/tauri.conf.json (pode ir para o GitHub).
// - A chave PRIVADA fica só neste computador (~/.tauri/farmacia-popular.key) e é copiada
//   para a área de transferência para você colar no segredo TAURI_SIGNING_PRIVATE_KEY
//   do GitHub. Nunca coloque a chave privada dentro do repositório.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const raiz = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const conf = join(raiz, 'src-tauri', 'tauri.conf.json');
const chave = process.env.FP_KEY_PATH || join(homedir(), '.tauri', 'farmacia-popular.key');
const win = process.platform === 'win32';

if (existsSync(chave)) {
  console.log(`A chave já existe em ${chave} — vou reaproveitá-la (não será sobrescrita).`);
} else {
  mkdirSync(dirname(chave), { recursive: true });
  console.log('Gerando o par de chaves...');
  const r = spawnSync(win ? 'npx.cmd' : 'npx', ['--yes', '@tauri-apps/cli@2', 'signer', 'generate', '--ci', '-w', chave], {
    stdio: 'inherit', shell: win,
  });
  if (r.status !== 0 || !existsSync(chave + '.pub')) {
    console.error('\nNão consegui gerar a chave. Confira se o Node.js está instalado e tente de novo.');
    process.exit(1);
  }
}

const publica = readFileSync(chave + '.pub', 'utf8').trim();
const privada = readFileSync(chave, 'utf8').trim();

const texto = readFileSync(conf, 'utf8');
const novo = texto.replace(/("pubkey"\s*:\s*")[^"]*(")/, (_, a, b) => a + publica + b);
if (novo === texto && !texto.includes(publica)) {
  console.error('Não achei o campo "pubkey" em src-tauri/tauri.conf.json.');
  process.exit(1);
}
writeFileSync(conf, novo);
console.log('✔ Chave pública gravada em src-tauri/tauri.conf.json');

let copiou = false;
const clip = win ? ['clip', []] : process.platform === 'darwin' ? ['pbcopy', []] : null;
if (clip) copiou = spawnSync(clip[0], clip[1], { input: privada, shell: win }).status === 0;

console.log(`
PRÓXIMO PASSO (uma vez só) — cadastrar a chave PRIVADA no GitHub:
  1. No repositório: Settings → Secrets and variables → Actions → New repository secret
  2. Name:   TAURI_SIGNING_PRIVATE_KEY
  3. Secret: ${copiou ? 'cole (Ctrl+V) — a chave já está na sua área de transferência' : `abra o arquivo ${chave} e copie TODO o conteúdo`}
  4. Faça commit e push do tauri.conf.json (agora com a chave pública).

Guarde uma cópia de ${chave} em lugar seguro: se perder essa chave, os
aplicativos já instalados não aceitarão atualizações assinadas por uma chave nova.`);
