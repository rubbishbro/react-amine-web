const CSRF_COOKIE = 'aw_csrf_token';
const REFRESH_LOCK_KEY = 'aw-refresh-lock';
const REFRESH_LOCK_TTL = 8000;
let refreshPromise: Promise<void> | null = null;

function readCookie(name: string): string {
	if (typeof document === 'undefined') return '';
	const prefix = `${encodeURIComponent(name)}=`;
	const hit = document.cookie.split('; ').find((v) => v.startsWith(prefix));
	return hit ? decodeURIComponent(hit.slice(prefix.length)) : '';
}

function takeRefreshLock(): boolean {
	if (typeof window === 'undefined') return true;
	try {
		const now = Date.now();
		const raw = localStorage.getItem(REFRESH_LOCK_KEY);
		if (raw && now - Number(raw) < REFRESH_LOCK_TTL) return false;
		localStorage.setItem(REFRESH_LOCK_KEY, String(now));
		return true;
	} catch {
		return true;
	}
}

function releaseRefreshLock(): void {
	try {
		localStorage.removeItem(REFRESH_LOCK_KEY);
	} catch {
		// ignore
	}
}

function waitRefreshLockGone(): Promise<void> {
	return new Promise((resolve) => {
		const started = Date.now();
		const tick = () => {
			let free = true;
			try {
				const raw = localStorage.getItem(REFRESH_LOCK_KEY);
				free = !raw || Date.now() - Number(raw) >= REFRESH_LOCK_TTL;
			} catch {
				free = true;
			}
			if (free || Date.now() - started >= REFRESH_LOCK_TTL) {
				resolve();
				return;
			}
			setTimeout(tick, 120);
		};
		tick();
	});
}

export class ApiError extends Error {
	status: number;
	requestId: string;
	retryAfter: number;

	constructor(message: string, status: number, requestId = '', retryAfter = 0) {
		super(message);
		this.name = 'ApiError';
		this.status = status;
		this.requestId = requestId;
		this.retryAfter = retryAfter;
	}
}

async function doRefresh(customFetch: typeof fetch, originalCsrf: string): Promise<void> {
	if (refreshPromise) return refreshPromise;

	const rotate = async () => {
		const csrf = readCookie(CSRF_COOKIE);
		if (csrf !== originalCsrf) return;
		const headers = new Headers();
		if (csrf) headers.set('X-CSRF-Token', csrf);
		const res = await customFetch('/api/v1/auth/refresh', {
			method: 'POST',
			headers,
			credentials: 'include'
		});
		if (res.status === 401) throw new ApiError('登录状态已过期，请重新登录', 401);
		if (!res.ok) throw new ApiError('暂时无法刷新登录状态，请稍后重试', res.status);
	};

	const run = async () => {
		if (typeof navigator !== 'undefined' && navigator.locks) {
			return navigator.locks.request(REFRESH_LOCK_KEY, rotate);
		}
		if (!takeRefreshLock()) {
			await waitRefreshLockGone();
			if (!takeRefreshLock()) throw new ApiError('登录状态正在刷新，请稍后重试', 503);
		}
		try {
			await rotate();
		} finally {
			releaseRefreshLock();
		}
	};

	refreshPromise = run().finally(() => {
		refreshPromise = null;
	});
	return refreshPromise;
}

export async function apiJson<T>(
	path: string,
	init: RequestInit = {},
	customFetch: typeof fetch = fetch,
	retryAuth = true
): Promise<T> {
	const method = (init.method ?? 'GET').toUpperCase();

	const execute = () => {
		const headers = new Headers(init.headers);
		if (!['GET', 'HEAD', 'OPTIONS'].includes(method)) {
			const csrf = readCookie(CSRF_COOKIE);
			if (csrf && !headers.has('X-CSRF-Token')) {
				headers.set('X-CSRF-Token', csrf);
			}
			if (init.body && !headers.has('Content-Type') && !(init.body instanceof FormData)) {
				headers.set('Content-Type', 'application/json');
			}
		}
		return customFetch(path, {
			...init,
			method,
			headers,
			credentials: 'include'
		});
	};

	const originalCsrf = readCookie(CSRF_COOKIE);
	let res = await execute();
	const isAuthRoute = /\/api\/v1\/auth\/(?:login|refresh|register-email|password-reset)$/.test(
		path
	);
	if (res.status === 401 && retryAuth && !isAuthRoute) {
		try {
			await doRefresh(customFetch, originalCsrf);
		} catch (err) {
			if (typeof window !== 'undefined' && err instanceof ApiError && err.status === 401) {
				window.dispatchEvent(new CustomEvent('aw:session-expired'));
			}
			throw err;
		}
		res = await execute();
	}

	if (!res.ok) {
		let detail = `请求失败 (HTTP ${res.status})`;
		let requestId = res.headers.get('x-request-id') ?? '';
		const retryAfter = Number(res.headers.get('retry-after') ?? '0') || 0;
		try {
			const body = (await res.json()) as { detail?: string; request_id?: string };
			if (body.detail) detail = body.detail;
			if (body.request_id) requestId = body.request_id;
		} catch {
			// keep fallback message
		}
		throw new ApiError(detail, res.status, requestId, retryAfter);
	}

	return (await res.json()) as T;
}
