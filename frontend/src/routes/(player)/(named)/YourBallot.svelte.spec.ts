import { page, userEvent } from 'vitest/browser';
import { expect, it } from 'vitest';
import { render } from 'vitest-browser-svelte';
import type { Ballot } from '#lib/api/ballot.ts';
import { lockTime } from '#lib/ui/instant.ts';
import { categories, complete, eightAndThree, empty } from './your-ballot.fixture.ts';
import YourBallot from './YourBallot.svelte';
import '../../layout.css';

const season = { ceremony: 99, lock_at: '2027-03-14T23:00:00Z', categories };
// 2 days, 4 hours and 18 minutes before the lock.
const serverNow = Date.parse('2027-03-14T23:00:00Z') - ((2 * 24 + 4) * 60 + 18) * 60_000;

function renderBallot(ballot: Ballot) {
	return render(YourBallot, { season, ballot, serverNow });
}

it('rule 4.2.11: the fixture reads "8 predictions saved · 3 favorites", under 8 of 24 categories', async () => {
	await renderBallot(eightAndThree);

	await expect
		.element(page.getByText('8 predictions saved · 3 favorites', { exact: true }))
		.toBeVisible();
	await expect.element(page.getByText('08', { exact: true })).toBeVisible();
	await expect.element(page.getByText('/ 24 categories', { exact: true })).toBeVisible();
});

it('rule 4.2.10: "Your picks" opens first, each row with its category, will-win, should-win or a dash, and Edit', async () => {
	await renderBallot(eightAndThree);

	await expect
		.element(page.getByRole('tab', { name: 'Your picks (8)' }))
		.toHaveAttribute('aria-selected', 'true');
	await expect
		.element(page.getByRole('tab', { name: 'Unpicked (16)' }))
		.toHaveAttribute('aria-selected', 'false');
	const panel = page.getByRole('tabpanel', { name: 'Your picks (8)' });
	const rows = panel.getByRole('row');
	// The header row, then one row per category with a will-win pick.
	expect(rows.elements()).toHaveLength(9);

	const supporting = rows.filter({ hasText: 'Actor in a Supporting Role' });
	await expect.element(supporting.getByText('Sean Penn', { exact: true })).toBeVisible();
	await expect
		.element(supporting.getByText('One Battle After Another', { exact: true }))
		.toBeVisible();
	await expect.element(supporting.getByText('Delroy Lindo', { exact: true })).toBeVisible();
	await expect
		.element(supporting.getByRole('link', { name: 'Edit Actor in a Supporting Role' }))
		.toHaveAttribute('href', '/picks/actor-supporting');

	const noFavorite = rows.filter({ hasText: 'Directing' });
	await expect.element(noFavorite.getByText('—', { exact: true })).toBeVisible();
});

it('rule 4.2.10: a category with only a should-win pick sits under Unpicked and shows it', async () => {
	await renderBallot({
		ceremony: 99,
		picks: [{ category: 'actor-supporting', will_win: null, should_win: 'delroy-lindo' }]
	});

	await page.getByRole('tab', { name: 'Unpicked (24)' }).click();

	const row = page
		.getByRole('tabpanel', { name: 'Unpicked (24)' })
		.getByRole('row')
		.filter({ hasText: 'Actor in a Supporting Role' });
	await expect.element(row.getByText('Delroy Lindo', { exact: true })).toBeVisible();
	await expect.element(row.getByText('—', { exact: true })).toBeVisible();
	await expect.element(page.getByRole('tab', { name: 'Your picks (0)' })).toBeVisible();
});

it('rule 4.2.10: the arrow keys, Home and End move between the tabs and open the one they reach (P6.4’s choices)', async () => {
	await renderBallot(eightAndThree);
	const yourPicks = page.getByRole('tab', { name: 'Your picks (8)' });
	const unpicked = page.getByRole('tab', { name: 'Unpicked (16)' });

	await userEvent.tab();
	await expect.element(yourPicks).toHaveFocus();
	await userEvent.keyboard('{ArrowRight}');

	await expect.element(unpicked).toHaveFocus();
	await expect.element(unpicked).toHaveAttribute('aria-selected', 'true');
	await expect.element(page.getByRole('tabpanel', { name: 'Unpicked (16)' })).toBeVisible();

	await userEvent.keyboard('{ArrowRight}');
	await expect.element(yourPicks).toHaveFocus();
	await expect.element(yourPicks).toHaveAttribute('aria-selected', 'true');

	await userEvent.keyboard('{ArrowLeft}');
	await expect.element(unpicked).toHaveFocus();
	await expect.element(unpicked).toHaveAttribute('aria-selected', 'true');

	await userEvent.keyboard('{Home}');
	await expect.element(yourPicks).toHaveFocus();
	await expect.element(yourPicks).toHaveAttribute('aria-selected', 'true');

	await userEvent.keyboard('{End}');
	await expect.element(unpicked).toHaveFocus();
	await expect.element(unpicked).toHaveAttribute('aria-selected', 'true');
});

