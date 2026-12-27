<script lang="ts">
	import {
		fetchAnnouncements,
		fetchNotifications,
		type AnnouncementOut,
		type NotificationOut
	} from '$lib/api/client';
	import {
		getNotificationVisual,
		matchesNotificationFilter,
		notificationHref,
		type NotificationCategory
	} from '$lib/notifications';
	import { auth } from '$lib/stores/auth.svelte';
	import { notificationsStore } from '$lib/stores/notifications.svelte';
	import { formatExactTime, formatRelativeTime } from '$lib/time';
	import UserAvatar from '$lib/components/UserAvatar.svelte';

	const FILTER_TABS: Array<{ key: NotificationCategory; label: string }> = [
		{ key: 'all', label: '全部' },
		{ key: 'unread', label: '未读' },
		{ key: 'reply', label: '💬 回复' },
		{ key: 'like', label: '♥ 点赞' },
		{ key: 'social', label: '✨ 关注与动态' }
	];

	let notifications = $state<NotificationOut[]>([]);
	let announcements = $state<AnnouncementOut[]>([]);
	let activeFilter = $state<NotificationCategory>('all');
	let loading = $state(true);
	let busy = $state(false);

	let unreadTotal = $derived(notifications.filter((n) => !n.is_read).length);
	let readTotal = $derived(notifications.length - unreadTotal);
	let filteredNotifications = $derived(
		notifications.filter((n) => matchesNotificationFilter(n, activeFilter))
	);

	$effect(() => {
		if (!auth.initialized) return;
		loading = true;
		const reqs: Promise<unknown>[] = [
			fetchAnnouncements()
				.then((list) => (announcements = list))
				.catch(() => (announcements = []))
		];
		if (auth.user) {
			reqs.push(
				fetchNotifications({ limit: 80 })
					.then((list) => {
						notifications = list;
						notificationsStore.syncFromList(list);
					})
					.catch(() => (notifications = []))
			);
		} else {
			notifications = [];
		}
		void Promise.all(reqs).finally(() => (loading = false));
	});

	async function handleMarkRead(id: number) {
		notifications = notifications.map((n) => (n.id === id ? { ...n, is_read: true } : n));
		const updated = await notificationsStore.markRead(id);
		if (updated) {
			notifications = notifications.map((n) => (n.id === id ? updated : n));
		}
	}

	async function handleMarkAllRead() {
		if (busy || unreadTotal === 0) return;
		busy = true;
		try {
			await notificationsStore.markAllRead();
			notifications = notifications.map((n) => ({ ...n, is_read: true }));
		} finally {
			busy = false;
		}
	}

	async function handleClearRead() {
		if (busy || readTotal === 0) return;
		busy = true;
		try {
			await notificationsStore.clearRead();
			notifications = notifications.filter((n) => !n.is_read);
		} finally {
			busy = false;
		}
	}
</script>

<svelte:head>
	<title>通知与公告 | E=mc² 动漫社</title>
</svelte:head>

