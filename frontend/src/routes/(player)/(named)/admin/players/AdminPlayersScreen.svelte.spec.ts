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

const blocked = [
	{ email: 'spoiler.alert@example.com', removed_at: '2026-03-10T12:00:00Z' },
	{ email: 'second.account@example.com', removed_at: '2026-02-26T12:00:00Z' }
];

/** The screen for the admin with ID 1; `onremove` records the removals it reports. */
function renderScreen(
	notice: NoticeContent | null = null,
	busy = false,
	blockedAccounts: typeof blocked = blocked
) {
	const onremove = vi.fn();
	render(AdminPlayersScreen, {
		players,
		blocked: blockedAccounts,
		ownId: 1,
		notice,
		busy,
		onremove
	});
	return onremove;
}

const playersTable = () => page.getByRole('table', { name: 'Who’s in the room.' });
const blockedTable = () => page.getByRole('table', { name: 'Blocked accounts' });
const rows = () => playersTable().getByRole('row').elements().slice(1);
const cells = (row: Element) =>
	[...row.querySelectorAll('td')].map((cell) => cell.textContent?.replace(/\s+/g, ' ').trim());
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

	await expect.element(playersTable()).toBeVisible();
	expect(
		playersTable()
			.getByRole('columnheader')
			.elements()
			.map((header) => header.textContent?.trim())
	).toEqual(['Name', 'Email', 'Joined', 'Action']);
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

it('rule 4.8.8.4: the blocked list shows each blocked email and its removal date, as listed', async () => {
	renderScreen();

	await expect.element(page.getByText('These Google accounts can’t sign in.')).toBeVisible();
	expect(
		blockedTable()
			.getByRole('columnheader')
			.elements()
			.map((header) => header.textContent?.trim())
	).toEqual(['Email', 'Removed']);
	expect(blockedTable().getByRole('row').elements().slice(1).map(cells)).toEqual([
		['spoiler.alert@example.com', 'Mar 10, 2026'],
		['second.account@example.com', 'Feb 26, 2026']
	]);
});

it('says so when no account is blocked', async () => {
	renderScreen(null, false, []);

	await expect.element(page.getByText('No account is blocked.')).toBeVisible();
	await expect.element(blockedTable()).not.toBeInTheDocument();
});

/** Rule 6.2.1 at phone width: a region that scrolls with nothing in it to focus fails the accessibility scan. */
it('fits a long blocked email at 360 px, so the blocked list does not scroll', async () => {
	await page.viewport(360, 800);
	renderScreen(null, false, [
		{ email: 'e2e-mk3x9q2f7a1b4c@example.com', removed_at: '2026-03-10T12:00:00Z' }
	]);

	const box = blockedTable().element().parentElement;
	await expect.element(blockedTable()).toBeVisible();
	expect(box?.scrollWidth).toBeLessThanOrEqual(box?.clientWidth ?? 0);
});
