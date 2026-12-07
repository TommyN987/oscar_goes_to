import type { Page } from '@playwright/test';
import {
	chooseName,
	expect,
	expectFitsAndScansClean,
	newAccount,
	signIn,
	test
} from './support.ts';

/**
 * "Your ballot" while the run's 99th is Open: the 98th fixture's nominees (`scripts/e2e.sh`).
 * Each test signs in a new player, so its ballot starts empty.
 */

async function signInNew(page: Page) {
	const account = newAccount();
	await signIn(page, account);
	await chooseName(page, account.googleName);
}

const toggle = (page: Page, name: string) => page.getByRole('button', { name, exact: true });
const saved = (page: Page) => expect(page.getByText('All changes saved')).toBeVisible();

test('rule 4.2.13: a ballot with no picks shows the invitation and the how-it-works steps, which open the first category', async ({
	page
}) => {
	await signInNew(page);
	await page.goto('/');

	await expect(page.getByRole('heading', { name: 'Your ballot is waiting.' })).toBeVisible();
	await expect(page.getByText('No predictions yet · 0 favorites')).toBeVisible();
	await expect(
		page.getByText(
			'Every correct prediction scores one point. Other players see your score, never your picks.'
		)
	).toBeVisible();

	await page.getByRole('link', { name: 'Make my first pick' }).click();

	await expect(page.getByRole('heading', { level: 1, name: 'Best Picture' })).toBeVisible();
});

test('rules 4.2.10–4.2.12, with rules 6.2.1 and 4.7.5: the review splits by will-win pick, sums up, and "Finish my ballot" opens the first unpicked category', async ({
	page
}) => {
	await signInNew(page);
	await page.goto('/picks/best-picture');
	await toggle(page, 'Will win: Sinners').click();
	await toggle(page, 'Should win: Hamnet').click();
	await saved(page);
	await page.goto('/picks/directing');
	await toggle(page, 'Should win: Chloé Zhao').click();
	await saved(page);

	await page.getByRole('link', { name: 'Review my ballot' }).click();

	await expect(page.getByText('1 prediction saved · 2 favorites')).toBeVisible();
	// The registry's visit sees only the empty ballot; the tabs and their rows are checked here (review of P6.4).
	await expectFitsAndScansClean(page);
	const yourPicks = page.getByRole('tabpanel', { name: 'Your picks (1)' });
	await expect(yourPicks.getByRole('row').filter({ hasText: 'Best Picture' })).toContainText(
		'Sinners'
	);
	await page.getByRole('tab', { name: 'Unpicked (23)' }).click();
	await expect(
		page
			.getByRole('tabpanel', { name: 'Unpicked (23)' })
			.getByRole('row')
			.filter({ hasText: 'Directing' })
	).toContainText('Chloé Zhao');
	await expectFitsAndScansClean(page);

	await page.getByRole('link', { name: 'Finish my ballot' }).click();

	await expect(page.getByRole('heading', { level: 1, name: 'Directing' })).toBeVisible();
});
