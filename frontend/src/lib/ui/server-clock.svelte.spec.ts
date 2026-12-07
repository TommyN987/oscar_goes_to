import { flushSync } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { ServerClock } from './server-clock.svelte.ts';

beforeEach(() => {
	vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] });
	// The browser's clock is an hour behind the server's: the countdown must not follow it (spec rule 4.2.8).
	vi.setSystemTime(Date.parse('2026-12-07T00:00:00Z'));
});

afterEach(() => {
	vi.useRealTimers();
});

it('rule 4.2.8: the clock starts at the server’s reading and runs on by the browser’s elapsed time', () => {
	let clock: ServerClock | undefined;
	const cleanup = $effect.root(() => {
		clock = new ServerClock(() => '2026-12-07T01:00:00Z');
	});
	flushSync();

	expect(clock?.now).toBe(Date.parse('2026-12-07T01:00:00Z'));

	vi.advanceTimersByTime(60_000);
	expect(clock?.now).toBe(Date.parse('2026-12-07T01:01:00Z'));

	cleanup();
	vi.advanceTimersByTime(60_000);
	expect(clock?.now).toBe(Date.parse('2026-12-07T01:01:00Z'));
});

it('with no reading of the server, the clock is the browser’s', () => {
	let clock: ServerClock | undefined;
	const cleanup = $effect.root(() => {
		clock = new ServerClock(() => null);
	});
	flushSync();

	expect(clock?.now).toBe(Date.parse('2026-12-07T00:00:00Z'));
	cleanup();
});

it('rule 4.2.8: a new reading, such as the first after a season is stored, sets the clock to the server’s (review of P6.4)', () => {
	let reading = $state<string | null>(null);
	let clock: ServerClock | undefined;
	const cleanup = $effect.root(() => {
		clock = new ServerClock(() => reading);
	});
	flushSync();

	reading = '2026-12-07T01:00:00Z';
	flushSync();

	expect(clock?.now).toBe(Date.parse('2026-12-07T01:00:00Z'));
	vi.advanceTimersByTime(60_000);
	expect(clock?.now).toBe(Date.parse('2026-12-07T01:01:00Z'));
	cleanup();
});
