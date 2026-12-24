import type { PageLoad } from './$types';
import { fetchAnimeCalendar, fetchPosts } from '$lib/api/client';

export const load: PageLoad = async ({ fetch }) => {
	const [calendarRes, postsRes] = await Promise.allSettled([
		fetchAnimeCalendar(fetch),
		fetchPosts({ category: '季度新番', limit: 12 }, fetch)
	]);

	return {
		days: calendarRes.status === 'fulfilled' ? calendarRes.value : [],
		posts: postsRes.status === 'fulfilled' ? postsRes.value.items : [],
		error:
			calendarRes.status === 'rejected'
				? calendarRes.reason instanceof Error
					? calendarRes.reason.message
					: '新番表加载失败'
				: null
	};
};
