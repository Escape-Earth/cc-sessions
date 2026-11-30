import { execFileSync } from 'node:child_process';
import { copyFile, readdir } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

// Tauri 包文件名用的是 Cargo 的三位版本。发布和更新器要产品版本，例如 0.7.5.1。
export function renamedReleaseAsset(name, baseVersion, productVersion) {
  if (!baseVersion || !productVersion || baseVersion === productVersion) return null;
  if (!/^\d+\.\d+\.\d+$/.test(baseVersion)) return null;
  const pattern = new RegExp(`(?<![0-9.])${baseVersion.replaceAll('.', '\\.')}(?![0-9.])`);
  if (!pattern.test(name)) return null;
  const renamed = name.replace(pattern, productVersion);
  return renamed === name ? null : renamed;
}

async function* filesUnder(dir) {
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) yield* filesUnder(full);
    else if (entry.isFile()) yield full;
  }
}

async function publishRenamedBundles() {
  const tag = process.env.GITHUB_REF_NAME;
  if (!tag) throw new Error('GITHUB_REF_NAME is required');
  const packageVersion = JSON.parse(await readText(path.join(repoRoot, 'package.json'))).version;
  const tauriVersion = JSON.parse(await readText(path.join(repoRoot, 'src-tauri/tauri.conf.json'))).version;
  if (packageVersion === tauriVersion) return 0;
  const bundleDir = path.join(repoRoot, 'src-tauri', 'target', 'release', 'bundle');
  let renamedCount = 0;
  for await (const source of filesUnder(bundleDir)) {
    const renamed = renamedReleaseAsset(path.basename(source), tauriVersion, packageVersion);
    if (!renamed) continue;
    const target = path.join(path.dirname(source), renamed);
    await copyFile(source, target);
    gh('release', 'upload', tag, target, '--clobber');
    gh('release', 'delete-asset', tag, path.basename(source), '--yes');
    renamedCount += 1;
    console.log(`${path.basename(source)} -> ${renamed}`);
  }
  if (renamedCount === 0) throw new Error(`No Tauri bundles contained version ${tauriVersion}`);
  return renamedCount;
}

function gh(...args) {
  execFileSync('gh', args, { stdio: 'inherit', windowsHide: true });
}

async function readText(filePath) {
  const { readFile } = await import('node:fs/promises');
  return readFile(filePath, 'utf8');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await publishRenamedBundles();
}
