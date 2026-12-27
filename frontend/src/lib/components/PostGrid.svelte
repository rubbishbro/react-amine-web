<script lang="ts">
	import { page } from '$app/state';
	import type { PostPublic } from '$lib/api/client';
	import { getCategoryStyle } from '$lib/config/categories';
	import { postLink } from '$lib/pagination';
	import { formatExactTime, formatRelativeTime } from '$lib/time';

	let { posts, preview = false }: { posts: PostPublic[]; preview?: boolean } = $props();
</script>

<div class="grid {preview ? 'gap-2.5 md:grid-cols-3 md:gap-4' : 'gap-4 sm:grid-cols-2 lg:grid-cols-3'}">
	{#each posts as post, idx (post.id)}
		<a
			href={preview ? '/post/' + post.id : postLink(post.id, page.url)}
			style="--stagger:{idx}"
			class="amine-post-card amine-card-enter group flex min-w-0 flex-col [overflow-wrap:anywhere] {preview ? 'px-3.5 py-3 md:p-5' : 'p-4 sm:p-5'}"
		>
			<div class="flex items-center justify-between gap-2 {preview ? 'mb-1.5 md:mb-2.5' : 'mb-2.5'}">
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
				<span
					title={formatExactTime(post.last_reply_at ?? post.created_at)}
					class="shrink-0 text-[11px] text-slate-400"
				>
					{formatRelativeTime(post.last_reply_at ?? post.created_at)}
				</span>
			</div>

			<h3 class="line-clamp-2 text-[15px] font-bold leading-snug text-slate-800 transition-colors group-hover:text-[#F04E7C]">
				{post.title}
			</h3>

			<p class="mt-2 line-clamp-2 flex-1 {preview ? 'max-md:hidden' : ''} text-xs leading-relaxed text-slate-500">
				{post.summary || '点击查看全文与社员讨论...'}
			</p>

			{#if !preview && post.tags.length > 0}
				<div class="mt-2.5 flex flex-wrap gap-1">
					{#each post.tags.slice(0, 3) as tag (tag)}
						<span class="rounded-md bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-500">
							#{tag}
						</span>
					{/each}
				</div>
			{/if}

			<div class="flex items-center justify-between text-[11px] text-slate-400 {preview ? 'mt-1.5 md:mt-3.5 md:border-t md:border-slate-100 md:pt-3' : 'mt-3.5 border-t border-slate-100 pt-3'}">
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
