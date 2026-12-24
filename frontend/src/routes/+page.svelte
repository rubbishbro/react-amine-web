<script lang="ts">
	import type { PageData } from './$types';
	import { CATEGORIES, getCategoryStyle } from '$lib/config/categories';

	let { data }: { data: PageData } = $props();

	let gridKey = $derived(`${data.category ?? 'all'}-${data.pageData.skip}`);
</script>

<svelte:head>
	<title>动漫社基地 - LNSY | 首页</title>
</svelte:head>

<section class="space-y-6">
	<!-- Hero Banner -->
	<div class="amine-welcome-banner px-6 py-7 text-white sm:px-9 sm:py-8">
		<div class="relative z-10 flex flex-wrap items-center justify-between gap-5">
			<div class="max-w-2xl">
				<div class="mb-2 inline-flex items-center gap-1.5 rounded-full bg-white/18 px-3 py-0.5 text-[11px] font-bold tracking-wide text-white ring-1 ring-white/30 backdrop-blur-xs">
					<span>✦</span>
					<span>LNSY · Est. 2011</span>
				</div>
				<h1 class="text-2xl font-extrabold tracking-tight drop-shadow-xs sm:text-3xl">
					欢迎回到 E=mc² 动漫社基地
				</h1>
				<p class="mt-2 text-sm leading-relaxed text-white/92">
					因为喜欢而聚在一起 —— 番剧讨论、同人创作、社团活动与技术分享
				</p>
			</div>

			<div class="flex flex-wrap items-center gap-2.5">
				<a
					href="/anime"
					class="inline-flex items-center gap-1.5 rounded-full bg-white/18 px-4 py-2 text-xs font-bold text-white ring-1 ring-white/45 backdrop-blur-xs transition duration-200 hover:-translate-y-0.5 hover:bg-white/28"
				>
					<span>📺</span>
					<span>本季新番表</span>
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

	<!-- Category Filter Bar -->
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex flex-wrap items-center gap-2" role="navigation" aria-label="帖子板块筛选">
			<a
				href="/"
				class="rounded-full px-4 py-1.5 text-xs font-bold transition-all duration-150 {!data.category
					? 'amine-btn-primary'
					: 'border border-slate-200 bg-white text-slate-600 hover:border-[#FF6B93]/40 hover:bg-[#FFF0F5] hover:text-[#F04E7C]'}"
			>
				全部 <span class="ml-0.5 opacity-80">({data.pageData.total})</span>
			</a>
			{#each CATEGORIES as cat (cat.key)}
				<a
					href="/?category={encodeURIComponent(cat.key)}"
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
			<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each data.pageData.items as post, idx (post.id)}
					<a
						href="/post/{post.id}"
						style="--stagger:{idx}"
						class="amine-post-card amine-card-enter group flex min-h-[168px] flex-col p-5"
					>
						<div class="mb-2.5 flex items-center justify-between gap-2">
							<div class="flex flex-wrap items-center gap-1.5">
								{#if post.category}
									<span
										style="background:{getCategoryStyle(post.category).bg};color:{getCategoryStyle(post.category).text}"
										class="inline-block rounded-lg px-2.5 py-0.5 text-[11px] font-bold"
									>
										{post.category}
									</span>
								{/if}
								{#if post.is_pinned}
									<span class="rounded-lg bg-[#FFF0F5] px-2 py-0.5 text-[11px] font-bold text-[#F04E7C] ring-1 ring-[#FF6B93]/25">
										置顶
									</span>
								{/if}
							</div>
							<span class="shrink-0 text-[11px] text-slate-400">
								{post.created_at.slice(0, 10)}
							</span>
						</div>

						<h2 class="line-clamp-2 text-[15px] font-bold leading-snug text-slate-800 transition-colors group-hover:text-[#F04E7C]">
							{post.title}
						</h2>

						<p class="mt-2 line-clamp-2 flex-1 text-xs leading-relaxed text-slate-500">
							{post.summary || '点击查看全文与社员讨论...'}
						</p>

						{#if post.tags.length > 0}
							<div class="mt-2.5 flex flex-wrap gap-1">
								{#each post.tags.slice(0, 3) as tag (tag)}
									<span class="rounded-md bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-500">
										#{tag}
									</span>
								{/each}
							</div>
						{/if}

						<div class="mt-3.5 flex items-center justify-between border-t border-slate-100 pt-3 text-[11px] text-slate-400">
							<div class="flex min-w-0 items-center gap-1.5">
								<span class="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[#FFF0F5] text-[10px] font-bold text-[#F04E7C]">
									{(post.author?.username ?? '匿').slice(0, 1).toUpperCase()}
								</span>
								<span class="truncate font-semibold text-slate-600">
									{post.author?.username ?? '匿名社员'}
								</span>
							</div>

							<div class="flex shrink-0 items-center gap-3 font-medium text-slate-500">
								<span class="inline-flex items-center gap-1" title="浏览">
									<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" class="h-3.5 w-3.5 text-slate-400">
										<path d="M2.5 10s2.8-5 7.5-5 7.5 5 7.5 5-2.8 5-7.5 5-7.5-5-7.5-5Z" />
										<circle cx="10" cy="10" r="2" />
									</svg>
									{post.views}
								</span>
								<span class="inline-flex items-center gap-1" title="点赞">
									<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" class="h-3.5 w-3.5 text-[#FF6B93]">
										<path d="M10 16.5s-6-3.7-6-8.1A3.4 3.4 0 0 1 10 6a3.4 3.4 0 0 1 6 2.4c0 4.4-6 8.1-6 8.1Z" stroke-linejoin="round" />
									</svg>
									{post.likes}
								</span>
								<span class="inline-flex items-center gap-1" title="评论">
									<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" class="h-3.5 w-3.5 text-sky-400">
										<path d="M4 5.5A2 2 0 0 1 6 3.5h8a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H9l-3.5 3v-3H6a2 2 0 0 1-2-2v-6Z" stroke-linejoin="round" />
									</svg>
									{post.replies}
								</span>
							</div>
						</div>
					</a>
				{/each}
			</div>
		{/key}
	{/if}
</section>
