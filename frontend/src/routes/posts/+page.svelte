<script lang="ts">
	import type { PageData } from './$types';
	import { CATEGORIES } from '$lib/config/categories';
	import Pagination from '$lib/components/Pagination.svelte';
	import PostGrid from '$lib/components/PostGrid.svelte';

	let { data }: { data: PageData } = $props();
	let gridKey = $derived(`${data.category}-${data.pageData.skip}`);
</script>

<svelte:head>
	<title>{data.category || '全部帖子'} · 第 {data.current} 页 | E=mc² 动漫社</title>
</svelte:head>

<section class="space-y-5">
	<div class="flex items-center justify-between gap-3">
		<div class="flex flex-wrap items-baseline gap-x-3">
			<h1 class="text-2xl font-extrabold text-slate-800">{data.category || '全部帖子'}</h1>
			{#if !data.error}
				<span class="text-xs font-medium text-slate-500">共 {data.pageData.total} 篇 · 第 {data.current} 页</span>
			{/if}
		</div>
		<a href="/editor" class="amine-btn-primary shrink-0 rounded-full px-4 py-2 text-xs font-bold">+ 发布新帖</a>
	</div>
	<!-- Category Filter Bar -->
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex flex-wrap items-center gap-2" role="navigation" aria-label="帖子板块筛选">
			<a
				href="/posts"
				aria-current={!data.category ? 'page' : undefined}
				class="rounded-full px-4 py-1.5 text-xs font-bold transition-all duration-150 {!data.category
					? 'amine-btn-primary'
					: 'border border-slate-200 bg-white text-slate-600 hover:border-[#FF6B93]/40 hover:bg-[#FFF0F5] hover:text-[#F04E7C]'}"
			>
				全部
			</a>
			{#each CATEGORIES as cat (cat.key)}
				<a
					href="/posts?category={encodeURIComponent(cat.key)}"
					aria-current={data.category === cat.key ? 'page' : undefined}
					style={data.category === cat.key ? `background:${cat.bg};color:${cat.text}` : ''}
					class="rounded-full px-3.5 py-1.5 text-xs font-bold transition-all duration-150 {data.category === cat.key
						? 'shadow-sm ring-2 ring-black/5'
						: 'border border-slate-200 bg-white text-slate-600 hover:border-[#FF6B93]/40 hover:bg-[#FFF0F5] hover:text-[#F04E7C]'}"
				>
					{cat.label}
				</a>
			{/each}
		</div>
	</div>

	{#if data.error}
		<div class="rounded-2xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-800">
			加载帖子失败：{data.error}
		</div>
	{:else if data.pageData.items.length === 0}
		<div class="amine-surface border-dashed border-[#FF6B93]/35 bg-white/85 p-12 text-center">
			<p class="text-sm font-medium text-slate-600">当前板块还没有发布的帖子，快来发布第一篇吧～</p>
			<a
				href="/editor"
				class="amine-btn-primary mt-4 inline-flex items-center gap-1 rounded-full px-4 py-2 text-xs font-bold"
			>
				+ 发布新帖
			</a>
		</div>
	{:else}
		{#key gridKey}
			<PostGrid posts={data.pageData.items} />
		{/key}
		<Pagination total={data.pageData.total} limit={data.pageData.limit} label="帖子分页" />
	{/if}
</section>
