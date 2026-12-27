<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import type { PageData } from './$types';
	import type { ForumSort } from './+page';
	import { ALL_BOARD, CATEGORIES, getBoardMeta } from '$lib/config/categories';
	import Pagination from '$lib/components/Pagination.svelte';
	import PostGrid from '$lib/components/PostGrid.svelte';
	import UserAvatar from '$lib/components/UserAvatar.svelte';
	import { postLink } from '$lib/pagination';
	import { formatExactTime, formatRelativeTime } from '$lib/time';

	const VIEW_STORAGE_KEY = 'amine_forum_view';

	const SORT_OPTIONS: Array<{ key: ForumSort; label: string; icon: string }> = [
		{ key: 'active', label: '最新回复', icon: '💬' },
		{ key: 'latest', label: '最新发布', icon: '🕒' },
		{ key: 'hot', label: '热门讨论', icon: '🔥' }
	];

	const QUICK_SHORTCUTS = [
		{
			href: '/guide',
			icon: '📖',
			title: 'Markdown 与公式指南',
			desc: '发帖排版语法 · LaTeX 数学公式示例',
			tint: 'from-pink-50/90 to-rose-50/40 border-pink-100/90 hover:border-[#FF6B93]/45'
		},
		{
			href: '/about',
			icon: '✨',
			title: '社团介绍与招新',
			desc: '认识 E=mc² 动漫社与活动日常',
			tint: 'from-violet-50/90 to-indigo-50/40 border-violet-100/90 hover:border-violet-300'
		},
		{
			href: '/anime',
			icon: '📺',
			title: '季度新番导视',
			desc: '同步每日放送表与追番讨论',
			tint: 'from-sky-50/90 to-cyan-50/40 border-sky-100/90 hover:border-sky-300'
		}
	];

	let { data }: { data: PageData } = $props();

	let viewMode = $state<'list' | 'card'>('list');
	let transitionClass = $state<'amine-board-morph' | 'amine-slide-next' | 'amine-slide-prev'>(
		'amine-board-morph'
	);
	let forumTopEl = $state<HTMLElement | null>(null);

	let prevCategory = '';
	let prevSort: ForumSort = 'active';
	let prevPage = 1;
	let initializedNav = false;

	const allBoards = [ALL_BOARD, ...CATEGORIES];

	let activeBoard = $derived(getBoardMeta(data.category));
	let listKey = $derived(`${data.category || 'all'}-${data.sort}-${data.current}-${viewMode}`);
	let totalPages = $derived(Math.max(1, Math.ceil(data.pageData.total / data.pageData.limit)));

	let pinnedPosts = $derived(data.pageData.items.filter((p) => p.is_pinned));
	let regularPosts = $derived(data.pageData.items.filter((p) => !p.is_pinned));

	let editorHref = $derived(
		data.category ? `/editor?category=${encodeURIComponent(data.category)}` : '/editor'
	);

	function boardHref(boardKey: string): string {
		const params = new URLSearchParams();
		if (boardKey) params.set('category', boardKey);
		if (data.sort !== 'active') params.set('sort', data.sort);
		const qs = params.toString();
		return qs ? `/posts?${qs}` : '/posts';
	}

	function sortHref(sortKey: ForumSort): string {
		const params = new URLSearchParams();
		if (data.category) params.set('category', data.category);
		if (sortKey !== 'active') params.set('sort', sortKey);
		const qs = params.toString();
		return qs ? `/posts?${qs}` : '/posts';
	}

	function boardCount(boardKey: string): number {
		if (!boardKey) return data.pageData.all_count ?? data.pageData.total;
		return data.pageData.category_counts?.[boardKey] ?? 0;
	}

	function isHotPost(post: { replies: number; likes: number }): boolean {
		return post.replies >= 5 || post.likes >= 5;
	}

	function authorDisplayName(post: { author?: { username?: string | null } | null }): string {
		return post.author?.username ?? '匿名社员';
	}

	function setViewMode(mode: 'list' | 'card') {
		if (viewMode === mode) return;
		viewMode = mode;
		transitionClass = 'amine-board-morph';
		try {
			localStorage.setItem(VIEW_STORAGE_KEY, mode);
		} catch {
			// ignore storage errors
		}
	}

	onMount(() => {
		try {
			const saved = localStorage.getItem(VIEW_STORAGE_KEY);
			if (saved === 'list' || saved === 'card') {
				viewMode = saved;
			}
		} catch {
			// ignore
		}
	});

	$effect(() => {
		const nextCat = data.category;
		const nextSort = data.sort;
		const nextPage = data.current;
		if (!initializedNav) {
			prevCategory = nextCat;
			prevSort = nextSort;
			prevPage = nextPage;
			initializedNav = true;
			return;
		}
		if (nextCat !== prevCategory || nextSort !== prevSort) {
			transitionClass = 'amine-board-morph';
		} else if (nextPage > prevPage) {
			transitionClass = 'amine-slide-next';
		} else if (nextPage < prevPage) {
			transitionClass = 'amine-slide-prev';
		} else {
			transitionClass = 'amine-board-morph';
		}

		if (nextCat !== prevCategory || nextSort !== prevSort || nextPage !== prevPage) {
			if (forumTopEl && forumTopEl.getBoundingClientRect().top < 0) {
				forumTopEl.scrollIntoView({ behavior: 'smooth', block: 'start' });
			}
		}

		prevCategory = nextCat;
		prevSort = nextSort;
		prevPage = nextPage;
	});
