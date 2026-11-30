import assert from 'node:assert/strict';
import test from 'node:test';
import { renamedReleaseAsset } from './rename-tauri-release-assets.mjs';

test('Tauri bundle names adopt the four-part product version', () => {
  const rename = (name) => renamedReleaseAsset(name, '0.7.5', '0.7.5.1');
  assert.equal(rename('CC.Sessions_0.7.5_x64-setup.exe'), 'CC.Sessions_0.7.5.1_x64-setup.exe');
  assert.equal(rename('CC.Sessions_0.7.5_amd64.AppImage'), 'CC.Sessions_0.7.5.1_amd64.AppImage');
  assert.equal(rename('CC.Sessions_0.7.5_aarch64.dmg'), 'CC.Sessions_0.7.5.1_aarch64.dmg');
  assert.equal(rename('CC.Sessions_0.7.5_x64.dmg'), 'CC.Sessions_0.7.5.1_x64.dmg');
  assert.equal(rename('CC.Sessions_0.7.5_x64_en-US.msi'), 'CC.Sessions_0.7.5.1_x64_en-US.msi');
  assert.equal(rename('CC.Sessions_0.7.5_amd64.deb'), 'CC.Sessions_0.7.5.1_amd64.deb');
  assert.equal(rename('CC.Sessions-0.7.5-1.x86_64.rpm'), 'CC.Sessions-0.7.5.1-1.x86_64.rpm');
  assert.equal(rename('CC.Sessions_aarch64.app.tar.gz'), null);
  assert.equal(rename('CC.Sessions_0.7.5.1_x64-setup.exe'), null);
  assert.equal(renamedReleaseAsset('CC.Sessions_0.7.5_x64-setup.exe', '0.7.5', '0.7.5'), null);
});
