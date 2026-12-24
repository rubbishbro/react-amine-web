import type { PageLoad } from './$types';
import { fetchPublicUser, fetchUserStats } from '$lib/api/client';

export const load: PageLoad = async ({ params, fetch }) => {
	const id = Number(params.id);
	if (!Number.isInteger(id) || id <= 0) {
		return { user: null, stats: { follower_count: 0, following_count: 0 }, error: '无效用户 ID' };
	}
	try {
		const [user, stats] = await Promise.all([
			fetchPublicUser(id, fetch),
			fetchUserStats(id, fetch).catch(() => ({ follower_count: 0, following_count: 0 }))
		]);
		return { user, stats, error: null };
	} catch (err) {
		return {
			user: null,
			stats: { follower_count: 0, following_count: 0 },
			error: err instanceof Error ? err.message : '用户不存在'
		};
	}
};
