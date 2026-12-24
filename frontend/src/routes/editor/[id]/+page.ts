import type { PageLoad } from './$types';
import { fetchPostById } from '$lib/api/client';

export const load: PageLoad = async ({ params, fetch }) => {
	const id = Number(params.id);
	if (!Number.isInteger(id) || id <= 0) {
		return { post: null, error: '无效的帖子 ID' };
	}
	try {
		const post = await fetchPostById(id, fetch);
		return { post, error: null };
	} catch (err) {
		return { post: null, error: err instanceof Error ? err.message : '加载帖子失败' };
	}
};
