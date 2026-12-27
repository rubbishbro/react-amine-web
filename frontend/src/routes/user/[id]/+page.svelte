<script lang="ts">
	import { tick } from 'svelte';
	import { slide } from 'svelte/transition';
	import { page } from '$app/state';
	import Pagination from '$lib/components/Pagination.svelte';
	import { postLink } from '$lib/pagination';
	import { goto } from '$app/navigation';
	import { renderMathInElement } from '$lib/markdown/renderMath';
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
	import { realtime } from '$lib/stores/realtime.svelte';
	import { formatRelativeTime } from '$lib/time';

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
	let userOnline = $derived(
		Boolean(
			data.user &&
				(realtime.isOnline(data.user.id) || (isSelf && realtime.status === 'connected'))
		)
	);
	let userLastSeen = $derived(data.user ? realtime.lastSeen(data.user.id) : null);

	let recentActivities = $derived(relation.is_blocked ? [] : data.recent);
	let coverBg = $derived(data.user?.cover_url || data.user?.avatar_url || '');

	// Auto-link bare https:// URLs in server-sanitized bio_html without touching existing <a> tags
	function linkifyBioHtml(html: string): string {
		if (!html) return '';
		return html
			.split(/(<[^>]+>)/g)
			.map((part, idx, arr) => {
				if (part.startsWith('<')) return part;
				const prevTag = arr[idx - 1]?.toLowerCase() ?? '';
				if (prevTag.startsWith('<a ')) return part;
				return part.replace(
					/(https?:\/\/[^\s<>"'，。；、）)]+)/g,
					'<a href="$1" target="_blank" rel="noopener noreferrer">$1</a>'
				);
			})
			.join('');
	}

	let renderedBioHtml = $derived(linkifyBioHtml(data.user?.bio_html ?? ''));
	let bioEl = $state<HTMLElement | null>(null);

	$effect(() => {
		const html = renderedBioHtml;
		const el = bioEl;
		if (!html || !el) return;
		void tick().then(() => renderMathInElement(el));
	});

	$effect(() => {
		stats = data.stats ?? { follower_count: 0, following_count: 0 };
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
	<div class="amine-surface p-10 text-center text-sm text-slate-500">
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
		<section class="amine-surface overflow-hidden">
			<!-- Cover Banner -->
			<div
				class="relative h-40 w-full sm:h-48"
				style={coverBg
					? `background: linear-gradient(125deg, rgba(15,23,42,0.32), rgba(30,27,75,0.52)), url('${coverBg}') center/cover no-repeat`
					: 'background: linear-gradient(125deg, #f45d8b 0%, #8b7cf6 52%, #38bdf8 100%)'}
			>
				<div class="pointer-events-none absolute inset-0 bg-gradient-to-t from-black/20 via-transparent to-transparent"></div>
			</div>

			<!-- Profile Header Bar: ONLY the avatar overlaps the banner; name/badges sit cleanly on white -->
			<div class="px-5 pb-6 sm:px-8">
				<div class="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
					<div class="flex items-start gap-4">
						<div class="relative -mt-12 h-24 w-24 shrink-0 overflow-hidden rounded-full border-4 border-white bg-[#FFF0F5] shadow-md ring-1 ring-slate-200/70 sm:-mt-14 sm:h-28 sm:w-28">
							{#if data.user.avatar_url}
								<img
									src={data.user.avatar_url}
									alt={data.user.username}
									width="112"
									height="112"
									class="h-full w-full object-cover"
								/>
							{:else}
								<div class="flex h-full w-full items-center justify-center bg-gradient-to-br from-[#FFF0F5] to-[#FFE2EC] text-3xl font-extrabold text-[#F04E7C]">
									{data.user.username.slice(0, 1).toUpperCase()}
								</div>
							{/if}
						</div>

						<div class="pt-3">
							<div class="flex flex-wrap items-center gap-2">
								<h1 class="text-xl font-extrabold tracking-tight text-slate-800 sm:text-2xl">
									{data.user.username}
								</h1>
								{#if userOnline}
									<span class="inline-flex items-center gap-1 rounded-full bg-emerald-50 px-2.5 py-0.5 text-[11px] font-bold text-emerald-700 ring-1 ring-emerald-200/80">
										<span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
										<span>在线</span>
									</span>
								{:else if userLastSeen}
									<span class="rounded-full bg-slate-100 px-2.5 py-0.5 text-[11px] font-medium text-slate-500">
										最近在线 {formatRelativeTime(userLastSeen)}
									</span>
								{/if}
								{#if data.user.is_superuser}
									<span class="rounded-full bg-[#FFF0F5] px-2.5 py-0.5 text-[11px] font-bold text-[#F04E7C] ring-1 ring-[#FF6B93]/25">
										管理员
									</span>
								{/if}
								{#if data.user.title}
									<span class="rounded-full bg-indigo-50 px-2.5 py-0.5 text-[11px] font-semibold text-indigo-600 ring-1 ring-indigo-200/70">
										{data.user.title}
									</span>
								{/if}
							</div>

							<div class="mt-1.5 flex flex-wrap items-center gap-x-2.5 gap-y-1 text-xs text-slate-500">
								<span class="font-medium text-slate-400">UID {data.user.id}</span>
								{#if isSelf && auth.user && (auth.user.userSchool || auth.user.userClass)}
									<span class="text-slate-300">·</span>
									<span>{[auth.user.userSchool, auth.user.userClass].filter(Boolean).join(' · ')}</span>
								{/if}
								{#if isSelf && auth.user?.email}
									<span class="text-slate-300">·</span>
									<span class="text-slate-400">{auth.user.email}</span>
								{/if}
							</div>
						</div>
					</div>

					<!-- Action Buttons -->
					<div class="flex flex-wrap items-center gap-2 pt-1 sm:pb-1">
						{#if isSelf}
							<a
								href="/profile"
								class="amine-btn-primary rounded-xl px-4 py-2 text-xs font-bold"
							>
								编辑资料
							</a>
							<a
								href="/messages"
								class="rounded-xl border border-slate-200 bg-white px-3.5 py-2 text-xs font-semibold text-slate-600 transition hover:border-slate-300 hover:bg-slate-50"
							>
								私信列表
							</a>
							<a
								href="/blacklist"
								class="rounded-xl border border-slate-200 bg-white px-3.5 py-2 text-xs font-semibold text-slate-600 transition hover:border-slate-300 hover:bg-slate-50"
							>
								黑名单
							</a>
							{#if auth.user?.is_superuser}
								<a
									href="/admin"
									class="rounded-xl border border-[#FF6B93]/35 bg-[#FFF0F5] px-3.5 py-2 text-xs font-bold text-[#F04E7C] transition hover:bg-pink-100"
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
									: 'amine-btn-primary'} disabled:opacity-40"
							>
								{relation.is_following ? '已关注' : '+ 关注TA'}
							</button>
							{#if !relation.is_blocked}
								<a
									href="/messages/{data.user.id}"
									class="rounded-xl bg-sky-500 px-4 py-2 text-xs font-bold text-white shadow-xs transition hover:bg-sky-600"
								>
									发私信
								</a>
							{/if}
							<button
								type="button"
								onclick={handleToggleBlock}
								class="cursor-pointer rounded-xl border border-rose-200 px-3 py-2 text-xs font-medium text-rose-600 transition hover:bg-rose-50"
							>
								{relation.is_blocked ? '取消拉黑' : '拉黑'}
							</button>
						{/if}

						<button
							type="button"
							onclick={handleToggleFollowingPanel}
							class="cursor-pointer rounded-xl border px-3.5 py-2 text-xs font-semibold transition {followingOpen
								? 'border-sky-300 bg-sky-50 text-sky-700'
								: 'border-slate-200 bg-white text-slate-600 hover:border-slate-300 hover:bg-slate-50'}"
						>
							关注 ({stats.following_count})
						</button>
					</div>
				</div>

				<!-- 5-Column Stats Bar -->
				<div class="mt-6 grid grid-cols-5 divide-x divide-slate-200/70 rounded-2xl border border-slate-100 bg-slate-50/80 py-3.5 text-center">
					<div class="px-1">
						<div class="text-lg font-extrabold text-slate-800">{data.stats?.post_count ?? data.total}</div>
						<div class="mt-0.5 text-[11px] font-medium text-slate-500">帖子</div>
					</div>
					<div class="px-1">
						<div class="text-lg font-extrabold text-slate-800">{data.stats?.views ?? '—'}</div>
						<div class="mt-0.5 text-[11px] font-medium text-slate-500">浏览</div>
					</div>
					<div class="px-1">
						<div class="text-lg font-extrabold text-slate-800">{data.stats?.likes ?? '—'}</div>
						<div class="mt-0.5 text-[11px] font-medium text-slate-500">获赞</div>
					</div>
					<div class="px-1">
						<div class="text-lg font-extrabold text-slate-800">{data.stats?.favorites ?? '—'}</div>
						<div class="mt-0.5 text-[11px] font-medium text-slate-500">收藏</div>
					</div>
					<div class="px-1">
						<div class="text-lg font-extrabold text-[#F04E7C]">{stats.follower_count}</div>
						<div class="mt-0.5 text-[11px] font-medium text-slate-500">粉丝</div>
					</div>
				</div>
			</div>
		</section>

		<!-- Two-Column Showcase Body (items-start prevents empty vertical stretching!) -->
		<section class="grid gap-6 lg:grid-cols-[340px_1fr] lg:items-start">
			<div class="space-y-5">
				<!-- Personal Bio (Server-rendered Markdown + auto-linked URLs) -->
				<div class="amine-surface p-5">
					<div class="mb-3 flex items-center gap-2">
						<span class="h-4 w-1 rounded-full bg-[#FF6B93]"></span>
						<h2 class="text-sm font-bold text-slate-800">个人简介</h2>
					</div>
					{#if renderedBioHtml}
						<div bind:this={bioEl} class="prose-amine break-words text-sm text-slate-700">
							{@html renderedBioHtml}
						</div>
					{:else}
						<p class="text-xs text-slate-400">这个人很懒，还没有填写个人简介～</p>
					{/if}
				</div>

				{#if followingOpen}
					<div transition:slide={{ duration: 180 }} class="amine-surface space-y-3 p-5">
						<div class="flex items-center justify-between">
							<div class="flex items-center gap-2">
								<span class="h-4 w-1 rounded-full bg-sky-400"></span>
								<h2 class="text-sm font-bold text-slate-800">关注列表</h2>
							</div>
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
										class="flex items-center justify-between rounded-xl border border-slate-100 bg-slate-50/80 px-3 py-2 text-xs transition hover:border-[#FF6B93]/35 hover:bg-[#FFF0F5]"
									>
										<div class="flex items-center gap-2">
											<span class="inline-flex h-6 w-6 items-center justify-center rounded-full bg-[#FFF0F5] text-[10px] font-bold text-[#F04E7C]">
												{u.username.slice(0, 1).toUpperCase()}
											</span>
											<span class="font-semibold text-slate-800">{u.username}</span>
										</div>
										<span class="font-medium text-[#F04E7C]">主页 →</span>
									</a>
								{/each}
							</div>
						{/if}
					</div>
				{/if}

				<!-- Recent Activity Timeline -->
				<div class="amine-surface p-5">
					<div class="mb-3 flex items-center gap-2">
						<span class="h-4 w-1 rounded-full bg-violet-400"></span>
						<h2 class="text-sm font-bold text-slate-800">最新动态</h2>
					</div>
					{#if recentActivities.length === 0}
						<p class="text-xs text-slate-400">暂无动态</p>
					{:else}
						<ul class="space-y-2.5 text-xs">
							{#each recentActivities as act (act.id)}
								<li class="flex items-center gap-2 rounded-xl px-1.5 py-1 transition hover:bg-slate-50">
									<span class="shrink-0 rounded-md bg-[#FFF0F5] px-1.5 py-0.5 text-[10px] font-bold text-[#F04E7C]">
										发布
									</span>
									<a
										href={postLink(act.id, page.url)}
										class="line-clamp-1 flex-1 font-medium text-slate-700 transition-colors hover:text-[#F04E7C]"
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
			<div id="author-posts" class="amine-surface scroll-mt-36 space-y-4 p-5 sm:p-6">
				<div class="flex items-center justify-between border-b border-slate-100 pb-3.5">
					<h2 class="text-base font-extrabold text-slate-800">
						{isSelf ? '我发布的帖子' : 'TA 的帖子'}
						<span class="ml-1 text-sm font-semibold text-slate-400">({data.total})</span>
					</h2>
					{#if isSelf}
						<a
							href="/editor"
							class="rounded-full bg-[#FFF0F5] px-3.5 py-1 text-xs font-bold text-[#F04E7C] ring-1 ring-[#FF6B93]/25 transition hover:bg-pink-100"
						>
							+ 写新帖
						</a>
					{/if}
				</div>

				{#if relation.is_blocked}
					<p class="rounded-xl bg-rose-50 p-4 text-xs text-rose-600">
						你已拉黑该用户，帖子内容已隐藏。
					</p>
				{:else if data.postsError}
					<p class="text-center text-sm text-slate-500">帖子加载失败，请稍后重试。</p>
				{:else if data.posts.length === 0}
					<div class="rounded-2xl border border-dashed border-slate-200 bg-slate-50/60 p-10 text-center text-xs text-slate-400">
						暂无发布内容
					</div>
				{:else}
					<div class="grid gap-3.5 sm:grid-cols-2">
						{#each data.posts as post (post.id)}
							<a href={postLink(post.id, page.url)} class="amine-post-card group flex flex-col p-4">
								<div class="mb-2 flex items-center justify-between gap-2">
									{#if post.category}
										<span
											style="background:{getCategoryStyle(post.category).bg};color:{getCategoryStyle(post.category).text}"
											class="inline-block w-fit rounded-lg px-2.5 py-0.5 text-[11px] font-bold"
										>
											{post.category}
										</span>
									{:else}
										<span></span>
									{/if}
									<span class="text-[11px] text-slate-400">{post.created_at.slice(0, 10)}</span>
								</div>
								<h3 class="line-clamp-2 text-sm font-bold text-slate-800 transition-colors group-hover:text-[#F04E7C]">
									{post.title}
								</h3>
								<p class="mt-1.5 line-clamp-2 flex-1 text-xs leading-relaxed text-slate-500">
									{post.summary || '点击查看全文...'}
								</p>
								<div class="mt-3 flex items-center justify-end gap-3 border-t border-slate-100 pt-2.5 text-[11px] font-medium text-slate-500">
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
							</a>
						{/each}
					</div>
					<Pagination total={data.total} limit={data.limit} label="个人主页帖子分页" anchor="#author-posts" />
				{/if}
			</div>
		</section>
	</div>
{/if}
