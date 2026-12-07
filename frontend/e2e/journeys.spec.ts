import {
	chooseName,
	expect,
	newAccount,
	newAdmin,
	returnToFromButton,
	sameOrigin,
	signIn,
	test,
	UPCOMING
} from './support.ts';

const nameStep = 'What should we call you?';
const signedOut = 'You’ve been signed out. Sign in to pick up where you left off.';

// The player has a name, so only the return path brings them back to the name step: home is where they would go.
test('rule 4.5.1: a signed-out visit ends on sign-in, and signing in returns to the page', async ({
	page
}) => {
	const account = newAccount();
	await signIn(page, account);
	await chooseName(page, account.googleName);
	await page.context().clearCookies();
	await page.goto('/name');
	await expect(page).toHaveURL((url) => url.pathname === '/sign-in');

	await signIn(page, account, await returnToFromButton(page));

	await expect(page).toHaveURL((url) => url.pathname === '/name');
	await expect(page.getByRole('heading', { name: nameStep })).toBeVisible();
});

test('rule 4.8.2.1: a first sign-in lands on the name step, which asks for a name', async ({
	page
}) => {
	const account = newAccount();

	await signIn(page, account);

	await expect(page).toHaveURL((url) => url.pathname === '/name');
	await expect(page.getByRole('heading', { name: nameStep })).toBeVisible();
	await expect(page.getByText('This is the name other players see.')).toBeVisible();
	await expect(page.getByRole('textbox', { name: 'Display name' })).toHaveValue(account.googleName);
});

// Rule 4.8.2.2 opens the ballot on a valid name (`picks.spec.ts`); while Upcoming, the ballot sends the player home.
test('while Upcoming, a valid name takes the player home', UPCOMING, async ({ page }) => {
	const account = newAccount();
	await signIn(page, account);

	await page.getByRole('button', { name: 'Take my seat' }).click();

	await expect(page).toHaveURL((url) => url.pathname === '/');
	// The run's 99th is Upcoming, so home is its notice (spec rule 4.2.14).
	await expect(page.getByRole('heading', { name: 'The nominees aren’t in yet.' })).toBeVisible();
});

test('rule 4.8.2.3: a name taken in another case is refused beside the field, which keeps it', async ({
	page
}) => {
	const first = newAccount();
	await signIn(page, first);
	await chooseName(page, first.googleName);
	await page.context().clearCookies();

	await signIn(page, newAccount());
	const field = page.getByRole('textbox', { name: 'Display name' });
	const taken = first.googleName.toUpperCase();
	await field.fill(taken);
	await page.getByRole('button', { name: 'Take my seat' }).click();

	await expect(field).toHaveAccessibleDescription(/^That name is taken\. Try another\./);
	await expect(field).toHaveValue(taken);
	await expect(page).toHaveURL((url) => url.pathname === '/name');
});

test('rule 4.8.2.5: "Not you? Sign out" ends on sign-in, signed out', async ({ page }) => {
	await signIn(page, newAccount());

	await page.getByRole('button', { name: 'Sign out' }).click();

	await expect(page).toHaveURL((url) => url.pathname === '/sign-in');
	await page.goto('/name');
	await expect(page).toHaveURL((url) => url.pathname === '/sign-in');
});

test('rules 6.4.4 and 4.8.10.4: a session ended elsewhere leads to sign-in, with the message, and back', async ({
	page,
	request
}) => {
	// A named player may open the name step, and only the return path brings them back to it.
	const account = newAccount();
	await signIn(page, account);
	await chooseName(page, account.googleName);
	await page.goto('/name');
	await expect(page.getByRole('heading', { name: nameStep })).toBeVisible();
	// The session ends on another device: the server forgets the token this browser still holds.
	// Expiry and a sign-out elsewhere end a session alike: either way the server no longer knows the token (D28).
	const cookies = await page.context().cookies();
	const session = cookies.find((cookie) => cookie.name === '__Host-session');
	expect(session, 'the browser holds a session cookie').toBeDefined();
	const ended = await request.post('/api/session/sign-out', {
		headers: { ...sameOrigin(), Cookie: `__Host-session=${session?.value}` },
		data: {}
	});
	expect(ended.status()).toBe(204);

	await page.getByRole('button', { name: 'Take my seat' }).click();

	await expect(page).toHaveURL((url) => url.pathname === '/sign-in');
	await expect(page.getByText(signedOut)).toBeVisible();
	await signIn(page, account, await returnToFromButton(page));
	await expect(page).toHaveURL((url) => url.pathname === '/name');
	await expect(page.getByRole('heading', { name: nameStep })).toBeVisible();
});

