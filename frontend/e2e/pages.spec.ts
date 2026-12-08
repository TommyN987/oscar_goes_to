import { PAGES } from './pages.ts';
import { expect, expectFitsAndScansClean, LOCKED, test, UPCOMING, visit } from './support.ts';

for (const registered of PAGES) {
	// A path registered in two phases, as home is, gets a title for each.
	const title =
		registered.phase === undefined ? registered.path : `${registered.path} (${registered.phase})`;
	const phase =
		registered.phase === undefined ? {} : { upcoming: UPCOMING, locked: LOCKED }[registered.phase];
	test.describe(title, phase, () => {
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

			await expectFitsAndScansClean(page);
		});
	});
}
