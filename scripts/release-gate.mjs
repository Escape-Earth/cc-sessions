import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export const platforms = ["windows", "linux", "macos-arm64", "macos-intel"];

export function validateRelease({ needs, sha, tagSha, version, proofs, assets, draft }) {
  for (const job of ["verify", "build"]) {
    if (needs[job]?.result !== "success") throw new Error(`Required job did not pass: ${job}`);
  }
  if (!sha || sha !== tagSha) throw new Error("Tag does not resolve to the verified commit");
  if (!draft) throw new Error("Release must remain a draft until this gate passes");
  for (const platform of platforms) {
    const proof = proofs.filter((p) => p.platform === platform);
    if (proof.length !== 1 || proof[0].sha !== sha || proof[0].version !== version) {
      throw new Error(`Missing or mismatched build proof: ${platform}`);
    }
  }
  const expected = [
    ...platforms.map((p) => `cc-sessions-cli-v${version}-${p}.zip`),
    `cc-session-manager-portable-v${version}-windows.exe`,
    `cc-session-manager-portable-v${version}-windows.zip`,
    `CC.Sessions_${version}_x64-setup.exe`,
    `CC.Sessions_${version}_amd64.AppImage`,
    `CC.Sessions_${version}_aarch64.dmg`, `CC.Sessions_${version}_x64.dmg`,
    `CC.Sessions_aarch64.app.tar.gz`, `CC.Sessions_x64.app.tar.gz`,
    `CC.Sessions_${version}_aarch64.app.zip`, `CC.Sessions_${version}_x64.app.zip`,
  ];
  for (const name of expected) {
    if (!assets.some((a) => a.name === name && a.size > 0)) throw new Error(`Missing release asset: ${name}`);
  }
}

export function formatChecksumManifest(entries) {
  const seen = new Set();
  const lines = [...entries].sort((left, right) => left.name.localeCompare(right.name));
  for (const entry of lines) {
    if (seen.has(entry.name)) throw new Error(`Duplicate checksum entry: ${entry.name}`);
    seen.add(entry.name);
    if (!/^[0-9a-f]{64}$/.test(entry.sha256)) throw new Error(`Invalid sha256 for ${entry.name}`);
    if (!Number.isSafeInteger(entry.size) || entry.size <= 0) throw new Error(`Invalid size for ${entry.name}`);
    if (!/^[A-Za-z0-9._+-]+$/.test(entry.name) || entry.name === "SHA256SUMS") {
      throw new Error(`Invalid asset name: ${entry.name}`);
    }
  }
  return lines.map((entry) => `${entry.sha256}  ${entry.size}  ${entry.name}`).join("\n") + (lines.length ? "\n" : "");
}

export function checksumManifestForFiles(files) {
  return formatChecksumManifest(files.map((file) => ({
    name: file.name,
    size: file.bytes.length,
    sha256: createHash("sha256").update(file.bytes).digest("hex"),
  })));
}

// The only publish command in the workflow is executed after these checks succeed.
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const tag = process.env.GITHUB_REF_NAME;
  const sha = process.env.GITHUB_SHA;
  const gh = (...args) => execFileSync("gh", args, { encoding: "utf8", windowsHide: true });
  const release = JSON.parse(gh("release", "view", tag, "--json", "isDraft,assets"));
  const proofs = platforms.map((platform) => JSON.parse(readFileSync(`output/release-gate/build-proof-${platform}.json`, "utf8")));
  validateRelease({ needs: JSON.parse(process.env.RELEASE_NEEDS), sha,
    tagSha: execFileSync("git", ["rev-parse", `${tag}^{commit}`], { encoding: "utf8" }).trim(),
    version: tag.slice(1), proofs, assets: release.assets, draft: release.isDraft });
  const assetDir = "output/release-assets";
  mkdirSync(assetDir, { recursive: true });
  gh("release", "download", tag, "--dir", assetDir, "--clobber");
  const files = readdirSync(assetDir)
    .filter((name) => name !== "SHA256SUMS")
    .map((name) => ({ name, bytes: readFileSync(join(assetDir, name)) }));
  if (files.length === 0) throw new Error("Release download produced no assets");
  const checksumPath = join(assetDir, "SHA256SUMS");
  writeFileSync(checksumPath, checksumManifestForFiles(files));
  gh("release", "upload", tag, checksumPath, "--clobber");
  gh("release", "edit", tag, "--draft=false", "--prerelease=false", "--verify-tag");
}
