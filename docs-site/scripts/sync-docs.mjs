// Converts the Markdown in docs/ into Starlight pages in src/content/docs/.
//
// docs/ stays the single source and reads well on GitHub; this script adds the
// frontmatter Starlight needs and rewrites relative links for the site:
// `edit-format.md#x` -> `../edit-format/#x`, and links to files outside docs/
// (`../shady.example.toml`) -> the file on GitHub. Only top-level files are
// published, so docs/superpowers/ never reaches the site.
import { mkdir, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { basename, join, posix } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCHEME = /^[a-z][a-z0-9+.-]*:/i;

/** Rewrites one relative link target for the site; returns other targets unchanged. */
function rewriteTarget(target, repoUrl) {
  if (target === '' || target.startsWith('#') || target.startsWith('/') || SCHEME.test(target)) {
    return target;
  }
  const hashAt = target.indexOf('#');
  const path = hashAt === -1 ? target : target.slice(0, hashAt);
  const hash = hashAt === -1 ? '' : target.slice(hashAt);
  if (path === '') return target;
  if (!path.includes('/') && path.endsWith('.md')) {
    return `../${path.slice(0, -'.md'.length)}/${hash}`;
  }
  const resolved = posix.normalize(posix.join('docs', path));
  if (resolved.startsWith('../')) return target; // outside the repository
  return `${repoUrl}/blob/main/${resolved}${hash}`;
}

/** Rewrites `](target)` links in text that contains no code. */
function rewriteLinks(text, repoUrl) {
  return text.replace(/\]\(([^)\s]*)((?:\s+"[^"]*")?)\)/g, (_, target, title) =>
    `](${rewriteTarget(target, repoUrl)}${title})`,
  );
}

/** Rewrites links in one line, skipping inline code spans. */
function rewriteLine(line, repoUrl) {
  let out = '';
  let rest = line;
  for (;;) {
    const open = rest.match(/`+/);
    if (!open) return out + rewriteLinks(rest, repoUrl);
    const start = open.index;
    const ticks = open[0];
    const end = rest.indexOf(ticks, start + ticks.length);
    if (end === -1) return out + rewriteLinks(rest, repoUrl);
    out += rewriteLinks(rest.slice(0, start), repoUrl) + rest.slice(start, end + ticks.length);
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
 * H1 removed, and relative links rewritten for the site.
 */
export function convertDoc(markdown, fileName, repoUrl) {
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
    return rewriteLine(line, repoUrl);
  });

  return `---\ntitle: ${JSON.stringify(title)}\n---\n\n${body.join('\n')}`;
}

/**
 * Converts every docsDir/*.md (top level only) into outDir/<name>.md, after
 * deleting the *.md pages already in outDir (other files, like index.mdx, stay).
 * Returns the written file names, sorted.
 */
export async function syncDocs(docsDir, outDir, repoUrl) {
  await mkdir(outDir, { recursive: true });
  for (const entry of await readdir(outDir, { withFileTypes: true })) {
    if (entry.isFile() && entry.name.endsWith('.md')) await rm(join(outDir, entry.name));
  }

  const names = (await readdir(docsDir, { withFileTypes: true }))
    .filter((entry) => entry.isFile() && entry.name.endsWith('.md'))
    .map((entry) => entry.name)
    .sort();
  for (const name of names) {
    const markdown = await readFile(join(docsDir, name), 'utf8');
    await writeFile(join(outDir, name), convertDoc(markdown, name, repoUrl));
  }
  return names;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const written = await syncDocs('../docs', 'src/content/docs', 'https://github.com/alangmeier/shady-16');
  console.log(`Synced ${written.length} docs: ${written.join(', ')}`);
}
