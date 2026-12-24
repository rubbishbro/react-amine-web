import type { PageLoad } from './$types';
import { fetchPosts } from '$lib/api/client';
import { checkPage, pageNumber, POST_PAGE_SIZE } from '$lib/pagination';

export const load: PageLoad = async ({ fetch, url }) => {
	const category = url.searchParams.get('category')?.trim() ?? '';
	const current = pageNumber(url);
	const limit = POST_PAGE_SIZE;
	const skip = (current - 1) * limit;
	let pageData;
	try {
		pageData = await fetchPosts({ limit, skip, category }, fetch);
	} catch {
		return { pageData: { items: [], total: 0, skip, limit }, category, current, error: '请稍后重试' };
	}
	checkPage(url, pageData.total, limit);
	return { pageData, category, current, error: null };
};
