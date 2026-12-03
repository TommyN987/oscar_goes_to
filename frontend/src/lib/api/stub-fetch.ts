/** A request a test's stand-in `fetch` received. */
export type SentRequest = { method: string; path: string; body: string };

/**
 * A stand-in for `fetch` that answers every request with `status` and the JSON `body`, or with no body at all, and records what it was sent.
 * For tests of the functions in `src/lib/api` only; pages are tested against the real server.
 */
export function answering(status: number, body?: unknown) {
	const sent: SentRequest[] = [];
	const fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
		const request = new Request(input, init);
		sent.push({
			method: request.method,
			path: new URL(request.url).pathname,
			body: await request.text()
		});
		return body === undefined
			? new Response(null, { status, headers: { 'content-length': '0' } })
			: new Response(JSON.stringify(body), {
					status,
					headers: { 'content-type': 'application/json' }
				});
	};
	return { fetch, sent };
}
