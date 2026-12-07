import { expect, it } from 'vitest';
import type { SeasonNominee } from '#lib/api/season.ts';
import { toggleName } from './toggle-name.ts';

const sean: SeasonNominee = {
	key: 'sean-penn',
	headline: 'Sean Penn',
	detail: 'One Battle After Another'
};
const delroy: SeasonNominee = { key: 'delroy-lindo', headline: 'Delroy Lindo', detail: 'Sinners' };

it('rule 6.3.1: a toggle is named for its kind and the nominee’s headline, as "Will win: Sean Penn"', () => {
	const category = [delroy, sean];

	expect(toggleName('will_win', sean, category)).toBe('Will win: Sean Penn');
	expect(toggleName('should_win', delroy, category)).toBe('Should win: Delroy Lindo');
});

it('adds the second line where another nominee of the category shares the headline', () => {
	const twice: SeasonNominee = { key: 'sean-penn-again', headline: 'Sean Penn', detail: 'Milk' };
	const category = [sean, twice, delroy];

	expect(toggleName('will_win', sean, category)).toBe(
		'Will win: Sean Penn, One Battle After Another'
	);
	expect(toggleName('will_win', twice, category)).toBe('Will win: Sean Penn, Milk');
	expect(toggleName('will_win', delroy, category)).toBe('Will win: Delroy Lindo');
});
