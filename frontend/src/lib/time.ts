/**
 * Parse backend NaiveDateTime strings (stored in UTC without trailing 'Z') safely.
 */
export function parseServerDate(iso: string | null | undefined): Date | null {
	if (!iso) return null;
	const trimmed = iso.trim();
	if (!trimmed) return null;
	const normalized =
		/[zZ]$|[+-]\d{2}:?\d{2}$/.test(trimmed) ? trimmed : `${trimmed.replace(' ', 'T')}Z`;
	const d = new Date(normalized);
	return Number.isNaN(d.getTime()) ? null : d;
}

export function formatExactTime(iso: string | null | undefined): string {
	const d = parseServerDate(iso);
	if (!d) return iso ? iso.slice(0, 16).replace('T', ' ') : '';
	const pad = (n: number) => String(n).padStart(2, '0');
	return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function formatRelativeTime(iso: string | null | undefined): string {
	const d = parseServerDate(iso);
	if (!d) return iso ? iso.slice(0, 10) : '';
	const diffSec = Math.floor((Date.now() - d.getTime()) / 1000);
	if (diffSec < 60) return '刚刚';
	const diffMin = Math.floor(diffSec / 60);
	if (diffMin < 60) return `${diffMin} 分钟前`;
	const diffHour = Math.floor(diffMin / 60);
	if (diffHour < 24) return `${diffHour} 小时前`;
	const diffDay = Math.floor(diffHour / 24);
	if (diffDay === 1) return '昨天';
	if (diffDay < 30) return `${diffDay} 天前`;

	const now = new Date();
	const pad = (n: number) => String(n).padStart(2, '0');
	if (d.getFullYear() === now.getFullYear()) {
		return `${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
	}
	return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function formatChatClock(iso: string | null | undefined): string {
	const d = parseServerDate(iso);
	if (!d) return '';
	const pad = (n: number) => String(n).padStart(2, '0');
	return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function formatChatDivider(iso: string | null | undefined): string {
	const d = parseServerDate(iso);
	if (!d) return '';
	const now = new Date();
	const pad = (n: number) => String(n).padStart(2, '0');
	const hm = `${pad(d.getHours())}:${pad(d.getMinutes())}`;

	const todayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
	const msgDayStart = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
	const dayDiff = Math.round((todayStart - msgDayStart) / 86_400_000);

	if (dayDiff === 0) return `今天 ${hm}`;
	if (dayDiff === 1) return `昨天 ${hm}`;
	if (d.getFullYear() === now.getFullYear()) {
		return `${d.getMonth() + 1}月${d.getDate()}日 ${hm}`;
	}
	return `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日 ${hm}`;
}
