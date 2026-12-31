import type { components } from '$lib/api/schema';

type Schemas = components['schemas'];
export type Room = Schemas['DrawView'];
export type Stroke = Schemas['DrawStroke'];
export type Action = Schemas['DrawAction'];
export type Setup = Schemas['DrawCreate'];
export type Play = (action: Action) => Promise<boolean>;

export const seats = 12;
export const themes = {
	mixed: '混合题库', school: '校园日常', animals: '动物世界', food: '美食厨房',
	items: '生活百物', actions: '动作挑战', jobs: '职业猜想', idioms: '成语挑战'
} satisfies Record<Setup['theme'], string>;

export type Rules = Schemas['DrawRules'];
export const frequencies = { lively: '活跃', relaxed: '悠闲', off: '仅点名' } satisfies Record<Rules['banter'], string>;
export const palette = ['#25314b','#f04458','#ff8a34','#ffcc36','#18ae83','#4084f5','#895ed9','#ff78b5','#ffffff'];

export function paint(ctx: CanvasRenderingContext2D, stroke: Stroke) {
	ctx.strokeStyle = palette[stroke.color];
	ctx.lineWidth = stroke.size;
	ctx.lineCap = ctx.lineJoin = 'round';
	ctx.beginPath();
	const [x, y] = stroke.points[0];
	ctx.moveTo(x, y);
	for (const [a, b] of stroke.points) ctx.lineTo(a, b);
	ctx.stroke();
}
