// @ts-check
import { readFileSync } from 'node:fs';

import starlight from '@astrojs/starlight';
import { defineConfig } from 'astro/config';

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
    starlight({
      title: 'Shady 16',
      logo: { src: './src/assets/logo.svg', alt: '' },
      favicon: '/favicon.svg',
      customCss: ['./src/styles/theme.css'],
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/alangmeier/shady-16' }],
      components: { SiteTitle: './src/components/SiteTitle.astro' },
      // Search engines should lead to the latest release only.
      head: version.base === '/' ? [] : [{ tag: 'meta', attrs: { name: 'robots', content: 'noindex' } }],
      sidebar,
    }),
  ],
});
