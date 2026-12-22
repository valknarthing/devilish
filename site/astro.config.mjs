import { defineConfig } from 'astro/config';
import sitemap from '@astrojs/sitemap';

// The marketing page of Devilish: one static page in English (/) and German (/de/). SITE_URL (for example
// https://devilish.pivoine.art) enables canonical links, the sitemap and absolute share links.
function siteUrl(raw) {
  const value = (raw ?? '').trim().replace(/\/+$/, '');
  if (!value) return undefined;
  const url = /^[a-z][a-z0-9+.-]*:\/\//i.test(value) ? value : `https://${value}`;
  try {
    return new URL(url).origin;
  } catch {
    console.warn(`SITE_URL "${raw}" is not a valid URL; building without canonical links and sitemap.`);
    return undefined;
  }
}
const site = siteUrl(process.env.SITE_URL);
export default defineConfig({
  site,
  integrations: site ? [sitemap()] : [],
  build: { format: 'directory' },
});
