import { expect, test } from './support.ts';

/** The watch of `support.ts` hears a violation: without it, no journey could fail on one (spec rule 6.5.1). */
test('the policy watch hears an inline script the policy blocks', async ({
	page,
	policyViolations
}) => {
	await page.goto('/sign-in');

	await page.evaluate(() => {
		const script = document.createElement('script');
		script.textContent = 'window.inlineScriptRan = true;';
		document.body.append(script);
	});

	await expect.poll(() => policyViolations.length).toBeGreaterThan(0);
	expect(policyViolations).toEqual([expect.stringMatching(/^script-src/)]);
	// Heard as it should be, so the watch's own check after the test finds nothing left.
	policyViolations.length = 0;
});
