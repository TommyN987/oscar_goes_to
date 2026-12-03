import { redirect } from '@sveltejs/kit';
import { NAME_STEP } from '#lib/session/name-step.ts';
import type { LayoutLoad } from './$types';

/**
 * Every page in this group needs a player with a display name: until one is chosen, a visit ends on the name step
 * (spec rules 3.1.3 and 4.8.2.4). The name step itself sits outside the group.
 * Precondition: the signed-in layout above has read the player.
 */
export const load: LayoutLoad = async ({ parent }) => {
	const { player } = await parent();
	if (player.display_name === null) {
		redirect(307, NAME_STEP);
	}
};
