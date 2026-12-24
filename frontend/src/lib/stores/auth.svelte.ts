import { ApiError, fetchCurrentUser, logoutSession, type UserMe } from '$lib/api/client';

function hasSessionCookie(): boolean {
	if (typeof document === 'undefined') return false;
	return document.cookie.split('; ').some((c) => c.startsWith('aw_csrf_token='));
}

class AuthStore {
	user = $state<UserMe | null>(null);
	initialized = $state(false);
	loading = $state(false);
	unavailable = $state(false);
	private version = 0;

	async init(): Promise<void> {
		if (this.initialized || this.loading) return;
		// Skip unnecessary unauthenticated 401 probe when no browser session cookie exists
		if (!hasSessionCookie()) {
			this.setUser(null);
			return;
		}
		const version = ++this.version;
		this.loading = true;
		try {
			const user = await fetchCurrentUser();
			if (version === this.version) this.setUser(user);
		} catch (err) {
			if (version !== this.version) return;
			if (err instanceof ApiError && err.status === 401) {
				this.setUser(null);
			} else {
				this.unavailable = true;
			}
		} finally {
			if (version === this.version) this.loading = false;
		}
	}

	setUser(user: UserMe | null): void {
		this.version++;
		this.loading = false;
		this.unavailable = false;
		this.user = user;
		this.initialized = true;
	}

	async logout(): Promise<void> {
		await logoutSession();
		this.setUser(null);
	}
}

export const auth = new AuthStore();
