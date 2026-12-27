<script lang="ts">
	import type { PostPage } from '$lib/api/client';
	import type { CategoryMeta } from '$lib/config/categories';
	import { realtime } from '$lib/stores/realtime.svelte';
	import UserAvatar from '$lib/components/UserAvatar.svelte';

	let {
		boards,
		activeCategory,
		pageData,
		hasError,
		boardHref
	}: {
		boards: CategoryMeta[];
		activeCategory: string;
		pageData: PostPage;
		hasError: boolean;
		boardHref: (key: string) => string;
	} = $props();

	function boardCount(boardKey: string): number {
		if (!boardKey) return pageData.all_count ?? pageData.total;
		return pageData.category_counts?.[boardKey] ?? 0;
	}

	let liveOnlineCount = $derived(
		realtime.status === 'connected'
			? Math.max(realtime.onlineCount, 1)
			: Math.max(realtime.onlineCount, pageData.pulse?.online_count ?? 0)
	);

	function isMemberOnline(uid: number): boolean {
		if (realtime.status === 'connected') return realtime.isOnline(uid);
		return realtime.isOnline(uid) || Boolean(pageData.pulse?.online_user_ids?.includes(uid));
	}
</script>

<aside aria-label="论坛板块导航" class="amine-surface min-w-0 p-2.5 lg:sticky lg:top-20 lg:p-3">
	<div class="hidden items-center justify-between px-2.5 pt-1 pb-2 text-[11px] font-extrabold tracking-wider text-slate-400 lg:flex">
		<span>社团板块大厅</span>
		{#if !hasError}
			<span class="font-semibold text-slate-400/80">{pageData.all_count} 帖</span>
		{/if}
	</div>

	<nav class="flex gap-1.5 overflow-x-auto pb-0.5 lg:flex-col lg:gap-1 lg:overflow-visible lg:pb-0">
		{#each boards as board (board.key || '__all')}
			<a
				href={boardHref(board.key)}
				aria-current={activeCategory === board.key ? 'page' : undefined}
				style="--item-accent:{board.accent};--item-dark:{board.dark};--item-soft:{board.soft};--item-ring:{board.ring}"
				class="board-nav-item relative flex shrink-0 items-center justify-between gap-2 whitespace-nowrap rounded-xl px-3 py-2 text-xs font-semibold transition-all duration-150 lg:w-full lg:text-[13px] {activeCategory === board.key
					? 'board-nav-active font-extrabold'
					: 'text-slate-600 hover:bg-slate-50 hover:text-slate-900'}"
			>
				<span class="flex items-center gap-2">
					<span class="text-sm leading-none" aria-hidden="true">{board.icon}</span>
					<span>{board.label}</span>
				</span>
				{#if !hasError}
					{#if activeCategory === board.key}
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

	{#if !hasError && pageData.pulse}
		<div class="mt-3 hidden border-t border-slate-100 pt-3 lg:block">
			<div class="mb-2 flex items-center justify-between px-2 text-[11px] font-extrabold tracking-wider text-slate-400">
				<span>社区动态</span>
				<span class="inline-flex items-center gap-1 font-semibold text-emerald-600">
					<span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
					<span>{liveOnlineCount} 人在线</span>
				</span>
			</div>

			<div class="grid grid-cols-3 gap-1 px-0.5">
				<div class="rounded-xl bg-slate-50/90 px-1.5 py-2 text-center">
					<div class="text-sm font-extrabold text-slate-800 tabular-nums">
						+{pageData.pulse.today_posts}
					</div>
					<div class="text-[10px] font-medium text-slate-400">今日</div>
				</div>
				<div class="rounded-xl bg-slate-50/90 px-1.5 py-2 text-center">
					<div class="text-sm font-extrabold text-slate-800 tabular-nums">
						{pageData.all_count}
					</div>
					<div class="text-[10px] font-medium text-slate-400">主题</div>
				</div>
				<div class="rounded-xl bg-slate-50/90 px-1.5 py-2 text-center">
					<div class="text-sm font-extrabold text-slate-800 tabular-nums">
						{pageData.pulse.total_users}
					</div>
					<div class="text-[10px] font-medium text-slate-400">成员</div>
				</div>
			</div>

			{#if pageData.pulse.active_members.length > 0}
				<div class="mt-2.5 px-2">
					<div class="mb-1.5 text-[10px] font-semibold text-slate-400">最近活跃社员</div>
					<div class="flex flex-wrap items-center gap-1.5">
						{#each pageData.pulse.active_members as member (member.id)}
							<a
								href="/user/{member.id}"
								title="{member.username}{isMemberOnline(member.id) ? '（在线）' : ''}{member.title ? ` · ${member.title}` : ''}"
								class="relative rounded-full ring-2 ring-white transition hover:z-10 hover:scale-110 hover:ring-[#FF6B93]/45"
							>
								<UserAvatar src={member.avatar_url} name={member.username} size={26} />
								{#if isMemberOnline(member.id)}
									<span class="absolute right-0 bottom-0 h-2 w-2 rounded-full bg-emerald-500 ring-1 ring-white"></span>
								{/if}
							</a>
						{/each}
					</div>
				</div>
			{/if}
		</div>
	{/if}
</aside>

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
</style>