<section class="mx-auto w-full max-w-4xl space-y-6">
	<!-- Announcements Section -->
	<div class="space-y-3">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<h2 class="flex items-center gap-2 text-sm font-extrabold text-slate-800">
				<span class="h-4 w-1 rounded-full bg-[#FF6B93]"></span>
				<span>社团公告</span>
			</h2>
			<a
				href="/guide"
				class="inline-flex items-center gap-1 rounded-full bg-[#FFF0F5] px-3 py-1 text-xs font-semibold text-[#F04E7C] ring-1 ring-[#FF6B93]/20 transition hover:bg-pink-100"
			>
				<span>📖 Markdown 与公式排版指南 →</span>
			</a>
		</div>

		{#if announcements.length > 0}
			<div class="space-y-2.5">
				{#each announcements as ann (ann.id)}
					<article class="rounded-2xl border border-[#FF6B93]/25 bg-gradient-to-br from-[#FFF6F9] to-white p-5 shadow-2xs">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<h3 class="text-sm font-extrabold text-[#be185d] sm:text-base">{ann.title}</h3>
							<span
								title={formatExactTime(ann.created_at)}
								class="text-[11px] font-medium text-slate-400"
							>
								{formatRelativeTime(ann.created_at)}
							</span>
						</div>
						<p class="mt-2 whitespace-pre-wrap text-sm leading-relaxed text-slate-700">
							{ann.content}
						</p>
					</article>
				{/each}
			</div>
		{:else if !loading}
			<div class="amine-surface px-5 py-4 text-xs text-slate-400">
				暂无最新社团公告，发帖排版可参考右上角「Markdown 与公式排版指南」。
			</div>
		{/if}
	</div>

	<!-- Notifications Center -->
	<div class="space-y-3.5">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<div class="flex items-center gap-2.5">
				<h1 class="text-xl font-extrabold text-slate-900">消息通知</h1>
				{#if auth.user && unreadTotal > 0}
					<span class="rounded-full bg-[#F04E7C] px-2.5 py-0.5 text-xs font-bold text-white tabular-nums">
						{unreadTotal} 未读
					</span>
				{/if}
			</div>

			{#if auth.user && notifications.length > 0}
				<div class="flex items-center gap-2">
					<button
						type="button"
						disabled={busy || unreadTotal === 0}
						onclick={handleMarkAllRead}
						class="cursor-pointer rounded-xl border border-slate-200 bg-white px-3 py-1.5 text-xs font-semibold text-slate-700 transition hover:border-[#FF6B93]/40 hover:bg-[#FFF0F5] hover:text-[#F04E7C] disabled:cursor-not-allowed disabled:opacity-45"
					>
						全部标为已读
					</button>
					<button
						type="button"
						disabled={busy || readTotal === 0}
						onclick={handleClearRead}
						class="cursor-pointer rounded-xl border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-500 transition hover:bg-slate-50 hover:text-rose-600 disabled:cursor-not-allowed disabled:opacity-45"
					>
						清理已读 ({readTotal})
					</button>
				</div>
			{/if}
		</div>

		{#if auth.user}
			<div class="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="筛选消息类型">
				{#each FILTER_TABS as tab (tab.key)}
					<button
						type="button"
						role="tab"
						aria-selected={activeFilter === tab.key}
						onclick={() => (activeFilter = tab.key)}
						class="cursor-pointer rounded-xl px-3 py-1.5 text-xs font-bold transition {activeFilter === tab.key
							? 'bg-[#FFF0F5] text-[#F04E7C] ring-1 ring-[#FF6B93]/30'
							: 'bg-white text-slate-500 ring-1 ring-slate-200/80 hover:text-slate-800'}"
					>
						{tab.label}
						{#if tab.key === 'unread' && unreadTotal > 0}
							<span class="ml-1 text-[10px] tabular-nums">({unreadTotal})</span>
						{/if}
					</button>
				{/each}
			</div>
		{/if}

		{#if !auth.user}
			<div class="amine-surface p-10 text-center text-sm text-slate-500">
				<a href="/login" class="font-bold text-[#F04E7C] hover:underline">登录后</a> 查看你的回复、点赞与关注通知。
			</div>
		{:else if loading}
			<div class="amine-surface p-10 text-center text-sm text-slate-400">正在加载通知...</div>
		{:else if filteredNotifications.length === 0}
			<div class="amine-surface border-dashed p-10 text-center text-sm text-slate-400">
				{#if notifications.length === 0}
					暂时还没有互动通知，去论坛逛逛吧～
				{:else if activeFilter === 'unread'}
					所有通知都已读完啦～
				{:else}
					该分类下暂时没有消息通知。
				{/if}
			</div>
		{:else}
			<div class="amine-surface overflow-hidden divide-y divide-slate-100">
				{#each filteredNotifications as n (n.id)}
					<div
						class="flex items-start gap-3.5 border-l-[3px] px-5 py-4 transition {n.is_read
							? 'border-l-transparent bg-white opacity-75 hover:opacity-100'
							: 'border-l-[#FF6B93] bg-[#FFFBFD]'}"
					>
						<div class="relative mt-0.5 shrink-0">
							{#if n.sender_id}
								<a href="/user/{n.sender_id}" title={n.sender_name ?? '查看用户'}>
									<UserAvatar src={n.sender_avatar} name={n.sender_name ?? '社'} size={36} />
								</a>
							{:else}
								<UserAvatar src={null} name="系" size={36} />
							{/if}
							{#if !n.is_read}
								<span class="absolute -top-0.5 -right-0.5 h-2.5 w-2.5 rounded-full bg-[#F04E7C] ring-2 ring-white"></span>
							{/if}
						</div>

						<div class="min-w-0 flex-1 space-y-1.5">
							<div class="flex flex-wrap items-center gap-2 text-xs">
								<span
									class="inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-bold ring-1 {getNotificationVisual(n.type).badgeClass}"
								>
									<span aria-hidden="true">{getNotificationVisual(n.type).icon}</span>
									<span>{getNotificationVisual(n.type).label}</span>
								</span>
								{#if n.sender_name && n.sender_id}
									<a
										href="/user/{n.sender_id}"
										class="font-bold text-slate-800 hover:text-[#F04E7C]"
									>
										{n.sender_name}
									</a>
									<span class="text-slate-400">{getNotificationVisual(n.type).action}</span>
								{/if}
								<span
									title={formatExactTime(n.created_at)}
									class="ml-auto text-[11px] text-slate-400"
								>
									{formatRelativeTime(n.created_at)}
								</span>
							</div>

							{#if n.content}
								<p class="text-sm leading-relaxed text-slate-700">{n.content}</p>
							{/if}

							{#if n.post_id}
								<a
									href={notificationHref(n)}
									onclick={() => {
										if (!n.is_read) void handleMarkRead(n.id);
									}}
									class="inline-flex max-w-full items-center gap-1.5 rounded-lg bg-slate-50 px-2.5 py-1 text-xs font-semibold text-[#F04E7C] ring-1 ring-slate-200/70 transition hover:bg-[#FFF0F5] hover:ring-[#FF6B93]/30"
								>
									<span class="truncate">
										{n.post_title ? `《${n.post_title}》` : '查看相关帖子'}
									</span>
									<span class="shrink-0">→</span>
								</a>
							{/if}
						</div>

						{#if !n.is_read}
							<button
								type="button"
								onclick={() => handleMarkRead(n.id)}
								class="shrink-0 cursor-pointer rounded-lg bg-[#FFF0F5] px-2.5 py-1 text-xs font-bold text-[#F04E7C] transition hover:bg-pink-100"
							>
								标为已读
							</button>
						{/if}
					</div>
				{/each}
			</div>
		{/if}
	</div>
</section>
