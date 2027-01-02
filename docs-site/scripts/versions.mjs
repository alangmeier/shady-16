// Which versions of the docs the site shows, and where their Markdown comes from.
import { execFileSync } from 'node:child_process';
import { readdir, readFile } from 'node:fs/promises';
import { join } from 'node:path';

const RELEASE = /^v(\d+)\.(\d+)\.(\d+)$/;

/**
 * Picks the releases to show from all tags: the newest patch of each minor version,
 * newest first. Pre-releases (`v0.2.0-rc.1`) are left out.
 * Returns `[{ name: 'v0.2', tag: 'v0.2.1' }, ...]`.
 */
export function pickReleases(tags) {
  const newestFirst = tags
    .map((tag) => tag.match(RELEASE))
    .filter(Boolean)
    .map(([tag, ...numbers]) => ({ tag, numbers: numbers.map(Number) }))
    .sort((a, b) => b.numbers[0] - a.numbers[0] || b.numbers[1] - a.numbers[1] || b.numbers[2] - a.numbers[2]);
  const byMinor = new Map();
  for (const { tag, numbers } of newestFirst) {
    const name = `v${numbers[0]}.${numbers[1]}`;
    if (!byMinor.has(name)) byMinor.set(name, { name, tag });
  }
  return [...byMinor.values()];
}

const git = (repo, ...args) => execFileSync('git', ['-C', repo, ...args], { encoding: 'utf8' });

export function listTags(repo) {
  return git(repo, 'tag', '--list', 'v*').split('\n').filter(Boolean);
}

/** Reads the README, the top-level docs and their diagrams as they were at `tag`. */
export function docsAtTag(repo, tag) {
  const read = (dir, extension) =>
    Object.fromEntries(
      git(repo, 'ls-tree', '--name-only', tag, dir)
        .split('\n')
        .filter((path) => path.endsWith(extension))
        .map((path) => [path.slice(dir.length), git(repo, 'show', `${tag}:${path}`)]),
    );
  return {
    readme: git(repo, 'show', `${tag}:README.md`),
    docs: read('docs/', '.md'),
    diagrams: read('docs/diagrams/', '.svg'),
  };
}

/** Reads the same as they are on disk. */
export async function docsOnDisk(repo) {
  const read = async (dir, extension) => {
    const files = {};
    for (const name of await readdir(join(repo, dir))) {
      if (name.endsWith(extension)) files[name] = await readFile(join(repo, dir, name), 'utf8');
    }
    return files;
  };
  return {
    readme: await readFile(join(repo, 'README.md'), 'utf8'),
    docs: await read('docs', '.md'),
    diagrams: await read('docs/diagrams', '.svg'),
  };
}
