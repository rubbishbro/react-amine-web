import type { components } from './schema';

export type PostPublic = components['schemas']['PostPublic'];
export type PostPage = components['schemas']['PostPage'];
export type AnimeWeekday = components['schemas']['AnimeWeekday'];
export type HealthResponse = components['schemas']['HealthResponse'];

const CSRF_COOKIE = 'aw_csrf_token';

function readCookie(name: string): string {
	if (typeof document === 'undefined') return '';
	const prefix = `${encodeURIComponent(name)}=`;
	const hit = document.cookie.split('; ').find((v) => v.startsWith(prefix));
	return hit ? decodeURIComponent(hit.slice(prefix.length)) : '';
}

export class ApiError extends Error {
	status: number;
	requestId: string;

	constructor(message: string, status: number, requestId = '') {
		super(message);
		this.name = 'ApiError';
		this.status = status;
		this.requestId = requestId;
	}
}

export async function apiJson<T>(
	path: string,
	init: RequestInit = {},
	customFetch: typeof fetch = fetch
): Promise<T> {
	const method = (init.method ?? 'GET').toUpperCase();
	const headers = new Headers(init.headers);
	if (!['GET', 'HEAD', 'OPTIONS'].includes(method)) {
		const csrf = readCookie(CSRF_COOKIE);
		if (csrf && !headers.has('X-CSRF-Token')) {
			headers.set('X-CSRF-Token', csrf);
		}
	}

	const res = await customFetch(path, {
		...init,
		method,
		headers,
		credentials: 'include'
	});

	if (!res.ok) {
		let detail = `请求失败 (HTTP ${res.status})`;
		let requestId = res.headers.get('x-request-id') ?? '';
		try {
			const body = (await res.json()) as { detail?: string; request_id?: string };
			if (body.detail) detail = body.detail;
			if (body.request_id) requestId = body.request_id;
		} catch {
			// keep fallback message
		}
		throw new ApiError(detail, res.status, requestId);
	}

	return (await res.json()) as T;
}

export function fetchPosts(
	params: { skip?: number; limit?: number; category?: string } = {},
	customFetch: typeof fetch = fetch
): Promise<PostPage> {
	const qs = new URLSearchParams();
	if (params.skip) qs.set('skip', String(params.skip));
	if (params.limit) qs.set('limit', String(params.limit));
	if (params.category) qs.set('category', params.category);
	const suffix = qs.toString() ? `?${qs.toString()}` : '';
	return apiJson<PostPage>(`/api/v1/posts${suffix}`, {}, customFetch);
}

export function fetchPostById(id: number, customFetch: typeof fetch = fetch): Promise<PostPublic> {
	return apiJson<PostPublic>(`/api/v1/posts/${id}`, {}, customFetch);
}

export function fetchAnimeCalendar(customFetch: typeof fetch = fetch): Promise<AnimeWeekday[]> {
	return apiJson<AnimeWeekday[]>('/api/v1/anime/calendar', {}, customFetch);
}
