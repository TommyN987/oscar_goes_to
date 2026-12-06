import { chooseName, expect, newAccount, signIn, test } from './support.ts';

/**
 * Rule 6.1.2: one lock, seen from two browser time zones. The run seeds the 99th without nominees
 * (`scripts/e2e.sh`), so home shows the Upcoming notice with its lock line.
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

		test(`rules 6.1.2 and 4.2.14: the Upcoming notice gives the lock in ${timezoneId}’s time`, async ({
			page
		}) => {
			const account = newAccount();
			await signIn(page, account);
			await chooseName(page, account.googleName);
			await page.goto('/');

			await expect(
				page.getByRole('heading', { level: 1, name: 'The nominees aren’t in yet.' })
			).toBeVisible();
			await expect(page.getByText(lockLine, { exact: true })).toBeVisible();
		});
	});
}
