import { createContext } from 'svelte';
import type { BallotEditor } from './ballot-editor.svelte.ts';

/**
 * What the picks layout hands each category page: the one editor, which outlives a move between categories,
 * so a save in flight is never lost (P6.3's choices), and the server's clock as the lock notice counts down from it.
 */
export type BallotEditing = { editor: BallotEditor; serverNow: () => number };

export const [getBallotEditing, setBallotEditing] = createContext<BallotEditing>();
