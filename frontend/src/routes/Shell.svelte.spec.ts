import { page, userEvent } from 'vitest/browser';
import { beforeEach, expect, it, vi } from 'vitest';
import { render } from 'vitest-browser-svelte';
import { createRawSnippet } from 'svelte';
import Shell, { type ShellPlayer, type ShellSeason } from './Shell.svelte';
import './layout.css';

const body = createRawSnippet(() => ({ render: () => '<main><h1>The page</h1></main>' }));
const player: ShellPlayer = { displayName: 'Alex Morgan', isAdmin: false };
const admin: ShellPlayer = { displayName: 'Tommy', isAdmin: true };
const openSeason: ShellSeason = { ceremony: 99, phase: 'open' };

async function renderShell({
	season = openSeason as ShellSeason | null,
	who = player as ShellPlayer | null,
	onsignout = vi.fn()
} = {}) {
	const screen = await render(Shell, {
		season,
		player: who,
		currentPath: '/',
		notice: null,
		onsignout,
		children: body
	});
	return { onsignout, screen };
}

beforeEach(async () => {
	await page.viewport(1280, 800);
});

const banner = () => page.getByRole('banner');
const nameMenu = (name: string) => banner().getByText(name, { exact: true });

it.each([
	[98, '98th Academy Awards'],
	[99, '99th Academy Awards']
])('rule 4.7.4: the season %i labels the navigation "%s"', async (ceremony, label) => {
	await renderShell({ season: { ceremony, phase: 'open' } });

	await expect.element(banner().getByText(label)).toBeVisible();
});

it('rule 4.8.3.4: an upcoming season shows no game link; the wordmark, the season label and the name menu do', async () => {
	await renderShell({ season: { ceremony: 99, phase: 'upcoming' } });

	await expect.element(banner().getByRole('link', { name: 'The Gold Ballot' })).toBeVisible();
	await expect.element(banner().getByText('99th Academy Awards')).toBeVisible();
	await expect.element(nameMenu('Alex Morgan')).toBeVisible();
	expect(banner().getByRole('link').elements()).toHaveLength(1);
	// Without a link the Game navigation is not drawn, so no empty landmark is announced.
	expect(banner().getByRole('navigation').elements()).toHaveLength(0);
});

it('rule 4.5.3 in part: an open season links "Your ballot", marked as the current page at home', async () => {
	await renderShell();

	const ballot = banner().getByRole('navigation').getByRole('link', { name: 'Your ballot' });
	await expect.element(ballot).toHaveAttribute('href', '/');
	await expect.element(ballot).toHaveAttribute('aria-current', 'page');
});

it('rule 4.5.3 in part: on a category of the ballot, "Make your picks" is marked as its section, not as the page, and "Your ballot" is not marked', async () => {
	const { screen } = await renderShell();
	await screen.rerender({ currentPath: '/picks/directing' });
	const navigation = banner().getByRole('navigation');

	await expect
		.element(navigation.getByRole('link', { name: 'Make your picks' }))
		.toHaveAttribute('aria-current', 'true');
	await expect
		.element(navigation.getByRole('link', { name: 'Your ballot' }))
		.not.toHaveAttribute('aria-current');
});

it('rule 4.5.4: the name opens Settings and Sign out, and a player sees no Admin entry', async () => {
	await renderShell();

	await nameMenu('Alex Morgan').click();

	await expect
		.element(page.getByRole('link', { name: 'Settings' }))
		.toHaveAttribute('href', '/settings');
	await expect.element(page.getByRole('button', { name: 'Sign out' })).toBeVisible();
	expect(page.getByRole('link', { name: 'Admin' }).elements()).toHaveLength(0);
});

it('rule 4.5.4: an admin’s menu has the Admin entry', async () => {
	await renderShell({ who: admin });

	await nameMenu('Tommy').click();

	await expect
		.element(page.getByRole('link', { name: 'Admin' }))
		.toHaveAttribute('href', '/admin/players');
});

