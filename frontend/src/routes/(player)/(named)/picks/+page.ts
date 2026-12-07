import { redirect } from '@sveltejs/kit';
import { resolve } from '$app/paths';
import type { PageLoad } from './$types';

/** `/picks` opens the first category in the season's order (P6.3's choices). */
export const load: PageLoad = async ({ parent }) => {
	const { season } = await parent();
	redirect(
		307,
		resolve('/(player)/(named)/picks/[category]', { category: season.categories[0].key })
	);
};
