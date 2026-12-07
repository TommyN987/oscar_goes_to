import AxeBuilder from '@axe-core/playwright';
import { PAGES } from './pages.ts';
import { expect, test, UPCOMING, visit } from './support.ts';

for (const registered of PAGES) {
	test.describe(registered.path, registered.phase === 'upcoming' ? UPCOMING : {}, () => {
		if (registered.visitor !== 'signed-out') {
			test('rule 4.5.1: a signed-out visit ends on sign-in', async ({ page }) => {
				await page.goto(registered.path);

				await expect(page).toHaveURL((url) => url.pathname === '/sign-in');
				await expect(page.getByRole('button', { name: 'Continue with Google' })).toBeVisible();
			});
		}

		test('rules 4.5.6 and 3.5.4: the footer carries the independence notice and links the privacy note', async ({
			page
		}) => {
			await visit(page, registered);

			await expect(page.getByText('Not affiliated with the Academy.')).toBeVisible();
			await expect(page.getByRole('link', { name: 'Privacy note' })).toHaveAttribute(
				'href',
				'/privacy'
			);
		});

		test('rules 6.2.1 and 4.7.5: fits the width, and the scan finds no serious issue and no contrast failure', async ({
			page
		}) => {
			await visit(page, registered);
			// The self-hosted fonts may be wider than the fallback they replace.
			await page.evaluate(() => document.fonts.ready);

			const scrolls = await page.evaluate(
				() => document.documentElement.scrollWidth > document.documentElement.clientWidth
			);
			expect(scrolls, 'the page scrolls sideways').toBe(false);
			// Firefox's content process crashed in about one scan in nine of a page that named a section or an aside
			// through `aria-labelledby`, and in none without it (review of P3.11); the scan would then fail at random.
			const labelledLandmarks = await page
				.locator('section[aria-labelledby], aside[aria-labelledby]')
				.count();
			expect(labelledLandmarks, 'a section or aside named through aria-labelledby').toBe(0);
			const { violations } = await new AxeBuilder({ page }).analyze();
			const reported = violations
				.filter(
					({ id, impact }) =>
						id === 'color-contrast' || impact === 'serious' || impact === 'critical'
				)
				.map(
					({ id, impact, nodes }) =>
						`${impact} ${id}: ${nodes.map((node) => node.target).join(', ')}`
				);
			expect(reported).toEqual([]);
		});
	});
}
