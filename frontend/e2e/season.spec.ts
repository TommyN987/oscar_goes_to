import { expect, test, UPCOMING } from './support.ts';

/**
 * Rule 4.8.1.1: the run seeds the 99th through the image's own import (`scripts/e2e.sh`). Only while Upcoming does it
 * lock at the ceremony's published start; the later phases lock relative to the run.
 */
test(
	'rules 4.8.1.1 and 4.7.4: with the 99th seeded, sign-in shows "99" and the 2027 date',
	UPCOMING,
	async ({ page }) => {
		await page.goto('/sign-in');

		await expect(page.getByText('The 99th Academy Awards')).toBeVisible();
		await expect(page.getByText('Sunday, March 14, 2027 / 7 PM ET')).toBeVisible();
		await expect(page.getByText('99', { exact: true }).filter({ visible: true })).toHaveCount(1);
	}
);