it('rule 4.2.12: "Finish my ballot" opens the first category without a will-win pick', async () => {
	await renderBallot(eightAndThree);

	await expect.element(page.getByText('16 categories to go', { exact: true })).toBeVisible();
	await expect
		.element(page.getByRole('link', { name: 'Finish my ballot' }))
		.toHaveAttribute('href', '/picks/casting');
});

it('rule 4.2.12: a complete ballot shows no such button, and the panel keeps its reassurance (P6.4’s choices)', async () => {
	await renderBallot(complete);

	await expect
		.element(page.getByText('Still time to change your mind.', { exact: true }))
		.toBeVisible();
	await expect
		.element(
			page.getByText('No final submission needed. Every pick saves automatically.', { exact: true })
		)
		.toBeVisible();
	await expect
		.element(page.getByRole('link', { name: 'Finish my ballot' }))
		.not.toBeInTheDocument();
	await expect.element(page.getByText(/to go$/)).not.toBeInTheDocument();
});

it('rule 4.2.8: the open ballot’s lock notice gives the lock in the viewer’s zone and counts down from server time', async () => {
	await renderBallot(eightAndThree);

	await expect
		.element(
			page.getByText('Head or heart? Here’s where you landed. Every pick is saved automatically.', {
				exact: true
			})
		)
		.toBeVisible();
	await expect.element(page.getByText('Your picks are still open', { exact: true })).toBeVisible();
	await expect
		.element(
			page.getByText(
				`Edit any prediction until ${lockTime(season.lock_at)}, when the ceremony begins.`,
				{ exact: true }
			)
		)
		.toBeVisible();
	await expect.element(page.getByText('02d 04h 18m', { exact: true })).toBeVisible();
});

it('rule 4.2.13: zero picks render the invitation and the how-it-works steps, and no tabs', async () => {
	await renderBallot(empty);

	await expect
		.element(page.getByRole('heading', { name: 'Your ballot is waiting.' }))
		.toBeVisible();
	await expect
		.element(page.getByRole('link', { name: 'Make my first pick' }))
		.toHaveAttribute('href', '/picks');
	await expect.element(page.getByText('How it works', { exact: true })).toBeVisible();
	await expect.element(page.getByText('Keep score', { exact: true })).toBeVisible();
	await expect.element(page.getByRole('tablist')).not.toBeInTheDocument();
});

it('rule 4.2.13: the empty ballot’s head, numeral and lock notice invite rather than review', async () => {
	await renderBallot(empty);

	await expect
		.element(page.getByText('Every great awards night starts with a hunch.', { exact: true }))
		.toBeVisible();
	await expect
		.element(page.getByText('No predictions yet · 0 favorites', { exact: true }))
		.toBeVisible();
	await expect.element(page.getByText('Your picks are open', { exact: true })).toBeVisible();
	await expect
		.element(
			page.getByText(`Picks lock ${lockTime(season.lock_at)}, when the ceremony begins.`, {
				exact: true
			})
		)
		.toBeVisible();
});

it('the Numeral block draws a bar under picks, and a rule while the ballot is empty, as the prototype does (review of P6.4)', async () => {
	const { unmount } = await renderBallot(eightAndThree);
	expect(document.querySelector('progress')?.value).toBe(8);
	unmount();

	await renderBallot(empty);
	expect(document.querySelector('progress')).toBeNull();
	expect(document.querySelector('main hr')).not.toBeNull();
});

it('on a phone each cell carries its column’s label, as the header row does (review of P6.4)', async () => {
	// The browser project's viewport is phone-sized, below Tailwind's `sm`.
	expect(window.innerWidth).toBeLessThan(640);
	await renderBallot(eightAndThree);

	const row = page.getByRole('row').filter({ hasText: 'Directing' });
	await expect.element(row.getByText('Will win', { exact: true })).toBeVisible();
	await expect.element(row.getByText('Should win · optional', { exact: true })).toBeVisible();
});

it('rule 6.4.5’s empty state of "Your picks": favorites alone leave it saying how a category joins (review of P6.4)', async () => {
	await renderBallot({
		ceremony: 99,
		picks: [{ category: 'actor-supporting', will_win: null, should_win: 'delroy-lindo' }]
	});

	const panel = page.getByRole('tabpanel', { name: 'Your picks (0)' });
	await expect
		.element(
			panel.getByText('No predictions yet. A category joins this tab once you pick who will win.', {
				exact: true
			})
		)
		.toBeVisible();
	await expect.element(panel.getByRole('table')).not.toBeInTheDocument();
});

it('rule 6.4.5’s empty state of "Unpicked": a complete ballot says every category has a prediction (review of P6.4)', async () => {
	await renderBallot(complete);

	await page.getByRole('tab', { name: 'Unpicked (0)' }).click();

	const panel = page.getByRole('tabpanel', { name: 'Unpicked (0)' });
	await expect
		.element(panel.getByText('Every category has a prediction.', { exact: true }))
		.toBeVisible();
	await expect.element(panel.getByRole('table')).not.toBeInTheDocument();
});
