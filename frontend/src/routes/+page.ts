import type { PageLoad } from './$types';
import { redirect } from '@sveltejs/kit';
import { broadcastDay } from '$lib/anime';
import { fetchAnimeCalendar, fetchPosts } from '$lib/api/client';

export const load: PageLoad = ({ fetch, url }) => {
	if (url.searchParams.has('category') || url.searchParams.has('page')) {
		redirect(307, '/posts' + url.search);
	}
	// The upstream schedule can take several seconds. Render each section independently.
	return {
		latest: fetchPosts({ limit: 3, latest: true }, fetch).then((r) => r.items).catch(() => null),
		today: fetchAnimeCalendar(fetch)
			.then((days) => days.find((day) => day.weekday_id === broadcastDay()))
			.catch(() => null)
	};
};
