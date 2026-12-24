<script lang="ts">
	import type { PageData } from './$types';
	import PostGrid from '$lib/components/PostGrid.svelte';
	import AnimeCard from '$lib/components/AnimeCard.svelte';

	let { data }: { data: PageData } = $props();
</script>

<svelte:head>
	<title>社区首页 | E=mc² 动漫社</title>
</svelte:head>

{#snippet detail(href: string, label: string)}
	<a {href} aria-label={label}
		class="group inline-flex shrink-0 items-center gap-1.5 rounded-full border border-pink-100 bg-white px-3.5 py-2 text-xs font-bold text-[#cb3362] transition hover:bg-pink-50">
		跳转至详情 <span aria-hidden="true" class="transition-transform group-hover:translate-x-0.5">→</span>
	</a>
{/snippet}

<div class="space-y-6">
	<!-- Hero Banner -->
	<div class="amine-welcome-banner px-4 py-4 text-white sm:px-8 sm:py-6">
		<div class="relative z-10 flex flex-wrap items-center justify-between gap-5">
			<div class="max-w-2xl">
				<div class="mb-2 hidden items-center gap-1.5 rounded-full bg-white/18 px-3 py-0.5 text-[11px] font-bold tracking-wide text-white ring-1 ring-white/30 backdrop-blur-xs sm:inline-flex">
					<span>✦</span>
					<span>LNSY · Est. 2011</span>
				</div>
				<h1 class="text-xl font-extrabold tracking-tight drop-shadow-xs sm:text-3xl">
					欢迎回到 E=mc² 动漫社<span class="hidden sm:inline">基地</span>
				</h1>
				<p class="mt-1.5 text-xs leading-relaxed text-white/95 sm:mt-2 sm:text-sm">
					<span class="hidden sm:inline">因为喜欢而聚在一起 —— </span>番剧讨论、同人创作、社团活动与技术分享
				</p>
			</div>

			<div class="hidden flex-wrap items-center gap-2.5 lg:flex">
				<a
					href="/editor"
					class="inline-flex items-center gap-1.5 rounded-full bg-white/18 px-4 py-2 text-xs font-bold text-white ring-1 ring-white/45 backdrop-blur-xs transition duration-200 hover:-translate-y-0.5 hover:bg-white/28"
				>
					<span aria-hidden="true">＋</span>
					<span>发布新帖</span>
				</a>
				<a
					href="/about"
					class="inline-flex items-center gap-1.5 rounded-full bg-white px-4 py-2 text-xs font-bold text-[#F04E7C] shadow-sm transition duration-200 hover:-translate-y-0.5 hover:shadow-md"
				>
					<span>了解 E 社</span>
					<span aria-hidden="true">→</span>
				</a>
			</div>
		</div>
	</div>

	<section class="space-y-3.5" aria-labelledby="latest-heading">
		<div class="flex items-center justify-between gap-2">
			<h2 id="latest-heading" class="flex items-center gap-2.5 text-xl font-extrabold text-slate-800">
				<span class="h-5 w-1.5 rounded-full bg-[#FF6B93]"></span>最新
			</h2>
			{@render detail('/posts', '跳转至详情，查看全部帖子')}
		</div>
		{#await data.latest}
			<p role="status" class="amine-surface p-6 text-sm text-slate-500">正在加载帖子…</p>
		{:then posts}
			{#if posts?.length}
				<PostGrid {posts} preview />
			{:else}
				<p class="amine-surface p-6 text-sm text-slate-500">
					{#if posts}
						还没有帖子。<a class="font-bold text-[#cb3362]" href="/editor">发布第一篇 →</a>
					{:else}
						帖子暂时无法加载，请稍后重试。
					{/if}
				</p>
			{/if}
		{/await}
	</section>

	<section class="space-y-3.5" aria-labelledby="today-heading">
		<div class="flex items-center justify-between gap-2">
			<h2 id="today-heading" class="flex items-center gap-2.5 text-xl font-extrabold text-slate-800">
				<span class="h-5 w-1.5 rounded-full bg-[#8174ed]"></span>今日新番
			</h2>
			{@render detail('/anime', '跳转至详情，查看季度新番')}
		</div>
		{#await data.today}
			<p role="status" class="amine-surface p-6 text-sm text-slate-500">正在加载今日放送表…</p>
		{:then today}
			{#if today?.items.length}
				<div class="grid grid-cols-3 gap-2.5 sm:gap-4 md:grid-cols-6">
					{#each today.items.slice(0, 6) as item, idx (item.id ?? item.name)}
						<AnimeCard {item} {idx} preview />
					{/each}
				</div>
			{:else}
				<p class="amine-surface p-6 text-sm text-slate-500">
					{today ? '今天暂无新番放送。' : '今日放送表暂时无法加载，请稍后重试。'}
				</p>
			{/if}
		{/await}
		<p class="text-right text-[11px] text-slate-500">
			按北京时间 · 放送资料来自
			<a class="underline" href="https://daily.animecat.top/" target="_blank" rel="noreferrer">Animecat</a>
			与 <a class="underline" href="https://bgm.tv/" target="_blank" rel="noreferrer">Bangumi</a>
		</p>
	</section>
</div>
