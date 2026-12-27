<script lang="ts">
	import { afterNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';
	import type { NotificationOut } from '$lib/api/client';
	import { getNotificationVisual, notificationHref } from '$lib/notifications';
	import { notificationsStore } from '$lib/stores/notifications.svelte';
	import { formatExactTime, formatRelativeTime } from '$lib/time';
	import UserAvatar from '$lib/components/UserAvatar.svelte';

	let open = $state(false);
	let containerEl = $state<HTMLElement | null>(null);
	let markingAll = $state(false);

	let isNotificationsRoute = $derived(page.url.pathname.startsWith('/notifications'));
	let badgeLabel = $derived(
		notificationsStore.unreadCount > 99 ? '99+' : String(notificationsStore.unreadCount)
	);

	afterNavigate(() => {
		open = false;
	});

	function toggleMenu() {
		open = !open;
		if (open) {
			void notificationsStore.loadRecent();
		}
	}

	async function handleItemClick(n: NotificationOut) {
		open = false;
		if (!n.is_read) {
			void notificationsStore.markRead(n.id);
		}
		await goto(notificationHref(n));
	}

	async function handleMarkAll() {
		if (markingAll || notificationsStore.unreadCount === 0) return;
		markingAll = true;
		try {
			await notificationsStore.markAllRead();
		} finally {
			markingAll = false;
		}
	}

	$effect(() => {
		if (!open) return;
		const onDocClick = (e: MouseEvent) => {
			if (containerEl && !containerEl.contains(e.target as Node)) {
				open = false;
			}
		};
		const onKey = (e: KeyboardEvent) => {
			if (e.key === 'Escape') open = false;
		};
		document.addEventListener('click', onDocClick);
		window.addEventListener('keydown', onKey);
		return () => {
			document.removeEventListener('click', onDocClick);
			window.removeEventListener('keydown', onKey);
		};
	});
</script>

<div bind:this={containerEl} class="relative">
	<button
		type="button"
		onclick={toggleMenu}
		title="消息通知"
		aria-label={notificationsStore.unreadCount > 0
			? `消息通知（${notificationsStore.unreadCount} 条未读）`
			: '消息通知'}
		aria-expanded={open}
		aria-haspopup="menu"
		class="relative inline-flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-xl transition {open ||
		isNotificationsRoute
			? 'bg-[#FFF0F5] text-[#F04E7C] ring-1 ring-[#FF6B93]/20'
			: 'text-slate-500 hover:bg-slate-100 hover:text-[#F04E7C]'}"
	>
		<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" class="h-4 w-4">
			<path
				d="M10 3a4.5 4.5 0 0 0-4.5 4.5v2.7L4 12.8c-.3.5 0 1.2.6 1.2h10.8c.6 0 .9-.7.6-1.2l-1.5-2.6V7.5A4.5 4.5 0 0 0 10 3Z"
				stroke-linejoin="round"
			/>
			<path d="M8.3 16a2 2 0 0 0 3.4 0" stroke-linecap="round" />
		</svg>
		{#if notificationsStore.unreadCount > 0}
			<span
				class="pointer-events-none absolute -top-1 -right-1 flex h-4 min-w-4 items-center justify-center rounded-full bg-[#F04E7C] px-1 text-[9px] font-extrabold text-white ring-2 ring-white tabular-nums"
			>
				{badgeLabel}
			</span>
		{/if}
	</button>

	{#if open}
		<div
			role="menu"
			aria-label="最近消息通知"
			class="amine-page-enter absolute right-0 z-50 mt-2 w-80 overflow-hidden rounded-2xl border border-slate-200/90 bg-white shadow-2xl sm:w-96"
		>
			<div class="flex items-center justify-between border-b border-slate-100 bg-slate-50/75 px-4 py-2.5">
				<div class="flex items-center gap-2">
					<span class="text-xs font-extrabold text-slate-800">消息通知</span>
					{#if notificationsStore.unreadCount > 0}
						<span class="rounded-full bg-[#FFF0F5] px-2 py-0.5 text-[10px] font-bold text-[#F04E7C] tabular-nums">
							{notificationsStore.unreadCount} 未读
						</span>
					{/if}
				</div>
				{#if notificationsStore.unreadCount > 0}
					<button
						type="button"
						disabled={markingAll}
						onclick={handleMarkAll}
						class="cursor-pointer text-[11px] font-semibold text-[#F04E7C] hover:underline disabled:opacity-50"
					>
						全部已读
					</button>
				{/if}
			</div>

			<div class="max-h-96 overflow-y-auto divide-y divide-slate-100">
				{#if notificationsStore.loadingRecent && !notificationsStore.loadedRecent}
					<div class="px-4 py-8 text-center text-xs text-slate-400">正在加载最新通知...</div>
				{:else if notificationsStore.recent.length === 0}
					<div class="px-4 py-8 text-center text-xs text-slate-400">
						暂时没有互动通知，去论坛逛逛吧～
					</div>
				{:else}
					{#each notificationsStore.recent as item (item.id)}
						<button
							type="button"
							role="menuitem"
							onclick={() => handleItemClick(item)}
							class="flex w-full cursor-pointer items-start gap-3 px-4 py-3 text-left transition hover:bg-[#FFF8FB] {item.is_read
								? 'opacity-75'
								: 'bg-[#FFFBFD]'}"
						>
							<div class="relative mt-0.5 shrink-0">
								<UserAvatar
									src={item.sender_avatar}
									name={item.sender_name ?? '系'}
									size={32}
								/>
								{#if !item.is_read}
									<span
										class="absolute -top-0.5 -right-0.5 h-2.5 w-2.5 rounded-full bg-[#F04E7C] ring-2 ring-white"
									></span>
								{/if}
							</div>

							<div class="min-w-0 flex-1 space-y-1">
								<div class="flex items-center justify-between gap-2 text-[11px]">
									<div class="flex min-w-0 items-center gap-1.5">
										<span
											class="inline-flex shrink-0 items-center gap-0.5 rounded-md px-1.5 py-0.5 text-[10px] font-bold ring-1 {getNotificationVisual(item.type).badgeClass}"
										>
											<span aria-hidden="true">{getNotificationVisual(item.type).icon}</span>
											<span>{getNotificationVisual(item.type).label}</span>
										</span>
										{#if item.sender_name}
											<span class="truncate font-bold text-slate-700">{item.sender_name}</span>
										{/if}
									</div>
									<span
										title={formatExactTime(item.created_at)}
										class="shrink-0 text-[10px] text-slate-400"
									>
										{formatRelativeTime(item.created_at)}
									</span>
								</div>

								{#if item.content}
									<p class="line-clamp-2 text-xs leading-relaxed text-slate-600">
										{item.content}
									</p>
								{:else}
									<p class="text-xs text-slate-600">
										{getNotificationVisual(item.type).action}
									</p>
								{/if}

								{#if item.post_title}
									<div class="truncate text-[11px] font-medium text-[#F04E7C]">
										《{item.post_title}》
									</div>
								{/if}
							</div>
						</button>
					{/each}
				{/if}
			</div>

			<div class="border-t border-slate-100 bg-slate-50/70 px-4 py-2 text-center">
				<a
					href="/notifications"
					class="inline-block text-xs font-bold text-[#F04E7C] transition hover:underline"
				>
					查看全部通知与社团公告 →
				</a>
			</div>
		</div>
	{/if}
</div>
