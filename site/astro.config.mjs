// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

// Published at https://drksci.github.io/pelickan by .github/workflows/pages.yml.
export default defineConfig({
	site: 'https://drksci.github.io',
	base: '/pelickan',
	trailingSlash: 'always',
	integrations: [
		starlight({
			title: 'Pelickan',
			description:
				'Find, preview and download open data from CKAN portals, on desktop, phone and in the terminal.',
			logo: { light: './src/assets/pelickan.svg', dark: './src/assets/pelickan-dark.svg', alt: 'Pelickan' },
			favicon: '/favicon.svg',
			head: [
				{ tag: 'meta', attrs: { name: 'keywords', content: 'CKAN, open data, data portal, bulk download, dataset downloader, CKAN client, CKAN explorer, data.gov.au, Humanitarian Data Exchange, open.canada.ca, TUI, CLI, Rust, Tauri' } },
				{ tag: 'meta', attrs: { property: 'og:site_name', content: 'Pelickan' } },
				{ tag: 'meta', attrs: { property: 'og:image', content: 'https://drksci.github.io/pelickan/og.png' } },
				{ tag: 'meta', attrs: { property: 'og:image:width', content: '1200' } },
				{ tag: 'meta', attrs: { property: 'og:image:height', content: '630' } },
				{ tag: 'meta', attrs: { property: 'og:image:alt', content: 'Pelickan, a CKAN open data explorer, showing a dataset and its files in the terminal' } },
				{ tag: 'meta', attrs: { name: 'twitter:card', content: 'summary_large_image' } },
				{ tag: 'meta', attrs: { name: 'twitter:image', content: 'https://drksci.github.io/pelickan/og.png' } },
				{
					tag: 'script',
					attrs: { type: 'application/ld+json' },
					content: JSON.stringify({
						'@context': 'https://schema.org',
						'@type': 'SoftwareApplication',
						name: 'Pelickan',
						applicationCategory: 'DeveloperApplication',
						operatingSystem: 'macOS, Windows, Linux, Android',
						description: 'Free, open-source explorer and bulk downloader for CKAN open-data portals: desktop, phone and terminal.',
						url: 'https://drksci.github.io/pelickan/',
						downloadUrl: 'https://github.com/drksci/pelickan/releases/latest',
						codeRepository: 'https://github.com/drksci/pelickan',
						license: 'https://opensource.org/licenses/MIT',
						offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
					}),
				},
			],
			social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/drksci/pelickan' }],
			customCss: [
				'@fontsource-variable/geist',
				'@fontsource-variable/jetbrains-mono',
				'./src/styles/pelickan.css',
			],
			components: { Footer: './src/components/Footer.astro' },
			lastUpdated: false,
			pagination: true,
			sidebar: [
				{
					label: 'Start here',
					items: [
						{ label: 'See it go', link: '/tour/' },
						{ label: 'Use cases', link: '/use/' },
						{ label: 'Getting started', slug: 'guide/getting-started' },
						{ label: 'Desktop app downloads', slug: 'guide/desktop-downloads' },
						{ label: 'User guide', slug: 'guide/user-guide' },
						{ label: 'Use case stories', slug: 'guide/use-cases' },
						{ label: 'Features', slug: 'guide/features' },
					],
				},
				{
					label: 'Portals and templates',
					items: [
						{ label: 'Portals in action', slug: 'portals' },
						{ label: 'Any portal, no template', slug: 'portals/any-portal' },
						{ label: 'Humanitarian Data Exchange', slug: 'portals/hdx' },
						{ label: 'openAFRICA', slug: 'portals/openafrica' },
						{ label: 'Open Data DK', slug: 'portals/opendata-dk' },
						{ label: 'Open Government Canada', slug: 'portals/open-canada' },
						{ label: 'Supported portals', slug: 'templates/portals' },
						{ label: 'Writing a template', slug: 'templates/authoring' },
						{ label: 'Template schema', slug: 'templates/schema' },
						{ label: 'CKAN compatibility', slug: 'templates/ckan-compatibility' },
						{ label: 'GSQ portal notes', slug: 'templates/gsq' },
					],
				},
				{
					label: 'Reference',
					items: [{ label: 'CLI and TUI', slug: 'reference/cli' }],
				},
				{
					label: 'Design',
					items: [
						{ label: 'Screens', slug: 'design/screens' },
						{ label: 'Product', slug: 'design/product' },
						{ label: 'Design system', slug: 'design/design-system' },
						{ label: 'Journeys', slug: 'design/journeys' },
					],
				},
				{
					label: 'Project',
					collapsed: true,
					items: [
						{ label: 'Roadmap', slug: 'project/roadmap' },
						{ label: 'Architecture', slug: 'project/architecture' },
						{ label: 'Security and privacy', slug: 'project/security-and-privacy' },
						{ label: 'Decisions', slug: 'project/decisions' },
						{ label: 'Development', slug: 'project/development' },
						{ label: 'History', slug: 'project/history' },
						{ label: 'Glossary', slug: 'project/glossary' },
					],
				},
			],
		}),
	],
});
