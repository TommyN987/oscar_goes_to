import { page, userEvent } from 'vitest/browser';
import { expect, it, vi } from 'vitest';
import { render } from 'vitest-browser-svelte';
import SettingsScreen from './SettingsScreen.svelte';
import '../../../layout.css';

const taken = 'That name is taken. Try another.';

/** Settings for Pat; `onsave`, `onsignout` and `ondelete` record what the screen reports. */
async function renderFor(props: Partial<Parameters<typeof render<typeof SettingsScreen>>[1]> = {}) {
	const onsave = vi.fn();
	const onsignout = vi.fn();
	const ondelete = vi.fn();
	const screen = await render(SettingsScreen, {
		email: 'pat@example.com',
		displayName: 'Pat Player',
		fieldError: null,
		nameNotice: null,
		signOutNotice: null,
		deletionNotice: null,
		saved: false,
		busy: false,
		onsave,
		onsignout,
		ondelete,
		...props
	});
	return { screen, onsave, onsignout, ondelete };
}

const field = () => page.getByRole('textbox', { name: 'Display name' });
const save = () => page.getByRole('button', { name: 'Save' });
const deleteButton = () => page.getByRole('button', { name: 'Delete my account' });
const confirmation = () => page.getByRole('dialog', { name: 'Delete your account?' });

it('heads the page with its eyebrow, title and lead', async () => {
	await renderFor();

	await expect.element(page.getByText('Account / Settings')).toBeVisible();
	await expect.element(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
	await expect
		.element(page.getByText('Change your name, sign out, or leave the game.'))
		.toBeVisible();
});

/** Rule 4.8.9.1 in part: the field. The rename journey shows the duplicate's message end to end. */
it('rule 4.8.9.1: the field holds the current name, and Save reports the typed one', async () => {
	const { onsave } = await renderFor();

	await expect.element(field()).toHaveValue('Pat Player');
	await expect
		.element(field())
		.toHaveAccessibleDescription(
			'1–40 characters, must be unique. This is the name other players see.'
		);
	await field().fill('Pat P.');
	await save().click();

	expect(onsave).toHaveBeenCalledExactlyOnceWith('Pat P.');
});

it('rule 4.8.9.1: a refused name shows the name step’s message beside the field, which keeps the typed name', async () => {
	const { screen } = await renderFor();
	await field().fill('PAT');

	await screen.rerender({ fieldError: taken });

	await expect.element(field()).toHaveAccessibleDescription(/^That name is taken\. Try another\./);
	await expect.element(field()).toHaveValue('PAT');
	await expect.element(field()).toHaveFocus();
});

it('says "Saved." in a status once the name is the player’s, and nothing before', async () => {
	const { screen } = await renderFor();
	const status = page.getByRole('status');
	await expect.element(status).toHaveTextContent('');

	await screen.rerender({ saved: true });

	await expect.element(status).toHaveTextContent('Saved.');
});

it('once saved, the field shows the name as stored, and "Saved." goes at the next edit', async () => {
	const { screen } = await renderFor();
	await field().fill('  Pat P.  ');
	await save().click();

	await screen.rerender({ saved: true, displayName: 'Pat P.' });
	await expect.element(field()).toHaveValue('Pat P.');
	await expect.element(page.getByRole('status')).toHaveTextContent('Saved.');

	await field().fill('Pat Q.');
	await expect.element(page.getByRole('status')).toHaveTextContent('');
});

const failure = { tone: 'error', text: 'Something went wrong on our side. Try again.' } as const;

/** Whether `inner` sits inside the nearest element around `outer` that matches `selector`. */
function within(selector: string, outer: Element, inner: Element): boolean {
	return outer.closest(selector)?.contains(inner) ?? false;
}

it('shows each failure beside the action that failed', async () => {
	const { screen } = await renderFor({ nameNotice: failure });
	expect(within('form', save().element(), page.getByRole('alert').element())).toBe(true);

	await screen.rerender({ nameNotice: null, signOutNotice: failure });
	const signOut = page.getByRole('button', { name: 'Sign out' }).element();
	expect(within('section', signOut, page.getByRole('alert').element())).toBe(true);

	await screen.rerender({ signOutNotice: null, deletionNotice: failure });
	expect(within('aside', deleteButton().element(), page.getByRole('alert').element())).toBe(true);
});

it('after a failed deletion, focus returns to "Delete my account"', async () => {
	const { screen } = await renderFor({ busy: true });

	await screen.rerender({ busy: false, deletionNotice: failure });

	await expect.element(deleteButton()).toHaveFocus();
});

it('rule 4.8.9.2: the email from Google is read-only text beside a Sign out button', async () => {
	const { onsignout } = await renderFor();

	await expect.element(page.getByText('Signed in with Google as pat@example.com')).toBeVisible();
	await expect
		.element(page.getByText('Your email comes from Google and can’t be changed here.'))
		.toBeVisible();
	expect(page.getByRole('textbox').elements()).toHaveLength(1);
	await page.getByRole('button', { name: 'Sign out' }).click();
	expect(onsignout).toHaveBeenCalledOnce();
});

it('rule 4.8.9.3: a tinted panel explains what deletion removes, and that it cannot be undone', async () => {
	await renderFor();

	const panel = page.getByRole('complementary');
	await expect.element(panel.getByRole('heading', { name: 'Delete your account' })).toBeVisible();
	await expect.element(panel).toHaveClass(/bg-base-300/);
	await expect.element(panel.getByText('Leaving the game')).toBeVisible();
	await expect
		.element(
			panel.getByText(
				'Your account, your predictions and your favorites are removed. This cannot be undone.'
			)
		)
		.toBeVisible();
});

/** Rule 4.8.9.4 in part: the confirmation. The deletion journey shows where confirming ends. */
it('rule 4.8.9.4: "Delete my account" asks first, and only "Yes, delete everything" reports the deletion', async () => {
	const { ondelete } = await renderFor();

	await deleteButton().click();
	await expect.element(confirmation()).toBeVisible();
	await page.getByRole('button', { name: 'Back' }).click();
	await expect.element(confirmation()).not.toBeInTheDocument();
	expect(ondelete).not.toHaveBeenCalled();

	await deleteButton().click();
	await expect
		.element(confirmation())
		.toHaveAccessibleDescription(
			'Your account, your predictions and your favorites are removed. This cannot be undone.'
		);
	await page.getByRole('button', { name: 'Yes, delete everything' }).click();
	expect(ondelete).toHaveBeenCalledOnce();
	await expect.element(confirmation()).not.toBeInTheDocument();
});

it('Escape closes the confirmation as Back does', async () => {
	const { ondelete } = await renderFor();

	await deleteButton().click();
	await expect.element(confirmation()).toBeVisible();
	await userEvent.keyboard('{Escape}');

	await expect.element(confirmation()).not.toBeInTheDocument();
	expect(ondelete).not.toHaveBeenCalled();
});

it('while a request runs, its buttons are disabled', async () => {
	await renderFor({ busy: true });

	await expect.element(save()).toBeDisabled();
	await expect.element(page.getByRole('button', { name: 'Sign out' })).toBeDisabled();
	await expect.element(deleteButton()).toBeDisabled();
});
