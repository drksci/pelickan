// Checks that relative links and #anchors in the repository's Markdown files point at something real.
// Usage: node scripts/check-links.mjs        (exits 1 on any broken link)
import { readFileSync, readdirSync, existsSync, statSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const SKIP = new Set(['node_modules', 'target', '.git', 'dist', '.astro', 'fixtures', 'prototypes', 'generated']);

function walk(dir, out = []) {
  for (const name of readdirSync(dir)) {
    if (SKIP.has(name)) continue;
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, out);
    else if (name.endsWith('.md')) out.push(p);
  }
  return out;
}

const slug = (h) => h.toLowerCase().replace(/<[^>]*>/g, '').replace(/[`*_]/g, '').replace(/[^\p{L}\p{N}\s-]/gu, '').trim().replace(/\s/g, '-');
const anchors = new Map();
function anchorsOf(file) {
  if (!anchors.has(file)) {
    const text = readFileSync(file, 'utf8').replace(/```[\s\S]*?```/g, '');
    anchors.set(file, new Set([...text.matchAll(/^#{1,6}\s+(.+)$/gm)].map((m) => slug(m[1]))));
  }
  return anchors.get(file);
}

let bad = 0;
for (const file of walk(root).filter((f) => !f.includes('/site/src/content/'))) {
  const text = readFileSync(file, 'utf8').replace(/```[\s\S]*?```/g, '');
  for (const m of text.matchAll(/\]\(([^)\s]+)\)/g)) {
    const href = m[1];
    if (/^(https?:|mailto:)/.test(href)) continue;
    const [path, hash] = href.split('#');
    const target = path ? resolve(dirname(file), path) : file;
    let problem = null;
    if (!existsSync(target)) problem = 'missing file';
    else if (hash && target.endsWith('.md') && !anchorsOf(target).has(hash)) problem = `missing anchor #${hash}`;
    if (problem) { bad++; console.log(`${file.slice(root.length + 1)}: ${href} (${problem})`); }
  }
}
console.log(bad ? `${bad} broken link(s)` : 'all relative links ok');
process.exit(bad ? 1 : 0);
