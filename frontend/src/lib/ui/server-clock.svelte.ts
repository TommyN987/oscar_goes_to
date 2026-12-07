/**
 * The server's clock as a page counts down from it (spec rule 4.2.8): it is the latest of the season's `server_time`
 * readings, run on by the browser's elapsed time since that reading arrived, so a viewer's wrong clock does not move
 * the countdown. `serverTime` gives the latest reading; each new one sets the clock again, and with none, before any
 * season is stored, the clock is the browser's.
 * `now` is in milliseconds since the epoch and moves each second.
 * Precondition: constructed while a component initializes, whose teardown stops the ticking.
 */
export class ServerClock {
	#browserNow = $state(Date.now());
	readonly #offset: number;
	readonly now: number;

	constructor(serverTime: () => string | null) {
		// Read when a reading arrives, so the browser's clock is taken at that moment.
		this.#offset = $derived.by(() => {
			const reading = serverTime();
			return reading === null ? 0 : Date.parse(reading) - Date.now();
		});
		this.now = $derived(this.#browserNow + this.#offset);
		$effect(() => {
			const ticking = setInterval(() => (this.#browserNow = Date.now()), 1000);
			return () => clearInterval(ticking);
		});
	}
}
