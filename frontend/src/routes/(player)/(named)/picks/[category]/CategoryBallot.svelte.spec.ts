import { page } from 'vitest/browser';
import { expect, it, vi } from 'vitest';
import { render } from 'vitest-browser-svelte';
import type { PickKind } from '#lib/api/ballot.ts';
import type { SeasonCategory } from '#lib/api/season.ts';
import { lockTime } from '#lib/ui/instant.ts';
import CategoryBallot from './CategoryBallot.svelte';
import '../../../../layout.css';

const season = { ceremony: 99, lock_at: '2027-03-14T23:00:00Z' };
const lock = Date.parse(season.lock_at);
const actorSupporting: SeasonCategory = {
	key: 'actor-supporting',
	name: 'Actor in a Supporting Role',
	nominees: [
		{ key: 'benicio-del-toro', headline: 'Benicio Del Toro', detail: 'One Battle After Another' },
		{ key: 'delroy-lindo', headline: 'Delroy Lindo', detail: 'Sinners' },
		{ key: 'sean-penn', headline: 'Sean Penn', detail: 'One Battle After Another' }
	]
};

/** The props of the 5th of 24 categories, with `picks` as the editor shows them. */
function propsWith(picks: Partial<Record<PickKind, string>> = {}) {
	return {
		season,
		serverNow: lock - (2 * 86_400_000 + 4 * 3_600_000 + 18 * 60_000),
		category: actorSupporting,
		position: 5,
		total: 24,
		previous: 'actress-leading',
		next: 'actress-supporting',
		pickOf: (_: string, kind: PickKind) => picks[kind] ?? null,
		status: 'saved' as const,
		onchoose: () => {},
		onretry: () => {}
	};
}

it('rule 6.3.1: the category is a labeled group whose toggles expose their pressed state and a name such as "Will win: Sean Penn"', async () => {
	await render(CategoryBallot, propsWith({ will_win: 'sean-penn' }));
	const group = page.getByRole('group', { name: 'Actor in a Supporting Role' });

	await expect
		.element(group.getByRole('button', { name: 'Will win: Sean Penn' }))
		.toHaveAttribute('aria-pressed', 'true');
	await expect
		.element(group.getByRole('button', { name: 'Should win: Sean Penn' }))
		.toHaveAttribute('aria-pressed', 'false');
	await expect
		.element(page.getByRole('heading', { level: 1, name: 'Actor in a Supporting Role' }))
		.toBeVisible();
});

it('rules 4.2.3 and 4.1.12: each nominee shows its two lines, with a "Will win" and a "Should win" toggle; only the picks are pressed', async () => {
	await render(CategoryBallot, propsWith({ will_win: 'sean-penn', should_win: 'delroy-lindo' }));

	await expect.element(page.getByText('Delroy Lindo')).toBeVisible();
	await expect.element(page.getByText('Sinners')).toBeVisible();
	expect(document.querySelectorAll('button[aria-pressed]')).toHaveLength(6);
	expect(document.querySelectorAll('button[aria-pressed="true"]')).toHaveLength(2);
	await expect
		.element(page.getByRole('button', { name: 'Should win: Delroy Lindo' }))
		.toHaveAttribute('aria-pressed', 'true');
});

it('rule 4.2.4: pressing a toggle chooses its nominee, and pressing a pressed one clears that pick', async () => {
	const onchoose = vi.fn();
	await render(CategoryBallot, { ...propsWith({ will_win: 'sean-penn' }), onchoose });

	await page.getByRole('button', { name: 'Will win: Delroy Lindo' }).click();
	await page.getByRole('button', { name: 'Will win: Sean Penn' }).click();

	expect(onchoose.mock.calls).toEqual([
		['will_win', 'delroy-lindo'],
		['will_win', null]
	]);
});

it('rules 4.2.8 and 1.2.9: the lock notice gives the lock in the viewer’s zone and counts down from the server’s time', async () => {
	await render(CategoryBallot, propsWith());

	await expect
		.element(page.getByText(`Picks lock ${lockTime(season.lock_at)}, when the ceremony begins.`))
		.toBeVisible();
	await expect.element(page.getByText('02d 04h 18m')).toBeVisible();
	await expect.element(page.getByText('The 99th Academy Awards / March 14, 2027')).toBeVisible();
	await expect.element(page.getByText('Category 05 / 24')).toBeVisible();
});

it('rule 4.2.9: Previous and Next open the neighbouring categories, and "Review my ballot" opens "Your ballot"', async () => {
	await render(CategoryBallot, propsWith());

	await expect
		.element(page.getByRole('link', { name: 'Previous category' }))
		.toHaveAttribute('href', '/picks/actress-leading');
	await expect
		.element(page.getByRole('link', { name: 'Next category' }))
		.toHaveAttribute('href', '/picks/actress-supporting');
	await expect
		.element(page.getByRole('link', { name: 'Review my ballot' }))
		.toHaveAttribute('href', '/');
});

it('rule 4.2.9: the first category has no Previous, and Next on the last opens "Your ballot"', async () => {
	await render(CategoryBallot, { ...propsWith(), previous: null, next: null });

	await expect
		.element(page.getByRole('link', { name: 'Previous category' }))
		.not.toBeInTheDocument();
	await expect
		.element(page.getByRole('link', { name: 'Next category' }))
		.toHaveAttribute('href', '/');
});

it('rule 4.2.5: the page’s one save status shows below the nominees, with its retry', async () => {
	const onretry = vi.fn();
	await render(CategoryBallot, { ...propsWith(), status: 'failed', onretry });

	await expect.element(page.getByRole('status')).toHaveTextContent('Couldn’t save your pick.');
	await page.getByRole('button', { name: 'Try again' }).click();

	expect(onretry).toHaveBeenCalledOnce();
});
