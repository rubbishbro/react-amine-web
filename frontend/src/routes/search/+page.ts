import type { PageLoad } from './$types';
import { searchAll } from '$lib/api/client';
import { checkPage, pageNumber, POST_PAGE_SIZE } from '$lib/pagination';

export const load: PageLoad = async ({ url, fetch }) => {
	const q = (url.searchParams.get('q') ?? '').trim();
	if (!q) return { q, result: null, error: null };

	const userLimit = 6;
	const postLimit = POST_PAGE_SIZE;
	let result;
	try {
		result = await searchAll(q, fetch, {
			post_skip: (pageNumber(url) - 1) * postLimit,
			post_limit: postLimit,
			user_skip: (pageNumber(url, 'users') - 1) * userLimit,
			user_limit: userLimit
		});
	} catch (err) {
		return { q, result: null, error: err instanceof Error ? err.message : '搜索失败' };
	}
	checkPage(url, result.post_total, postLimit);
	checkPage(url, result.user_total, userLimit, 'users');
	return { q, result, postLimit, userLimit, error: null };
};
