import { page } from 'vitest/browser';
import { expect, it } from 'vitest';
import { render } from 'vitest-browser-svelte';
import type { Ballot } from '#lib/api/ballot.ts';
import { lockTime } from '#lib/ui/instant.ts';
import { categories, complete, eightAndThree, empty } from './your-ballot.fixture.ts';
import SealedBallot from './SealedBallot.svelte';
import '../../layout.css';

const season = { ceremony: 99, lock_at: '2027-03-14T23:00:00Z', categories };

function renderSealed(ballot: Ballot, lockRefused = false) {
	return render(SealedBallot, { season, ballot, lockRefused });
}

it('rule 4.2.15: from the lock the page is the sealed, read-only view, with no Edit link and no toggle', async () => {
	await renderSealed(eightAndThree);

	await expect.element(page.getByText('The 99th Academy Awards / Picks locked')).toBeVisible();
	await expect
		.element(page.getByRole('heading', { level: 1, name: 'The ballot is sealed.' }))
		.toBeVisible();
	await expect
		.element(
			page.getByText('The guessing is over. Now let the movies do the talking.', { exact: true })
		)
		.toBeVisible();
	expect(document.querySelectorAll('a[href^="/picks"]')).toHaveLength(0);
	expect(document.querySelectorAll('[aria-pressed]')).toHaveLength(0);
	await expect.element(page.getByRole('link', { name: /Edit/ })).not.toBeInTheDocument();
});

it('rule 4.2.15: the banner says the picks are locked and read-only, at the lock time in the viewer’s zone', async () => {
	await renderSealed(eightAndThree);

	await expect.element(page.getByText('Picks locked', { exact: true })).toBeVisible();
	await expect
		.element(
			page.getByText(`${lockTime(season.lock_at)}. Your predictions can no longer be changed.`, {
				exact: true
			})
		)
		.toBeVisible();
	await expect.element(page.getByText('READ ONLY', { exact: true })).toBeVisible();
});

it('rule 4.2.15: the tabs are "Saved picks" and "No prediction", each row its category and the prediction, with the favorite under it', async () => {
	await renderSealed(eightAndThree);

	await expect
		.element(page.getByRole('tab', { name: 'Saved picks (8)' }))
		.toHaveAttribute('aria-selected', 'true');
	await expect.element(page.getByRole('tab', { name: 'No prediction (16)' })).toBeVisible();
	const row = page
		.getByRole('tabpanel', { name: 'Saved picks (8)' })
		.getByRole('row')
		.filter({ hasText: 'Actor in a Supporting Role' });
	await expect.element(row.getByText('Sean Penn', { exact: true })).toBeVisible();
	await expect.element(row.getByText('One Battle After Another', { exact: true })).toBeVisible();
	await expect.element(row.getByText('Should win: Delroy Lindo', { exact: true })).toBeVisible();
});

it('rule 4.2.15: a favorite without a prediction sits under "No prediction" and still shows', async () => {
	await renderSealed({
		ceremony: 99,
		picks: [{ category: 'actor-supporting', will_win: null, should_win: 'delroy-lindo' }]
	});

	await page.getByRole('tab', { name: 'No prediction (24)' }).click();

	const row = page
		.getByRole('tabpanel', { name: 'No prediction (24)' })
		.getByRole('row')
		.filter({ hasText: 'Actor in a Supporting Role' });
	await expect.element(row.getByText('—', { exact: true })).toBeVisible();
	await expect.element(row.getByText('Should win: Delroy Lindo', { exact: true })).toBeVisible();
});

it('rule 4.2.11 holds sealed: the numeral and the summary stay until results bring points (P6.5’s choices)', async () => {
	await renderSealed(eightAndThree);

	await expect
		.element(page.getByText('8 predictions saved · 3 favorites', { exact: true }))
		.toBeVisible();
	await expect.element(page.getByText('/ 24 categories', { exact: true })).toBeVisible();
});

it('rule 6.4.5’s empty states: a ballot sealed without a prediction, and one with every category predicted', async () => {
	const { unmount } = await renderSealed(empty);
	await expect
		.element(page.getByText('No predictions saved · 0 favorites', { exact: true }))
		.toBeVisible();
	await expect
		.element(
			page
				.getByRole('tabpanel', { name: 'Saved picks (0)' })
				.getByText('You saved no predictions before picks locked.', { exact: true })
		)
		.toBeVisible();
	unmount();

	await renderSealed(complete);
	await page.getByRole('tab', { name: 'No prediction (0)' }).click();
	await expect
		.element(
			page
				.getByRole('tabpanel', { name: 'No prediction (0)' })
				.getByText('Every category has a prediction.', { exact: true })
		)
		.toBeVisible();
});

it('rule 6.4.3: after a save refused as locked, a notice says the last change was not saved (P6.5’s choices)', async () => {
	await renderSealed(eightAndThree, true);

	await expect
		.element(
			page.getByText(
				`Picks locked at ${lockTime(season.lock_at)}. Your last change came after the lock, so it wasn’t saved.`,
				{ exact: true }
			)
		)
		.toBeVisible();
});

it('rule 6.4.3: without a refusal there is no such notice', async () => {
	await renderSealed(eightAndThree);

	await expect
		.element(page.getByText(/Your last change came after the lock/))
		.not.toBeInTheDocument();
});
