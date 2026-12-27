import type { NotificationOut } from '$lib/api/client';

export type NotificationCategory = 'all' | 'unread' | 'reply' | 'like' | 'social';

export interface NotificationVisual {
	icon: string;
	label: string;
	action: string;
	badgeClass: string;
}

const META_MAP: Record<string, NotificationVisual> = {
	REPLY: {
		icon: '💬',
		label: '回复',
		action: '回复了你',
		badgeClass: 'bg-sky-50 text-sky-700 ring-sky-200/70'
	},
	LIKE: {
		icon: '♥',
		label: '点赞',
		action: '赞了你',
		badgeClass: 'bg-rose-50 text-rose-600 ring-rose-200/70'
	},
	FOLLOW: {
		icon: '✨',
		label: '关注',
		action: '关注了你',
		badgeClass: 'bg-violet-50 text-violet-700 ring-violet-200/70'
	},
	MENTION: {
		icon: '@',
		label: '提及',
		action: '提到了你',
		badgeClass: 'bg-amber-50 text-amber-700 ring-amber-200/70'
	},
	SYSTEM: {
		icon: '📢',
		label: '动态',
		action: '社区动态',
		badgeClass: 'bg-pink-50 text-[#F04E7C] ring-[#FF6B93]/25'
	}
};

export function getNotificationVisual(type: string): NotificationVisual {
	const key = (type || 'SYSTEM').toUpperCase();
	return (
		META_MAP[key] ?? {
			icon: '🔔',
			label: '通知',
			action: '新通知',
			badgeClass: 'bg-slate-100 text-slate-600 ring-slate-200/70'
		}
	);
}

export function notificationHref(n: NotificationOut): string {
	if (n.post_id) return `/post/${n.post_id}`;
	if (n.sender_id) return `/user/${n.sender_id}`;
	return '/notifications';
}

export function matchesNotificationFilter(
	n: NotificationOut,
	filter: NotificationCategory
): boolean {
	const t = (n.type || '').toUpperCase();
	if (filter === 'all') return true;
	if (filter === 'unread') return !n.is_read;
	if (filter === 'reply') return t === 'REPLY' || t === 'MENTION';
	if (filter === 'like') return t === 'LIKE';
	return t === 'FOLLOW' || t === 'SYSTEM' || (t !== 'REPLY' && t !== 'MENTION' && t !== 'LIKE');
}
