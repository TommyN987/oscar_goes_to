import { page } from 'vitest/browser';
import { expect, it } from 'vitest';
import { render } from 'vitest-browser-svelte';
import SignInScreen from './SignInScreen.svelte';
import '../layout.css';

/** The rest of rule 4.7.2: `scripts/smoke-image.sh` pins the policy of the one shell every page shares, which lets no font come from another origin. */
it('rule 4.7.2: the page sets its text in Bodoni Moda and Inter, loaded from its own origin and no font host', async () => {
	render(SignInScreen, { notice: null, blocked: false, ceremony: null, oncontinue: () => {} });
	await expect.element(page.getByRole('heading', { name: 'The ballot is yours.' })).toBeVisible();
	await document.fonts.ready;

	const loaded = [...document.fonts]
		.filter((face) => face.status === 'loaded')
		.map((face) => face.family);
	expect(loaded).toContain('Bodoni Moda Variable');
	expect(loaded).toContain('Inter Variable');
	const fontFiles = performance
		.getEntriesByType('resource')
		.map((entry) => new URL(entry.name))
		.filter((url) => /\.(woff2?|ttf|otf)$/.test(url.pathname));
	expect(fontFiles.length).toBeGreaterThan(0);
	for (const file of fontFiles) {
		expect(file.origin).toBe(location.origin);
	}
});
