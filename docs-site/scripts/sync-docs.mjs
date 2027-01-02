// Converts the Markdown in docs/ into Starlight pages in src/content/docs/.
//
// docs/ stays the single source and reads well on GitHub; this script adds the
// frontmatter Starlight needs and rewrites relative links for the site:
// `edit-format.md#x` -> `../edit-format/#x`, and links to files outside docs/
// (`../shady.example.toml`) -> the file on GitHub. Only top-level files are
// published, so docs/superpowers/ never reaches the site. The "Quick start" page
// is that section of the README.
import { mkdir, readdir, rm, writeFile } from 'node:fs/promises';
import { basename, join, posix } from 'node:path';

const REPO_URL = 'https://github.com/alangmeier/shady-16';
const SCHEME = /^[a-z][a-z0-9+.-]*:/i;

/**
 * Rewrites one relative link target for the site; returns other targets unchanged.
 * `from.dir` is the folder of the file with the link, `from.ref` the tag or branch it is from.
 */
function rewriteTarget(target, from) {
  if (target === '' || target.startsWith('#') || target.startsWith('/') || SCHEME.test(target)) {
    return target;
  }
  const hashAt = target.indexOf('#');
  const path = hashAt === -1 ? target : target.slice(0, hashAt);
  const hash = hashAt === -1 ? '' : target.slice(hashAt);
  if (path === '') return target;
  const resolved = posix.normalize(posix.join(from.dir, path));
  if (resolved.startsWith('../')) return target; // outside the repository
  const page = resolved.match(/^docs\/([^/]+)\.md$/);
  if (page) return `../${page[1]}/${hash}`;
  // Astro takes these from next to the page; see syncDocs.
  if (/^docs\/diagrams\/[^/]+\.svg$/.test(resolved)) return `./${resolved.slice('docs/'.length)}`;
  return `${REPO_URL}/blob/${from.ref}/${resolved}${hash}`;
}

/** Rewrites `](target)` links in text that contains no code. */
function rewriteLinks(text, from) {
  return text.replace(/\]\(([^)\s]*)((?:\s+"[^"]*")?)\)/g, (_, target, title) =>
    `](${rewriteTarget(target, from)}${title})`,
  );
}

/** Rewrites links in one line, skipping inline code spans. */
function rewriteLine(line, from) {
  let out = '';
  let rest = line;
  for (;;) {
    const open = rest.match(/`+/);
    if (!open) return out + rewriteLinks(rest, from);
    const start = open.index;
    const ticks = open[0];
    const end = rest.indexOf(ticks, start + ticks.length);
    if (end === -1) return out + rewriteLinks(rest, from);
    out += rewriteLinks(rest.slice(0, start), from) + rest.slice(start, end + ticks.length);
    rest = rest.slice(end + ticks.length);
  }
}

function titleFromFileName(fileName) {
  const words = basename(fileName, '.md').replace(/[-_]+/g, ' ').trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/**
 * Returns `markdown` (the contents of docs/`fileName`) as a Starlight page:
 * frontmatter with the H1 as title (or one derived from the file name), the
 * H1 removed, and relative links rewritten for the site. `banner` is HTML for the
 * bar above the page.
 */
export function convertDoc(markdown, fileName, { ref = 'main', dir = 'docs', banner } = {}) {
  const lines = markdown.split('\n');
  let title = titleFromFileName(fileName);

  const first = lines.findIndex((line) => line.trim() !== '');
  const h1 = first === -1 ? null : lines[first].match(/^#\s+(.+?)\s*#*\s*$/);
  if (h1) {
    title = h1[1];
    lines.splice(first, 1);
    while (lines.length > 0 && lines[0].trim() === '') lines.shift();
  }

  let fence = null;
  const body = lines.map((line) => {
    const marker = line.match(/^\s*(`{3,}|~{3,})/);
    if (fence) {
      if (marker && marker[1][0] === fence[0] && marker[1].length >= fence.length) fence = null;
      return line;
    }
    if (marker) {
      fence = marker[1];
      return line;
    }
    return rewriteLine(line, { ref, dir });
  });

  const frontmatter = [`title: ${JSON.stringify(title)}`];
  if (banner) frontmatter.push(`banner: ${JSON.stringify({ content: banner })}`);
  return `---\n${frontmatter.join('\n')}\n---\n\n${body.join('\n')}`;
}

/** Returns the README's "Quick start" section as a page of its own, with an H1. */
export function quickStart(readme) {
  const lines = readme.split('\n');
  const start = lines.findIndex((line) => line.startsWith('## Quick start'));
  if (start === -1) throw new Error('README.md has no "## Quick start" section');
  const length = lines.slice(start + 1).findIndex((line) => line.startsWith('## '));
  const body = lines.slice(start + 1, length === -1 ? undefined : start + 1 + length);
  return `# Quick start\n${body.join('\n')}`;
}

/** Returns the page names (`configuration`, ...) that `source` will have on the site. */
export function pageNames(source) {
  return ['quick-start', ...Object.keys(source.docs).map((name) => basename(name, '.md'))].sort();
}

/**
 * Writes the pages and diagrams of `source` (see versions.mjs) into outDir, after deleting
 * those already there (other files, like index.mdx, stay). `bannerFor` returns the
 * banner of a page, given its name.
 */
export async function syncDocs(source, outDir, { ref = 'main', bannerFor = () => undefined } = {}) {
  await mkdir(outDir, { recursive: true });
  for (const entry of await readdir(outDir, { withFileTypes: true })) {
    if (entry.isFile() && entry.name.endsWith('.md')) await rm(join(outDir, entry.name));
  }
  const diagrams = join(outDir, 'diagrams');
  await rm(diagrams, { recursive: true, force: true });
  await mkdir(diagrams);
  for (const [name, svg] of Object.entries(source.diagrams)) await writeFile(join(diagrams, name), svg);

  const write = (fileName, markdown, dir) => {
    const banner = bannerFor(basename(fileName, '.md'));
    return writeFile(join(outDir, fileName), convertDoc(markdown, fileName, { ref, dir, banner }));
  };
  await write('quick-start.md', quickStart(source.readme), '.');
  for (const [fileName, markdown] of Object.entries(source.docs)) await write(fileName, markdown, 'docs');
}
