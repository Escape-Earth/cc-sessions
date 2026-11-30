import assert from 'node:assert/strict';
import test from 'node:test';
import { githubReleaseAssetName, releaseAssetRename, renamedReleaseAsset } from './rename-tauri-release-assets.mjs';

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

test('Release asset names replace spaces the way GitHub does', () => {
  assert.equal(
    githubReleaseAssetName('CC Sessions_0.7.5_amd64.AppImage'),
    'CC.Sessions_0.7.5_amd64.AppImage',
  );
  assert.equal(
    githubReleaseAssetName('CC Sessions_0.7.5_x64_en-US.msi'),
    'CC.Sessions_0.7.5_x64_en-US.msi',
  );
  const plan = releaseAssetRename(
    'CC Sessions_0.7.5_amd64.AppImage',
    '0.7.5',
    '0.7.5.2',
    ['CC.Sessions_0.7.5_amd64.AppImage', 'CC Sessions_0.7.5.2_amd64.AppImage'],
  );
  assert.deepEqual(plan, {
    uploadName: 'CC.Sessions_0.7.5.2_amd64.AppImage',
    remove: ['CC.Sessions_0.7.5_amd64.AppImage', 'CC Sessions_0.7.5.2_amd64.AppImage'],
  });
  assert.equal(releaseAssetRename(
    'CC Sessions_0.7.5_amd64.AppImage.sig',
    '0.7.5',
    '0.7.5.2',
    ['CC.Sessions_0.7.5_amd64.AppImage'],
  ), null);
});
