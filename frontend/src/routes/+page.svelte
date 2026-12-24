<script lang="ts">
	import type { PageData } from './$types';

	let { data }: { data: PageData } = $props();

	const categories = [
		{ key: '', label: '全部' },
		{ key: 'forum', label: '论坛闲聊' },
		{ key: 'derivativeworks', label: '同人杂谈' },
		{ key: 'activities', label: '社团活动' },
		{ key: 'musicgames', label: '音游区' },
		{ key: 'tech', label: '前沿技术' },
		{ key: 'resources', label: '网络资源' }
	];
</script>

<svelte:head>
	<title>动漫社基地 | 首页</title>
</svelte:head>

<section class="space-y-5">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div>
			<h1 class="text-2xl font-bold text-slate-900">社区动态</h1>
			<p class="mt-0.5 text-sm text-slate-500">悬停卡片即可自动预加载详情，零等待切页</p>
		</div>
		<span class="rounded-full bg-slate-100 px-3 py-1 text-xs font-medium text-slate-600">
			共 {data.pageData.total} 篇帖子
		</span>
	</div>

	<div class="flex flex-wrap gap-2">
		{#each categories as cat (cat.key)}
			<a
				href={cat.key ? `/?category=${cat.key}` : '/'}
				class="rounded-full px-3.5 py-1.5 text-xs font-medium transition-colors {data.category === cat.key
					? 'bg-pink-600 text-white'
					: 'bg-white text-slate-600 ring-1 ring-slate-200 hover:bg-slate-100'}"
			>
				{cat.label}
			</a>
		{/each}
	</div>

	{#if data.error}
		<div class="rounded-xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-800">
			后端暂未联通（{data.error}）。本地联调请先启动 <code>cargo run --bin amine-server</code>。
		</div>
	{:else if data.pageData.items.length === 0}
		<div class="rounded-2xl border border-dashed border-slate-300 bg-white p-10 text-center text-sm text-slate-500">
			当前分类还没有发布的帖子。
		</div>
	{:else}
		<div class="grid gap-3">
			{#each data.pageData.items as post (post.id)}
				<a
					href="/post/{post.id}"
					class="group block rounded-2xl border border-slate-200/80 bg-white p-5 transition hover:border-pink-300 hover:shadow-sm"
				>
					<div class="flex items-start justify-between gap-3">
						<h2 class="text-lg font-semibold text-slate-900 group-hover:text-pink-600">
							{#if post.is_pinned}
								<span class="mr-1.5 inline-block rounded bg-pink-100 px-1.5 py-0.5 text-xs font-medium text-pink-700">
									置顶
								</span>
							{/if}
							{post.title}
						</h2>
						{#if post.category}
							<span class="shrink-0 rounded-md bg-slate-100 px-2 py-0.5 text-xs text-slate-600">
								{post.category}
							</span>
						{/if}
					</div>
					{#if post.summary}
						<p class="mt-2 line-clamp-2 text-sm text-slate-600">{post.summary}</p>
					{/if}
					<div class="mt-3 flex flex-wrap items-center gap-4 text-xs text-slate-400">
						<span>{post.author?.username ?? '匿名社员'}</span>
						<span>浏览 {post.views}</span>
						<span>点赞 {post.likes}</span>
						<span>评论 {post.replies}</span>
					</div>
				</a>
			{/each}
		</div>
	{/if}
</section>
