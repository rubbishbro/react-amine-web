import type { PageLoad } from './$types';
import { fetchPosts } from '$lib/api/client';

export const load: PageLoad = async ({ fetch, url }) => {
	const category = url.searchParams.get('category') ?? undefined;
	try {
		const pageData = await fetchPosts({ limit: 20, category }, fetch);
		return { pageData, category: category ?? '', error: null };
	} catch (err) {
		return {
			pageData: { items: [], total: 0, skip: 0, limit: 20 },
			category: category ?? '',
			error: err instanceof Error ? err.message : '加载帖子失败'
		};
	}
};
