// See https://svelte.dev/docs/kit/types#app.d.ts
// for information about these interfaces
declare global {
	namespace App {
		// interface Error {}
		// interface Locals {}
		// interface PageData {}
		interface PageState {
			/** The player came to the sealed "Your ballot" because a save was refused as locked (spec rule 6.4.3). */
			lockRefused?: boolean;
		}
		// interface Platform {}
	}
}

export {};
