import { page } from 'vitest/browser';
import { expect, it, vi } from 'vitest';
import { render } from 'vitest-browser-svelte';
import { readSignInQuery } from '#lib/session/sign-in.ts';
import SignInScreen from './SignInScreen.svelte';
import '../layout.css';

/** The screen a visit to the sign-in page with `query` shows; `oncontinue` records the presses it reports. */
function renderFor(query = '', oncontinue = vi.fn()) {
	const { notice, blocked } = readSignInQuery(new URLSearchParams(query));
	render(SignInScreen, { notice, blocked, oncontinue });
	return oncontinue;
}

const button = () => page.getByRole('button', { name: 'Continue with Google' });

function follows(earlier: Element, later: Element): boolean {
	return (earlier.compareDocumentPosition(later) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
}

it.each([
	['failure=canceled', 'Sign-in was canceled. Try again when you’re ready.'],
	['failure=google_error', 'Google couldn’t sign you in. Try again in a moment.'],
	[
		'failure=unverified_email',
		'Your Google email isn’t verified. Verify it with Google, then try again.'
	]
])(
	'rules 3.1.6 and 4.8.10.2: %s shows its own message above the button, and the button to retry',
	async (query, message) => {
		renderFor(query);

		await expect.element(page.getByText(message)).toBeVisible();
		await expect.element(button()).toBeEnabled();
		expect(follows(page.getByText(message).element(), button().element())).toBe(true);
	}
);

/** The spec's Notice pattern: an outlined message with an icon, which only decorates. */
it('a message is an outlined notice with an icon', async () => {
	renderFor('failure=google_error');

	const notice = page.getByRole('alert').element();
	expect(notice.classList).toContain('alert-outline');
	expect(notice.querySelector('svg[aria-hidden="true"]')).not.toBeNull();
});

/** Finding 2.7 of the P3.4 review: the callback's own failure ends here too. */
it('a server failure during sign-in shows its own message', async () => {
	renderFor('failure=server_error');

	await expect
		.element(page.getByText('Something went wrong on our side. Try again.'))
		.toBeVisible();
});

/** Rule 4.8.10.4's message; plan item P3.6.1 closes rules 6.4.4 and 4.8.10.4 with a journey. */
it('an ended session is told it was signed out', async () => {
	renderFor('session=ended');

	await expect
		.element(page.getByText('You’ve been signed out. Sign in to pick up where you left off.'))
		.toBeVisible();
});

/** Rule 4.8.9.4's message; the deletion journey of plan item P3.7 closes the rule. */
it('a deleted account is told so, as a status in the success tone', async () => {
	renderFor('account=deleted');

	const status = page.getByRole('status');
	await expect.element(status).toHaveTextContent('Your account is deleted.');
	await expect.element(status).toHaveClass(/alert-success/);
});

it('a plain visit shows no message', async () => {
	renderFor();

	await expect.element(button()).toBeVisible();
	expect(document.querySelector('[role="alert"], [role="status"]')).toBeNull();
});

it('rule 4.8.1.2: the form panel holds the eyebrow, the headline and one button, and no input field', async () => {
	renderFor();

	await expect.element(page.getByText('Your seat at awards night')).toBeVisible();
	await expect.element(page.getByRole('heading', { name: 'The ballot is yours.' })).toBeVisible();
	await expect.element(button()).toBeVisible();
	expect(page.getByRole('button').elements()).toHaveLength(1);
	expect(document.querySelectorAll('input, textarea, select, [contenteditable]')).toHaveLength(0);
});

it('rule 4.8.1.3: under the button are the email line, the privacy-note link and the independence notice', async () => {
	renderFor();

	for (const line of [
		page.getByText('We use your Google account only to confirm your email.'),
		page.getByRole('link', { name: 'Read the privacy note' }),
		page.getByText('An independent celebration of cinema. Not affiliated with the Academy.')
	]) {
		await expect.element(line).toBeVisible();
		expect(follows(button().element(), line.element())).toBe(true);
	}
	await expect
		.element(page.getByRole('link', { name: 'Read the privacy note' }))
		.toHaveAttribute('href', '/privacy');
});

it('rule 4.8.1.4: after a press the button is disabled and reads "Opening Google…", and a second press does nothing', async () => {
	const oncontinue = renderFor();

	await button().click();
	const pressed = page.getByRole('button', { name: 'Opening Google…' });
	await expect.element(pressed).toBeDisabled();
	(pressed.element() as HTMLButtonElement).click();

	expect(oncontinue).toHaveBeenCalledTimes(1);
});

/** Back from Google's consent page may restore the pressed page from the back/forward cache; a retry must still work. */
it('a page restored by Back offers the button again', async () => {
	const oncontinue = renderFor();
	await button().click();
	await expect.element(page.getByRole('button', { name: 'Opening Google…' })).toBeDisabled();

	window.dispatchEvent(new PageTransitionEvent('pageshow', { persisted: true }));

	await expect.element(button()).toBeEnabled();
	await button().click();
	expect(oncontinue).toHaveBeenCalledTimes(2);
});

/** Rule 4.8.10.3: the refusal a removed account's sign-in ends on; the admin journey shows it is reached. */
it('rule 4.8.10.3: a blocked account sees "This account can’t join." and a button for another account', async () => {
	const oncontinue = renderFor('failure=blocked');

	await expect
		.element(page.getByRole('heading', { level: 1, name: 'This account can’t join.' }))
		.toBeVisible();
	await expect
		.element(page.getByText('This Google account was removed from the game by the admin.'))
		.toBeVisible();
	await expect.element(button()).not.toBeInTheDocument();
	await page.getByRole('button', { name: 'Use a different Google account' }).click();
	expect(oncontinue).toHaveBeenCalledOnce();
});
