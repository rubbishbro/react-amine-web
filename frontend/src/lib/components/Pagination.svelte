<script lang="ts">
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import { pageLink, pageNumber } from '$lib/pagination';

	let { total, limit, label, param = 'page', anchor = '' }: {
		total: number;
		limit: number;
		label: string;
		param?: string;
		anchor?: string;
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
</script>

{#if count > 1}
	<nav aria-label={label} class="flex flex-wrap items-center justify-center gap-1.5 pt-2 text-xs font-semibold text-slate-600">
		{#if current > 1}
			<a class="step" href={pageLink(page.url, current - 1, param, anchor)} rel="prev">上一页</a>
		{:else}
			<span class="step" aria-disabled="true">上一页</span>
		{/if}
		{#if numbers[0] > 1}
			<a class="step hidden sm:inline-flex" href={pageLink(page.url, 1, param, anchor)}>1</a>
			{#if numbers[0] > 2}<span class="hidden sm:inline">…</span>{/if}
		{/if}
		{#each numbers as number (number)}
			<a class="step hidden sm:inline-flex" aria-label="第 {number} 页"
				aria-current={number === current ? 'page' : undefined}
				href={pageLink(page.url, number, param, anchor)}>{number}</a>
		{/each}
		{#if numbers[numbers.length - 1] < count}
			{#if numbers[numbers.length - 1] < count - 1}<span class="hidden sm:inline">…</span>{/if}
			<a class="step hidden sm:inline-flex" href={pageLink(page.url, count, param, anchor)}>{count}</a>
		{/if}
		{#if current < count}
			<a class="step" href={pageLink(page.url, current + 1, param, anchor)} rel="next">下一页</a>
		{:else}
			<span class="step" aria-disabled="true">下一页</span>
		{/if}
		{#key current}
			<form class="flex items-center gap-1.5 tabular-nums {count <= 7 ? 'sm:hidden' : 'sm:ml-2'}" onsubmit={jump}>
				<input type="number" inputmode="numeric" name="target" min="1" max={count} required
					aria-label="{label}，输入页码" value={current}
					class="w-12 rounded-xl border border-slate-200 bg-white py-2 text-center focus:border-pink-400" />
				<span>/ {count} 页</span>
				<button type="submit" class="cursor-pointer rounded-xl bg-pink-50 px-2 py-2 text-[#cb3362] hover:bg-pink-100">跳转</button>
			</form>
		{/key}
	</nav>
{/if}

<style>
	.step {
		align-items: center;
		justify-content: center;
		min-width: 2.25rem;
		padding: .55rem .65rem;
		text-align: center;
		border-radius: .8rem;
		border: 1px solid #e2e8f0;
		background: white;
	}
	.step[aria-disabled] { opacity: .5; }
	input { appearance: textfield; }
	input::-webkit-inner-spin-button { appearance: none; }
	a.step:hover { border-color: #ff85a1; color: #c72d61; }
	.step[aria-current] { color: white; background: #da386a; border-color: #da386a; }
</style>
