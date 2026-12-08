import type { Locator, Page } from '@playwright/test';
import {
	chooseName,
	expect,
	expectFitsAndScansClean,
	LOCKED,
	newAccount,
	signIn,
	test
} from './support.ts';

/**
 * "Make your picks" while the run's 99th is Open: the 98th fixture's nominees, locking 30 days on (`scripts/e2e.sh`).
 * Each test signs in a new player, so its ballot starts empty.
 */

/** Signs a new player in, names them, and opens `path` of the ballot, once its category shows. */
async function openBallot(page: Page, path = '/picks/best-picture') {
	const account = newAccount();
	await signIn(page, account);
	await chooseName(page, account.googleName);
	await page.goto(path);
	await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
}

const toggle = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const saved = (page: Page) => expect(page.getByText('All changes saved')).toBeVisible();

/** The category list's link named `name`; on a phone, the list opens first if it is folded. */
async function categoryLink(page: Page, name: string): Promise<Locator> {
	const categories = page.getByRole('navigation', { name: 'Categories' });
	const opener = categories.getByRole('button', { name: 'All categories' });
	if ((await opener.isVisible()) && (await opener.getAttribute('aria-expanded')) === 'false') {
		await opener.click();
	}
	return categories.getByRole('link', { name, exact: true });
}

/** The focused element's name as a keyboard user hears it: its label, or else its text. */
function focusedName(page: Page): Promise<string> {
	return page.evaluate(() => {
		const focused = document.activeElement;
		return focused?.getAttribute('aria-label') ?? focused?.textContent?.trim() ?? '';
	});
}

/**
 * Presses Tab until the focused element's name matches `name`, as a keyboard user would.
 * It reads the focus with one cheap call per press: a role query after each press made the journey crawl.
 */
async function tabTo(page: Page, name: RegExp) {
	for (let presses = 0; presses < 60; presses++) {
		await page.keyboard.press('Tab');
		if (name.test(await focusedName(page))) {
			return;
		}
	}
	throw new Error(`Tab never reached ${name}`);
}

test('rule 1.2.7, with rules 2.3.4, 4.2.1 and 4.2.3: a player signs in and picks; a second "Will win" releases the first, and the picks survive a reload of the category’s URL', async ({
	page
}) => {
	await openBallot(page);

	await toggle(page, 'Will win: Hamnet').click();
	await toggle(page, 'Will win: Sinners').click();
	await toggle(page, 'Should win: Hamnet').click();
	await saved(page);
	await page.reload();

	await expect(page.getByRole('heading', { level: 1, name: 'Best Picture' })).toBeVisible();
	await expect(toggle(page, 'Will win: Sinners')).toHaveAttribute('aria-pressed', 'true');
	await expect(toggle(page, 'Will win: Hamnet')).toHaveAttribute('aria-pressed', 'false');
	await expect(toggle(page, 'Should win: Hamnet')).toHaveAttribute('aria-pressed', 'true');
});

test.describe('in Budapest', () => {
	test.use({ timezoneId: 'Europe/Budapest' });

	test('rule 1.2.9: the ballot shows "N of 24 picked" and the lock time in the viewer’s zone, both from the server’s data', async ({
		page
	}) => {
		await openBallot(page);
		await toggle(page, 'Will win: Sinners').click();
		await saved(page);
		await page.reload();
		const { lock_at } = (await (await page.request.get('/api/season')).json()) as {
			lock_at: string;
		};
		// The lock's day in Budapest, worked out here rather than by the page's own formatting.
		const day = new Intl.DateTimeFormat('en-US', {
			timeZone: 'Europe/Budapest',
			weekday: 'long',
			month: 'long',
			day: 'numeric',
			year: 'numeric'
		}).format(new Date(lock_at));

		await expect(page.getByText('1 of 24 picked')).toBeVisible();
		await expect(
			page.getByText(
				new RegExp(
					`^Picks lock ${day} at \\d{1,2}:\\d{2} [AP]M Central European (Standard|Summer) Time, when the ceremony begins\\.$`
				)
			)
		).toBeVisible();
	});
});

test('rule 4.2.4: pressing a pressed toggle clears that pick, and a reload shows no pick', async ({
	page
}) => {
	await openBallot(page);

	await toggle(page, 'Will win: Sinners').click();
	await saved(page);
	await toggle(page, 'Will win: Sinners').click();
	await saved(page);
	await page.reload();

	await expect(toggle(page, 'Will win: Sinners')).toHaveAttribute('aria-pressed', 'false');
	await expect(page.locator('button[aria-pressed="true"]')).toHaveCount(0);
});

test('rule 4.2.2: the category’s tick appears after its first will-win pick', async ({ page }) => {
	await openBallot(page);

	await expect(await categoryLink(page, 'Best Picture')).toBeVisible();
	await toggle(page, 'Will win: Sinners').click();

	await expect(await categoryLink(page, 'Best Picture, picked')).toBeVisible();
	await expect(page.getByText('1 of 24 picked')).toBeVisible();
});

