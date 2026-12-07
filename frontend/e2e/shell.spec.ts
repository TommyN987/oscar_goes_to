import type { Page } from '@playwright/test';
import {
	chooseName,
	expect,
	LOCKED,
	newAccount,
	newAdmin,
	signIn,
	test,
	UPCOMING
} from './support.ts';

/** The run meets the 99th Upcoming, then Open, then Locked (`scripts/e2e.sh`); a test that needs one phase carries its tag. */

const banner = (page: Page) => page.getByRole('banner');

/** Rules 4.5.6 and 3.5.4 on a page outside the registry: the footer's notice and privacy-note link. */
async function expectFooter(page: Page) {
	const footer = page.getByRole('contentinfo');
	await expect(footer.getByText('Not affiliated with the Academy.')).toBeVisible();
	await expect(footer.getByRole('link', { name: 'Privacy note' })).toHaveAttribute(
		'href',
		'/privacy'
	);
}

async function signInNamed(page: Page, account = newAccount()) {
	await signIn(page, account);
	await chooseName(page, account.googleName);
	await page.goto('/');
	await expect(banner(page).getByText(account.googleName)).toBeVisible();
	return account;
}

test('rules 4.5.8 and 4.8.10.1: /nope renders the not-found page inside the shell, whose link leads to the ballot', async ({
	page
}) => {
	const account = await signInNamed(page);

	await page.goto('/nope');

	await expect(
		page.getByRole('heading', { level: 1, name: 'This scene didn’t make the final cut.' })
	).toBeVisible();
	await expect(banner(page).getByRole('link', { name: 'The Gold Ballot' })).toBeVisible();
	await expect(banner(page).getByText(account.googleName)).toBeVisible();
	await expectFooter(page);
	await page.getByRole('link', { name: 'Back to the ballot' }).click();
	await expect(page).toHaveURL((url) => url.pathname === '/');
});

test('a signed-out visit to /nope shows the not-found page with the wordmark and no name menu', async ({
	page
}) => {
	await page.goto('/nope');

	await expect(
		page.getByRole('heading', { level: 1, name: 'This scene didn’t make the final cut.' })
	).toBeVisible();
	await expect(banner(page).getByRole('link', { name: 'The Gold Ballot' })).toBeVisible();
	await expect(banner(page).locator('summary')).toHaveCount(0);
});

test('rule 4.5.4: a player’s name menu has Settings and Sign out, and no Admin entry', async ({
	page
}) => {
	const account = await signInNamed(page);

	await banner(page).getByText(account.googleName).click();

	await expect(page.getByRole('link', { name: 'Settings' })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Sign out' })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Admin' })).toHaveCount(0);
});

test('rule 4.5.4: an admin’s name menu has the Admin entry, which opens the players', async ({
	page
}) => {
	const account = await signInNamed(page, newAdmin());

	await banner(page).getByText(account.googleName).click();
	await page.getByRole('link', { name: 'Admin' }).click();

	await expect(page.getByRole('heading', { level: 1, name: 'Who’s in the room.' })).toBeVisible();
});

test('rule 4.5.4: the menu’s Sign out ends on sign-in, and the shell then knows no player', async ({
	page
}) => {
	const account = await signInNamed(page);

	await banner(page).getByText(account.googleName).click();
	await page.getByRole('button', { name: 'Sign out' }).click();

	await expect(page).toHaveURL((url) => url.pathname === '/sign-in');
	await page.getByRole('link', { name: 'Privacy note' }).click();
	await expect(
		page.getByRole('heading', { level: 1, name: 'What we keep, and who sees it.' })
	).toBeVisible();
	await expect(banner(page).getByText(account.googleName)).toHaveCount(0);
});

test('rule 4.7.4: with the 99th seeded, the navigation reads "99th Academy Awards"', async ({
	page
}) => {
	test.skip(
		(page.viewportSize()?.width ?? 0) < 1024,
		'the label shows from 1024 px; the phone frame leaves it out (P5.1’s choices)'
	);
	await signInNamed(page);

	await expect(banner(page).getByText('99th Academy Awards')).toBeVisible();
});

test(
	'rule 4.8.3.4: the Upcoming 99th shows no game link; the wordmark, the season label and the name menu do',
	UPCOMING,
	async ({ page }) => {
		const account = await signInNamed(page);

		await expect(banner(page).getByRole('link')).toHaveCount(1);
		await expect(banner(page).getByRole('link', { name: 'The Gold Ballot' })).toBeVisible();
		await expect(banner(page).getByText(account.googleName)).toBeVisible();
		// The label shows from 1024 px; the phone frame leaves it out (P5.1's choices).
		if ((page.viewportSize()?.width ?? 0) >= 1024) {
			await expect(banner(page).getByText('99th Academy Awards')).toBeVisible();
		}
	}
);

test('rule 4.5.3: while Open, the navigation links "Make your picks" and "Your ballot"', async ({
	page
}) => {
	await signInNamed(page);
	const navigation = banner(page).getByRole('navigation');

	await expect(navigation.getByRole('link', { name: 'Make your picks' })).toBeVisible();
	await expect(navigation.getByRole('link', { name: 'Your ballot' })).toBeVisible();
});

test('rule 4.5.3: a locked season shows no "Make your picks" link', LOCKED, async ({ page }) => {
	await signInNamed(page);

	await expect(banner(page).getByRole('link', { name: 'Your ballot' })).toBeVisible();
	await expect(banner(page).getByRole('link', { name: 'Make your picks' })).toHaveCount(0);
});

test('rule 4.8.10.5: a forced server error renders the error page inside the shell', async ({
	page
}) => {
	// The one test that stands in for the API: the real container cannot be made to fail on demand.
	await page.route(
		(url) => url.pathname === '/api/session',
		(route) =>
			route.fulfill({
				status: 500,
				contentType: 'application/json',
				body: JSON.stringify({ code: 'internal', message: 'Something went wrong on our side.' })
			})
	);

	await page.goto('/settings');

	await expect(
		page.getByRole('heading', { level: 1, name: 'Something went wrong on our side.' })
	).toBeVisible();
	await expect(page.getByText('Refresh to try again.')).toBeVisible();
	await expect(banner(page).getByRole('link', { name: 'The Gold Ballot' })).toBeVisible();
	await expectFooter(page);
});
