import {
	clearReadNotifications,
	fetchNotifications,
	fetchUnreadDmCount,
	fetchUnreadNotificationCount,
	markAllNotificationsRead,
	markNotificationRead,
	type NotificationOut
} from '$lib/api/client';

let unreadCount = $state(0);
let dmUnreadCount = $state(0);
let recent = $state<NotificationOut[]>([]);
let loadingRecent = $state(false);
let loadedRecent = $state(false);
let lastCountFetchAt = 0;

export const notificationsStore = {
	get unreadCount() {
		return unreadCount;
	},
	get dmUnreadCount() {
		return dmUnreadCount;
	},
	get recent() {
		return recent;
	},
	get loadingRecent() {
		return loadingRecent;
	},
	get loadedRecent() {
		return loadedRecent;
	},

	reset() {
		unreadCount = 0;
		dmUnreadCount = 0;
		recent = [];
		loadingRecent = false;
		loadedRecent = false;
		lastCountFetchAt = 0;
	},

	syncFromList(list: NotificationOut[]) {
		unreadCount = list.filter((n) => !n.is_read).length;
		recent = list.slice(0, 8);
		loadedRecent = true;
	},

	async refreshCounts(force = false) {
		const now = Date.now();
		if (!force && now - lastCountFetchAt < 25_000) return;
		lastCountFetchAt = now;
		const [notifRes, dmRes] = await Promise.allSettled([
			fetchUnreadNotificationCount(),
			fetchUnreadDmCount()
		]);
		if (notifRes.status === 'fulfilled') {
			unreadCount = notifRes.value.unread_count;
		}
		if (dmRes.status === 'fulfilled') {
			dmUnreadCount = dmRes.value.unread_count;
		}
	},

	async loadRecent() {
		loadingRecent = true;
		try {
			const list = await fetchNotifications({ limit: 8 });
			recent = list;
			loadedRecent = true;
			void this.refreshCounts(true);
		} catch {
			// keep existing snapshot
		} finally {
			loadingRecent = false;
		}
	},

	async markRead(id: number): Promise<NotificationOut | null> {
		const target = recent.find((n) => n.id === id);
		if (target && !target.is_read) {
			unreadCount = Math.max(0, unreadCount - 1);
			recent = recent.map((n) => (n.id === id ? { ...n, is_read: true } : n));
		}
		try {
			const updated = await markNotificationRead(id);
			recent = recent.map((n) => (n.id === id ? updated : n));
			if (!target) {
				unreadCount = Math.max(0, unreadCount - 1);
			}
			return updated;
		} catch {
			void this.refreshCounts(true);
			return null;
		}
	},

	async markAllRead() {
		await markAllNotificationsRead();
		unreadCount = 0;
		recent = recent.map((n) => ({ ...n, is_read: true }));
	},

	async clearRead() {
		await clearReadNotifications();
		recent = recent.filter((n) => !n.is_read);
	}
};
