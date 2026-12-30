<script lang="ts">
	import { paint, palette, type Play, type Room, type Stroke } from './game';

	let { room, enabled, play }: { room: Room; enabled: boolean; play: Play } = $props();
	let canvas: HTMLCanvasElement;
	let size = $state(6);
	let color = $state(0);
	let drawing = $state<Stroke | null>(null);
	let pending = $state<Stroke[]>([]);
	let owner = -1;
	const names = ['墨黑','红色','橙色','黄色','绿色','蓝色','紫色','粉色','橡皮擦'];

	$effect(() => {
		const ctx = canvas.getContext('2d');
		if (!ctx) return;
		ctx.setTransform(2, 0, 0, 2, 0, 0);
		ctx.fillStyle = '#fff';
		ctx.fillRect(0, 0, 640, 400);
		for (const stroke of room.strokes) paint(ctx, stroke);
		if (enabled) {
			for (const stroke of pending) paint(ctx, stroke);
			if (drawing) paint(ctx, drawing);
		}
	});

	function point(event: PointerEvent) {
		const rect = canvas.getBoundingClientRect();
		return [
			Math.max(0, Math.min(640, Math.round((event.clientX - rect.left) * 640 / rect.width))),
			Math.max(0, Math.min(400, Math.round((event.clientY - rect.top) * 400 / rect.height)))
		];
	}

	function begin(e: PointerEvent) {
		if (!enabled || e.button !== 0 || drawing || pending.length >= 20) return;
		owner = e.pointerId;
		canvas.setPointerCapture(owner);
		drawing = { color, size: color === 8 ? 26 : size, points: [point(e)] };
	}

	function move(e: PointerEvent) {
		if (!drawing || owner !== e.pointerId || !enabled) return;
		const p = point(e);
		const prev = drawing.points.at(-1)!;
		if (prev[0] === p[0] && prev[1] === p[1]) return;
		if (drawing.points.length >= 400) {
			drawing.points = drawing.points.filter((_, i) => i % 2 === 0);
		}
		drawing.points.push(p);
	}

	async function finish(e: PointerEvent) {
		if (!drawing || owner !== e.pointerId) return;
		if (e.type === 'pointerup') move(e);
		const stroke = drawing;
		drawing = null;
		if (!enabled) return;
		pending.push(stroke);
		if (pending.length > 1) return;
		const turn = room.turn;
		while (pending.length && enabled && room.turn === turn) {
			await play({ type: 'stroke', stroke: pending[0], turn });
			pending.shift();
		}
	}
</script>

<div class="overflow-hidden rounded-2xl border border-slate-200 bg-white">
	<canvas bind:this={canvas} width="1280" height="800" class={['block h-auto w-full', {editable: enabled}]}
		aria-label={enabled ? '你的画布，可用鼠标或触屏作画' : '本轮画布'}
		onpointerdown={begin} onpointermove={move} onpointerup={finish} onpointercancel={finish} onlostpointercapture={finish}></canvas>
	{#if enabled}
		<div class="flex flex-wrap items-center justify-between gap-3 border-t border-slate-100 bg-slate-50/70 p-3">
			<div class="flex flex-wrap items-center gap-2">
				{#each palette as ink, i}
					<button class="ink" style:background={ink} aria-label={names[i]} title={names[i]} aria-pressed={color === i} onclick={() => color = i}>
						{#if i === 8}
							<svg viewBox="0 0 20 20" class="h-4 w-4" stroke="currentColor" stroke-width="1.6" fill="none" aria-hidden="true"><path d="M3 12 12 3l6 6-8 8H8Zm4-4 6 6m-4 3h9"/></svg>
						{/if}
					</button>
				{/each}
			</div>
			<div class="flex items-center gap-1">
				{#each [3,6,12] as width}
					<button class="tool" aria-label={'笔宽 ' + width} aria-pressed={size === width && color !== 8} onclick={() => {size = width; if (color === 8) color = 0;}}>
						<span class="rounded-full bg-current" style:height={width + 'px'} style:width={width + 'px'}></span>
					</button>
				{/each}
				<button class="tool" disabled={!room.strokes.length || !!pending.length} onclick={() => play({type:'undo', turn: room.turn})}>撤销</button>
				<button class="tool" disabled={!room.strokes.length || !!pending.length} onclick={() => play({type:'clear', turn: room.turn})}>清空</button>
			</div>
		</div>
	{/if}
</div>

<style>
	.editable { cursor: crosshair; touch-action: none; user-select: none; }
	button { display: grid; place-items: center; font-size: .8rem; font-weight: 600; color: #475569; }
	.ink { width: 1.55rem; height: 1.55rem; border-radius: 50%; box-shadow: 0 0 0 1px #19223512; }
	.ink[aria-pressed='true'] { box-shadow: 0 0 0 2px white, 0 0 0 4px #535c77; }
	.tool { height: 2rem; min-width: 2rem; padding: 0 .5rem; border-radius: .55rem; }
	.tool[aria-pressed='true'], .tool:hover { background: #ebe6ff; color: #6741c7; }
</style>
