<script lang="ts">
	import { goto } from '$app/navigation';
	import type { PageData } from './$types';
	import {
		ApiError,
		blockUser,
		fetchRelationStatus,
		fetchUserFollowing,
		followUser,
		unblockUser,
		unfollowUser,
		type RelationStatus,
		type UserPublic
	} from '$lib/api/client';
	import { getCategoryStyle } from '$lib/config/categories';
	import { auth } from '$lib/stores/auth.svelte';

	let { data }: { data: PageData } = $props();

	let stats = $state({ follower_count: 0, following_count: 0 });
	let relation = $state<RelationStatus>({
		is_following: false,
		is_blocked: false,
		is_muted: false,
		is_followed_by: false
	});
	let followingOpen = $state(false);
	let followingList = $state<UserPublic[]>([]);
	let loadingFollowing = $state(false);
	let errorMsg = $state('');

	let isSelf = $derived(Boolean(auth.user && data.user && auth.user.id === data.user.id));

	let postTotals = $derived.by(() => {
		let views = 0;
		let likes = 0;
		let favorites = 0;
		for (const p of data.posts) {
			views += p.views;
			likes += p.likes;
			favorites += p.favorites;
		}
		return { posts: data.posts.length, views, likes, favorites };
	});

	let recentActivities = $derived(data.posts.slice(0, 5));

	let coverBg = $derived(data.user?.cover_url || data.user?.avatar_url || '');

	$effect(() => {
		stats = { ...data.stats };
		errorMsg = '';
		followingOpen = false;
		followingList = [];
		relation = { is_following: false, is_blocked: false, is_muted: false, is_followed_by: false };
		if (data.user && auth.user && auth.user.id !== data.user.id) {
			void fetchRelationStatus(data.user.id)
				.then((r) => (relation = r))
				.catch(() => {});
		}
	});

	async function handleToggleFollowingPanel() {
		if (!data.user) return;
		followingOpen = !followingOpen;
		if (followingOpen && followingList.length === 0) {
			loadingFollowing = true;
			try {
				followingList = await fetchUserFollowing(data.user.id);
			} catch {
				followingList = [];
			} finally {
				loadingFollowing = false;
			}
		}
	}

	async function handleToggleFollow() {
		if (!data.user) return;
		if (!auth.user) {
			await goto('/login');
			return;
		}
		const prev = relation.is_following;
		relation = { ...relation, is_following: !prev };
		stats = { ...stats, follower_count: Math.max(0, stats.follower_count + (prev ? -1 : 1)) };
		try {
			if (prev) {
				await unfollowUser(data.user.id);
			} else {
				await followUser(data.user.id);
			}
		} catch (err) {
			relation = { ...relation, is_following: prev };
			stats = { ...stats, follower_count: Math.max(0, stats.follower_count + (prev ? 1 : -1)) };
			errorMsg = err instanceof ApiError ? err.message : '操作失败';
		}
	}

	async function handleToggleBlock() {
		if (!data.user) return;
		if (!auth.user) {
			await goto('/login');
			return;
		}
		try {
			if (relation.is_blocked) {
				await unblockUser(data.user.id);
				relation = { ...relation, is_blocked: false };
			} else {
				await blockUser(data.user.id);
				relation = { ...relation, is_blocked: true, is_following: false };
			}
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '操作失败';
		}
	}
</script>

<svelte:head>
	<title>{data.user ? `${data.user.username} 的个人主页 | E=mc² 动漫社` : '用户主页 | 动漫社'}</title>
</svelte:head>

