import { page } from 'vitest/browser';
import { expect, it } from 'vitest';
import { render } from 'vitest-browser-svelte';
import PrivacyNote from './PrivacyNote.svelte';
import '../layout.css';

/** The section headed `name`, so each claim is read where the page states it. */
async function sectionHeaded(name: string): Promise<HTMLElement> {
	const heading = page.getByRole('heading', { level: 2, name });
	await expect.element(heading).toBeVisible();
	const section = heading.element().closest('section');
	if (section === null) {
		throw new Error(`no section around the heading "${name}"`);
	}
	return section;
}

/**
 * Every paragraph of the section under the heading `name`, with its spacing collapsed. The tests compare the whole
 * list, because a note that says more than the rules allow fails rule 4.8.11.1 as surely as one that says less.
 */
async function paragraphsUnder(name: string): Promise<string[]> {
	return [...(await sectionHeaded(name)).querySelectorAll('p')].map((paragraph) =>
		(paragraph.textContent ?? '').replace(/\s+/g, ' ').trim()
	);
}

it('heads the page with its eyebrow, title and lead', async () => {
	render(PrivacyNote);

	await expect.element(page.getByText('Privacy note', { exact: true })).toBeVisible();
	await expect
		.element(page.getByRole('heading', { level: 1, name: 'What we keep, and who sees it.' }))
		.toBeVisible();
	await expect
		.element(
			page.getByText('The short version: as little as possible, and only what the game needs.')
		)
		.toBeVisible();
});

it('says what is stored, who can see it and how to delete it, under three headings and no others', async () => {
	render(PrivacyNote);

	await expect.element(page.getByRole('heading', { level: 1 })).toBeVisible();
	expect(
		page
			.getByRole('heading', { level: 2 })
			.elements()
			.map((heading) => heading.textContent)
	).toEqual(['What is stored', 'Who can see it', 'How to delete it']);
});

it('rule 4.8.11.1: what is stored is what 3.5.1 allows, a blocked account’s record included', async () => {
	render(PrivacyNote);

	expect(await paragraphsUnder('What is stored')).toEqual([
		'For each player we store a Google account ID, the email address Google confirms, your display name, ' +
			'and timestamps such as when you joined. Until you choose a display name, we also keep the name ' +
			'your Google account gives, to suggest one. Your predictions and favorites are stored with your account.',
		'If the admin removes a player, we keep that account’s ID, email and removal time so it stays blocked.'
	]);
});

it('rule 4.8.11.1: who can see it matches 1.2.6: only you see your predictions', async () => {
	render(PrivacyNote);

	expect(await paragraphsUnder('Who can see it')).toEqual([
		'Only you can see your predictions and favorites, at every stage of the game. ' +
			'Other players see your display name and your score. Favorites appear only as anonymous counts. ' +
			'The admin can see your display name and email.'
	]);
});

it('rule 4.8.11.1: how to delete it is 4.8.9.4’s path, through Settings', async () => {
	render(PrivacyNote);

	expect(await paragraphsUnder('How to delete it')).toEqual([
		'Open Settings and choose “Delete my account”. Your account, predictions and favorites are erased, ' +
			'and it cannot be undone.'
	]);
	const settings = page.getByRole('link', { name: 'Settings' });
	await expect.element(settings).toHaveAttribute('href', '/settings');
	expect((await sectionHeaded('How to delete it')).contains(settings.element())).toBe(true);
});
