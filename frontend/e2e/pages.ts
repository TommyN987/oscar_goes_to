/**
 * The page registry: every page of the app, with who may see it and the heading that shows it has rendered.
 * `pages.spec.ts` runs the same checks on each one (plan item P3.6.1); from P3.7 on, a page slice adds its page here.
 */

/** Who opens a page: nobody signed in, a player who has no display name yet, one who has, or the admin. */
export type Visitor = 'signed-out' | 'nameless' | 'named' | 'admin';

/**
 * `upcoming` and `locked` check a page while the season is in that phase, as one whose heading is that phase's own;
 * any other page is checked while Open.
 */
export type RegisteredPage = {
	path: string;
	visitor: Visitor;
	heading: string;
	phase?: 'upcoming' | 'locked';
};

export const PAGES: RegisteredPage[] = [
	{ path: '/sign-in', visitor: 'signed-out', heading: 'The ballot is yours.' },
	{ path: '/privacy', visitor: 'signed-out', heading: 'What we keep, and who sees it.' },
	{ path: '/name', visitor: 'nameless', heading: 'What should we call you?' },
	{ path: '/', visitor: 'named', heading: 'The nominees aren’t in yet.', phase: 'upcoming' },
	{ path: '/', visitor: 'named', heading: 'Your night. Your predictions.' },
	{ path: '/', visitor: 'named', heading: 'The ballot is sealed.', phase: 'locked' },
	{ path: '/picks/best-picture', visitor: 'named', heading: 'Best Picture' },
	{ path: '/settings', visitor: 'named', heading: 'Settings' },
	{ path: '/admin/players', visitor: 'admin', heading: 'Who’s in the room.' }
];
