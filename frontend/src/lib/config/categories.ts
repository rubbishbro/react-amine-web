export type BoardPattern = 'dots' | 'grid' | 'waves' | 'film' | 'code';

export interface CategoryMeta {
	key: string;
	label: string;
	icon: string;
	slogan: string;
	bg: string;
	text: string;
	accent: string;
	dark: string;
	soft: string;
	ring: string;
	grad: string;
	shadow: string;
	pattern: BoardPattern;
}

export const ALL_BOARD: CategoryMeta = {
	key: '',
	label: '全部大厅',
	icon: '✦',
	slogan: '社团最新讨论与精选主题',
	bg: '#FF6B93',
	text: '#ffffff',
	accent: '#ff6b93',
	dark: '#e03e6d',
	soft: '#fff0f5',
	ring: 'rgba(255, 107, 147, 0.24)',
	grad: 'linear-gradient(125deg, #f45d8b 0%, #7c6cf0 54%, #299be6 100%)',
	shadow: 'rgba(124, 108, 240, 0.24)',
	pattern: 'dots'
};

export const CATEGORIES: CategoryMeta[] = [
	{
		key: '季度新番',
		label: '季度新番',
		icon: '📺',
		slogan: '新番讨论、观后感与安利推荐',
		bg: '#FF99C8',
		text: '#ffffff',
		accent: '#f43f5e',
		dark: '#be123c',
		soft: '#fff1f2',
		ring: 'rgba(244, 63, 94, 0.24)',
		grad: 'linear-gradient(125deg, #fb7185 0%, #f43f5e 50%, #e11d48 100%)',
		shadow: 'rgba(244, 63, 94, 0.25)',
		pattern: 'film'
	},
	{
		key: '论坛闲聊',
		label: '论坛闲聊',
		icon: '☕',
		slogan: '校园日常、茶话闲聊与随手分享',
		bg: '#FCF6BD',
		text: '#6b5b00',
		accent: '#f59e0b',
		dark: '#b45309',
		soft: '#fffbeb',
		ring: 'rgba(245, 158, 11, 0.26)',
		grad: 'linear-gradient(125deg, #f59e0b 0%, #f97316 55%, #fb7185 100%)',
		shadow: 'rgba(245, 158, 11, 0.24)',
		pattern: 'dots'
	},
	{
		key: '同人/杂谈',
		label: '同人/杂谈',
		icon: '🎨',
		slogan: '插画、文稿、剪辑与作品杂谈',
		bg: '#FF85A1',
		text: '#ffffff',
		accent: '#ec4899',
		dark: '#be185d',
		soft: '#fdf2f8',
		ring: 'rgba(236, 72, 153, 0.24)',
		grad: 'linear-gradient(125deg, #ec4899 0%, #a855f7 55%, #6366f1 100%)',
		shadow: 'rgba(168, 85, 247, 0.25)',
		pattern: 'waves'
	},
	{
		key: '社团活动',
		label: '社团活动',
		icon: '🎪',
		slogan: '活动通知、线下聚会与精彩返图',
		bg: '#A9DEF9',
		text: '#1d4f6e',
		accent: '#0ea5e9',
		dark: '#0369a1',
		soft: '#f0f9ff',
		ring: 'rgba(14, 165, 233, 0.25)',
		grad: 'linear-gradient(125deg, #38bdf8 0%, #0ea5e9 50%, #14b8a6 100%)',
		shadow: 'rgba(14, 165, 233, 0.25)',
		pattern: 'dots'
	},
	{
		key: '音游区',
		label: '音游区',
		icon: '🎵',
		slogan: '音游日常、曲目推荐与成绩分享',
		bg: '#6dd394',
		text: '#ffffff',
		accent: '#10b981',
		dark: '#047857',
		soft: '#ecfdf5',
		ring: 'rgba(16, 185, 129, 0.26)',
		grad: 'linear-gradient(125deg, #10b981 0%, #06b6d4 55%, #3b82f6 100%)',
		shadow: 'rgba(16, 185, 129, 0.25)',
		pattern: 'waves'
	},
	{
		key: '前沿技术',
		label: '前沿技术',
		icon: '⚡',
		slogan: '科技动态、软件工具与技术交流',
		bg: '#E4C1F9',
		text: '#4e276b',
		accent: '#8b5cf6',
		dark: '#6d28d9',
		soft: '#f5f3ff',
		ring: 'rgba(139, 92, 246, 0.26)',
		grad: 'linear-gradient(125deg, #7c3aed 0%, #4f46e5 55%, #0284c7 100%)',
		shadow: 'rgba(124, 58, 237, 0.26)',
		pattern: 'grid'
	},
	{
		key: '网络资源',
		label: '网络资源',
		icon: '📦',
		slogan: '实用工具、学习资料与好物分享',
		bg: '#4CC9F0',
		text: '#ffffff',
		accent: '#06b6d4',
		dark: '#0e7490',
		soft: '#ecfeff',
		ring: 'rgba(6, 182, 212, 0.25)',
		grad: 'linear-gradient(125deg, #06b6d4 0%, #2563eb 100%)',
		shadow: 'rgba(6, 182, 212, 0.25)',
		pattern: 'grid'
	},
	{
		key: '网站开发',
		label: '网站开发',
		icon: '🛠️',
		slogan: '小站更新记录、建议反馈与开发交流',
		bg: '#FFD6A5',
		text: '#73440d',
		accent: '#ea580c',
		dark: '#c2410c',
		soft: '#fff7ed',
		ring: 'rgba(234, 88, 12, 0.25)',
		grad: 'linear-gradient(125deg, #f97316 0%, #ea580c 45%, #334155 100%)',
		shadow: 'rgba(234, 88, 12, 0.24)',
		pattern: 'code'
	}
];

const categoryMap = new Map(CATEGORIES.map((c) => [c.key, c]));

export function getBoardMeta(category: string | null | undefined): CategoryMeta {
	if (!category) return ALL_BOARD;
	return categoryMap.get(category) ?? ALL_BOARD;
}

export function getCategoryStyle(category: string | null | undefined): { bg: string; text: string } {
	if (!category) return { bg: '#e2e8f0', text: '#475569' };
	const hit = categoryMap.get(category);
	return hit ? { bg: hit.bg, text: hit.text } : { bg: '#9a9d9e', text: '#ffffff' };
}
