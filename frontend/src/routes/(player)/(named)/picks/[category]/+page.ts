import { error } from '@sveltejs/kit';
import type { PageLoad } from './$types';

/**
 * One category, by its key in the URL, so reloading it shows it again (spec rule 4.2.1); a key the season does not
 * have is not found (spec rule 4.8.10.1). Its neighbours in the season's order are `null` at either end.
 */
export const load: PageLoad = async ({ params, parent }) => {
	const { season } = await parent();
	const index = season.categories.findIndex((category) => category.key === params.category);
	if (index < 0) {
		error(404, 'There is no such category.');
	}
	return {
		category: season.categories[index],
		position: index + 1,
		previous: season.categories[index - 1]?.key ?? null,
		next: season.categories[index + 1]?.key ?? null
	};
};
