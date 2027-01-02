import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

import { convertDoc, pageNames, quickStart, syncDocs } from './sync-docs.mjs';

const R = 'https://github.com/alangmeier/shady-16';

test('uses the H1 as the title and drops it from the body', () => {
  const out = convertDoc('# Configuration\n\nText.\n', 'configuration.md');
  assert.ok(out.startsWith('---\ntitle: "Configuration"\n---\n'), out);
  assert.ok(!out.includes('# Configuration'), out);
  assert.ok(out.includes('Text.'), out);
});

test('derives the title from the file name without an H1', () => {
  const out = convertDoc('Text.\n', 'edit-format.md');
  assert.ok(out.startsWith('---\ntitle: "Edit format"\n---\n'), out);
});

test('escapes quotes in the title', () => {
  const out = convertDoc('# The "edit" format\n', 'x.md');
  assert.ok(out.startsWith('---\ntitle: "The \\"edit\\" format"\n---\n'), out);
});

test('rewrites links between docs to site pages', () => {
  assert.ok(convertDoc('See [spec](edit-format.md).\n', 'a.md').includes('[spec](../edit-format/)'));
  assert.ok(convertDoc('See [s](configuration.md#server).\n', 'a.md').includes('[s](../configuration/#server)'));
});

test('rewrites links outside docs/ to GitHub', () => {
  const out = convertDoc('Start from [ex](../shady.example.toml).\n', 'a.md');
  assert.ok(out.includes(`[ex](${R}/blob/main/shady.example.toml)`), out);
});

test('leaves absolute links, anchors and code alone', () => {
  const body = [
    'A [site](https://example.com/page.md) and [here](#releases).',
    'Code `[x](edit-format.md)` stays.',
    '',
    '```md',
    '[y](api.md)',
    '```',
    '',
  ].join('\n');
  const out = convertDoc(body, 'a.md');
  assert.ok(out.endsWith(body), out);
});

test('links files outside docs/ at the version of the docs', () => {
  const out = convertDoc('See [ex](../shady.example.toml).\n', 'a.md', { ref: 'v0.1.0' });
  assert.ok(out.includes(`[ex](${R}/blob/v0.1.0/shady.example.toml)`), out);
});

test('rewrites links in pages from the root of the repository', () => {
  const out = convertDoc('[a](docs/configuration.md#https) [b](LICENSE)\n', 'a.md', { dir: '.' });
  assert.ok(out.includes(`[a](../configuration/#https) [b](${R}/blob/main/LICENSE)`), out);
});

test('keeps diagrams next to the page', () => {
  const out = convertDoc('![A diagram](diagrams/app.svg)\n', 'a.md');
  assert.ok(out.includes('![A diagram](./diagrams/app.svg)'), out);
});

test('puts the banner in the frontmatter', () => {
  const out = convertDoc('# A\n', 'a.md', { banner: 'See the <a href="/a/">latest</a>.' });
  assert.ok(out.includes('banner: {"content":"See the <a href=\\"/a/\\">latest</a>."}\n---'), out);
});

test('takes the quick start from the README, up to the next section', () => {
  const readme = '# Shady 16\n\n## Quick start (Docker)\n\nRun it.\n\n### Podman\n\n## From source\n\nBuild it.\n';
  assert.equal(quickStart(readme), '# Quick start\n\nRun it.\n\n### Podman\n');
  assert.equal(quickStart('## Quick start\nRun it.'), '# Quick start\nRun it.');
  assert.throws(() => quickStart('# Shady 16\n'), /Quick start/);
});

test('syncDocs writes the pages and replaces old ones', async () => {
  const out = await mkdtemp(join(tmpdir(), 'sync-docs-'));
  try {
    await writeFile(join(out, 'old.md'), 'old');
    await writeFile(join(out, 'index.mdx'), 'index');
    await mkdir(join(out, 'diagrams'));
    await writeFile(join(out, 'diagrams/old.svg'), 'old');
    const source = {
      readme: '## Quick start\nRun it.\n',
      docs: { 'a.md': '# A\n', 'b.md': '# B\n' },
      diagrams: { 'd.svg': '<svg/>' },
    };

    await syncDocs(source, out, { bannerFor: (page) => (page === 'b' ? 'Old' : undefined) });
    assert.deepEqual(pageNames(source), ['a', 'b', 'quick-start']);
    assert.deepEqual((await readdir(out)).sort(), ['a.md', 'b.md', 'diagrams', 'index.mdx', 'quick-start.md']);
    assert.deepEqual(await readdir(join(out, 'diagrams')), ['d.svg']);
    assert.equal(await readFile(join(out, 'index.mdx'), 'utf8'), 'index');
    assert.ok((await readFile(join(out, 'a.md'), 'utf8')).startsWith('---\ntitle: "A"\n---\n'));
    assert.ok((await readFile(join(out, 'b.md'), 'utf8')).includes('banner: {"content":"Old"}'));
  } finally {
    await rm(out, { recursive: true, force: true });
  }
});
