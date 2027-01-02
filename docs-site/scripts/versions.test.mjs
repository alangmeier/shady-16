import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

import { docsAtTag, docsOnDisk, listTags, pickReleases } from './versions.mjs';

test('shows the newest patch of each minor version, newest first', () => {
  const tags = ['v0.1.0', 'v0.10.0', 'v0.2.0', 'v0.2.10', 'v0.2.9', 'v1.0.0'];
  assert.deepEqual(pickReleases(tags), [
    { name: 'v1.0', tag: 'v1.0.0' },
    { name: 'v0.10', tag: 'v0.10.0' },
    { name: 'v0.2', tag: 'v0.2.10' },
    { name: 'v0.1', tag: 'v0.1.0' },
  ]);
});

test('leaves out pre-releases and other tags', () => {
  assert.deepEqual(pickReleases(['v0.2.0-rc.1', 'v0.2', 'vnext']), []);
});

test('reads the top-level docs of a tag and of the disk', async () => {
  const repo = await mkdtemp(join(tmpdir(), 'versions-'));
  const git = (...args) =>
    execFileSync('git', ['-C', repo, '-c', 'user.name=t', '-c', 'user.email=t@example.com', ...args]);
  try {
    await mkdir(join(repo, 'docs/superpowers'), { recursive: true });
    await mkdir(join(repo, 'docs/diagrams'));
    await writeFile(join(repo, 'README.md'), 'readme 1');
    await writeFile(join(repo, 'docs/a.md'), 'a 1');
    await writeFile(join(repo, 'docs/superpowers/x.md'), 'x');
    git('init', '-q');
    git('add', '.');
    git('commit', '-qm', '1', '--no-gpg-sign');
    git('tag', '--no-sign', 'v0.1.0');
    await writeFile(join(repo, 'docs/a.md'), 'a 2');
    await writeFile(join(repo, 'docs/b.md'), 'b');
    await writeFile(join(repo, 'docs/diagrams/d.d2'), 'x -> y');
    await writeFile(join(repo, 'docs/diagrams/d.svg'), '<svg/>');

    assert.deepEqual(listTags(repo), ['v0.1.0']);
    assert.deepEqual(docsAtTag(repo, 'v0.1.0'), { readme: 'readme 1', docs: { 'a.md': 'a 1' }, diagrams: {} });
    assert.deepEqual(await docsOnDisk(repo), {
      readme: 'readme 1',
      docs: { 'a.md': 'a 2', 'b.md': 'b' },
      diagrams: { 'd.svg': '<svg/>' },
    });
  } finally {
    await rm(repo, { recursive: true, force: true });
  }
});
