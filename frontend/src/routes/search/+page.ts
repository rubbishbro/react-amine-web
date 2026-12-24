import type { PageLoad } from './$types';
import { searchAll } from '$lib/api/client';

export const load: PageLoad = async ({ url, fetch }) => {
	const q = (url.searchParams.get('q') ?? '').trim();
	if (!q) {
		return { q: '', result: null, error: null };
	}
	try {
		const result = await searchAll(q, fetch);
		return { q, result, error: null };
	} catch (err) {
		return {
			q,
			result: null,
			error: err instanceof Error ? err.message : '搜索失败'
		};
	}
};
