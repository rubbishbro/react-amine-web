<script lang="ts">
	import { onMount } from 'svelte';
	import { apiJson } from '$lib/api/client';
	import type { components } from '$lib/api/schema';
	import { paint, type Room, type Stroke } from './game';

	let {room, close}: {room: Room; close: () => void} = $props();
	let dialog: HTMLDialogElement;
	let canvas = $state<HTMLCanvasElement>();
	let round = $state(1);
	let replay = $state.raw<components['schemas']['DrawReplay'] | null>(null);
	let error = $state('');
	let position = $state(0);
	let speed = $state(2);
	let playing = $state(false);
	let duration = $derived(Math.max(1000, replay?.duration_ms ?? 0));
	let count = $derived.by(() => {
		if (!replay) return 0;
		const next = replay.frames.findIndex(frame => frame.at_ms > position);
		return next < 0 ? replay.frames.length : next;
	});

	onMount(() => dialog.showModal());

	$effect(() => {
		const abort = new AbortController();
		const path = '/api/v1/draw/rooms/' + room.code + '/replay/' + round;
		playing = false;
		replay = null;
		error = '';
		apiJson<components['schemas']['DrawReplay']>(path, {signal:abort.signal, cache:'no-store'})
			.then((data) => {
				if (abort.signal.aborted) return;
				replay = data;
				position = Math.max(0, (data.frames[0]?.at_ms ?? 0) - 600);
				playing = true;
			}).catch(() => {
				if (!abort.signal.aborted) error = '回放暂时不可用，可能已经开始下一场。';
			});
		return () => abort.abort();
	});

	$effect(() => {
		if (!playing) return;
		let last = performance.now();
		const timer = setInterval(() => {
			const now = performance.now();
			position = Math.min(duration, position + (now - last) * speed);
			last = now;
			if (position >= duration) playing = false;
		}, 40);
		return () => clearInterval(timer);
	});

	$effect(() => {
		const ctx = canvas?.getContext('2d');
		if (!replay || !ctx) return;
		const lines: Stroke[] = [];
		for (let i = 0; i < count; i++) {
			const edit = replay.frames[i].edit;
			if (edit.type === 'stroke') lines.push(edit.stroke);
			else if (edit.type === 'undo') lines.pop();
			else lines.length = 0;
		}
		ctx.setTransform(2,0,0,2,0,0);
		ctx.fillStyle = '#fff';
		ctx.fillRect(0,0,640,400);
		for (const line of lines) paint(ctx, line);
	});

	function toggle() {
		if (position >= duration) position = 0;
		playing = !playing;
	}
</script>

<dialog bind:this={dialog} onclose={close} class="m-auto max-h-[92dvh] w-[min(92vw,760px)] rounded-3xl bg-white p-4 text-slate-800 shadow-xl backdrop:bg-slate-900/50 sm:p-6" aria-label="全场回放">
	<div class="mb-4 flex flex-wrap items-center gap-3">
		<h2 class="text-lg font-extrabold">全场回放</h2>
		<select aria-label="选择回放轮次" bind:value={round} class="amine-input rounded-lg px-2 py-1 text-sm">
			{#each Array(room.round) as _, i}<option value={i+1}>第 {i+1} 轮</option>{/each}
		</select>
		<button class="ml-auto text-sm text-slate-600" onclick={() => dialog.close()}>关闭回放</button>
	</div>
	{#if replay}
		<p class="mb-2 break-all text-sm font-semibold text-violet-700">第 {replay.cycle} 局 · {replay.drawer} · {replay.answer ? '画的是「' + replay.answer + '」' : '本轮跳过'}</p>
		<canvas bind:this={canvas} width="1280" height="800" class="block h-auto w-full rounded-xl border border-slate-200" aria-label="回放画布"></canvas>
		<input aria-label="回放进度" type="range" min="0" max={duration} step="1" bind:value={position} oninput={() => playing = false} class="my-3 w-full accent-violet-600" />
		<div class="flex flex-wrap items-center gap-3 text-sm">
			<button class="rounded-xl bg-violet-600 px-4 py-2 font-bold text-white" onclick={toggle}>{playing ? '暂停' : position >= duration ? '重播' : '播放'}</button>
			<span class="tabular-nums text-slate-500">{(position/1000).toFixed(1)} / {(duration/1000).toFixed(1)} 秒</span>
			<select aria-label="播放速度" bind:value={speed} class="amine-input ml-auto rounded-lg px-2 py-1">
				{#each [1,2,4] as n}<option value={n}>{n} 倍速</option>{/each}
			</select>
		</div>
		<div class="mt-3 min-h-9 max-h-28 overflow-y-auto rounded-xl bg-slate-50 p-2 text-sm">
			{#each replay.events.filter(e => e.at_ms <= position).reverse() as event}
				<p class="break-all {event.correct ? 'text-emerald-600' : 'text-slate-600'}">{(event.at_ms/1000).toFixed(1)}s　<b>{event.name}</b>　{event.text}</p>
			{:else}
				<p class="text-slate-500">{replay.frames.length ? '等待猜词…' : '本轮没有笔画'}</p>
			{/each}
		</div>
	{:else}
		<p class="p-6 text-center text-sm text-slate-500">{error || '正在加载回放…'}</p>
	{/if}
</dialog>
