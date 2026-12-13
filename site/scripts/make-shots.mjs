// Prepares the framed pictures the site uses: trims the empty window bar vhs draws into the TUI
// captures (the site draws its own frame), converts to WebP, and cuts detail tiles from the designs.
// Run by hand after re-capturing or re-designing: `node scripts/make-shots.mjs` (uses ffmpeg for the GIF).
import sharp from 'sharp';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const docs = join(site, '..', 'docs');
const out = join(site, 'public/shots');
mkdirSync(out, { recursive: true });
const webp = { quality: 88 };

// TUI captures are 1280x760 with a 36px bar on top and padding below.
for (const n of ['sites', 'collections', 'datasets', 'dataset', 'downloads', 'search', 'palette', 'series-results', 'series-confirm']) {
  await sharp(join(docs, `images/tui-${n}.png`)).extract({ left: 0, top: 36, width: 1280, height: 724 }).webp(webp).toFile(join(out, `tui-${n}.webp`));
}
// The tour GIF, trimmed the same way.
execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', join(docs, 'images/pelickan-tour.gif'),
  '-vf', 'crop=1280:724:0:36,split[a][b];[a]palettegen=max_colors=96[p];[b][p]paletteuse=dither=bayer:bayer_scale=4', join(out, 'tui-tour.gif')]);

// Designs, whole.
const d = (kind, f) => join(docs, 'design/screens', kind, f);
const designs = {
  'design-desktop-home': d('desktop', '02-site-home.png'),
  'design-desktop-dataset': d('desktop', '04-dataset-page.png'),
  'design-desktop-preview': d('desktop', '05-preview.png'),
  'design-desktop-downloads': d('desktop', '06-downloads.png'),
  'design-desktop-ask': d('desktop', '10-ask-answer.png'),
  'design-phone-home': d('mobile', '02-site-home.png'),
  'design-phone-dataset': d('mobile', '05-dataset-page.png'),
  'design-phone-get': d('mobile', '06-get-sheet.png'),
  'design-desktop-picker': d('desktop', '01-site-picker.png'),
  'design-desktop-list': d('desktop', '03-dataset-list.png'),
  'design-desktop-smartbox': d('desktop', '12-smart-box.png'),
  'design-desktop-preflight': d('desktop', '08-preflight.png'),
  'design-desktop-basket': d('desktop', '14-saved-search-basket.png'),
  'design-phone-picker': d('mobile', '01-site-picker.png'),
  'design-phone-list': d('mobile', '03-dataset-list.png'),
  'design-phone-downloads': d('mobile', '07-downloads.png'),
  'design-phone-smartbox': d('mobile', '10-smart-box.png'),
};
for (const [name, file] of Object.entries(designs)) {
  const m = await sharp(file).metadata();
  const w = m.width > 1000 ? 1200 : 560;
  await sharp(file).resize({ width: w }).webp(webp).toFile(join(out, `${name}.webp`));
}

// Detail tiles for the feature grid: [name, source, left, top, width, height] in source pixels.
const tiles = [
  ['tile-filters', join(docs, 'images/tui-search.png'), 30, 90, 330, 260],
  ['tile-list', join(docs, 'images/tui-datasets.png'), 340, 90, 900, 330],
  ['tile-downloads', join(docs, 'images/tui-downloads.png'), 30, 80, 1220, 360],
];
for (const [name, src, left, top, width, height] of tiles) {
  await sharp(src).extract({ left, top, width, height }).webp(webp).toFile(join(out, `${name}.webp`));
}
// Portal walk-throughs (docs/tapes/portal-*.tape), trimmed like the other TUI captures.
for (const [k, steps] of Object.entries({
  hdx: ['search', 'dataset', 'get'],
  openafrica: ['search', 'dataset', 'get'],
  'opendata-dk': ['home', 'dataset', 'get'],
  'open-canada': ['home', 'dataset', 'get'],
  any: ['paste', 'home', 'search', 'host'],
})) {
  for (const n of steps) {
    await sharp(join(docs, `images/portal-${k}-${n}.png`)).extract({ left: 0, top: 36, width: 1280, height: 724 }).webp(webp).toFile(join(out, `portal-${k}-${n}.webp`));
  }
}

// Social card for link previews: 1200x630, the TUI on black with the name.
const card = await sharp(join(docs, 'images/portal-hdx-dataset.png')).extract({ left: 0, top: 36, width: 1280, height: 724 }).resize({ width: 640 }).png().toBuffer();
const title = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="630"><rect width="1200" height="630" fill="#0E0E0E"/><rect x="0" y="0" width="12" height="630" fill="#FFC72C"/><text x="64" y="150" font-family="Geist, Helvetica, Arial, sans-serif" font-size="76" font-weight="700" fill="#F5F5F0">Pelickan</text><text x="64" y="222" font-family="Geist, Helvetica, Arial, sans-serif" font-size="36" fill="#FFC72C">Open data, scooped up.</text><text x="64" y="290" font-family="Geist, Helvetica, Arial, sans-serif" font-size="26" fill="#C9C6BF">Find, preview and bulk-download</text><text x="64" y="326" font-family="Geist, Helvetica, Arial, sans-serif" font-size="26" fill="#C9C6BF">open data from CKAN portals.</text></svg>`);
await sharp(title).composite([{ input: card, left: 520, top: 200 }]).png().toFile(join(site, 'public/og.png'));
console.log('shots written to', out);
