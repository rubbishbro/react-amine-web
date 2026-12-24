<script lang="ts">
	import { goto } from '$app/navigation';
	import type { PageData } from './$types';

	let { data }: { data: PageData } = $props();
	let queryInput = $state('');

	$effect(() => {
		queryInput = data.q;
	});

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		const q = queryInput.trim();
		if (!q) return;
		await goto(`/search?q=${encodeURIComponent(q)}`);
	}
</script>

<svelte:head>
	<title>{data.q ? `搜索「${data.q}」 | 动漫社` : '搜索 | 动漫社'}</title>
</svelte:head>

<section class="space-y-6">
	<form onsubmit={handleSubmit} class="flex gap-2">
		<input
			bind:value={queryInput}
			type="search"
			placeholder="输入关键词，或以 # 开头搜索标签（如 #新番）"
			class="flex-1 rounded-xl border border-slate-200 bg-white px-4 py-2.5 text-sm outline-none focus:border-pink-500"
		/>
		<button
			type="submit"
			class="cursor-pointer rounded-xl bg-pink-600 px-5 py-2.5 text-sm font-semibold text-white hover:bg-pink-700"
		>
			搜索
		</button>
	</form>

	{#if data.error}
		<div class="rounded-xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-800">
			{data.error}
		</div>
	{:else if data.result}
		<div class="space-y-6">
			{#if data.result.users.length > 0}
				<div class="space-y-2.5">
					<h2 class="text-sm font-bold text-slate-700">
						匹配用户 ({data.result.users.length})
					</h2>
					<div class="grid gap-3 sm:grid-cols-2 md:grid-cols-3">
						{#each data.result.users as u (u.id)}
							<div class="rounded-xl border border-slate-200/80 bg-white p-4">
								<div class="font-semibold text-slate-900">{u.username}</div>
								{#if u.bio}
									<p class="mt-1 line-clamp-2 text-xs text-slate-500">{u.bio}</p>
								{/if}
							</div>
						{/each}
					</div>
				</div>
			{/if}

			<div class="space-y-2.5">
				<h2 class="text-sm font-bold text-slate-700">
					{data.result.is_tag_search ? '标签匹配帖子' : '匹配帖子'} ({data.result.posts.length})
				</h2>
				{#if data.result.posts.length === 0}
					<div class="rounded-2xl border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500">
						没有找到与「{data.q}」相关的帖子。
					</div>
				{:else}
					<div class="grid gap-3">
						{#each data.result.posts as post (post.id)}
							<a
								href="/post/{post.id}"
								class="group block rounded-2xl border border-slate-200/80 bg-white p-5 transition hover:border-pink-300"
							>
								<h3 class="text-base font-semibold text-slate-900 group-hover:text-pink-600">
									{post.title}
								</h3>
								{#if post.summary}
									<p class="mt-1.5 line-clamp-2 text-xs text-slate-600">{post.summary}</p>
								{/if}
								<div class="mt-2.5 flex items-center gap-4 text-xs text-slate-400">
									<span>{post.author?.username ?? '匿名社员'}</span>
									<span>点赞 {post.likes}</span>
									<span>评论 {post.replies}</span>
								</div>
							</a>
						{/each}
					</div>
				{/if}
			</div>
		</div>
	{/if}
</section>
