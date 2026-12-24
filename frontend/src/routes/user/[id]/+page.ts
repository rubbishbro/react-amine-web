import type { PageLoad } from './$types';
import { fetchPosts, fetchPublicUser, fetchUserStats } from '$lib/api/client';

export const load: PageLoad = async ({ params, fetch }) => {
	const id = Number(params.id);
	if (!Number.isInteger(id) || id <= 0) {
		return {
			user: null,
			stats: { follower_count: 0, following_count: 0 },
			posts: [],
			error: '无效用户 ID'
		};
	}
	try {
		const [user, stats, postsPage] = await Promise.all([
			fetchPublicUser(id, fetch),
			fetchUserStats(id, fetch).catch(() => ({ follower_count: 0, following_count: 0 })),
			fetchPosts({ author_id: id, limit: 50 }, fetch).catch(() => ({
				items: [],
				total: 0,
				skip: 0,
				limit: 50
			}))
		]);
		return { user, stats, posts: postsPage.items, error: null };
	} catch (err) {
		return {
			user: null,
			stats: { follower_count: 0, following_count: 0 },
			posts: [],
			error: err instanceof Error ? err.message : '用户不存在'
		};
	}
};
