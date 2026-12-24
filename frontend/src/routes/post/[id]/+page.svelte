<script lang="ts">
	import type { PageData } from './$types';

	let { data }: { data: PageData } = $props();
</script>

<svelte:head>
	<title>{data.post ? `${data.post.title} | 动漫社` : '帖子详情 | 动漫社'}</title>
</svelte:head>

{#if data.error || !data.post}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center">
		<p class="text-sm text-slate-500">{data.error ?? '帖子不存在'}</p>
		<a href="/" class="mt-4 inline-block text-sm font-medium text-pink-600 hover:underline">
			返回社区首页
		</a>
	</div>
{:else}
	<article class="rounded-2xl border border-slate-200/80 bg-white p-6 md:p-8">
		<div class="mb-4 flex flex-wrap items-center gap-2 text-xs text-slate-500">
			<a href="/" class="text-pink-600 hover:underline">← 返回列表</a>
			<span>·</span>
			<span>{data.post.author?.username ?? '匿名社员'}</span>
			<span>·</span>
			<span>浏览 {data.post.views}</span>
			<span>·</span>
			<span>点赞 {data.post.likes}</span>
		</div>

		<h1 class="text-2xl font-bold text-slate-900">{data.post.title}</h1>

		{#if data.post.tags.length > 0}
			<div class="mt-3 flex flex-wrap gap-1.5">
				{#each data.post.tags as tag (tag)}
					<span class="rounded-full bg-pink-50 px-2.5 py-0.5 text-xs text-pink-700">#{tag}</span>
				{/each}
			</div>
		{/if}

		<!-- Server-side pre-rendered and ammonia-sanitized HTML -->
		<div class="prose-amine mt-6 border-t border-slate-100 pt-6 text-slate-800">
			{@html data.post.content_html}
		</div>
	</article>
{/if}
