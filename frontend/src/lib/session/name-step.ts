/** The step a signed-in player without a display name ends on (spec rules 3.1.3 and 4.8.2.4). */
export const NAME_STEP = '/name';

/** The key the signed-in layout's load depends on, so a change to the player, such as a new name, can rerun it. */
export const SESSION_DEPENDENCY = 'app:session';
