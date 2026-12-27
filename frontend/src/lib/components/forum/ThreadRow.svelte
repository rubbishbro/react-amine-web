<script lang="ts">
	import type { PostPublic } from '$lib/api/client';
	import { getBoardMeta } from '$lib/config/categories';
	import { formatExactTime, formatRelativeTime } from '$lib/time';
	import UserAvatar from '$lib/components/UserAvatar.svelte';

	let { post, href }: { post: PostPublic; href: string } = $props();

	let authorName = $derived(post.author?.username ?? '匿名社员');
	let isHot = $derived(post.replies >= 5 || post.likes >= 5);
</script>

<a
	{href}
	class="thread-row group grid grid-cols-[40px_1fr] items-center gap-3.5 border-b border-slate-100 border-l-[3px] border-l-transparent px-4 py-3.5 transition-colors duration-150 last:border-b-0 sm:grid-cols-[42px_1fr_auto] sm:px-5 sm:py-4"
>
	<UserAvatar src={post.author?.avatar_url} name={authorName} size={40} className="shadow-xs" />

	<div class="min-w-0">
		<div class="flex flex-wrap items-center gap-1.5">
			{#if post.category}
				<span
					style="background:{getBoardMeta(post.category).soft};color:{getBoardMeta(post.category).dark};border-color:{getBoardMeta(post.category).ring}"
					class="inline-flex shrink-0 items-center gap-1 rounded-md border px-2 py-0.5 text-[11px] font-bold"
				>
					<span aria-hidden="true">{getBoardMeta(post.category).icon}</span>
					<span>{post.category}</span>
				</span>
			{/if}
			{#if isHot}
				<span class="shrink-0 rounded-md border border-rose-200 bg-rose-50 px-1.5 py-0.5 text-[10px] font-extrabold text-rose-600">
					🔥 热议
				</span>
			{/if}
			<h2 class="thread-title line-clamp-1 text-[15px] font-bold text-slate-800 transition-colors group-hover:text-[var(--board-dark)]">
				{post.title}
			</h2>
		</div>

		<p class="mt-1 line-clamp-1 text-xs text-slate-500">
			{post.summary || '点击查看全文与社员讨论...'}
		</p>

		<div class="mt-2 flex flex-wrap items-center gap-x-2 gap-y-1 text-[11px] text-slate-400">
			<span class="font-semibold text-slate-600">{authorName}</span>
			{#if post.author?.is_superuser}
				<span class="rounded bg-[#FFF0F5] px-1.5 py-0.2 text-[10px] font-bold text-[#F04E7C]">
					管理员
				</span>
			{:else if post.author?.title}
				<span class="rounded bg-indigo-50 px-1.5 py-0.2 text-[10px] font-semibold text-indigo-600">
					{post.author.title}
				</span>
			{/if}
			<span>·</span>
			<span title={formatExactTime(post.created_at)}>
				{formatRelativeTime(post.created_at)}
			</span>

			{#if post.last_replier && post.last_reply_at}
				<span
					title="最新回复：{formatExactTime(post.last_reply_at)}"
					class="inline-flex items-center gap-1 rounded-full bg-slate-100/90 px-2 py-0.5 text-[10px] font-medium text-slate-500"
				>
					<UserAvatar
						src={post.last_replier.avatar_url}
						name={post.last_replier.username}
						size={15}
					/>
					<span class="max-w-20 truncate font-semibold text-slate-600">
						{post.last_replier.username}
					</span>
					<span>回复于 {formatRelativeTime(post.last_reply_at)}</span>
				</span>
			{/if}

			{#if post.tags.length > 0}
				<div class="hidden flex-wrap gap-1 md:flex">
					{#each post.tags.slice(0, 3) as tag (tag)}
						<span class="rounded bg-slate-100 px-1.5 py-0.2 text-[10px] text-slate-500">
							#{tag}
						</span>
					{/each}
				</div>
			{/if}

			<span class="ml-auto flex items-center gap-2 sm:hidden">
				<span>👁 {post.views}</span>
				<span>♥ {post.likes}</span>
				<span class="font-bold text-[var(--board-dark)]">💬 {post.replies}</span>
			</span>
		</div>
	</div>

	<div class="hidden shrink-0 items-center gap-3 sm:flex">
		<div class="space-y-0.5 text-right text-[11px] font-medium text-slate-400">
			<div class="flex items-center justify-end gap-1" title="浏览">
				<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" class="h-3.5 w-3.5">
					<path d="M2.5 10s2.8-5 7.5-5 7.5 5 7.5 5-2.8 5-7.5 5-7.5-5-7.5-5Z" />
					<circle cx="10" cy="10" r="2" />
				</svg>
				<span>{post.views}</span>
			</div>
			<div class="flex items-center justify-end gap-1 text-slate-500" title="点赞">
				<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" class="h-3.5 w-3.5 text-[#FF6B93]">
					<path d="M10 16.5s-6-3.7-6-8.1A3.4 3.4 0 0 1 10 6a3.4 3.4 0 0 1 6 2.4c0 4.4-6 8.1-6 8.1Z" stroke-linejoin="round" />
				</svg>
				<span>{post.likes}</span>
			</div>
		</div>

		<div class="reply-bubble flex h-10 min-w-[48px] flex-col items-center justify-center rounded-xl px-2.5 leading-tight transition-all duration-200">
			<span class="text-sm font-extrabold">{post.replies}</span>
			<span class="text-[9px] font-semibold opacity-80">回复</span>
		</div>
	</div>
</a>

<style>
	.thread-row:visited .thread-title {
		color: #64748b;
	}

	.thread-row:hover {
		background: linear-gradient(90deg, var(--board-soft), rgba(255, 255, 255, 0.55) 68%);
		border-left-color: var(--board-accent);
	}

	.reply-bubble {
		background: var(--board-soft);
		color: var(--board-dark);
		border: 1px solid var(--board-ring);
	}

	.thread-row:hover .reply-bubble {
		background: var(--board-accent);
		border-color: var(--board-accent);
		color: #ffffff;
		transform: scale(1.05);
	}
</style>
