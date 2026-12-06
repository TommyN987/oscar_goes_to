import { page, userEvent } from 'vitest/browser';
import { expect, it, vi } from 'vitest';
import { render } from 'vitest-browser-svelte';
import NameScreen from './NameScreen.svelte';
import '../../layout.css';

const taken = 'That name is taken. Try another.';

/** The name step for Pat, prefilled with `prefill`; `onsubmit` and `onsignout` record what the screen reports. */
async function renderFor(props: Partial<Parameters<typeof render<typeof NameScreen>>[1]> = {}) {
	const onsubmit = vi.fn();
	const onsignout = vi.fn();
	const screen = await render(NameScreen, {
		email: 'pat@example.com',
		prefill: 'Pat Player',
		fieldError: null,
		notice: null,
		saving: false,
		ceremony: null,
		onsubmit,
		onsignout,
		...props
	});
	return { screen, onsubmit, onsignout };
}

const field = () => page.getByRole('textbox', { name: 'Display name' });
const button = () => page.getByRole('button', { name: 'Take my seat' });

/** Rule 4.8.2.1 in part: the text. That it renders on first sign-in is P3.6.1's journey. */
it('rules 4.8.2.1 and 4.5.2: the form panel asks for a name, in the two-panel layout of sign-in', async () => {
	await renderFor();

	await expect.element(page.getByText('One last thing')).toBeVisible();
	await expect
		.element(page.getByRole('heading', { name: 'What should we call you?' }))
		.toBeVisible();
	await expect.element(page.getByText('This is the name other players see.')).toBeVisible();
	await expect
		.element(page.getByText('For the films you believe in. And the ones you just know will win.'))
		.toBeVisible();
	await expect
		.element(
			page.getByText('An independent celebration of cinema. Not affiliated with the Academy.')
		)
		.toBeVisible();
});

it('rules 4.5.6 and 3.5.4: the closing line carries the independence notice and the privacy-note link', async () => {
	await renderFor();

	await expect
		.element(
			page.getByText('An independent celebration of cinema. Not affiliated with the Academy.')
		)
		.toBeVisible();
	await expect
		.element(page.getByRole('link', { name: 'Privacy note' }))
		.toHaveAttribute('href', '/privacy');
});

/** Rule 4.8.2.2's form; plan item P6.3 closes the rule when a valid name opens the ballot. */
it('one field, prefilled from Google, with its rule, and the button', async () => {
	await renderFor();

	await expect.element(field()).toHaveValue('Pat Player');
	await expect.element(field()).toHaveAccessibleDescription('1–40 characters, must be unique');
	await expect.element(button()).toBeEnabled();
	expect(document.querySelectorAll('input, textarea, select')).toHaveLength(1);
});

it('reports the typed name when the player takes their seat, by button or by Enter', async () => {
	const { onsubmit } = await renderFor();

	await field().fill('Pat');
	await button().click();
	await field().click();
	await userEvent.keyboard('{Enter}');

	expect(onsubmit.mock.calls).toEqual([['Pat'], ['Pat']]);
});

it('rule 4.8.2.3: a taken name is shown beside the field, which keeps the typed value', async () => {
	const { screen, onsubmit } = await renderFor();
	await field().fill('PAT');
	await button().click();

	await screen.rerender({ fieldError: taken });

	await expect.element(page.getByText(taken)).toBeVisible();
	await expect.element(field()).toHaveValue('PAT');
	// The refusal is read out: focus returns to the field, which the message describes.
	await expect.element(field()).toHaveFocus();
	await expect.element(field()).toHaveAttribute('aria-invalid', 'true');
	await expect
		.element(field())
		.toHaveAccessibleDescription(`${taken} 1–40 characters, must be unique`);
	expect(onsubmit).toHaveBeenCalledWith('PAT');
});

/** Rule 4.8.2.5's line; plan item P3.6.1 closes the rule with a journey that ends on sign-in. */
it('shows the signed-in email, and "Not you? Sign out" reports a sign-out', async () => {
	const { onsignout } = await renderFor();

	await expect.element(page.getByText(/^Signed in as pat@example\.com\. Not you\?/)).toBeVisible();
	await page.getByRole('button', { name: 'Sign out' }).click();

	expect(onsignout).toHaveBeenCalledTimes(1);
});

it('without a name from Google, the field starts empty', async () => {
	await renderFor({ prefill: '' });

	await expect.element(field()).toHaveValue('');
});

it('while the name saves, the button is disabled', async () => {
	await renderFor({ saving: true });

	await expect.element(button()).toBeDisabled();
});

it('a failure other than the name itself is a notice above the button', async () => {
	await renderFor({
		notice: { tone: 'error', text: 'Something went wrong on our side. Try again.' }
	});

	await expect
		.element(page.getByRole('alert'))
		.toHaveTextContent('Something went wrong on our side. Try again.');
});

it('an empty field is reported too, so the server’s bounds are shown beside it, not the browser’s', async () => {
	const { onsubmit } = await renderFor({ prefill: '' });

	await button().click();

	expect(onsubmit).toHaveBeenCalledWith('');
});
