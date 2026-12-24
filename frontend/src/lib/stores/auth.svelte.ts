import {
	ApiError,
	fetchCurrentUser,
	logoutSession,
	type UserMe
} from '$lib/api/client';

class AuthStore {
	user = $state<UserMe | null>(null);
	initialized = $state(false);
	loading = $state(false);

	async init(): Promise<void> {
		if (this.initialized || this.loading) return;
		this.loading = true;
		try {
			this.user = await fetchCurrentUser();
		} catch (err) {
			// Only clear auth on genuine 401; transient 5xx/network errors stay non-destructive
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
