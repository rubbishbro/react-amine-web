export interface CategoryMeta {
	key: string;
	label: string;
	bg: string;
	text: string;
}

export const CATEGORIES: CategoryMeta[] = [
	{ key: '季度新番', label: '季度新番', bg: '#FF99C8', text: '#ffffff' },
	{ key: '论坛闲聊', label: '论坛闲聊', bg: '#FCF6BD', text: '#6b5b00' },
	{ key: '同人/杂谈', label: '同人/杂谈', bg: '#FF85A1', text: '#ffffff' },
	{ key: '社团活动', label: '社团活动', bg: '#A9DEF9', text: '#1d4f6e' },
	{ key: '音游区', label: '音游区', bg: '#6dd394', text: '#ffffff' },
	{ key: '前沿技术', label: '前沿技术', bg: '#E4C1F9', text: '#4e276b' },
	{ key: '网络资源', label: '网络资源', bg: '#4CC9F0', text: '#ffffff' },
	{ key: '网站开发', label: '网站开发', bg: '#FFD6A5', text: '#73440d' }
];

const colorMap = new Map(CATEGORIES.map((c) => [c.key, c]));

export function getCategoryStyle(category: string | null | undefined): { bg: string; text: string } {
	if (!category) return { bg: '#e2e8f0', text: '#475569' };
	const hit = colorMap.get(category);
	return hit ? { bg: hit.bg, text: hit.text } : { bg: '#9a9d9e', text: '#ffffff' };
}
