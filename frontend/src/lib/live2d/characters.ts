export type TouhouCharacterId = 'reimu' | 'marisa' | 'flandre';

export type MascotMood =
	| 'normal'
	| 'happy'
	| 'angry'
	| 'shy'
	| 'sad'
	| 'surprised'
	| 'smug'
	| 'sleep';

export interface TouhouCharacterMeta {
	id: TouhouCharacterId;
	name: string;
	shortName: string;
	title: string;
	modelUrl: string;
	accent: string;
	greeting: string;
	headTapLines: { text: string; mood: MascotMood }[];
	bodyTapLines: { text: string; mood: MascotMood }[];
}

export const MOOD_TO_EXPRESSION: Record<MascotMood, string> = {
	normal: '01_平常_Normal',
	happy: '02_微笑_Happy',
	angry: '03_愤怒_Angry',
	shy: '04_害羞_Shy',
	sad: '05_哭泣_Sad',
	surprised: '06_狂气_Surprised',
	smug: '07_坏笑_Smug',
	sleep: '08_闭目_Sleep'
};

export const MOOD_LABEL: Record<MascotMood, string> = {
	normal: '平常',
	happy: '开心',
	angry: '生气',
	shy: '害羞',
	sad: '低落',
	surprised: '惊讶',
	smug: '得意',
	sleep: '困倦'
};

export const TOUHOU_CHARACTERS: TouhouCharacterMeta[] = [
	{
		id: 'reimu',
		name: '博丽灵梦',
		shortName: '灵梦',
		title: '博丽神社的巫女',
		modelUrl: '/live2d/reimu/Reimu.model3.json',
		accent: '#e11d48',
		greeting: '你好呀～我是博丽灵梦。来 E=mc² 动漫社喝杯茶，顺便逛逛新番和帖子吧！',
		headTapLines: [
			{ text: '干嘛突然摸头啦……发型会乱的！', mood: 'shy' },
			{ text: '哼哼，顺手往赛钱箱投点香火钱就原谅你～', mood: 'smug' },
			{ text: '嗯？找我有什么事吗？', mood: 'happy' }
		],
		bodyTapLines: [
			{ text: '喂喂，别乱戳巫女服呀！', mood: 'angry' },
			{ text: '今天社区挺热闹的，去看看新番表吧～', mood: 'happy' }
		]
	},
	{
		id: 'marisa',
		name: '雾雨魔理沙',
		shortName: '魔理沙',
		title: '普通的魔法使',
		modelUrl: '/live2d/marisa/Marisa.model3.json',
		accent: '#d97706',
		greeting: '哟！我是雾雨魔理沙 DA☆ZE！想看本季新番还是发帖整活，尽管问我！',
		headTapLines: [
			{ text: '嘿！可别把我最宝贝的魔女帽弄掉了 DA☆ZE！', mood: 'surprised' },
			{ text: '哈哈，摸头可换不来免费魔法书哦～', mood: 'smug' },
			{ text: '喂、喂！突然摸头会不好意思的啦！', mood: 'shy' }
		],
		bodyTapLines: [
			{ text: '准备好看一发极限火花了吗？开玩笑的～', mood: 'smug' },
			{ text: '有好帖子记得借我看看，咳，是分享给大家！', mood: 'happy' }
		]
	},
	{
		id: 'flandre',
		name: '芙兰朵露',
		shortName: '芙兰',
		title: '红魔馆的二小姐',
		modelUrl: '/live2d/flandre/Flandre.model3.json',
		accent: '#db2777',
		greeting: '你好呀～我是芙兰朵露！终于有人来 E=mc² 陪芙兰一起玩啦～',
		headTapLines: [
			{ text: '诶嘿嘿～摸头好舒服，再多陪芙兰玩一会儿嘛！', mood: 'shy' },
			{ text: '要和芙兰一起玩弹幕游戏吗～？', mood: 'happy' },
			{ text: '哇！突然戳帽子会吓一跳的哦！', mood: 'surprised' }
		],
		bodyTapLines: [
			{ text: '哼～乱碰可是会被芙兰记住的哦！', mood: 'angry' },
			{ text: '去看看社区里大家发的新帖子吧，好好玩～', mood: 'happy' }
		]
	}
];

export function getCharacterMeta(id: string): TouhouCharacterMeta {
	return TOUHOU_CHARACTERS.find((c) => c.id === id) ?? TOUHOU_CHARACTERS[0];
}

export function normalizeMood(raw: string | null | undefined): MascotMood {
	const v = (raw ?? '').trim().toLowerCase();
	if (v in MOOD_TO_EXPRESSION) return v as MascotMood;
	return 'normal';
}
