import type { PageLoad } from './$types';
import { fetchPostById, fetchPostComments } from '$lib/api/client';

export const load: PageLoad = async ({ params, fetch }) => {
	const id = Number(params.id);
	if (!Number.isInteger(id) || id <= 0) {
		return { post: null, comments: [], error: '无效的帖子 ID' };
	}
	try {
		const [post, comments] = await Promise.all([
			fetchPostById(id, fetch),
			fetchPostComments(id, fetch).catch(() => [])
		]);
		return { post, comments, error: null };
	} catch (err) {
		return {
			post: null,
			comments: [],
			error: err instanceof Error ? err.message : '帖子加载失败'
		};
	}
};
