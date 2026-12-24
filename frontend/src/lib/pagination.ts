import { redirect } from '@sveltejs/kit';

export const POST_PAGE_SIZE = 12;

export function pageNumber(url: URL, key = 'page') {
	const raw = url.searchParams.get(key);
	const value = Number(raw);
	return raw && /^\d+$/.test(raw) && value > 0 && Number.isSafeInteger(value * POST_PAGE_SIZE) ? value : 1;
}

export function pageLink(url: URL, number: number, key = 'page', anchor = '') {
	const params = new URLSearchParams(url.search);
	if (number > 1) params.set(key, String(number));
	else params.delete(key);
	return url.pathname + (params.size ? '?' + params : '') + anchor;
}

// A bookmarked last page may have disappeared after deletions.
export function checkPage(url: URL, total: number, limit: number, key = 'page') {
	const raw = url.searchParams.get(key);
	const current = Math.min(pageNumber(url, key), Math.max(1, Math.ceil(total / limit)));
	if (raw !== null && raw !== String(current)) redirect(307, pageLink(url, current, key));
}

export function postLink(id: number, url: URL) {
	return '/post/' + id + '?from=' + encodeURIComponent(url.pathname + url.search);
}

export function returnLink(url: URL) {
	const from = url.searchParams.get('from');
	return from && /^\/(?:posts|search|user\/\d+)(?:\?|$)/.test(from) ? from : '/posts';
}
