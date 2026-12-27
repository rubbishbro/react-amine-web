<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import type { PageData } from './$types';
	import { ALL_BOARD, CATEGORIES, getBoardMeta } from '$lib/config/categories';
	import Pagination from '$lib/components/Pagination.svelte';
	import PostGrid from '$lib/components/PostGrid.svelte';
	import { postLink } from '$lib/pagination';

	const VIEW_STORAGE_KEY = 'amine_forum_view';
	const AVATAR_PALETTE = [
		'#f43f5e',
		'#8b5cf6',
		'#0ea5e9',
		'#10b981',
		'#f59e0b',
		'#ec4899',
		'#6366f1'
	];

	let { data }: { data: PageData } = $props();

	let viewMode = $state<'list' | 'card'>('list');
	let transitionClass = $state<'amine-board-morph' | 'amine-slide-next' | 'amine-slide-prev'>(
		'amine-board-morph'
	);
	let forumTopEl = $state<HTMLElement | null>(null);

	let prevCategory = '';
	let prevPage = 1;
	let initializedNav = false;

	const allBoards = [ALL_BOARD, ...CATEGORIES];

	let activeBoard = $derived(getBoardMeta(data.category));
	let listKey = $derived(`${data.category || 'all'}-${data.current}-${viewMode}`);
	let totalPages = $derived(Math.max(1, Math.ceil(data.pageData.total / data.pageData.limit)));

	// Separate pinned announcements cleanly from regular discussion threads on page 1
	let pinnedPosts = $derived(data.pageData.items.filter((p) => p.is_pinned));
	let regularPosts = $derived(data.pageData.items.filter((p) => !p.is_pinned));

	let editorHref = $derived(
		data.category ? `/editor?category=${encodeURIComponent(data.category)}` : '/editor'
	);

	function isHotPost(post: { replies: number; likes: number }): boolean {
		return post.replies >= 5 || post.likes >= 5;
	}

	function authorDisplayName(post: { author?: { username?: string | null } | null }): string {
		return post.author?.username ?? '匿名社员';
	}

	function avatarBg(name: string): string {
		let hash = 0;
		for (let i = 0; i < name.length; i++) {
			hash = (hash * 31 + name.charCodeAt(i)) >>> 0;
		}
		return AVATAR_PALETTE[hash % AVATAR_PALETTE.length];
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

	// Track board/page changes for directional slide animation + smooth scroll back to forum top
	$effect(() => {
		const nextCat = data.category;
		const nextPage = data.current;
		if (!initializedNav) {
			prevCategory = nextCat;
			prevPage = nextPage;
			initializedNav = true;
			return;
		}
		if (nextCat !== prevCategory) {
			transitionClass = 'amine-board-morph';
		} else if (nextPage > prevPage) {
			transitionClass = 'amine-slide-next';
		} else if (nextPage < prevPage) {
			transitionClass = 'amine-slide-prev';
		} else {
			transitionClass = 'amine-board-morph';
		}

		if (nextCat !== prevCategory || nextPage !== prevPage) {
			if (forumTopEl && forumTopEl.getBoundingClientRect().top < 0) {
				forumTopEl.scrollIntoView({ behavior: 'smooth', block: 'start' });
			}
		}

		prevCategory = nextCat;
		prevPage = nextPage;
	});
</script>

<svelte:head>
	<title>{activeBoard.label} · 第 {data.current} 页 | E=mc² 动漫社论坛</title>
</svelte:head>

<section
	bind:this={forumTopEl}
	style="--board-accent:{activeBoard.accent};--board-dark:{activeBoard.dark};--board-soft:{activeBoard.soft};--board-ring:{activeBoard.ring};--board-grad:{activeBoard.grad};--board-shadow:{activeBoard.shadow}"
	class="grid scroll-mt-24 grid-cols-1 gap-5 lg:grid-cols-[224px_1fr] lg:items-start"
>
	<!-- Left Sticky Board Sidebar (Desktop) / Horizontal Scroll Board Bar (Mobile & Tablet) -->
	<aside
		aria-label="论坛板块导航"
		class="amine-surface min-w-0 p-2.5 lg:sticky lg:top-20 lg:p-3"
	>
		<div class="hidden px-2.5 pt-1 pb-2 text-[11px] font-extrabold tracking-wider text-slate-400 lg:block">
			社团板块大厅
		</div>

		<nav class="flex gap-1.5 overflow-x-auto pb-0.5 lg:flex-col lg:gap-1 lg:overflow-visible lg:pb-0">
			{#each allBoards as board (board.key || '__all')}
				<a
					href={board.key ? `/posts?category=${encodeURIComponent(board.key)}` : '/posts'}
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
					{#if data.category === board.key && !data.error}
						<span
							style="background:{board.accent}"
							class="rounded-full px-2 py-0.5 text-[10px] font-bold text-white"
						>
							{data.pageData.total}
						</span>
					{/if}
				</a>
			{/each}
		</nav>
	</aside>

	<!-- Right Main Forum Stream -->
	<div class="min-w-0 space-y-4">
		<!-- Dynamic Morphing Board Hero Banner -->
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

		<!-- Dedicated Pinned Notices Strip (cleanly separated from regular discussions) -->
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
						<span class="shrink-0 text-[11px] text-slate-400">
							{pin.author?.username ?? '匿名社员'} · 💬 {pin.replies}
						</span>
					</a>
				{/each}
			</div>
		{/if}

		<!-- Forum Toolbar: Discussion Counter + List / Card View Switcher -->
		<div class="flex flex-wrap items-center justify-between gap-2.5">
			<div class="flex items-center gap-2 text-xs font-semibold text-slate-500">
				<span
					style="background:{activeBoard.accent}"
					class="h-3.5 w-1 rounded-full transition-colors duration-300"
				></span>
				<span>
					{#if data.error}
						帖子列表加载异常
					{:else if data.pageData.total === 0}
						等待第一篇主题诞生
					{:else}
						本页展示 {data.pageData.items.length} 篇讨论 · 共 {data.pageData.total} 篇
					{/if}
				</span>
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

		<!-- Content Area -->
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
				<p class="mt-1 text-xs text-slate-500">{activeBoard.slogan}</p>
				<a
					href={editorHref}
					style="background:{activeBoard.accent}"
					class="mt-4 inline-flex items-center gap-1 rounded-full px-5 py-2 text-xs font-bold text-white shadow-sm transition hover:-translate-y-0.5"
				>
					＋ 抢先发布第一篇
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
										<!-- Author Avatar -->
										<div class="h-10 w-10 shrink-0 overflow-hidden rounded-full shadow-xs">
											{#if post.author?.avatar_url}
												<img
													src={post.author.avatar_url}
													alt={authorDisplayName(post)}
													width="40"
													height="40"
													loading="lazy"
													class="h-full w-full object-cover"
												/>
											{:else}
												<div
													style="background:{avatarBg(authorDisplayName(post))}"
													class="flex h-full w-full items-center justify-center text-sm font-extrabold text-white"
												>
													{authorDisplayName(post).slice(0, 1).toUpperCase()}
												</div>
											{/if}
										</div>

										<!-- Thread Title, Summary, Metadata -->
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
												<h2 class="line-clamp-1 text-[15px] font-bold text-slate-800 transition-colors group-hover:text-[var(--board-dark)]">
													{post.title}
												</h2>
											</div>

											<p class="mt-1 line-clamp-1 text-xs text-slate-500">
												{post.summary || '点击查看全文与社员讨论...'}
											</p>

											<div class="mt-2 flex flex-wrap items-center gap-x-2.5 gap-y-1 text-[11px] text-slate-400">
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
												<span>{post.created_at.slice(0, 10)}</span>

												{#if post.tags.length > 0}
													<div class="hidden flex-wrap gap-1 sm:flex">
														{#each post.tags.slice(0, 3) as tag (tag)}
															<span class="rounded bg-slate-100 px-1.5 py-0.2 text-[10px] text-slate-500">
																#{tag}
															</span>
														{/each}
													</div>
												{/if}

												<!-- Mobile compact metrics -->
												<span class="ml-auto flex items-center gap-2 sm:hidden">
													<span>👁 {post.views}</span>
													<span>♥ {post.likes}</span>
													<span class="font-bold text-[var(--board-dark)]">💬 {post.replies}</span>
												</span>
											</div>
										</div>

										<!-- Desktop Right-Side Metrics & Prominent Reply Bubble -->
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