test('rules 4.5.7 and 4.8.9.1: settings changes the display name, and a duplicate shows the name step’s message', async ({
	page
}) => {
	const other = newAccount();
	await signIn(page, other);
	await chooseName(page, other.googleName);
	await page.context().clearCookies();
	const account = newAccount();
	await signIn(page, account);
	await chooseName(page, account.googleName);
	await page.goto('/settings');
	const field = page.getByRole('textbox', { name: 'Display name' });
	const save = page.getByRole('button', { name: 'Save' });

	await field.fill(other.googleName.toUpperCase());
	await save.click();
	await expect(field).toHaveAccessibleDescription(/^That name is taken\. Try another\./);

	// The server trims the name; the field shows it as stored once the signed-in layout has read the player again.
	const renamed = `${account.googleName} 2`;
	await field.fill(`  ${renamed}  `);
	await save.click();
	await expect(page.getByRole('status')).toHaveText('Saved.');
	await expect(field).toHaveValue(renamed);
	await page.reload();
	await expect(field).toHaveValue(renamed);
});

test('rules 4.5.7 and 4.8.9.4: deleting the account asks first, and ends on sign-in with "Your account is deleted."', async ({
	page
}) => {
	const account = newAccount();
	await signIn(page, account);
	await chooseName(page, account.googleName);
	await page.goto('/settings');

	await page.getByRole('button', { name: 'Delete my account' }).click();
	await page
		.getByRole('dialog', { name: 'Delete your account?' })
		.getByRole('button', { name: 'Yes, delete everything' })
		.click();

	await expect(page).toHaveURL((url) => url.pathname === '/sign-in');
	await expect(page.getByText('Your account is deleted.')).toBeVisible();
	await page.goto('/settings');
	await expect(page).toHaveURL((url) => url.pathname === '/sign-in');
	// The account is gone, not blocked: signing in again starts over, at the name step.
	await signIn(page, account);
	await expect(page.getByRole('heading', { name: nameStep })).toBeVisible();
});

test('rule 4.8.11.1: the sign-in page’s link opens the privacy note, which a signed-out visitor can read', async ({
	page
}) => {
	await page.goto('/sign-in');

	await page.getByRole('link', { name: 'Privacy note' }).click();

	await expect(page).toHaveURL((url) => url.pathname === '/privacy');
	await expect(page.getByRole('heading', { name: 'What we keep, and who sees it.' })).toBeVisible();
	await expect(page).toHaveTitle('Privacy note · The Gold Ballot');
});

// Rule 1.6.7's removal and block; plan item P9.1 closes it once the leaderboard exists to leave.
test('rules 4.8.8.2, 4.8.8.4, 3.2.5, 3.1.5 and 4.8.10.3: the admin removes a player, whose session ends and whose sign-in is refused', async ({
	page,
	request
}) => {
	const player = newAccount();
	await signIn(page, player);
	await chooseName(page, player.googleName);
	const session = (await page.context().cookies()).find(
		(cookie) => cookie.name === '__Host-session'
	);
	expect(session, 'the browser holds a session cookie').toBeDefined();
	await page.context().clearCookies();
	const admin = newAdmin();
	await signIn(page, admin);
	await chooseName(page, admin.googleName);
	await page.goto('/admin/players');
	const row = page
		.getByRole('table', { name: 'Who’s in the room.' })
		.getByRole('row')
		.filter({ hasText: player.email });
	await expect(row).toContainText(player.googleName);

	await row.getByRole('button', { name: `Remove ${player.googleName}` }).click();
	await page
		.getByRole('dialog', { name: `Remove ${player.googleName}?` })
		.getByRole('button', { name: 'Remove player' })
		.click();

	await expect(row).toHaveCount(0);
	await expect(
		page
			.getByRole('table', { name: 'Blocked accounts' })
			.getByRole('row')
			.filter({ hasText: player.email })
	).toHaveCount(1);
	const oldSession = await request.get('/api/session', {
		headers: { Cookie: `__Host-session=${session?.value}` }
	});
	expect(oldSession.status(), 'the removed player’s session has ended').toBe(401);
	await page.context().clearCookies();
	await signIn(page, player);
	await expect(page).toHaveURL((url) => url.pathname === '/sign-in');
	await expect(
		page.getByRole('heading', { level: 1, name: 'This account can’t join.' })
	).toBeVisible();
	// "Use a different Google account" asks Google for its account chooser; the test image has no Google to reach.
	const isStart = (url: URL) => url.pathname === '/api/session/sign-in';
	await page.route(isStart, (route) => route.abort());
	const aborted = page.waitForEvent('requestfailed', (started) => isStart(new URL(started.url())));
	await page.getByRole('button', { name: 'Use a different Google account' }).click();
	expect(new URL((await aborted).url()).searchParams.get('choose_account')).toBe('true');
});

test('a player who opens the admin’s page goes home', async ({ page }) => {
	const account = newAccount();
	await signIn(page, account);
	await chooseName(page, account.googleName);

	await page.goto('/admin/players');

	await expect(page).toHaveURL((url) => url.pathname === '/');
});
