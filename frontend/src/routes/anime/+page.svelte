<script lang="ts">
	import type { PageData } from './$types';
	import AnimeCard from '$lib/components/AnimeCard.svelte';
	import { broadcastDay } from '$lib/anime';

	let { data }: { data: PageData } = $props();

	let selectedIdx = $state<number | null>(null);
	let todayIdx = $derived(data.days.findIndex((day) => day.weekday_id === broadcastDay()));
	let activeDay = $derived(selectedIdx ?? Math.max(0, todayIdx));
	let currentDay = $derived(data.days[activeDay] ?? null);
</script>

<svelte:head>
	<title>季度新番 | E=mc² 动漫社</title>
</svelte:head>

<section class="space-y-6">
	<!-- Hero Banner -->
	<div class="amine-welcome-banner px-6 py-7 text-white sm:px-9 sm:py-8">
		<div class="relative z-10 flex flex-wrap items-center justify-between gap-4">
			<div>
				<div class="mb-2 inline-flex items-center gap-1.5 rounded-full bg-white/18 px-3 py-0.5 text-[11px] font-bold text-white ring-1 ring-white/30">
					<span>📺</span>
					<span>放送资料来自 <a class="underline" href="https://daily.animecat.top/" target="_blank" rel="noreferrer">Animecat</a> 与 <a class="underline" href="https://bgm.tv/" target="_blank" rel="noreferrer">Bangumi 番组计划</a></span>
				</div>
				<h1 class="text-2xl font-extrabold tracking-tight drop-shadow-xs sm:text-3xl">
					季度新番放送表
				</h1>
				<p class="mt-1.5 text-sm text-white/92">
					选择星期查看当天放送的作品，点击海报查看番剧详情。
				</p>
			</div>

			{#if currentDay}
				<div class="rounded-2xl bg-white/16 px-4 py-2.5 text-right ring-1 ring-white/30 backdrop-blur-xs">
					<div class="text-lg font-extrabold leading-tight">{currentDay.weekday_cn}</div>
					<div class="text-[11px] text-white/90">共 {currentDay.items.length} 部新番放送</div>
				</div>
			{/if}
		</div>
	</div>

	{#if data.error}
		<div class="rounded-2xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-800">
			{data.error}
		</div>
	{:else if data.days.length > 0}
		<!-- Weekday Tabs -->
		<div class="flex flex-wrap items-center gap-2" role="tablist" aria-label="按星期筛选新番">
			{#each data.days as day, idx (day.weekday_id ?? idx)}
				<button
					type="button"
					role="tab"
					aria-selected={activeDay === idx}
					onclick={() => (selectedIdx = idx)}
					class="inline-flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-bold transition-all duration-150 {activeDay === idx
						? 'amine-btn-primary'
						: 'border border-slate-200 bg-white text-slate-600 hover:border-[#FF6B93]/40 hover:bg-[#FFF0F5] hover:text-[#F04E7C]'}"
				>
					{#if idx === todayIdx}
						<span
							class="h-1.5 w-1.5 rounded-full {activeDay === idx ? 'bg-white' : 'bg-[#FF6B93]'}"
							title="今日放送"
						></span>
					{/if}
					<span>{day.weekday_cn || `周${idx + 1}`}</span>
					<span class="opacity-75">({day.items.length})</span>
				</button>
			{/each}
		</div>

		{#if currentDay}
			{#key activeDay}
				<div class="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4">
					{#each currentDay.items as item, idx (item.id ?? item.name)}
						<AnimeCard {item} {idx} />
					{/each}
				</div>
			{/key}
		{/if}
	{/if}

	{#if data.posts.length > 0}
		<div class="space-y-3.5 pt-2">
			<div class="flex items-center justify-between">
				<h2 class="text-base font-extrabold text-slate-800">💬 社团新番讨论</h2>
				<a
					href="/posts?category={encodeURIComponent('季度新番')}"
					class="text-xs font-semibold text-[#F04E7C] hover:underline"
				>
					查看全部 →
				</a>
			</div>
			<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each data.posts as post (post.id)}
					<a href="/post/{post.id}" class="amine-post-card group flex flex-col p-4">
						<h3 class="line-clamp-2 text-sm font-bold text-slate-800 transition-colors group-hover:text-[#F04E7C]">
							{post.title}
						</h3>
						{#if post.summary}
							<p class="mt-1.5 line-clamp-2 flex-1 text-xs leading-relaxed text-slate-500">
								{post.summary}
							</p>
						{/if}
						<div class="mt-3 flex items-center justify-between border-t border-slate-100 pt-2.5 text-[11px] text-slate-400">
							<span class="font-semibold text-slate-600">{post.author?.username ?? '匿名社员'}</span>
							<span>♥ {post.likes} · 💬 {post.replies}</span>
						</div>
					</a>
				{/each}
			</div>
		</div>
	{/if}
</section>
