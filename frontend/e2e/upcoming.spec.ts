import { chooseName, expect, newAccount, signIn, test, UPCOMING } from './support.ts';

/**
 * Rule 6.1.2: one lock, seen from two browser time zones, and one nominations day, the same in both.
 * While the run's 99th is Upcoming (`scripts/e2e.sh`), home shows its notice.
 */
for (const [timezoneId, lockLine] of [
	['America/Los_Angeles', 'Picks lock Sunday, March 14, 2027 at 4:00 PM Pacific Daylight Time.'],
	[
		'Europe/Budapest',
		'Picks lock Monday, March 15, 2027 at 12:00 AM Central European Standard Time.'
	]
] as const) {
	test.describe(timezoneId, () => {
		test.use({ timezoneId });

		test(
			`rules 6.1.2 and 4.2.14: the Upcoming notice gives the lock in ${timezoneId}’s time`,
			UPCOMING,
			async ({ page }) => {
				const account = newAccount();
				await signIn(page, account);
				await chooseName(page, account.googleName);
				await page.goto('/');

				await expect(
					page.getByRole('heading', { level: 1, name: 'The nominees aren’t in yet.' })
				).toBeVisible();
				await expect(
					page.getByText(`Nominations: Thursday, January 21, 2027. ${lockLine}`, {
						exact: true
					})
				).toBeVisible();
			}
		);
	});
}

test(
	'rules 4.8.3.3 and 4.1.11: the Upcoming 99th lists its 24 category names, each awaiting nominees, and gives its nominations date',
	UPCOMING,
	async ({ page }) => {
		const account = newAccount();
		await signIn(page, account);
		await chooseName(page, account.googleName);
		await page.goto('/');

		await expect(page.getByText('24 categories', { exact: true })).toBeVisible();
		const categories = page.getByRole('list', { name: '24 categories' }).getByRole('listitem');
		await expect(categories).toHaveCount(24);
		await expect(page.getByRole('main').getByText('Awaiting nominees')).toHaveCount(24);
		await expect(categories.first()).toContainText('Best Picture');
		await expect(page.getByText(/^Nominations: Thursday, January 21, 2027\./)).toBeVisible();
	}
);
