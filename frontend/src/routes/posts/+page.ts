import type { PageLoad } from './$types';
import { fetchPosts } from '$lib/api/client';
import { checkPage, pageNumber, POST_PAGE_SIZE } from '$lib/pagination';

export type ForumSort = 'active' | 'latest' | 'hot';

function parseSort(raw: string | null): ForumSort {
	if (raw === 'latest' || raw === 'hot' || raw === 'active') return raw;
	return 'active';
}

export const load: PageLoad = async ({ fetch, url }) => {
	const category = url.searchParams.get('category')?.trim() ?? '';
	const sort = parseSort(url.searchParams.get('sort'));
	const current = pageNumber(url);
	const limit = POST_PAGE_SIZE;
	const skip = (current - 1) * limit;
	let pageData;
	try {
		pageData = await fetchPosts({ limit, skip, category, sort }, fetch);
	} catch {
		return {
			pageData: {
				items: [],
				total: 0,
				skip,
				limit,
				all_count: 0,
				category_counts: {} as Record<string, number>,
				pulse: null
			},
			category,
			sort,
			current,
			error: '请稍后重试'
		};
	}
	checkPage(url, pageData.total, limit);
	return { pageData, category, sort, current, error: null };
};
