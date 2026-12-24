import type { PageLoad } from './$types';
import { fetchAnimeCalendar } from '$lib/api/client';

export const load: PageLoad = async ({ fetch }) => {
	try {
		const days = await fetchAnimeCalendar(fetch);
		return { days, error: null };
	} catch (err) {
		return { days: [], error: err instanceof Error ? err.message : '新番表加载失败' };
	}
};
