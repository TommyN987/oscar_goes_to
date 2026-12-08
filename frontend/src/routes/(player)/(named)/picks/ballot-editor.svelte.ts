import type { Ballot, PickKind, PickOutcome } from '#lib/api/ballot.ts';

/** Saves one pick, or clears it with `null`: `setPick` in the app, a stand-in in tests. */
export type SavePick = (
	category: string,
	kind: PickKind,
	nominee: string | null
) => Promise<PickOutcome>;

/** The one status a ballot page shows for all its saves (spec rule 4.2.5). */
export type SaveStatus = 'saving' | 'saved' | 'failed';

const PICK_KINDS: readonly PickKind[] = ['will_win', 'should_win'];

/** One pick of one kind in one category, as the editor tracks it. */
type PickSlot = {
	category: string;
	kind: PickKind;
	/** What the server last accepted. */
	confirmed: string | null;
	/** What the page shows. */
	shown: string | null;
	/** Whether a write is in flight. */
	sending: boolean;
	/** The latest press made while a write was in flight, sent when it ends; `undefined` for none. */
	queued?: string | null;
	/** The latest press whose save failed, kept for a retry; `undefined` while none failed. */
	failedPress?: string | null;
};

/**
 * The picks a player is editing, saved as each is chosen (spec rule 1.2.7): the one rune module of design section 14.
 *
 * The caller chooses only categories and nominees the season gives; the server refuses any other, as a failure.
 * At most one write per pick is in flight, and a pick with none in flight shows what the server last accepted,
 * so page and server end on the last press however the network orders the answers (spec rules 4.2.6, 1.2.8).
 *
 * `onSignedOut` is called for each write refused for want of a session, so the page may hear it more than once.
 * `onLocked` is called at the first write refused as locked, which the page answers with the sealed view
 * (spec rule 4.2.17); later refusals still revert, but the page has already moved on (review of P6.5).
 * Neither may throw, as each runs inside a save the page does not await.
 */
export class BallotEditor {
	#slots: Record<string, PickSlot> = $state({});
	readonly #save: SavePick;
	readonly #onSignedOut: (ended: boolean) => void;
	readonly #onLocked: () => void;
	#lockRefused = false;
	/** Who waits for the writes in flight to end; told the status then. */
	#settling: ((status: SaveStatus) => void)[] = [];

	constructor(
		ballot: Ballot,
		ports: { save: SavePick; onSignedOut: (ended: boolean) => void; onLocked: () => void }
	) {
		this.#save = ports.save;
		this.#onSignedOut = ports.onSignedOut;
		this.#onLocked = ports.onLocked;
		for (const picks of ballot.picks) {
			for (const kind of PICK_KINDS) {
				this.#slots[slotKey(picks.category, kind)] = savedSlot(picks.category, kind, picks[kind]);
			}
		}
	}

	/** The nominee the page shows for one pick, or `null` for none. */
	pickOf(category: string, kind: PickKind): string | null {
		return this.#slots[slotKey(category, kind)]?.shown ?? null;
	}

	/**
	 * Shows `nominee` as the pick at once, or no pick for `null`, and saves it.
	 * It replaces a failed press of the same pick.
	 */
	choose(category: string, kind: PickKind, nominee: string | null): void {
		const slot = this.#slotOf(category, kind);
		slot.shown = nominee;
		slot.failedPress = undefined;
		if (slot.sending) {
			slot.queued = nominee;
		} else {
			void this.#send(slot, nominee);
		}
	}

	/** Chooses again the latest press of every pick whose save failed (spec rule 4.2.5). */
	retry(): void {
		for (const slot of Object.values(this.#slots)) {
			if (slot.failedPress !== undefined) {
				this.choose(slot.category, slot.kind, slot.failedPress);
			}
		}
	}

	/**
	 * Resolves with the status once there is nothing left to wait for: `failed` at once while a pick has failed,
	 * since the player must see it; otherwise `saved` once no write is in flight.
	 * A page that is leaving the ballot waits for it, so no failure goes unseen (spec rule 6.4.2).
	 */
	settled(): Promise<SaveStatus> {
		if (this.status !== 'saving') {
			return Promise.resolve(this.status);
		}
		return new Promise((resolve) => this.#settling.push(resolve));
	}

	/** A failure outranks a save in flight, so a later save never hides it (spec rule 6.4.2). */
	get status(): SaveStatus {
		const slots = Object.values(this.#slots);
		if (slots.some((slot) => slot.failedPress !== undefined)) {
			return 'failed';
		}
		return slots.some((slot) => slot.sending) ? 'saving' : 'saved';
	}

	/**
	 * The slot of one pick, created empty on first use. It is read back from the reactive record:
	 * the object assigned is not the proxy that state changes go through.
	 */
	#slotOf(category: string, kind: PickKind): PickSlot {
		const key = slotKey(category, kind);
		this.#slots[key] ??= savedSlot(category, kind, null);
		return this.#slots[key];
	}

	/**
	 * Saves `nominee`, then each press queued meanwhile, one write at a time (spec rule 4.2.6).
	 * A failed write reverts the slot to its saved pick and drops the queued press, keeping it for a retry (spec rule 6.4.2).
	 */
	async #send(slot: PickSlot, nominee: string | null) {
		slot.sending = true;
		for (let sent = nominee; ;) {
			if (!(await this.#saved(slot, sent))) {
				slot.failedPress = slot.queued === undefined ? sent : slot.queued;
				slot.queued = undefined;
				slot.shown = slot.confirmed;
				break;
			}
			slot.confirmed = sent;
			if (slot.queued === undefined) {
				break;
			}
			sent = slot.queued;
			slot.queued = undefined;
		}
		slot.sending = false;
		this.#tellSettled();
	}

	/** Tells each waiter the status once the last write in flight has ended. */
	#tellSettled() {
		if (Object.values(this.#slots).some((slot) => slot.sending)) {
			return;
		}
		const status = this.status;
		for (const resolve of this.#settling.splice(0)) {
			resolve(status);
		}
	}

	/**
	 * Whether the server saved the write; a refusal, or a request that never reached it, is a failure.
	 * A refusal for want of a session also goes to the page, which sends the player to sign in (spec rule 6.4.4);
	 * so does a refusal as locked, which the page answers with the sealed view (spec rule 4.2.17).
	 */
	async #saved(slot: PickSlot, nominee: string | null): Promise<boolean> {
		let outcome: PickOutcome;
		try {
			outcome = await this.#save(slot.category, slot.kind, nominee);
		} catch {
			return false;
		}
		if (outcome.kind === 'signed-out') {
			this.#onSignedOut(outcome.ended);
		} else if (outcome.kind === 'locked' && !this.#lockRefused) {
			this.#lockRefused = true;
			this.#onLocked();
		}
		return outcome.kind === 'saved';
	}
}

function savedSlot(category: string, kind: PickKind, nominee: string | null): PickSlot {
	return { category, kind, confirmed: nominee, shown: nominee, sending: false };
}

function slotKey(category: string, kind: PickKind): string {
	return `${category}/${kind}`;
}
