// Builds the site: one Astro build per version of the docs, so that each has its own pages,
// sidebar and search.
//
//   node scripts/build.mjs                releases only: the latest at /, older ones at /v0.1/ etc.
//   node scripts/build.mjs --unreleased   also the docs on disk, at /unreleased/
//   node scripts/build.mjs --dev          no build: prepares the docs on disk for `astro dev`
//
// Releases come from the Git tags of the repository, so those must be in the clone.
import { execFileSync } from 'node:child_process';
import { rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { pageNames, syncDocs } from './sync-docs.mjs';
import { docsAtTag, docsOnDisk, listTags, pickReleases } from './versions.mjs';

const site = fileURLToPath(new URL('..', import.meta.url));
const repo = join(site, '..');
const dev = process.argv.includes('--dev');

const versions = dev
  ? []
  : pickReleases(listTags(repo)).map(({ name, tag }, index) => ({
      name,
      label: index === 0 ? `${name} (latest)` : name,
      base: index === 0 ? '/' : `/${name}/`,
      ref: tag,
      source: docsAtTag(repo, tag),
    }));
if (dev || process.argv.includes('--unreleased')) {
  versions.push({
    name: 'unreleased',
    label: 'Unreleased',
    base: dev ? '/' : '/unreleased/',
    ref: 'main',
    source: await docsOnDisk(repo),
  });
}
if (!versions.some(({ base }) => base === '/')) {
  throw new Error('No release tags (vX.Y.Z) in this clone. Get them with: git fetch --tags');
}

for (const version of versions) version.pages = pageNames(version.source);
const latest = versions.find(({ base }) => base === '/');

/** The bar above a page that isn't about the latest release, with a link to the page that is. */
function bannerFor(version, page) {
  if (version === latest) return undefined;
  const link = `<a href="/${latest.pages.includes(page) ? `${page}/` : ''}">latest release</a>`;
  return version.name === 'unreleased'
    ? `This page describes changes that aren't released yet. See the ${link}.`
    : `This page is about ${version.name}. See the ${link}.`;
}

for (const version of versions) {
  await syncDocs(version.source, join(site, 'src/content/docs'), {
    ref: version.ref,
    bannerFor: (page) => bannerFor(version, page),
  });
  // Read by astro.config.mjs and the version menu.
  const list = versions.map(({ name, label, base, pages }) => ({ name, label, base, pages }));
  await writeFile(
    join(site, 'src/versions.json'),
    `${JSON.stringify({ current: version.name, versions: list }, null, 2)}\n`,
  );
  if (dev) break;
  console.log(`\nBuilding ${version.label} at ${version.base}`);
  execFileSync('npx', ['astro', 'build'], { cwd: site, stdio: 'inherit' });
  // Cloudflare reads this file at the root only.
  if (version !== latest) await rm(join(site, 'dist', version.base, '_headers'));
}

// Links with the latest version in them work too, and keep working when it gets old.
if (!dev) await writeFile(join(site, 'dist/_redirects'), `/${latest.name}/* /:splat 302\n`);
