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
