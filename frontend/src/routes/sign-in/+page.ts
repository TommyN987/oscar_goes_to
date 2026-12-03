import { readSignInQuery } from '#lib/session/sign-in.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = ({ url }) => readSignInQuery(url.searchParams);
