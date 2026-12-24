import assert from 'node:assert/strict';
import { mkdtemp, mkdir, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

import { convertDoc, syncDocs } from './sync-docs.mjs';

const R = 'https://github.com/alangmeier/shady-16';

test('uses the H1 as the title and drops it from the body', () => {
  const out = convertDoc('# Configuration\n\nText.\n', 'configuration.md', R);
  assert.ok(out.startsWith('---\ntitle: "Configuration"\n---\n'), out);
  assert.ok(!out.includes('# Configuration'), out);
  assert.ok(out.includes('Text.'), out);
});

test('derives the title from the file name without an H1', () => {
  const out = convertDoc('Text.\n', 'edit-format.md', R);
  assert.ok(out.startsWith('---\ntitle: "Edit format"\n---\n'), out);
});

test('escapes quotes in the title', () => {
  const out = convertDoc('# The "edit" format\n', 'x.md', R);
  assert.ok(out.startsWith('---\ntitle: "The \\"edit\\" format"\n---\n'), out);
});

test('rewrites links between docs to site pages', () => {
  assert.ok(convertDoc('See [spec](edit-format.md).\n', 'a.md', R).includes('[spec](../edit-format/)'));
  assert.ok(convertDoc('See [s](configuration.md#server).\n', 'a.md', R).includes('[s](../configuration/#server)'));
});

test('rewrites links outside docs/ to GitHub', () => {
  const out = convertDoc('Start from [ex](../shady.example.toml).\n', 'a.md', R);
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
  const out = convertDoc(body, 'a.md', R);
  assert.ok(out.endsWith(body), out);
});

test('syncDocs converts top-level docs only and replaces old pages', async () => {
  const root = await mkdtemp(join(tmpdir(), 'sync-docs-'));
  try {
    const docs = join(root, 'docs');
    const out = join(root, 'out');
    await mkdir(join(docs, 'superpowers'), { recursive: true });
    await mkdir(out);
    await writeFile(join(docs, 'a.md'), '# A\n');
    await writeFile(join(docs, 'b.md'), '# B\n');
    await writeFile(join(docs, 'superpowers', 'x.md'), '# X\n');
    await writeFile(join(out, 'old.md'), 'old');
    await writeFile(join(out, 'index.mdx'), 'index');

    assert.deepEqual(await syncDocs(docs, out, R), ['a.md', 'b.md']);
    assert.deepEqual((await readdir(out)).sort(), ['a.md', 'b.md', 'index.mdx']);
    assert.equal(await readFile(join(out, 'index.mdx'), 'utf8'), 'index');
    assert.ok((await readFile(join(out, 'a.md'), 'utf8')).startsWith('---\ntitle: "A"\n---\n'));
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
