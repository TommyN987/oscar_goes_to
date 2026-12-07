import AxeBuilder from '@axe-core/playwright';
import { test as base, expect, type Page } from '@playwright/test';
import type { RegisteredPage } from './pages.ts';

declare global {
	interface Window {
		reportPolicyViolation(violation: string): void;
	}
}

/**
 * Every test fails if a page it opened broke the content security policy (spec rule 6.5.1, the journeys' half).
 * The listener is installed in every document of the test's browser context, so a navigation loses nothing.
 * `policyViolations` holds what it heard; `policy.spec.ts` shows that it hears a violation.
 */
export const test = base.extend<{ policyViolations: string[] }>({
	// Playwright reads a fixture's dependencies from its first parameter, so this one destructures nothing.
	// eslint-disable-next-line no-empty-pattern
	policyViolations: async ({}, use) => {
		const violations: string[] = [];
		await use(violations);
		expect(violations, 'content security policy violations').toEqual([]);
	},
	context: async ({ context, policyViolations }, use) => {
		await context.exposeFunction('reportPolicyViolation', (violation: string) =>
			policyViolations.push(violation)
		);
		await context.addInitScript(() =>
			document.addEventListener('securitypolicyviolation', (event) =>
				window.reportPolicyViolation(`${event.violatedDirective} blocked ${event.blockedURI}`)
			)
		);
		await use(context);
	}
});

export { expect };

/**
 * The run meets the 99th in three phases, in order: Upcoming, Open, then Locked (`scripts/e2e.sh`).
 * A test that needs Upcoming or Locked carries that phase's tag and runs only in it; an untagged test runs while Open.
 */
export const UPCOMING = { tag: '@upcoming' };
export const LOCKED = { tag: '@locked' };

/** A Google account no other test uses, whose Google name the name step offers. */
export type Account = { subject: string; email: string; googleName: string };

export function newAccount(): Account {
	const id = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`;
	return { subject: `e2e-${id}`, email: `e2e-${id}@example.com`, googleName: `Player ${id}` };
}

/**
 * A Google account no other test uses, at the address `compose.yaml` makes the admin (spec rule 1.6.3).
 * A player's email need not be unique, so each test has an admin of its own.
 */
export function newAdmin(): Account {
	return { ...newAccount(), email: 'e2e-admin@example.com' };
}

/** The header a request from the app's own pages carries, so the mutation guard lets it through (spec rule 3.2.6). */
export function sameOrigin() {
	const origin = test.info().project.use.baseURL;
	if (origin === undefined) {
		throw new Error('playwright.config.ts sets baseURL');
	}
	return { Origin: new URL(origin).origin };
}

/**
 * Signs `account` in through the fake identity route, in the page's browser context, and opens the page the
 * server sends it to: `returnTo` as the sign-in button sends it, or home.
 */
export async function signIn(page: Page, account: Account, returnTo = '/') {
	const answer = await page.request.post('/api/fake-identity/sign-in', {
		headers: sameOrigin(),
		data: {
			subject: account.subject,
			email: account.email,
			name: account.googleName,
			return_to: returnTo
		},
		maxRedirects: 0
	});
	expect(answer.status(), 'the fake sign-in ends on a page of the server’s choosing').toBe(303);
	const location = answer.headers()['location'];
	if (location === undefined) {
		throw new Error('the fake sign-in answered 303 without a Location');
	}
	await page.goto(location);
}

/**
 * Presses "Continue with Google" on the sign-in page and returns the path the button asks the sign-in to end on.
 * The request goes no further: the test image has no Google credentials, and `signIn` stands in for Google.
 */
export async function returnToFromButton(page: Page): Promise<string> {
	const isStart = (url: URL) => url.pathname === '/api/session/sign-in';
	await page.route(isStart, (route) => route.abort());
	// Settled once the abort has ended the button's navigation, so the next one interrupts nothing.
	const aborted = page.waitForEvent('requestfailed', (request) => isStart(new URL(request.url())));
	await page.getByRole('button', { name: 'Continue with Google' }).click();
	return new URL((await aborted).url()).searchParams.get('return_to') ?? '/';
}

/** Gives the signed-in player of `page` the display name `name`, through the API. */
export async function chooseName(page: Page, name: string) {
	const answer = await page.request.put('/api/account/display-name', {
		headers: sameOrigin(),
		data: { display_name: name }
	});
	expect(answer.status(), 'the display name is saved').toBe(204);
}

/** Opens `registered` as the visitor it is for, and waits until its heading shows. */
export async function visit(page: Page, registered: RegisteredPage) {
	if (registered.visitor !== 'signed-out') {
		const account = registered.visitor === 'admin' ? newAdmin() : newAccount();
		await signIn(page, account);
		if (registered.visitor !== 'nameless') {
			await chooseName(page, account.googleName);
		}
	}
	await page.goto(registered.path);
	await expect(page.getByRole('heading', { level: 1, name: registered.heading })).toBeVisible();
}

/**
 * The shared page checks (rules 6.2.1 and 4.7.5): the page fits the width, and the accessibility scan finds no
 * serious or critical issue and no contrast failure, on the page as it shows now.
 */
export async function expectFitsAndScansClean(page: Page) {
	// The self-hosted fonts may be wider than the fallback they replace.
	await page.evaluate(() => document.fonts.ready);

	const scrolls = await page.evaluate(
		() => document.documentElement.scrollWidth > document.documentElement.clientWidth
	);
	expect(scrolls, 'the page scrolls sideways').toBe(false);
	// Firefox's content process crashed in about one scan in nine of a page that named a section or an aside
	// through `aria-labelledby`, and in none without it (review of P3.11); the scan would then fail at random.
	const labelledLandmarks = await page
		.locator('section[aria-labelledby], aside[aria-labelledby]')
		.count();
	expect(labelledLandmarks, 'a section or aside named through aria-labelledby').toBe(0);
	const { violations } = await new AxeBuilder({ page }).analyze();
	const reported = violations
		.filter(
			({ id, impact }) => id === 'color-contrast' || impact === 'serious' || impact === 'critical'
		)
		.map(
			({ id, impact, nodes }) => `${impact} ${id}: ${nodes.map((node) => node.target).join(', ')}`
		);
	expect(reported).toEqual([]);
}
