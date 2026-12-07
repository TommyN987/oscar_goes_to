import { isHttpError } from '@sveltejs/kit';
import { expect, it } from 'vitest';
import { load } from './+page.ts';

type LoadEvent = Parameters<typeof load>[0];

const categories = [
	{ key: 'best-picture', name: 'Best Picture', nominees: [] },
	{ key: 'directing', name: 'Directing', nominees: [] },
	{ key: 'casting', name: 'Casting', nominees: [] }
];

/** What the category page's load gives for the key `category`: its data, or what it threw. */
async function loadCategory(category: string): Promise<unknown> {
	const event = {
		params: { category },
		parent: async () => ({ season: { categories } })
	} as unknown as LoadEvent;
	try {
		return await load(event);
	} catch (thrown) {
		return thrown;
	}
}

it('rule 4.2.1: a category’s key opens it, with its place and neighbours in the season’s order', async () => {
	expect(await loadCategory('directing')).toEqual({
		category: categories[1],
		position: 2,
		previous: 'best-picture',
		next: 'casting'
	});
});

it('the first category has no previous, and the last no next', async () => {
	expect(await loadCategory('best-picture')).toMatchObject({ previous: null, next: 'directing' });
	expect(await loadCategory('casting')).toMatchObject({ previous: 'directing', next: null });
});

it('rule 4.8.10.1: a key the season does not have is not found', async () => {
	const thrown = await loadCategory('nope');

	expect(isHttpError(thrown) && thrown.status).toBe(404);
});
