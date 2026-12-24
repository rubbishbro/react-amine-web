import { ApiError, fetchCurrentUser, logoutSession, type UserMe } from '$lib/api/client';

function hasSessionCookie(): boolean {
	if (typeof document === 'undefined') return false;
	return document.cookie.split('; ').some((c) => c.startsWith('aw_csrf_token='));
}

class AuthStore {
	user = $state<UserMe | null>(null);
	initialized = $state(false);
	loading = $state(false);

	async init(): Promise<void> {
		if (this.initialized || this.loading) return;
		// Skip unnecessary unauthenticated 401 probe when no browser session cookie exists
		if (!hasSessionCookie()) {
			this.user = null;
			this.initialized = true;
			return;
		}
		this.loading = true;
		try {
			this.user = await fetchCurrentUser();
		} catch (err) {
			if (err instanceof ApiError && err.status === 401) {
				this.user = null;
			}
		} finally {
			this.loading = false;
			this.initialized = true;
		}
	}

	setUser(user: UserMe | null): void {
		this.user = user;
		this.initialized = true;
	}

	async logout(): Promise<void> {
		try {
			await logoutSession();
		} finally {
			this.user = null;
		}
	}
}

export const auth = new AuthStore();
