import { request } from '@playwright/test';

/** Waits until the app answers through the edge: the container may still be running its migrations. */
export default async function appReady() {
	const api = await request.newContext({ ignoreHTTPSErrors: true });
	const deadline = Date.now() + 60_000;
	try {
		for (;;) {
			const live = await api.get(`${process.env.E2E_ORIGIN}/api/health`).catch(() => null);
			if (live?.ok()) {
				return;
			}
			if (Date.now() > deadline) {
				throw new Error(`The app at ${process.env.E2E_ORIGIN} did not answer within a minute.`);
			}
			await new Promise((resolve) => setTimeout(resolve, 500));
		}
	} finally {
		await api.dispose();
	}
}
