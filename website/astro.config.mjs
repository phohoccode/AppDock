import { defineConfig } from 'astro/config';
import react from '@astrojs/react';
import sitemap from '@astrojs/sitemap';
import tailwindcss from '@tailwindcss/vite';
import { pwaBuildStamp } from './src/pwa/buildStamp.mjs';

const site = process.env.SITE_URL || 'https://appdock.pages.dev';

export default defineConfig({
  site,
  output: 'static',
  build: {
    inlineStylesheets: 'always',
  },
  trailingSlash: 'ignore',
  integrations: [
    react(),
    sitemap({
      filter: (page) => !page.endsWith('/offline/') && !page.endsWith('/offline'),
      i18n: {
        defaultLocale: 'en',
        locales: {
          en: 'en',
          vi: 'vi',
        },
      },
    }),
    pwaBuildStamp(),
  ],
  i18n: {
    defaultLocale: 'en',
    locales: ['en', 'vi'],
    routing: {
      prefixDefaultLocale: false,
    },
  },
  vite: {
    plugins: [tailwindcss()],
  },
  image: {
    service: {
      entrypoint: 'astro/assets/services/sharp',
    },
  },
});
