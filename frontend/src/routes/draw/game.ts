import type { components } from '$lib/api/schema';

type Schemas = components['schemas'];
export type Room = Schemas['DrawView'];
export type Stroke = Schemas['DrawStroke'];
export type Action = Schemas['DrawAction'];
export type Setup = Schemas['DrawCreate'];
export type Play = (action: Action) => Promise<boolean>;

export const themes = { school: '校园日常', animals: '动物世界' };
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