test('rule 4.2.9: Next on the last category opens "Your ballot"', async ({ page }) => {
	await openBallot(page, '/picks/documentary-short');

	await page.getByRole('link', { name: 'Next category' }).click();

	await expect(page).toHaveURL((url) => url.pathname === '/');
	await expect(page.getByRole('banner').getByRole('link', { name: 'Your ballot' })).toHaveAttribute(
		'aria-current',
		'page'
	);
});

test('rule 4.2.8: the countdown runs on the server’s clock, though the browser’s is ten days ahead', async ({
	page
}) => {
	// The run's 99th locks 30 days after the run starts (`scripts/e2e.sh`).
	await page.clock.install({ time: Date.now() + 10 * 86_400_000 });
	await openBallot(page);

	await expect(page.getByText(/^(29|30)d \d{2}h \d{2}m$/)).toBeVisible();
});

test('rules 4.8.2.4 and 4.8.2.2: a nameless player opening the ballot lands on the name step, and a valid name there opens the ballot', async ({
	page
}) => {
	await signIn(page, newAccount(), '/picks');

	await expect(page).toHaveURL((url) => url.pathname === '/name');
	await page.getByRole('button', { name: 'Take my seat' }).click();

	await expect(page).toHaveURL((url) => url.pathname === '/picks/best-picture');
	await expect(page.getByRole('heading', { level: 1, name: 'Best Picture' })).toBeVisible();
});

test('rule 6.3.2 in part: moving to another category puts the focus on its heading, so the next Tab reaches its first toggle', async ({
	page
}) => {
	await openBallot(page);

	await page.getByRole('link', { name: 'Next category' }).click();

	await expect(page.getByRole('heading', { level: 1, name: 'Directing' })).toBeFocused();
	await page.keyboard.press('Tab');
	await expect(page.getByRole('group').getByRole('button').first()).toBeFocused();
});

test('rule 6.3.2: a keyboard-only journey completes a ballot', async ({ page }) => {
	// Twenty-four categories by Tab and Enter take WebKit about 35 s under the suite's load, past the 30 s default.
	test.setTimeout(90_000);
	await openBallot(page);

	for (let category = 1; category <= 24; category++) {
		await expect(
			page.getByText(`Category ${String(category).padStart(2, '0')} / 24`)
		).toBeVisible();
		// Each category is a group named by its heading (spec rule 6.3.1).
		const name = (await page.getByRole('heading', { level: 1 }).textContent())?.trim() ?? '';
		await expect(page.getByRole('group', { name })).toBeVisible();
		await tabTo(page, /^Will win: /);
		await page.keyboard.press('Space');
		await expect(page.locator('[role="group"] [aria-pressed="true"]')).toHaveCount(1);
		await tabTo(page, /^Next category$/);
		await page.keyboard.press('Enter');
	}

	// Next on the last category waits for the saves in flight before it leaves the ballot.
	await expect(page).toHaveURL((url) => url.pathname === '/');
	await page.goto('/picks/best-picture');
	await expect(page.getByText('24 of 24 picked')).toBeVisible();
});

test(
	'rule 4.2.15: a locked season sends the ballot’s pages to the sealed "Your ballot", which has no toggle',
	LOCKED,
	async ({ page }) => {
		await openBallot(page);

		await expect(page).toHaveURL((url) => url.pathname === '/');
		await expect(
			page.getByRole('heading', { level: 1, name: 'The ballot is sealed.' })
		).toBeVisible();
		await expect(page.locator('[aria-pressed]')).toHaveCount(0);
	}
);

test('rules 6.4.3 and 4.2.17: a pick pressed after the lock turns the ballot read-only, with a message', async ({
	page
}) => {
	await openBallot(page);
	await toggle(page, 'Will win: Sinners').click();
	await saved(page);
	await page.goto('/picks/directing');
	// The page's own reads come after the load event; they must read the season Open, before the clock moves.
	await expect(page.getByRole('heading', { level: 1, name: 'Directing' })).toBeVisible();

	// The run's 99th locks 30 days on; this browser's requests now arrive a minute after it (plan decision D8).
	// The cookie is the whole origin's: one set for the page's own URL would be kept for /picks/ alone.
	const season = await (await page.request.get('/api/season')).json();
	const afterTheLock = new Date(Date.parse(season.lock_at) + 60_000).toISOString();
	await page
		.context()
		.addCookies([{ name: 'fake_now', value: afterTheLock, url: new URL('/', page.url()).href }]);
	await toggle(page, 'Will win: Ryan Coogler').click();

	await expect(page).toHaveURL((url) => url.pathname === '/');
	await expect(
		page.getByRole('heading', { level: 1, name: 'The ballot is sealed.' })
	).toBeVisible();
	const message = page.getByText(/Your last change came after the lock, so it wasn’t saved\.$/);
	await expect(message).toBeVisible();
	// A screen reader hears it: the page moves the focus to it (review of P6.5).
	await expect(page.getByRole('status').filter({ has: message })).toBeFocused();
	await expect(page.getByRole('tab', { name: 'Saved picks (1)' })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Make your picks' })).toHaveCount(0);
	await expect(page.locator('[aria-pressed]')).toHaveCount(0);
	// The registry's visit sees only a sealed ballot without picks; its rows and the notice are checked here.
	await expectFitsAndScansClean(page);
});
