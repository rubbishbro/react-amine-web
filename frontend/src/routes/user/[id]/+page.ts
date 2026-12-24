import type { PageLoad } from './$types';
import { fetchPosts, fetchPublicUser, fetchUserStats } from '$lib/api/client';
import { checkPage, pageNumber, POST_PAGE_SIZE } from '$lib/pagination';

export const load: PageLoad = async ({ params, url, fetch }) => {
	const id = Number(params.id);
	const current = pageNumber(url);
	const limit = POST_PAGE_SIZE;
	const empty = { user: null, stats: null, posts: [], total: 0, limit, recent: [], postsError: false };
	if (!Number.isInteger(id) || id <= 0) return { ...empty, error: '无效用户 ID' };

	const byAuthor = (skip: number) =>
		fetchPosts({ author_id: id, latest: true, limit, skip }, fetch).catch(() => null);
	const postsPage = byAuthor((current - 1) * limit);
	const [user, stats, posts, first] = await Promise.all([
		fetchPublicUser(id, fetch).catch(() => null),
		fetchUserStats(id, fetch).catch(() => null),
		postsPage,
		current === 1 ? postsPage : byAuthor(0)
	]);
	if (!user) return { ...empty, error: '暂时无法加载用户主页' };
	if (posts) checkPage(url, posts.total, limit);
	return {
		user, stats, limit,
		posts: posts?.items ?? [],
		total: posts?.total ?? stats?.post_count ?? 0,
		recent: first?.items.slice(0, 5) ?? [],
		postsError: !posts,
		error: null
	};
};
