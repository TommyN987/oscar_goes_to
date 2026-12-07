import { page } from 'vitest/browser';
import { expect, it } from 'vitest';
import { render } from 'vitest-browser-svelte';
import { lockDay, lockTime } from '#lib/ui/instant.ts';
import UpcomingNotice from './UpcomingNotice.svelte';
import '../../layout.css';

const categories = [
	{ key: 'best-picture', name: 'Best Picture', nominees: [] },
	{ key: 'directing', name: 'Directing', nominees: [] },
	{ key: 'casting', name: 'Casting', nominees: [] }
];
const the99th = {
	ceremony: 99,
	lock_at: '2027-03-14T23:00:00Z',
	nominations_on: null,
	categories
};
const the99thDated = { ...the99th, nominations_on: '2027-01-21' };

it('rules 4.2.14 and 4.8.3.1: a season without nominees renders the notice, under its title', async () => {
	await render(UpcomingNotice, { season: the99th });

	await expect.element(page.getByText('The 99th Academy Awards / Coming soon')).toBeVisible();
	await expect
		.element(page.getByRole('heading', { level: 1, name: 'The nominees aren’t in yet.' }))
		.toBeVisible();
	await expect
		.element(page.getByText('The ballot opens as soon as they are announced.'))
		.toBeVisible();
});

it('rule 4.2.14: the notice has no toggle', async () => {
	await render(UpcomingNotice, { season: the99th });

	expect(document.querySelectorAll('button, input, [aria-pressed]')).toHaveLength(0);
});

it('rule 4.8.3.2: with no nominations date, the banner gives only the lock time, in the viewer’s zone', async () => {
	await render(UpcomingNotice, { season: the99th });

	await expect.element(page.getByText('Mark your calendar')).toBeVisible();
	await expect
		.element(page.getByText(`Picks lock ${lockTime(the99th.lock_at)}.`, { exact: true }))
		.toBeVisible();
	// The figure repeats the lock line's day, so a screen reader skips it.
	await expect
		.element(page.getByText(lockDay(the99th.lock_at), { exact: true }))
		.toHaveAttribute('aria-hidden', 'true');
	expect(page.getByText(/[Nn]ominations/).elements()).toHaveLength(0);
});

it('rules 4.1.11 and 4.8.3.2: with a nominations date, the banner gives it and the lock time, and its figure is that day', async () => {
	await render(UpcomingNotice, { season: the99thDated });

	await expect
		.element(
			page.getByText(
				`Nominations: Thursday, January 21, 2027. Picks lock ${lockTime(the99th.lock_at)}.`,
				{ exact: true }
			)
		)
		.toBeVisible();
	await expect
		.element(page.getByText('Jan 21', { exact: true }))
		.toHaveAttribute('aria-hidden', 'true');
});

it('rule 4.8.3.3: the page lists the category names in the season’s order, each awaiting nominees', async () => {
	await render(UpcomingNotice, { season: the99th });

	await expect.element(page.getByText('3 categories', { exact: true })).toBeVisible();
	const list = page.getByRole('list', { name: '3 categories' });
	// Tailwind's reset takes the markers off, and Safari then drops the list's role unless it is given.
	await expect.element(list).toHaveAttribute('role', 'list');
	const rows = list.getByRole('listitem').elements();
	expect(rows.map((row) => row.textContent?.replace(/\s+/g, ' ').trim())).toEqual([
		'01 Best Picture Awaiting nominees',
		'02 Directing Awaiting nominees',
		'03 Casting Awaiting nominees'
	]);
});

it('the notice shows "How it works" beside the categories (P6.4’s choices)', async () => {
	await render(UpcomingNotice, { season: the99th });

	await expect.element(page.getByText('How it works', { exact: true })).toBeVisible();
	await expect.element(page.getByText('Call the winner', { exact: true })).toBeVisible();
});
