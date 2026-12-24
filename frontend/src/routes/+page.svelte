<script lang="ts">
	import type { PageData } from './$types';
	import { CATEGORIES, getCategoryStyle } from '$lib/config/categories';

	let { data }: { data: PageData } = $props();
</script>

<svelte:head>
	<title>动漫社基地 - LNSY | 首页</title>
</svelte:head>

<section class="space-y-6">
	<div class="amine-welcome-banner relative overflow-hidden px-6 py-6 text-white sm:px-8 sm:py-7">
		<div class="flex flex-wrap items-center justify-between gap-4">
			<div>
				<h1 class="text-2xl font-extrabold tracking-wide drop-shadow-xs sm:text-3xl">
					欢迎回到 E=mc² 动漫社基地 ✨
				</h1>
				<p class="mt-1.5 text-sm text-white/95">
					因为喜欢而聚在一起 —— 番剧讨论、同人创作、社团活动与技术分享
				</p>
			</div>
			<div class="flex items-center gap-2">
				<a
					href="/anime"
					class="rounded-full bg-white/25 px-4 py-1.5 text-xs font-bold text-white backdrop-blur-xs transition hover:bg-white/35"
				>
					📺 本季新番表
				</a>
				<a
					href="/about"
					class="rounded-full bg-white px-4 py-1.5 text-xs font-bold text-[#3b82f6] shadow-xs transition hover:scale-105"
				>
					了解 E 社 →
				</a>
			</div>
		</div>
	</div>

	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex flex-wrap gap-2">
			<a
				href="/"
				class="rounded-full px-3.5 py-1.5 text-xs font-bold transition {!data.category
					? 'bg-[#FF85A1] text-white shadow-xs'
					: 'bg-white text-[#4A4A4A] ring-1 ring-slate-200/80 hover:bg-[#FFF0F3] hover:text-[#FF85A1]'}"
			>
				全部 ({data.pageData.total})
			</a>
			{#each CATEGORIES as cat (cat.key)}
				<a
					href="/?category={encodeURIComponent(cat.key)}"
					style={data.category === cat.key ? `background:${cat.bg};color:${cat.text}` : ''}
					class="rounded-full px-3.5 py-1.5 text-xs font-bold transition {data.category === cat.key
						? 'shadow-xs'
						: 'bg-white text-[#4A4A4A] ring-1 ring-slate-200/80 hover:bg-[#FFF0F3] hover:text-[#FF85A1]'}"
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
		<div class="rounded-2xl border border-dashed border-[#FF85A1]/40 bg-white/80 p-12 text-center text-sm text-slate-500">
			当前板块还没有发布的帖子，快来发布第一篇吧～
		</div>
	{:else}
		<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
			{#each data.pageData.items as post (post.id)}
				<a
					href="/post/{post.id}"
					class="amine-post-card group flex min-h-[188px] flex-col p-5"
				>
					<div class="mb-2.5 flex items-center justify-between gap-2">
						{#if post.category}
							<span
								style="background:{getCategoryStyle(post.category).bg};color:{getCategoryStyle(post.category).text}"
								class="inline-block rounded-xl px-2.5 py-0.5 text-[11px] font-bold"
							>
								{post.category}
							</span>
						{:else}
							<span></span>
						{/if}

						{#if post.is_pinned}
							<span class="rounded-lg bg-[#FFF0F3] px-2 py-0.5 text-[11px] font-bold text-[#FF85A1]">
								置顶
							</span>
						{/if}
					</div>

					<h2 class="line-clamp-2 text-base font-bold text-[#4A4A4A] transition-colors group-hover:text-[#FF85A1]">
						{post.title}
					</h2>

					<p class="mt-2 line-clamp-3 flex-1 text-xs leading-relaxed text-[#888888]">
						{post.summary || '点击查看全文与社员讨论...'}
					</p>

					<div class="mt-4 flex items-center justify-between border-t border-slate-100 pt-3 text-[11px] text-slate-400">
						<span class="truncate font-semibold text-slate-600">
							{post.author?.username ?? '匿名社员'}
						</span>
						<div class="flex shrink-0 items-center gap-2.5">
							<span>👁 {post.views}</span>
							<span>♥ {post.likes}</span>
							<span>💬 {post.replies}</span>
						</div>
					</div>
				</a>
			{/each}
		</div>
	{/if}
</section>
