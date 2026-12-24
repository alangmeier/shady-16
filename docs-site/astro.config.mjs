// @ts-check
import starlight from '@astrojs/starlight';
import { defineConfig } from 'astro/config';

// Pages come from ../docs through scripts/sync-docs.mjs (run by `npm run dev` and `npm run build`).
export default defineConfig({
  integrations: [
    starlight({
      title: 'Shady 16',
      logo: { src: './src/assets/logo.svg', alt: '' },
      favicon: '/favicon.svg',
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/alangmeier/shady-16' }],
      sidebar: [
        { label: 'Configuration', slug: 'configuration' },
        { label: 'API', slug: 'api' },
        { label: 'Edit format', slug: 'edit-format' },
        { label: 'Architecture', slug: 'architecture' },
        { label: 'Development', slug: 'development' },
      ],
    }),
  ],
});
