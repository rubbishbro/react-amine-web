<script lang="ts">
	import type { PageData } from './$types';

	let { data }: { data: PageData } = $props();
	let activeDay = $state(0);

	let currentDay = $derived(data.days[activeDay] ?? null);
</script>

<svelte:head>
	<title>季度新番 | LNSY 动漫社</title>
</svelte:head>

<section class="space-y-5">
	<h1 class="text-2xl font-bold text-slate-900">季度新番放送表</h1>

	{#if data.error}
		<div class="rounded-xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-800">
			{data.error}
		</div>
	{:else if data.days.length > 0}
		<div class="flex flex-wrap gap-2">
			{#each data.days as day, idx (day.weekday_id ?? idx)}
				<button
					type="button"
					onclick={() => (activeDay = idx)}
					class="cursor-pointer rounded-full px-3.5 py-1.5 text-xs font-medium transition-colors {activeDay === idx
						? 'bg-pink-600 text-white'
						: 'bg-white text-slate-600 ring-1 ring-slate-200 hover:bg-slate-100'}"
				>
					{day.weekday_cn || `周${idx + 1}`}
				</button>
			{/each}
		</div>

		{#if currentDay}
			<div class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4">
				{#each currentDay.items as item (item.id ?? item.name)}
					<a
						href={item.url}
						target="_blank"
						rel="noopener noreferrer"
						class="group overflow-hidden rounded-xl border border-slate-200 bg-white transition hover:border-pink-300"
					>
						{#if item.image}
							<img
								src={item.image}
								alt={item.name_cn}
								loading="lazy"
								decoding="async"
								class="aspect-[3/4] w-full object-cover"
							/>
						{/if}
						<div class="p-3">
							<h2 class="line-clamp-2 text-sm font-semibold text-slate-900 group-hover:text-pink-600">
								{item.name_cn}
							</h2>
							{#if item.score}
								<p class="mt-1 text-xs text-amber-600">★ {item.score.toFixed(1)}</p>
							{/if}
						</div>
					</a>
				{/each}
			</div>
		{/if}
	{/if}
</section>