</script>

<svelte:head>
	<title>{activeBoard.label} · 第 {data.current} 页 | E=mc² 动漫社论坛</title>
</svelte:head>

<section
	bind:this={forumTopEl}
	style="--board-accent:{activeBoard.accent};--board-dark:{activeBoard.dark};--board-soft:{activeBoard.soft};--board-ring:{activeBoard.ring};--board-grad:{activeBoard.grad};--board-shadow:{activeBoard.shadow}"
	class="grid scroll-mt-24 grid-cols-1 gap-5 lg:grid-cols-[232px_1fr] lg:items-start"
>
	<aside
		aria-label="论坛板块导航"
		class="amine-surface min-w-0 p-2.5 lg:sticky lg:top-20 lg:p-3"
	>
		<div class="hidden items-center justify-between px-2.5 pt-1 pb-2 text-[11px] font-extrabold tracking-wider text-slate-400 lg:flex">
			<span>社团板块大厅</span>
			{#if !data.error}
				<span class="font-semibold text-slate-400/80">{data.pageData.all_count} 帖</span>
			{/if}
		</div>

		<nav class="flex gap-1.5 overflow-x-auto pb-0.5 lg:flex-col lg:gap-1 lg:overflow-visible lg:pb-0">
			{#each allBoards as board (board.key || '__all')}
				<a
					href={boardHref(board.key)}
					aria-current={data.category === board.key ? 'page' : undefined}
					style="--item-accent:{board.accent};--item-dark:{board.dark};--item-soft:{board.soft};--item-ring:{board.ring}"
					class="board-nav-item relative flex shrink-0 items-center justify-between gap-2 whitespace-nowrap rounded-xl px-3 py-2 text-xs font-semibold transition-all duration-150 lg:w-full lg:text-[13px] {data.category === board.key
						? 'board-nav-active font-extrabold'
						: 'text-slate-600 hover:bg-slate-50 hover:text-slate-900'}"
				>
					<span class="flex items-center gap-2">
						<span class="text-sm leading-none" aria-hidden="true">{board.icon}</span>
						<span>{board.label}</span>
					</span>
					{#if !data.error}
						{#if data.category === board.key}
							<span
								style="background:{board.accent}"
								class="rounded-full px-2 py-0.5 text-[10px] font-bold text-white tabular-nums"
							>
								{boardCount(board.key)}
							</span>
						{:else}
							<span class="rounded-full bg-slate-100/90 px-1.5 py-0.5 text-[10px] font-semibold text-slate-400 tabular-nums">
								{boardCount(board.key)}
							</span>
						{/if}
					{/if}
				</a>
			{/each}
		</nav>

		{#if !data.error && data.pageData.pulse}
			<div class="mt-3 hidden border-t border-slate-100 pt-3 lg:block">
				<div class="mb-2 flex items-center justify-between px-2 text-[11px] font-extrabold tracking-wider text-slate-400">
					<span>社区动态</span>
					<span class="inline-flex items-center gap-1 font-semibold text-emerald-600">
						<span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
						<span>今日 +{data.pageData.pulse.today_posts}</span>
					</span>
				</div>

				<div class="grid grid-cols-2 gap-1.5 px-1">
					<div class="rounded-xl bg-slate-50/90 px-2.5 py-2 text-center">
						<div class="text-sm font-extrabold text-slate-800 tabular-nums">
							{data.pageData.all_count}
						</div>
						<div class="text-[10px] font-medium text-slate-400">主题帖</div>
					</div>
					<div class="rounded-xl bg-slate-50/90 px-2.5 py-2 text-center">
						<div class="text-sm font-extrabold text-slate-800 tabular-nums">
							{data.pageData.pulse.total_users}
						</div>
						<div class="text-[10px] font-medium text-slate-400">社团成员</div>
					</div>
				</div>

				{#if data.pageData.pulse.active_members.length > 0}
					<div class="mt-2.5 px-2">
						<div class="mb-1.5 text-[10px] font-semibold text-slate-400">最近活跃社员</div>
						<div class="flex flex-wrap items-center gap-1.5">
							{#each data.pageData.pulse.active_members as member (member.id)}
								<a
									href="/user/{member.id}"
									title="{member.username}{member.title ? ` · ${member.title}` : ''}"
									class="rounded-full ring-2 ring-white transition hover:z-10 hover:scale-110 hover:ring-[#FF6B93]/45"
								>
									<UserAvatar src={member.avatar_url} name={member.username} size={26} />
								</a>
							{/each}
						</div>
					</div>
				{/if}
			</div>
		{/if}
	</aside>

	<div class="min-w-0 space-y-4">
		<div
			style="background:{activeBoard.grad};box-shadow:0 12px 26px {activeBoard.shadow}, inset 0 1px 0 rgba(255,255,255,0.28)"
			class="relative overflow-hidden rounded-[20px] px-5 py-5 text-white transition-all duration-300 sm:px-7 sm:py-6"
		>
			<div
				class="pointer-events-none absolute inset-0 opacity-[0.16] board-pattern-{activeBoard.pattern}"
				aria-hidden="true"
			></div>

			<div class="relative z-10 flex flex-wrap items-center justify-between gap-4">
				<div class="flex min-w-0 items-center gap-3.5">
					<div
						class="flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl border border-white/35 bg-white/20 text-2xl backdrop-blur-xs"
						aria-hidden="true"
					>
						{activeBoard.icon}
					</div>
					<div class="min-w-0">
						<div class="flex flex-wrap items-center gap-2">
							<h1 class="text-xl font-extrabold tracking-tight drop-shadow-xs sm:text-2xl">
								{activeBoard.label}
							</h1>
							{#if !data.error}
								<span class="rounded-full border border-white/30 bg-white/20 px-2.5 py-0.5 text-[11px] font-bold">
									{data.pageData.total} 篇主题
								</span>
								{#if totalPages > 1}
									<span class="rounded-full border border-white/25 bg-black/10 px-2.5 py-0.5 text-[11px] font-semibold">
										第 {data.current} / {totalPages} 页
									</span>
								{/if}
							{/if}
						</div>
						<p class="mt-1 text-xs leading-relaxed text-white/92 sm:text-[13px]">
							{activeBoard.slogan}
						</p>
					</div>
				</div>

				<a
					href={editorHref}
					style="color:{activeBoard.dark}"
					class="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-white px-4 py-2 text-xs font-extrabold shadow-md transition duration-200 hover:-translate-y-0.5 hover:shadow-lg"
				>
					<span aria-hidden="true">＋</span>
					<span>{data.category ? `在「${data.category}」发帖` : '发布新帖'}</span>
				</a>
			</div>
		</div>

		<!-- Compact 3-Card Pinned Guide & Club Shortcut Strip -->
		<div class="grid gap-2.5 sm:grid-cols-3">
			{#each QUICK_SHORTCUTS as card (card.href)}
				<a
					href={card.href}
					class="group flex items-center gap-3 rounded-2xl border bg-gradient-to-br px-3.5 py-2.5 transition duration-150 hover:-translate-y-0.5 hover:shadow-xs {card.tint}"
				>
					<span
						class="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-white text-lg shadow-2xs"
						aria-hidden="true"
					>
						{card.icon}
					</span>
					<div class="min-w-0">
						<div class="truncate text-xs font-extrabold text-slate-800 group-hover:text-[#F04E7C]">
							{card.title}
						</div>
						<div class="truncate text-[11px] text-slate-500">
							{card.desc}
						</div>
					</div>
				</a>
			{/each}
		</div>

		{#if !data.error && pinnedPosts.length > 0}
			<div
				style="background:linear-gradient(90deg, {activeBoard.soft}, #ffffff 72%);border-color:{activeBoard.ring}"
				class="rounded-2xl border px-3.5 py-2 transition-colors duration-300"
			>
				{#each pinnedPosts as pin (pin.id)}
					<a
						href={postLink(pin.id, page.url)}
						class="group flex items-center justify-between gap-3 border-b border-dashed border-slate-200/80 py-2 text-xs last:border-b-0 sm:text-[13px]"
					>
						<div class="flex min-w-0 items-center gap-2">
							<span
								style="background:{activeBoard.accent}"
								class="shrink-0 rounded-md px-1.5 py-0.5 text-[10px] font-extrabold text-white"
							>
								置顶
							</span>
							<span class="truncate font-bold text-slate-800 transition-colors group-hover:text-[var(--board-dark)]">
								{pin.title}
							</span>
						</div>
						<span
							title={formatExactTime(pin.last_reply_at ?? pin.created_at)}
							class="shrink-0 text-[11px] text-slate-400"
						>
							{pin.author?.username ?? '匿名社员'} · {formatRelativeTime(pin.last_reply_at ?? pin.created_at)} · 💬 {pin.replies}
						</span>
					</a>
				{/each}
			</div>
		{/if}

		<!-- Sort Tabs + View Switcher Bar -->
		<div class="flex flex-wrap items-center justify-between gap-2.5">
			<div class="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="帖子排序方式">
				{#each SORT_OPTIONS as opt (opt.key)}
					<a
						href={sortHref(opt.key)}
						role="tab"
						aria-selected={data.sort === opt.key}
						class="inline-flex items-center gap-1 rounded-xl px-3 py-1.5 text-xs font-bold transition {data.sort === opt.key
							? 'sort-tab-active'
							: 'bg-white/80 text-slate-500 ring-1 ring-slate-200/80 hover:bg-white hover:text-slate-800'}"
					>
						<span aria-hidden="true">{opt.icon}</span>
						<span>{opt.label}</span>
					</a>
				{/each}
			</div>

			<div
				class="inline-flex rounded-xl bg-slate-100/90 p-0.5 text-xs font-bold"
				role="group"
				aria-label="切换帖子展示视图"
			>
				<button
					type="button"
					onclick={() => setViewMode('list')}
					class="cursor-pointer rounded-lg px-3 py-1.5 transition {viewMode === 'list'
						? 'bg-white text-[var(--board-dark)] shadow-2xs'
						: 'text-slate-500 hover:text-slate-800'}"
				>
					☰ 论坛列表
				</button>
				<button
					type="button"
					onclick={() => setViewMode('card')}
					class="cursor-pointer rounded-lg px-3 py-1.5 transition {viewMode === 'card'
						? 'bg-white text-[var(--board-dark)] shadow-2xs'
						: 'text-slate-500 hover:text-slate-800'}"
				>
					⊞ 卡片画廊
				</button>
			</div>
		</div>

		{#if data.error}
			<div class="rounded-2xl border border-amber-200 bg-amber-50 p-5 text-sm text-amber-800">
				加载帖子失败：{data.error}
			</div>
		{:else if data.pageData.items.length === 0}
			<div
				style="border-color:{activeBoard.ring};background:linear-gradient(180deg, {activeBoard.soft}, #ffffff 65%)"
				class="rounded-2xl border border-dashed p-12 text-center"
			>
				<div class="mx-auto mb-2 flex h-12 w-12 items-center justify-center rounded-2xl bg-white text-2xl shadow-xs">
					{activeBoard.icon}
				</div>
				<p class="text-sm font-bold text-slate-700">
					「{activeBoard.label}」暂时还没有帖子
				</p>
				<a
					href={editorHref}
					style="background:{activeBoard.accent}"
					class="mt-4 inline-flex items-center gap-1 rounded-full px-5 py-2 text-xs font-bold text-white shadow-sm transition hover:-translate-y-0.5"
				>
					＋ 发布第一篇
				</a>
			</div>
		{:else}
			{#key listKey}
				<div class={transitionClass}>
					{#if viewMode === 'list'}
						{#if regularPosts.length > 0}
							<div class="amine-surface overflow-hidden">
								{#each regularPosts as post (post.id)}
									<a
										href={postLink(post.id, page.url)}
										class="thread-row group grid grid-cols-[40px_1fr] items-center gap-3.5 border-b border-slate-100 border-l-[3px] border-l-transparent px-4 py-3.5 transition-colors duration-150 last:border-b-0 sm:grid-cols-[42px_1fr_auto] sm:px-5 sm:py-4"
									>
										<UserAvatar
											src={post.author?.avatar_url}
											name={authorDisplayName(post)}
											size={40}
											className="shadow-xs"
										/>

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
												{#if isHotPost(post)}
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
												<span class="font-semibold text-slate-600">{authorDisplayName(post)}</span>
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
								{/each}
							</div>
						{/if}
					{:else}
						<PostGrid posts={regularPosts.length > 0 ? regularPosts : data.pageData.items} />
					{/if}
				</div>
			{/key}

			<Pagination
				total={data.pageData.total}
				limit={data.pageData.limit}
				label="帖子分页"
				keyboard
				accent={activeBoard.accent}
				accentDark={activeBoard.dark}
				accentSoft={activeBoard.soft}
				accentRing={activeBoard.ring}
			/>
		{/if}
	</div>
</section>

<style>
	.board-nav-active {
		background: var(--item-soft);
		color: var(--item-dark);
		box-shadow: inset 0 0 0 1px var(--item-ring);
	}

	@media (min-width: 1024px) {
		.board-nav-active::before {
			content: '';
			position: absolute;
			left: 0;
			top: 7px;
			bottom: 7px;
			width: 3.5px;
			border-radius: 0 4px 4px 0;
			background: var(--item-accent);
		}
	}

	.sort-tab-active {
		background: var(--board-soft);
		color: var(--board-dark);
		box-shadow: inset 0 0 0 1px var(--board-ring);
	}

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
