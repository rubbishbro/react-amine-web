<script lang="ts">
	import { page } from '$app/state';
	import Pagination from '$lib/components/Pagination.svelte';
	import { postLink } from '$lib/pagination';
	import { goto } from '$app/navigation';
	import type { PageData } from './$types';
	import { getCategoryStyle } from '$lib/config/categories';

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
	<title>{data.q ? `搜索「${data.q}」 | E=mc² 动漫社` : '搜索 | E=mc² 动漫社'}</title>
</svelte:head>

<section class="mx-auto w-full max-w-4xl space-y-6">
	<form onsubmit={handleSubmit} class="flex gap-2.5">
		<input
			id="search-page-input"
			name="q"
			bind:value={queryInput}
			type="search"
			placeholder="输入关键词，或以 # 开头搜索标签（如 #新番）"
			class="amine-input min-w-0 flex-1 rounded-2xl px-4 py-2.5 text-sm"
		/>
		<button
			type="submit"
			class="amine-btn-primary cursor-pointer rounded-2xl px-6 py-2.5 text-sm font-bold"
		>
			搜索
		</button>
	</form>

	{#if data.error}
		<div class="rounded-2xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-800">
			{data.error}
		</div>
	{:else if data.result}
		<div class="space-y-6">
			{#if data.result.users.length > 0}
				<div class="space-y-3">
					<h2 class="flex items-center gap-2 text-sm font-extrabold text-slate-800">
						<span class="h-4 w-1 rounded-full bg-sky-400"></span>
						<span>匹配用户 ({data.result.user_total})</span>
					</h2>
					<div class="grid gap-3 sm:grid-cols-2 md:grid-cols-3">
						{#each data.result.users as u (u.id)}
							<a
								href="/user/{u.id}"
								class="amine-post-card group flex items-center gap-3 p-4"
							>
								<span class="inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-[#FFF0F5] text-sm font-extrabold text-[#F04E7C]">
									{u.username.slice(0, 1).toUpperCase()}
								</span>
								<div class="min-w-0">
									<div class="truncate font-bold text-slate-800 group-hover:text-[#F04E7C]">
										{u.username}
									</div>
									{#if u.bio}
										<p class="mt-0.5 line-clamp-1 text-xs text-slate-500">{u.bio}</p>
									{:else}
										<p class="mt-0.5 text-xs text-slate-400">查看个人主页 →</p>
									{/if}
								</div>
							</a>
						{/each}
					</div>
					<Pagination total={data.result.user_total} limit={data.userLimit} label="搜索用户分页" param="users" />
				</div>
			{/if}

			<div id="search-posts" class="scroll-mt-36 space-y-3">
				<h2 class="flex items-center gap-2 text-sm font-extrabold text-slate-800">
					<span class="h-4 w-1 rounded-full bg-[#FF6B93]"></span>
					<span>
						{data.result.is_tag_search ? '标签匹配帖子' : '匹配帖子'} ({data.result.post_total})
					</span>
				</h2>
				{#if data.result.posts.length === 0}
					<div class="amine-surface border-dashed p-10 text-center text-sm text-slate-500">
						没有找到与「{data.q}」相关的帖子。
					</div>
				{:else}
					<div class="grid gap-3.5">
						{#each data.result.posts as post (post.id)}
							<a href={postLink(post.id, page.url)} class="amine-post-card group block p-5">
								<div class="mb-2 flex items-center justify-between gap-2">
									{#if post.category}
										<span
											style="background:{getCategoryStyle(post.category).bg};color:{getCategoryStyle(post.category).text}"
											class="rounded-lg px-2.5 py-0.5 text-[11px] font-bold"
										>
											{post.category}
										</span>
									{:else}
										<span></span>
									{/if}
									<span class="text-[11px] text-slate-400">{post.created_at.slice(0, 10)}</span>
								</div>
								<h3 class="text-base font-bold text-slate-800 transition-colors group-hover:text-[#F04E7C]">
									{post.title}
								</h3>
								{#if post.summary}
									<p class="mt-1.5 line-clamp-2 text-xs leading-relaxed text-slate-500">
										{post.summary}
									</p>
								{/if}
								<div class="mt-3 flex items-center gap-4 text-xs text-slate-400">
									<span class="font-semibold text-slate-600">{post.author?.username ?? '匿名社员'}</span>
									<span>♥ {post.likes}</span>
									<span>💬 {post.replies}</span>
								</div>
							</a>
						{/each}
					</div>
					<Pagination total={data.result.post_total} limit={data.postLimit} label="搜索帖子分页" anchor="#search-posts" />
				{/if}
			</div>
		</div>
	{/if}
</section>
