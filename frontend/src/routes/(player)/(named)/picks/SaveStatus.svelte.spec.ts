import { page } from 'vitest/browser';
import { expect, it, vi } from 'vitest';
import { render } from 'vitest-browser-svelte';
import SaveStatus from './SaveStatus.svelte';
import '../../../layout.css';

it('rule 4.2.5: a save in flight reads saving, with no retry', async () => {
	await render(SaveStatus, { status: 'saving', onretry: () => {} });

	await expect.element(page.getByRole('status')).toHaveTextContent('Saving…');
	await expect.element(page.getByRole('button')).not.toBeInTheDocument();
});

it('rule 4.2.5: with every save done it reads "All changes saved", with no retry', async () => {
	await render(SaveStatus, { status: 'saved', onretry: () => {} });

	await expect.element(page.getByRole('status')).toHaveTextContent('All changes saved');
	await expect.element(page.getByRole('button')).not.toBeInTheDocument();
});

it('rules 4.2.5 and 6.4.2: a failed save is shown, with a retry', async () => {
	const onretry = vi.fn();
	await render(SaveStatus, { status: 'failed', onretry });

	await expect.element(page.getByRole('status')).toHaveTextContent('Couldn’t save your pick.');
	await page.getByRole('button', { name: 'Try again' }).click();

	expect(onretry).toHaveBeenCalledOnce();
});

it('a retry keeps focus on the status, which stays one live region through the change', async () => {
	const screen = await render(SaveStatus, { status: 'failed', onretry: () => {} });
	const status = document.querySelector('[role="status"]');

	await page.getByRole('button', { name: 'Try again' }).click();
	await screen.rerender({ status: 'saving' });

	await expect.element(page.getByRole('status')).toHaveTextContent('Saving…');
	expect(document.querySelector('[role="status"]')).toBe(status);
	expect(document.activeElement).toBe(status);
});
