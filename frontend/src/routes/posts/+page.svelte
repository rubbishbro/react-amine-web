<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import type { PageData } from './$types';
	import type { ForumSort } from './+page';
	import { ALL_BOARD, CATEGORIES, getBoardMeta } from '$lib/config/categories';
	import Pagination from '$lib/components/Pagination.svelte';
	import PostGrid from '$lib/components/PostGrid.svelte';
	import BoardSidebar from '$lib/components/forum/BoardSidebar.svelte';
	import ThreadRow from '$lib/components/forum/ThreadRow.svelte';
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
	<BoardSidebar
		boards={allBoards}
		activeCategory={data.category}
		pageData={data.pageData}
		hasError={Boolean(data.error)}
		{boardHref}
	/>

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
									<ThreadRow {post} href={postLink(post.id, page.url)} />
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
	.sort-tab-active {
		background: var(--board-soft);
		color: var(--board-dark);
		box-shadow: inset 0 0 0 1px var(--board-ring);
	}
</style>
