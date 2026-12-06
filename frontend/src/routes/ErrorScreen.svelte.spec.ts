import { page } from 'vitest/browser';
import { expect, it } from 'vitest';
import { render } from 'vitest-browser-svelte';
import ErrorScreen from './ErrorScreen.svelte';
import './layout.css';

it('rules 4.5.8 and 4.8.10.1: a missing page says so, with a link to the ballot', async () => {
	render(ErrorScreen, { status: 404 });

	await expect
		.element(page.getByRole('heading', { level: 1, name: 'This scene didn’t make the final cut.' }))
		.toBeVisible();
	await expect
		.element(page.getByRole('link', { name: 'Back to the ballot' }))
		.toHaveAttribute('href', '/');
});

it.each([500, 503, 400])('rule 4.8.10.5: a failed load (%i) asks for a refresh', async (status) => {
	render(ErrorScreen, { status });

	await expect
		.element(page.getByRole('heading', { level: 1, name: 'Something went wrong on our side.' }))
		.toBeVisible();
	await expect.element(page.getByText('Refresh to try again.')).toBeVisible();
	await expect.element(page.getByRole('button', { name: 'Refresh' })).toBeVisible();
});