it('rule 4.5.4: Sign out reports the press', async () => {
	const { onsignout } = await renderShell();

	await nameMenu('Alex Morgan').click();
	await page.getByRole('button', { name: 'Sign out' }).click();

	expect(onsignout).toHaveBeenCalledOnce();
	await expect
		.poll(() => page.getByRole('button', { name: 'Sign out' }).elements())
		.toHaveLength(0);
	expect(document.activeElement?.tagName).toBe('SUMMARY');
});

it('the menu closes when the page changes', async () => {
	const { screen } = await renderShell();
	await nameMenu('Alex Morgan').click();
	await expect.element(page.getByRole('link', { name: 'Settings' })).toBeVisible();

	await screen.rerender({ currentPath: '/settings' });

	await expect.poll(() => page.getByRole('link', { name: 'Settings' }).elements()).toHaveLength(0);
});

it('Escape closes the menu and returns focus to the name', async () => {
	await renderShell();
	await nameMenu('Alex Morgan').click();
	await expect.element(page.getByRole('link', { name: 'Settings' })).toBeVisible();

	await userEvent.keyboard('{Escape}');

	await expect.poll(() => page.getByRole('link', { name: 'Settings' }).elements()).toHaveLength(0);
	expect(document.activeElement?.tagName).toBe('SUMMARY');
});

it('a click outside closes the menu', async () => {
	await renderShell();
	await nameMenu('Alex Morgan').click();
	await expect.element(page.getByRole('link', { name: 'Settings' })).toBeVisible();

	await page.getByRole('heading', { level: 1, name: 'The page' }).click();

	await expect.poll(() => page.getByRole('link', { name: 'Settings' }).elements()).toHaveLength(0);
});

it('the name is announced as the account menu', async () => {
	await renderShell();

	expect(document.querySelector('summary')?.textContent?.replace(/\s+/g, ' ').trim()).toBe(
		'Alex Morgan, account menu'
	);
});

it('rule 6.2.1: a 40-character name fits the header at 360 px', async () => {
	await page.viewport(360, 800);
	await renderShell({
		who: { displayName: 'Maximilianabartholomewfeatherstonehaughx', isAdmin: false }
	});

	await expect.element(nameMenu('Maximilianabartholomewfeatherstonehaughx')).toBeInTheDocument();
	expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(
		document.documentElement.clientWidth
	);
});

it('a visitor without a name sees neither the name menu nor a game link', async () => {
	await renderShell({ who: null });

	await expect.element(banner().getByRole('link', { name: 'The Gold Ballot' })).toBeVisible();
	expect(banner().getByRole('navigation').elements()).toHaveLength(0);
	expect(banner().getByRole('button').elements()).toHaveLength(0);
});

it('without a season the navigation has no label and no game link', async () => {
	await renderShell({ season: null });

	expect(
		banner()
			.getByText(/Academy Awards/)
			.elements()
	).toHaveLength(0);
	expect(banner().getByRole('navigation').elements()).toHaveLength(0);
});

it('rules 4.5.6 and 3.5.4: the footer carries the independence notice and the privacy-note link', async () => {
	await renderShell();

	const footer = page.getByRole('contentinfo');
	await expect
		.element(
			footer.getByText('An independent celebration of cinema. Not affiliated with the Academy.')
		)
		.toBeVisible();
	await expect
		.element(footer.getByRole('link', { name: 'Privacy note' }))
		.toHaveAttribute('href', '/privacy');
});

it('renders the page between the header and the footer', async () => {
	await renderShell();

	await expect.element(page.getByRole('heading', { level: 1, name: 'The page' })).toBeVisible();
});

it('shows a notice under the header', async () => {
	render(Shell, {
		season: openSeason,
		player,
		currentPath: '/',
		notice: { tone: 'error', text: 'Something went wrong on our side. Try again in a moment.' },
		onsignout: vi.fn(),
		children: body
	});

	await expect
		.element(page.getByText('Something went wrong on our side. Try again in a moment.'))
		.toBeVisible();
});
