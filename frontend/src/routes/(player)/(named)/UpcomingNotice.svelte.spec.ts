import { page } from 'vitest/browser';
import { expect, it } from 'vitest';
import { render } from 'vitest-browser-svelte';
import { lockDay, lockTime } from '#lib/ui/instant.ts';
import UpcomingNotice from './UpcomingNotice.svelte';
import '../../layout.css';

const the99th = { ceremony: 99, lock_at: '2027-03-14T23:00:00Z' };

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