{#if data.error || !data.user}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
		{data.error ?? '用户不存在'}
	</div>
{:else}
	<div class="space-y-6">
		{#if errorMsg}
			<div class="rounded-xl border border-rose-200 bg-rose-50 px-4 py-2 text-xs text-rose-700">
				{errorMsg}
			</div>
		{/if}

		<!-- Hero Showcase Card -->
		<section class="overflow-hidden rounded-3xl bg-white shadow-sm ring-1 ring-slate-100">
			<div
				class="relative h-36 w-full sm:h-48"
				style={coverBg
					? `background: linear-gradient(120deg, rgba(20,20,40,0.38), rgba(30,30,60,0.62)), url('${coverBg}') center/cover no-repeat`
					: 'background: linear-gradient(120deg, #ff9a9e 0%, #a1c4fd 55%, #c2e9fb 100%)'}
			></div>

			<div class="px-5 pb-5 sm:px-8">
				<div class="relative -mt-12 flex flex-wrap items-end justify-between gap-4">
					<div class="flex flex-wrap items-end gap-4">
						<div class="h-24 w-24 shrink-0 overflow-hidden rounded-full border-4 border-white bg-[#FFF0F3] shadow-md">
							{#if data.user.avatar_url}
								<img
									src={data.user.avatar_url}
									alt={data.user.username}
									width="96"
									height="96"
									class="h-full w-full object-cover"
								/>
							{:else}
								<div class="flex h-full w-full items-center justify-center text-3xl font-extrabold text-[#FF85A1]">
									{data.user.username.slice(0, 1).toUpperCase()}
								</div>
							{/if}
						</div>

						<div class="pt-2 pb-1">
							<div class="flex flex-wrap items-center gap-2">
								<h1 class="text-2xl font-extrabold text-[#4A4A4A]">{data.user.username}</h1>
								{#if data.user.is_superuser}
									<span class="rounded-full bg-[#FFF0F3] px-2.5 py-0.5 text-xs font-bold text-[#FF85A1]">
										管理员
									</span>
								{/if}
								{#if data.user.title}
									<span class="rounded-full bg-indigo-50 px-2.5 py-0.5 text-xs font-semibold text-indigo-600">
										{data.user.title}
									</span>
								{/if}
							</div>
							<div class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-slate-500">
								<span>ID: {data.user.id}</span>
								{#if data.user.userSchool || data.user.userClass}
									<span>· {[data.user.userSchool, data.user.userClass].filter(Boolean).join(' · ')}</span>
								{/if}
								{#if isSelf && auth.user?.email}
									<span>· {auth.user.email}</span>
								{/if}
							</div>
						</div>
					</div>

					<div class="flex flex-wrap gap-2 pb-1">
						{#if isSelf}
							<a
								href="/profile"
								class="rounded-xl bg-[#FF85A1] px-4 py-2 text-xs font-bold text-white shadow-xs transition hover:bg-[#f46688]"
							>
								编辑资料
							</a>
							<a
								href="/blacklist"
								class="rounded-xl border border-slate-200 bg-white px-3.5 py-2 text-xs font-semibold text-slate-600 hover:bg-slate-50"
							>
								黑名单
							</a>
							<a
								href="/messages"
								class="rounded-xl border border-slate-200 bg-white px-3.5 py-2 text-xs font-semibold text-slate-600 hover:bg-slate-50"
							>
								私信列表
							</a>
							{#if auth.user?.is_superuser}
								<a
									href="/admin"
									class="rounded-xl border border-[#FF85A1]/40 bg-[#FFF0F3] px-3.5 py-2 text-xs font-bold text-[#FF85A1] hover:bg-pink-100"
								>
									管理后台
								</a>
							{/if}
						{:else}
							<button
								type="button"
								onclick={handleToggleFollow}
								disabled={relation.is_blocked}
								class="cursor-pointer rounded-xl px-4 py-2 text-xs font-bold transition {relation.is_following
									? 'border border-slate-200 bg-white text-slate-700 hover:bg-slate-50'
									: 'bg-[#FF85A1] text-white hover:bg-[#f46688]'} disabled:opacity-40"
							>
								{relation.is_following ? '已关注' : '+ 关注TA'}
							</button>
							{#if !relation.is_blocked}
								<a
									href="/messages/{data.user.id}"
									class="rounded-xl bg-[#4CC9F0] px-4 py-2 text-xs font-bold text-white transition hover:opacity-90"
								>
									发私信
								</a>
							{/if}
							<button
								type="button"
								onclick={handleToggleBlock}
								class="cursor-pointer rounded-xl border border-rose-200 px-3 py-2 text-xs text-rose-600 hover:bg-rose-50"
							>
								{relation.is_blocked ? '取消拉黑' : '拉黑'}
							</button>
						{/if}

						<button
							type="button"
							onclick={handleToggleFollowingPanel}
							class="cursor-pointer rounded-xl border border-slate-200 bg-white px-3.5 py-2 text-xs font-semibold text-slate-600 hover:bg-slate-50"
						>
							关注列表 ({stats.following_count})
						</button>
					</div>
				</div>

				<!-- 5-Column Stats Bar -->
				<div class="mt-6 grid grid-cols-5 gap-2 rounded-2xl bg-slate-50/90 p-3 text-center">
					<div>
						<div class="text-lg font-extrabold text-[#4A4A4A]">{postTotals.posts}</div>
						<div class="text-[11px] text-slate-400">帖子</div>
					</div>
					<div>
						<div class="text-lg font-extrabold text-[#4A4A4A]">{postTotals.views}</div>
						<div class="text-[11px] text-slate-400">浏览</div>
					</div>
					<div>
						<div class="text-lg font-extrabold text-[#4A4A4A]">{postTotals.likes}</div>
						<div class="text-[11px] text-slate-400">获赞</div>
					</div>
					<div>
						<div class="text-lg font-extrabold text-[#4A4A4A]">{postTotals.favorites}</div>
						<div class="text-[11px] text-slate-400">收藏</div>
					</div>
					<div>
						<div class="text-lg font-extrabold text-[#FF85A1]">{stats.follower_count}</div>
						<div class="text-[11px] text-slate-400">粉丝</div>
					</div>
				</div>
			</div>
		</section>

		<!-- Two-Column Showcase Body -->
		<section class="grid gap-6 lg:grid-cols-[320px_1fr]">
			<div class="space-y-5">
				<!-- Personal Bio (Server-rendered Markdown!) -->
				<div class="rounded-2xl bg-white p-5 shadow-xs ring-1 ring-slate-100">
					<h2 class="mb-3 text-sm font-bold text-[#FF85A1]">个人简介</h2>
					{#if data.user.bio_html}
						<div class="prose-amine text-sm text-[#4A4A4A]">
							{@html data.user.bio_html}
						</div>
					{:else}
						<p class="text-xs text-slate-400">这个人很懒，还没有填写个人简介～</p>
					{/if}
				</div>

				{#if followingOpen}
					<div class="rounded-2xl bg-white p-5 shadow-xs ring-1 ring-slate-100 space-y-3">
						<div class="flex items-center justify-between">
							<h2 class="text-sm font-bold text-[#4CC9F0]">关注列表</h2>
							<button
								type="button"
								onclick={() => (followingOpen = false)}
								class="cursor-pointer text-xs text-slate-400 hover:text-slate-600"
							>
								收起
							</button>
						</div>
						{#if loadingFollowing}
							<p class="text-xs text-slate-400">加载中...</p>
						{:else if followingList.length === 0}
							<p class="text-xs text-slate-400">暂时还没有关注任何人。</p>
						{:else}
							<div class="space-y-2">
								{#each followingList as u (u.id)}
									<a
										href="/user/{u.id}"
										class="flex items-center justify-between rounded-xl bg-slate-50 px-3 py-2 text-xs transition hover:bg-[#FFF0F3]"
									>
										<span class="font-semibold text-slate-800">{u.username}</span>
										<span class="text-[#FF85A1]">主页 →</span>
									</a>
								{/each}
							</div>
						{/if}
					</div>
				{/if}

				<!-- Recent Activity Timeline -->
				<div class="rounded-2xl bg-white p-5 shadow-xs ring-1 ring-slate-100">
					<h2 class="mb-3 text-sm font-bold text-[#4A4A4A]">最新动态</h2>
					{#if recentActivities.length === 0}
						<p class="text-xs text-slate-400">暂无动态</p>
					{:else}
						<ul class="space-y-2.5 text-xs">
							{#each recentActivities as act (act.id)}
								<li class="flex items-start gap-2">
									<span class="shrink-0 rounded bg-[#FFF0F3] px-1.5 py-0.5 text-[10px] font-bold text-[#FF85A1]">
										发布
									</span>
									<a
										href="/post/{act.id}"
										class="line-clamp-1 flex-1 font-medium text-slate-700 hover:text-[#FF85A1]"
									>
										《{act.title}》
									</a>
									<span class="shrink-0 text-[10px] text-slate-400">
										{act.created_at.slice(0, 10)}
									</span>
								</li>
							{/each}
						</ul>
					{/if}
				</div>
			</div>

			<!-- Author's Posts Grid -->
			<div class="rounded-2xl bg-white p-5 shadow-xs ring-1 ring-slate-100 space-y-4">
				<div class="flex items-center justify-between">
					<h2 class="text-base font-bold text-[#4A4A4A]">
						{isSelf ? '我发布的帖子' : 'TA 的帖子'} ({data.posts.length})
					</h2>
					{#if isSelf}
						<a
							href="/editor"
							class="rounded-full bg-[#FFF0F3] px-3 py-1 text-xs font-bold text-[#FF85A1] hover:bg-pink-100"
						>
							+ 写新帖
						</a>
					{/if}
				</div>

				{#if relation.is_blocked}
					<p class="rounded-xl bg-rose-50 p-4 text-xs text-rose-600">
						你已拉黑该用户，帖子内容已隐藏。
					</p>
				{:else if data.posts.length === 0}
					<div class="rounded-2xl border border-dashed border-slate-200 p-10 text-center text-xs text-slate-400">
						暂无发布内容
					</div>
				{:else}
					<div class="grid gap-3.5 sm:grid-cols-2">
						{#each data.posts as post (post.id)}
							<a href="/post/{post.id}" class="amine-post-card group flex flex-col p-4">
								{#if post.category}
									<span
										style="background:{getCategoryStyle(post.category).bg};color:{getCategoryStyle(post.category).text}"
										class="mb-2 inline-block w-fit rounded-xl px-2.5 py-0.5 text-[11px] font-bold"
									>
										{post.category}
									</span>
								{/if}
								<h3 class="line-clamp-2 text-sm font-bold text-[#4A4A4A] group-hover:text-[#FF85A1]">
									{post.title}
								</h3>
								<p class="mt-1.5 line-clamp-2 flex-1 text-xs text-slate-500">
									{post.summary || '点击查看全文...'}
								</p>
								<div class="mt-3 flex items-center justify-between text-[11px] text-slate-400">
									<span>{post.created_at.slice(0, 10)}</span>
									<span>👁 {post.views} · ♥ {post.likes} · 💬 {post.replies}</span>
								</div>
							</a>
						{/each}
					</div>
				{/if}
			</div>
		</section>
	</div>
{/if}
