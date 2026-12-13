# Website

The Pelickan website, built with [Astro Starlight](https://starlight.astro.build) and published to GitHub Pages by `.github/workflows/pages.yml` on every push to `main`.

```sh
cd site
npm install
npm run dev      # syncs docs, then serves at http://localhost:4321/pelickan/
npm run build    # syncs docs, then builds to dist/
```

## Where pages come from

| Source | Becomes |
|---|---|
| `docs/*.md` and `CONTRIBUTING.md` | Pages in `guide/`, `reference/`, `templates/`, `design/`, `portals/gsq` and `project/`. Listed in `PAGES` in `scripts/sync-docs.mjs`; anything not listed is not published |
| `templates/` | The generated *Supported portals* page |
| `docs/images`, `docs/design/screens` | `public/media/` |
| `src/content/docs/{tour,use,portals}/*.mdx` and `index.mdx`, `download.mdx` | Hand-made pages with pictures. These are not generated |

The generated folders are git-ignored. To add a page, list it in `PAGES` and in the sidebar in `astro.config.mjs`.

## Pictures

`src/components/` holds `Shot`, `Step`, `Feature` and `Preview`. Images in `public/shots/` come from `node scripts/make-shots.mjs`, which reads `docs/images` and `docs/design/screens` (needs ffmpeg). Terminal captures are made with `scripts/capture-screens.sh` (needs [vhs](https://github.com/charmbracelet/vhs)).

## Look

Zinc neutrals, hairline borders, pelican yellow only as a small accent; Geist and JetBrains Mono. The rules are in [docs/design/DESIGN.md](../docs/design/DESIGN.md) and the styles in `src/styles/pelickan.css`.
