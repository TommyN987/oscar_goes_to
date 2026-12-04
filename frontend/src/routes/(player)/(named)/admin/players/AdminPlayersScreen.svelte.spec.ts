import { page } from 'vitest/browser';
import { expect, it, vi } from 'vitest';
import { render } from 'vitest-browser-svelte';
import type { NoticeContent } from '#lib/ui/Notice.svelte';
import AdminPlayersScreen from './AdminPlayersScreen.svelte';
import '../../../../layout.css';

const players = [
	{ id: 3, display_name: 'Sam', email: 'sam@example.com', joined_at: '2026-03-14T12:00:00Z' },
	{ id: 2, display_name: null, email: 'new@example.com', joined_at: '2026-03-12T12:00:00Z' },
	{ id: 1, display_name: 'Tommy', email: 'tommy@example.com', joined_at: '2026-01-22T12:00:00Z' }
];

/** The screen for the admin with ID 1; `onremove` records the removals it reports. */
function renderScreen(notice: NoticeContent | null = null, busy = false) {
	const onremove = vi.fn();
	render(AdminPlayersScreen, { players, ownId: 1, notice, busy, onremove });
	return onremove;
}

const rows = () => page.getByRole('row').elements().slice(1);
const confirmation = () => page.getByRole('dialog', { name: 'Remove Sam?' });

it('heads the page with its eyebrow, title and the number of players', async () => {
	renderScreen();

	await expect
		.element(page.getByRole('main').getByText('Admin / Players', { exact: true }))
		.toBeVisible();
	await expect
		.element(page.getByRole('heading', { level: 1, name: 'Who’s in the room.' }))
		.toBeVisible();
	await expect
		.element(
			page.getByText(
				'3 players, newest first. Removing a player deletes their predictions and blocks their Google account.'
			)
		)
		.toBeVisible();
});

it('rule 4.8.8.1: the table has Name, Email, Joined and a Remove action, one row per player, as listed', async () => {
	renderScreen();

	await expect.element(page.getByRole('table')).toBeVisible();
	expect(
		page
			.getByRole('columnheader')
			.elements()
			.map((header) => header.textContent?.trim())
	).toEqual(['Name', 'Email', 'Joined', 'Action']);
	const cells = (row: Element) =>
		[...row.querySelectorAll('td')].map((cell) => cell.textContent?.replace(/\s+/g, ' ').trim());
	expect(rows().map(cells)).toEqual([
		['Sam', 'sam@example.com', 'Mar 14, 2026', 'Remove'],
		['No name yet', 'new@example.com', 'Mar 12, 2026', 'Remove'],
		['Tommy You', 'tommy@example.com', 'Jan 22, 2026', '']
	]);
});

it('rule 4.8.8.3: the admin’s own row says "You" and has no Remove action', async () => {
	renderScreen();

	await expect.element(page.getByRole('button', { name: 'Remove Sam' })).toBeVisible();
	await expect.element(page.getByRole('button', { name: 'Remove new@example.com' })).toBeVisible();
	await expect.element(page.getByRole('button', { name: 'Remove Tommy' })).not.toBeInTheDocument();
	expect(rows()[2].textContent).toContain('You');
});

/** Rule 4.8.8.2 in part: the confirmation. The admin journey shows what confirming does, and closes the rule in P3.8. */
it('rule 4.8.8.2: Remove asks first with the rule’s words, and only "Remove player" reports the removal', async () => {
	const onremove = renderScreen();

	await page.getByRole('button', { name: 'Remove Sam' }).click();
	await expect
		.element(confirmation())
		.toHaveAccessibleDescription(
			'Their predictions are deleted and this Google account is blocked.'
		);
	await page.getByRole('button', { name: 'Back' }).click();
	await expect.element(confirmation()).not.toBeInTheDocument();
	expect(onremove).not.toHaveBeenCalled();

	await page.getByRole('button', { name: 'Remove Sam' }).click();
	await page.getByRole('button', { name: 'Remove player' }).click();

	expect(onremove).toHaveBeenCalledExactlyOnceWith(3);
	await expect.element(confirmation()).not.toBeInTheDocument();
});

it('names a player without a display name by email in the confirmation', async () => {
	renderScreen();

	await page.getByRole('button', { name: 'Remove new@example.com' }).click();

	await expect.element(page.getByRole('dialog', { name: 'Remove new@example.com?' })).toBeVisible();
});

it('shows a failed removal above the table', async () => {
	renderScreen({ tone: 'error', text: 'That player has already left the game.' });

	await expect.element(page.getByText('That player has already left the game.')).toBeVisible();
});

it('disables Remove while a request runs', async () => {
	renderScreen(null, true);

	await expect.element(page.getByRole('button', { name: 'Remove Sam' })).toBeDisabled();
	await expect.element(page.getByRole('button', { name: 'Remove new@example.com' })).toBeDisabled();
});
