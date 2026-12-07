import { page } from 'vitest/browser';
import { expect, it } from 'vitest';
import { render } from 'vitest-browser-svelte';
import HowItWorks from './HowItWorks.svelte';
import '../../layout.css';

it('rule 4.2.13: "How it works" gives its four steps, in order', async () => {
	await render(HowItWorks);

	await expect.element(page.getByText('How it works', { exact: true })).toBeVisible();
	const steps = page.getByRole('listitem');
	await expect.element(steps.nth(0).getByText('Call the winner', { exact: true })).toBeVisible();
	await expect.element(steps.nth(1).getByText('Follow your heart', { exact: true })).toBeVisible();
	await expect.element(steps.nth(2).getByText('Change your mind', { exact: true })).toBeVisible();
	await expect.element(steps.nth(3).getByText('Keep score', { exact: true })).toBeVisible();
	expect(steps.elements()).toHaveLength(4);
});

it('rule 4.5.5: it states that a correct prediction scores one point (rule 1.4.1) and that others see scores, not picks (rule 1.2.6)', async () => {
	await render(HowItWorks);

	await expect
		.element(
			page.getByText(
				'Every correct prediction scores one point. Other players see your score, never your picks.',
				{ exact: true }
			)
		)
		.toBeVisible();
});
