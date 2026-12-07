import { page } from 'vitest/browser';
import { beforeEach, expect, it } from 'vitest';
import { render } from 'vitest-browser-svelte';
import type { PickKind } from '#lib/api/ballot.ts';
import CategoryList from './CategoryList.svelte';
import '../../../layout.css';

const categories = [
	{ key: 'best-picture', name: 'Best Picture' },
	{ key: 'directing', name: 'Directing' },
	{ key: 'casting', name: 'Casting' }
];

/** Picks as the editor would show them: category → kind → nominee. */
function picksOf(picks: Record<string, Partial<Record<PickKind, string>>>) {
	return (category: string, kind: PickKind) => picks[category]?.[kind] ?? null;
}

beforeEach(async () => {
	await page.viewport(1280, 800);
});

it('rule 4.2.2: the list holds every category in the season’s order, and ticks each with a will-win pick', async () => {
	await render(CategoryList, {
		categories,
		pickOf: picksOf({ directing: { will_win: 'chloe-zhao' } }),
		current: 'casting'
	});
	const links = page.getByRole('navigation', { name: 'Categories' }).getByRole('link');

	await expect.element(links.nth(0)).toHaveAccessibleName('Best Picture');
	await expect.element(links.nth(1)).toHaveAccessibleName('Directing, picked');
	await expect.element(links.nth(2)).toHaveAccessibleName('Casting');
	await expect.element(links.nth(2)).toHaveAttribute('aria-current', 'page');
	await expect.element(links.nth(1)).toHaveAttribute('href', '/picks/directing');
});

it('rule 4.2.7: progress counts will-win picks, so a should-win pick alone leaves it unchanged', async () => {
	await render(CategoryList, {
		categories,
		pickOf: picksOf({
			'best-picture': { will_win: 'sinners', should_win: 'hamnet' },
			directing: { should_win: 'chloe-zhao' }
		}),
		current: 'best-picture'
	});

	await expect.element(page.getByText('1 of 3 picked')).toBeVisible();
	await expect
		.element(page.getByRole('link', { name: 'Directing', exact: true }))
		.toBeInTheDocument();
});

it('rule 4.2.2: on a phone the list folds away under the progress, and opens', async () => {
	await page.viewport(390, 800);
	await render(CategoryList, {
		categories,
		pickOf: picksOf({ directing: { will_win: 'chloe-zhao' } }),
		current: 'casting'
	});

	await expect.element(page.getByText('1 of 3 picked')).toBeVisible();
	await expect.element(page.getByRole('link', { name: 'Casting' })).not.toBeInTheDocument();
	await page.getByText('All categories').click();

	await expect.element(page.getByRole('link', { name: 'Directing, picked' })).toBeVisible();
});

it('rule 6.4.5’s empty state: a ballot with no pick reads "0 of 3 picked" and ticks no category', async () => {
	await render(CategoryList, { categories, pickOf: picksOf({}), current: 'best-picture' });

	await expect.element(page.getByText('0 of 3 picked')).toBeVisible();
	expect(
		[...document.querySelectorAll('nav a')].filter((link) =>
			link.getAttribute('aria-label')?.endsWith(', picked')
		)
	).toEqual([]);
});

it('rule 4.2.2: on a phone the opened list folds again once another category is chosen', async () => {
	await page.viewport(390, 800);
	const screen = await render(CategoryList, {
		categories,
		pickOf: picksOf({}),
		current: 'best-picture'
	});
	await page.getByText('All categories').click();
	await expect.element(page.getByRole('link', { name: 'Casting' })).toBeVisible();

	await screen.rerender({ current: 'casting' });

	await expect.element(page.getByRole('link', { name: 'Casting' })).not.toBeInTheDocument();
});
