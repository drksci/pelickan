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
console.log('shots written to', out);
