// @ts-check
import { readFileSync } from 'node:fs';

import starlight from '@astrojs/starlight';
import { defineConfig } from 'astro/config';
import mermaid from 'astro-mermaid';

// The version of the docs to build. scripts/build.mjs writes this file, and the pages from ../docs,
// before each build; `npm run dev` and `npm run build` run it.
const { current, versions } = JSON.parse(readFileSync(new URL('./src/versions.json', import.meta.url), 'utf8'));
const version = versions.find(({ name }) => name === current);

// A page that a version doesn't have is left out of its sidebar.
const sidebar = [
  { label: 'Quick start', slug: 'quick-start' },
  { label: 'Configuration', slug: 'configuration' },
  { label: 'API', slug: 'api' },
  { label: 'Edit format', slug: 'edit-format' },
  { label: 'Architecture', slug: 'architecture' },
  { label: 'Development', slug: 'development' },
].filter(({ slug }) => version.pages.includes(slug));

export default defineConfig({
  site: 'https://docs.shady-16.com',
  base: version.base,
  outDir: `./dist${version.base}`,
  integrations: [
    // Draws the diagrams in the browser. Before starlight(), which would show them as code.
    mermaid({ enableLog: false, mermaidConfig: { sequence: { actorMargin: 20, width: 110, mirrorActors: false } } }),
    starlight({
      title: 'Shady 16',
      logo: { src: './src/assets/logo.svg', alt: '' },
      favicon: '/favicon.svg',
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/alangmeier/shady-16' }],
      components: { SiteTitle: './src/components/SiteTitle.astro' },
      // Search engines should lead to the latest release only.
      head: version.base === '/' ? [] : [{ tag: 'meta', attrs: { name: 'robots', content: 'noindex' } }],
      sidebar,
    }),
  ],
});
