<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import { pageLink, pageNumber } from '$lib/pagination';

	let {
		total,
		limit,
		label,
		param = 'page',
		anchor = '',
		keyboard = false,
		accent = '#ff6b93',
		accentDark = '#e03e6d',
		accentSoft = '#fff0f5',
		accentRing = 'rgba(255, 107, 147, 0.24)'
	}: {
		total: number;
		limit: number;
		label: string;
		param?: string;
		anchor?: string;
		keyboard?: boolean;
		accent?: string;
		accentDark?: string;
		accentSoft?: string;
		accentRing?: string;
	} = $props();

	let count = $derived(Math.ceil(total / limit));
	let current = $derived(pageNumber(page.url, param));
	let numbers = $derived.by(() => {
		const start = Math.max(1, Math.min(current - 2, count - 4));
		return Array.from({ length: Math.min(5, count) }, (_, i) => start + i);
	});

	function jump(event: SubmitEvent & { currentTarget: HTMLFormElement }) {
		event.preventDefault();
		const value = Number(new FormData(event.currentTarget).get('target'));
		if (Number.isInteger(value) && value >= 1 && value <= count) {
			void goto(pageLink(page.url, value, param, anchor));
		}
	}

	onMount(() => {
		if (!keyboard) return;
		const onKeyDown = (e: KeyboardEvent) => {
			if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
			const target = e.target as HTMLElement | null;
			if (
				target &&
				(target.tagName === 'INPUT' ||
					target.tagName === 'TEXTAREA' ||
					target.tagName === 'SELECT' ||
					target.isContentEditable)
			) {
				return;
			}
			if (e.key === 'ArrowRight' && current < count) {
				e.preventDefault();
				void goto(pageLink(page.url, current + 1, param, anchor));
			} else if (e.key === 'ArrowLeft' && current > 1) {
				e.preventDefault();
				void goto(pageLink(page.url, current - 1, param, anchor));
			}
		};
		window.addEventListener('keydown', onKeyDown);
		return () => window.removeEventListener('keydown', onKeyDown);
	});
</script>

{#if count > 1}
	<nav
		aria-label={label}
		style="--pg-accent:{accent};--pg-dark:{accentDark};--pg-soft:{accentSoft};--pg-ring:{accentRing}"
		class="amine-surface flex flex-wrap items-center justify-between gap-3 px-4 py-3 text-xs font-semibold text-slate-600"
	>
		<div class="hidden items-center gap-2 text-slate-500 md:flex">
			<span>第 <strong class="text-slate-800">{current}</strong> / {count} 页 · 共 {total} 条</span>
			{#if keyboard}
				<span class="text-[11px] text-slate-400">
					· 快捷键 <kbd class="pg-kbd">←</kbd> <kbd class="pg-kbd">→</kbd>
				</span>
			{/if}
		</div>

		<div class="mx-auto flex flex-wrap items-center justify-center gap-1.5 md:mx-0">
			{#if current > 1}
				<a class="step" href={pageLink(page.url, current - 1, param, anchor)} rel="prev">← 上一页</a>
			{:else}
				<span class="step" aria-disabled="true">← 上一页</span>
			{/if}

			{#if numbers[0] > 1}
				<a class="step hidden sm:inline-flex" href={pageLink(page.url, 1, param, anchor)}>1</a>
				{#if numbers[0] > 2}<span class="hidden px-1 text-slate-400 sm:inline">…</span>{/if}
			{/if}

			{#each numbers as number (number)}
				<a
					class="step hidden sm:inline-flex"
					aria-label="第 {number} 页"
					aria-current={number === current ? 'page' : undefined}
					href={pageLink(page.url, number, param, anchor)}
				>
					{number}
				</a>
			{/each}

			{#if numbers[numbers.length - 1] < count}
				{#if numbers[numbers.length - 1] < count - 1}
					<span class="hidden px-1 text-slate-400 sm:inline">…</span>
				{/if}
				<a class="step hidden sm:inline-flex" href={pageLink(page.url, count, param, anchor)}>
					{count}
				</a>
			{/if}

			{#if current < count}
				<a class="step" href={pageLink(page.url, current + 1, param, anchor)} rel="next">下一页 →</a>
			{:else}
				<span class="step" aria-disabled="true">下一页 →</span>
			{/if}

			{#key current}
				<form
					class="flex items-center gap-1.5 tabular-nums {count <= 7 ? 'sm:hidden' : 'sm:ml-1.5'}"
					onsubmit={jump}
				>
					<input
						type="number"
						inputmode="numeric"
						name="target"
						min="1"
						max={count}
						required
						aria-label="{label}，输入页码"
						value={current}
						class="pg-input w-12 rounded-xl border border-slate-200 bg-white py-1.5 text-center text-slate-700"
					/>
					<span class="text-slate-400">/ {count}</span>
					<button type="submit" class="pg-jump cursor-pointer rounded-xl px-2.5 py-1.5 font-bold">
						跳转
					</button>
				</form>
			{/key}
		</div>
	</nav>
{/if}

<style>
	.step {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		min-width: 2.15rem;
		height: 2.15rem;
		padding: 0 0.65rem;
		text-align: center;
		border-radius: 0.72rem;
		border: 1px solid #e2e8f0;
		background: #ffffff;
		transition:
			border-color 0.16s ease,
			color 0.16s ease,
			background-color 0.16s ease,
			transform 0.16s ease,
			box-shadow 0.16s ease;
	}
	.step[aria-disabled] {
		opacity: 0.45;
		cursor: not-allowed;
	}
	a.step:hover {
		border-color: var(--pg-accent);
		color: var(--pg-dark);
		background: var(--pg-soft);
		transform: translateY(-1px);
	}
	.step[aria-current] {
		color: #ffffff;
		background: var(--pg-accent);
		border-color: var(--pg-accent);
		box-shadow: 0 4px 12px var(--pg-ring);
	}
	.pg-jump {
		background: var(--pg-soft);
		color: var(--pg-dark);
		border: 1px solid var(--pg-ring);
		transition: filter 0.15s ease;
	}
	.pg-jump:hover {
		filter: brightness(0.96);
	}
	.pg-input {
		appearance: textfield;
		outline: none;
	}
	.pg-input:focus {
		border-color: var(--pg-accent);
		box-shadow: 0 0 0 3px var(--pg-ring);
	}
	.pg-input::-webkit-inner-spin-button {
		appearance: none;
	}
	.pg-kbd {
		display: inline-block;
		padding: 0 5px;
		border-radius: 5px;
		background: #f1f5f9;
		border: 1px solid #cbd5e1;
		font-size: 10px;
		font-family: inherit;
		color: #475569;
	}
</style>
