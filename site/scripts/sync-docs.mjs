// Builds the site's content from the repository: docs/*.md become pages,
// templates/ becomes the portal index, and screenshots are copied to public/.
// Run by `npm run build` and `npm run dev`; the output is git-ignored.
import { readFileSync, writeFileSync, mkdirSync, rmSync, existsSync, cpSync, readdirSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(site, '..');
const docs = join(repo, 'docs');
const out = join(site, 'src/content/docs');
const BASE = '/pelickan';
const REPO_URL = 'https://github.com/drksci/pelickan';

// docs/<file>.md -> site section/slug. Files not listed here are not published.
const PAGES = {
  'getting-started.md': ['guide', 'getting-started'],
  'desktop-downloads.md': ['guide', 'desktop-downloads'],
  'user-guide.md': ['guide', 'user-guide'],
  'use-cases.md': ['guide', 'use-cases'],
  'features.md': ['guide', 'features'],
  'cli.md': ['reference', 'cli'],
  'templates.md': ['templates', 'authoring'],
  'template-schema.md': ['templates', 'schema'],
  'ckan-compatibility.md': ['templates', 'ckan-compatibility'],
  'gsq.md': ['portals', 'gsq'],
  'product.md': ['design', 'product'],
  'design/DESIGN.md': ['design', 'design-system'],
  'design/journeys.md': ['design', 'journeys'],
  'architecture.md': ['project', 'architecture'],
  'roadmap.md': ['project', 'roadmap'],
  'decisions.md': ['project', 'decisions'],
  'security-and-privacy.md': ['project', 'security-and-privacy'],
  'development.md': ['project', 'development'],
  'history.md': ['project', 'history'],
  'glossary.md': ['project', 'glossary'],
  '../CONTRIBUTING.md': ['project', 'contributing'],
};
// Generated pages live under these sections and are cleaned on every run.
const GENERATED = ['reference', 'templates', 'project', 'guide'];
rmSync(join(out, 'portals/gsq.md'), { force: true });
for (const f of ['product.md', 'design-system.md', 'journeys.md']) rmSync(join(out, 'design', f), { force: true });

for (const g of GENERATED) rmSync(join(out, g), { recursive: true, force: true });

// Pictures: docs/images and docs/design/screens are served from /pelickan/media/.
const media = join(site, 'public/media');
rmSync(media, { recursive: true, force: true });
for (const [from, to] of [['images', 'images'], ['design/screens', 'design/screens']]) {
  if (existsSync(join(docs, from))) cpSync(join(docs, from), join(media, to), { recursive: true });
}

function slugFor(docPath) {
  const p = PAGES[docPath];
  return p ? `${BASE}/${p[0]}/${p[1]}/` : null;
}

function rewriteLinks(md, docPath) {
  const atRoot = docPath.startsWith('../');
  const dir = atRoot ? '' : dirname(docPath) === '.' ? '' : dirname(docPath) + '/';
  return md.replace(/(!?)\[([^\]]*)\]\(([^)\s]+)\)/g, (all, bang, text, href) => {
    if (/^(https?:|mailto:|#)/.test(href)) return all;
    const [path, hash] = href.split('#');
    // Files at the repository root link to docs/... as written; strip that prefix to match PAGES keys.
    const resolved = atRoot ? (path.startsWith('docs/') ? normalise(path.slice(5)) : '../' + normalise(path)) : normalise(dir + path);
    const anchor = hash ? `#${hash}` : '';
    if (bang || /\.(png|jpe?g|gif|svg|webp)$/i.test(path)) {
      const m = resolved.replace(/^docs\//, '');
      if (m.startsWith('images/') || m.startsWith('design/screens/')) return `${bang}[${text}](${BASE}/media/${m})`;
    }
    const target = slugFor(resolved);
    if (target) return `${bang}[${text}](${target}${anchor})`;
    // Anything else in the repository links to GitHub.
    const repoPath = resolved.startsWith('../') ? resolved.slice(3) : `docs/${resolved}`;
    return `${bang}[${text}](${REPO_URL}/blob/main/${repoPath}${anchor})`;
  });
}

function normalise(p) {
  const parts = [];
  for (const seg of p.split('/')) {
    if (seg === '..') { if (parts.length && parts[parts.length - 1] !== '..') parts.pop(); else parts.push('..'); }
    else if (seg && seg !== '.') parts.push(seg);
  }
  return parts.join('/');
}

function yamlString(s) { return JSON.stringify(s); }

for (const [docPath, [section, slug]] of Object.entries(PAGES)) {
  const src = join(docs, docPath);
  const editPath = docPath.startsWith('../') ? docPath.slice(3) : `docs/${docPath}`;
  if (!existsSync(src)) { console.warn(`skip ${docPath}: not in this checkout`); continue; }
  let md = readFileSync(src, 'utf8');
  const h1 = md.match(/^#\s+(.+)$/m);
  const title = h1 ? h1[1].trim() : slug;
  if (h1) md = md.replace(h1[0], '').replace(/^\s+/, '');
  // The first paragraph becomes the page description.
  const first = md.split(/\n\s*\n/).find((p) => p.trim() && !p.startsWith('#') && !p.startsWith('|') && !p.startsWith('!') && !p.startsWith('**'));
  const description = first ? first.replace(/\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/[`*_]/g, '').replace(/\s+/g, ' ').trim().slice(0, 200) : '';
  md = rewriteLinks(md, docPath);
  // Starlight treats `<` in prose as HTML only in MDX; these are plain .md, so nothing else to escape.
  const front = [
    '---',
    `title: ${yamlString(title)}`,
    description ? `description: ${yamlString(description)}` : null,
    'editUrl: ' + yamlString(`${REPO_URL}/edit/main/${editPath}`),
    '---',
    '',
  ].filter((l) => l !== null).join('\n');
  mkdirSync(join(out, section), { recursive: true });
  writeFileSync(join(out, section, `${slug}.md`), front + md);
}

// The portal index, from templates/index.json and each template file.
const index = JSON.parse(readFileSync(join(repo, 'templates/index.json'), 'utf8'));
const rows = [];
const cards = [];
for (const t of index.templates) {
  const tpl = JSON.parse(readFileSync(join(repo, 'templates', t.path), 'utf8'));
  const host = new URL(t.site).host;
  const nouns = tpl.nouns ?? {};
  const words = ['collection', 'dataset', 'resource'].map((k) => (nouns[k] ? nouns[k][0] : { collection: 'collection', dataset: 'dataset', resource: 'file' }[k]));
  const facets = (tpl.facets ?? []).map((f) => f.label).join(', ') || '—';
  const session = tpl.files?.session && tpl.files.session !== 'none' ? 'A person confirms once per session' : 'Direct';
  const accent = tpl.branding?.accent ?? '#888';
  rows.push(`| <span class="swatch" style="background:${accent}"></span> **${t.name}** | [${host}](${t.site}) | ${t.builtIn ? 'Built in' : 'Registry'} | \`${t.id}\` ${t.version} |`);
  const table = [
    '| | |',
    '|---|---|',
    `| Portal | [${host}](${t.site}) |`,
    `| Template | [\`${t.id}\` ${t.version}](${REPO_URL}/blob/main/templates/${t.path}) |`,
    `| Words on screen | ${words.map((w) => w[0].toUpperCase() + w.slice(1)).join(' → ')} |`,
    `| Filters | ${facets} |`,
    `| Collections from | ${tpl.collections?.source ?? 'groups'}${tpl.collections?.field ? ` (\`${tpl.collections.field}\`)` : ''} |`,
    `| File downloads | ${session} |`,
    `| Publisher | ${tpl.publisher?.name ?? '—'}${tpl.publisher?.official ? ' (official)' : ' (community)'} |`,
    tpl.notice ? `| Notice | ${tpl.notice} |` : null,
  ].filter(Boolean).join('\n');
  cards.push([
    `### <span class="swatch" style="background:${accent}"></span> ${t.name}`,
    t.summary,
    tpl.branding?.tagline ? `> ${tpl.branding.tagline}` : null,
    table,
  ].filter(Boolean).join('\n\n'));
}
mkdirSync(join(out, 'templates'), { recursive: true });
writeFileSync(join(out, 'templates/portals.md'), `---
title: Supported portals
description: CKAN portals with a Pelickan site template, generated from the templates/ folder of the repository.
---

Pelickan works with **any CKAN portal from its bare URL**. A site template adds polish: friendly names for collections, the right filters, file handling and a little personality. These are the templates in the [registry](${REPO_URL}/tree/main/templates), generated from \`templates/index.json\` each time the site is built.

| Portal | Address | Install | Template |
|---|---|---|---|
${rows.join('\n')}

Any other portal: run \`pelickan sites add https://your-portal.example\` or paste its address into the site picker. Pelickan probes it and makes a default template on the fly.

## Template details

${cards.join('\n\n')}

## Add your portal

A template is one JSON file and no code. Start with \`pelickan template init <url>\`, check it with \`pelickan template lint\`, and open a pull request that adds \`templates/<id>/<version>.pelickan.json\`. The [authoring guide](${BASE}/templates/authoring/) explains every part, and the [schema reference](${BASE}/templates/schema/) lists every key.
`);
console.log(`synced ${Object.keys(PAGES).length} docs and ${index.templates.length} portal templates`);
