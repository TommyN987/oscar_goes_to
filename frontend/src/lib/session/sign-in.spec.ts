import { describe, expect, it } from 'vitest';
import {
	SIGN_IN_AFTER_DELETION,
	readSignInQuery,
	signInPageFor,
	startSignInChoosingAccount,
	startSignInUrl
} from './sign-in.ts';

/** The part of spec rule 4.5.1 that needs no browser; plan item P3.6.1 closes the rule with a visit. */
describe('signInPageFor', () => {
	it('keeps the path and query of the visit to return to', () => {
		for (const [visit, signInPage] of [
			['/', '/sign-in'],
			['/ballot?category=best-picture', '/sign-in?return_to=%2Fballot%3Fcategory%3Dbest-picture'],
			['/nope', '/sign-in?return_to=%2Fnope']
		]) {
			expect(signInPageFor(new URL(visit, 'https://gold-ballot.test'), false)).toBe(signInPage);
		}
	});

	it('says when the session has ended (spec rule 4.8.10.4)', () => {
		expect(signInPageFor(new URL('https://gold-ballot.test/'), true)).toBe(
			'/sign-in?session=ended'
		);
		expect(signInPageFor(new URL('https://gold-ballot.test/ballot'), true)).toBe(
			'/sign-in?return_to=%2Fballot&session=ended'
		);
	});
});

describe('readSignInQuery', () => {
	it('reads the failure, or else an ended session, and the page to return to', () => {
		const failed = readSignInQuery(
			new URLSearchParams('failure=canceled&session=ended&return_to=%2Fballot')
		);
		const ended = readSignInQuery(new URLSearchParams('session=ended'));

		expect(failed).toEqual({
			notice: { tone: 'info', text: 'Sign-in was canceled. Try again when you’re ready.' },
			returnTo: '/ballot',
			blocked: false
		});
		expect(ended.notice?.text).toBe(
			'You’ve been signed out. Sign in to pick up where you left off.'
		);
	});

	/** Spec rule 4.8.9.4: deletion ends on sign-in with its message. */
	it('says the account is deleted on the page a deletion ends on', () => {
		const query = new URL(SIGN_IN_AFTER_DELETION, 'https://app.example').searchParams;

		expect(new URL(SIGN_IN_AFTER_DELETION, 'https://app.example').pathname).toBe('/sign-in');
		expect(readSignInQuery(query)).toEqual({
			notice: { tone: 'success', text: 'Your account is deleted.' },
			returnTo: null,
			blocked: false
		});
	});

	/** Spec rule 3.1.5: a removed account's sign-in ends on the refusal, which replaces the button and its notice. */
	it('reads a blocked account’s refusal, which returns nowhere', () => {
		expect(readSignInQuery(new URLSearchParams('failure=blocked&return_to=%2Fballot'))).toEqual({
			notice: null,
			returnTo: null,
			blocked: true
		});
	});

	it('shows no message for a plain visit or a failure it does not know', () => {
		expect(readSignInQuery(new URLSearchParams()).notice).toBeNull();
		expect(readSignInQuery(new URLSearchParams('failure=constructor')).notice).toBeNull();
	});
});

describe('startSignInUrl', () => {
	it('carries the page to return to, when there is one', () => {
		expect(startSignInUrl(null)).toBe('/api/session/sign-in');
		expect(startSignInUrl('/ballot?category=best-picture')).toBe(
			'/api/session/sign-in?return_to=%2Fballot%3Fcategory%3Dbest-picture'
		);
	});
});

/** Spec rule 4.8.10.3: "Use a different Google account" asks Google for its account chooser. */
describe('startSignInChoosingAccount', () => {
	it('asks the server for Google’s account chooser', () => {
		expect(startSignInChoosingAccount()).toBe('/api/session/sign-in?choose_account=true');
	});
});
