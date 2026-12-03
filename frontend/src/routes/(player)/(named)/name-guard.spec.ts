import { isRedirect } from '@sveltejs/kit';
import { expect, it } from 'vitest';
import type { Player } from '#lib/api/session.ts';
import { load } from './+layout.ts';

type LoadEvent = Parameters<typeof load>[0];

/** What the group's layout load does for `player`, whom the signed-in layout above it has read: nothing, or what it threw. */
async function visitAs(player: Player): Promise<unknown> {
	const event = { parent: async () => ({ player }) } as unknown as LoadEvent;
	try {
		await load(event);
		return undefined;
	} catch (thrown) {
		return thrown;
	}
}

const pat = (display_name: string | null): Player => ({
	player_id: 7,
	email: 'pat@example.com',
	display_name,
	suggested_name: display_name === null ? 'Pat Player' : null,
	is_admin: false
});

/** Spec rules 3.1.3 and 4.8.2.1 in part: a first sign-in ends on the name step. P3.6.1 closes 4.8.2.1 with a journey, and P6.3 closes 4.8.2.4 with the ballot. */
it('sends a player without a display name to the name step', async () => {
	const thrown = await visitAs(pat(null));

	expect(isRedirect(thrown) && thrown.location).toBe('/name');
});

it('lets a player with a display name through', async () => {
	expect(await visitAs(pat('Pat'))).toBeUndefined();
});
