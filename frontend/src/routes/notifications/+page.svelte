<script lang="ts">
	import {
		clearReadNotifications,
		fetchAnnouncements,
		fetchNotifications,
		markAllNotificationsRead,
		markNotificationRead,
		type AnnouncementOut,
		type NotificationOut
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';

	let notifications = $state<NotificationOut[]>([]);
	let announcements = $state<AnnouncementOut[]>([]);
	let loading = $state(true);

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
				fetchNotifications()
					.then((list) => (notifications = list))
					.catch(() => (notifications = []))
			);
		}
		void Promise.all(reqs).finally(() => (loading = false));
	});

	async function handleMarkRead(id: number) {
		const updated = await markNotificationRead(id);
		notifications = notifications.map((n) => (n.id === id ? updated : n));
	}

	async function handleMarkAllRead() {
		await markAllNotificationsRead();
		notifications = notifications.map((n) => ({ ...n, is_read: true }));
	}

	async function handleClearRead() {
		await clearReadNotifications();
		notifications = notifications.filter((n) => !n.is_read);
	}
</script>

<svelte:head>
	<title>通知与公告 | LNSY 动漫社</title>
</svelte:head>

<section class="mx-auto max-w-3xl space-y-6">
	{#if announcements.length > 0}
		<div class="space-y-3">
			<h2 class="text-sm font-bold text-slate-700">社团公告</h2>
			{#each announcements as ann (ann.id)}
				<div class="rounded-2xl border border-pink-200/80 bg-pink-50/50 p-5">
					<h3 class="font-semibold text-pink-900">{ann.title}</h3>
					<p class="mt-1.5 whitespace-pre-wrap text-sm text-pink-950/80">{ann.content}</p>
				</div>
			{/each}
		</div>
	{/if}

	<div class="space-y-3">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<h1 class="text-xl font-bold text-slate-900">消息通知</h1>
			{#if auth.user && notifications.length > 0}
				<div class="flex gap-2">
					<button
						type="button"
						onclick={handleMarkAllRead}
						class="cursor-pointer rounded-xl border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
					>
						全部已读
					</button>
					<button
						type="button"
						onclick={handleClearRead}
						class="cursor-pointer rounded-xl border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-500 hover:bg-slate-50"
					>
						清理已读
					</button>
				</div>
			{/if}
		</div>

		{#if !auth.user}
			<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
				<a href="/login" class="font-medium text-pink-600 hover:underline">登录后</a> 查看个人互动通知。
			</div>
		{:else if loading}
			<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-400">
				加载中...
			</div>
		{:else if notifications.length === 0}
			<div class="rounded-2xl border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500">
				暂时没有新通知。
			</div>
		{:else}
			<div class="divide-y divide-slate-100 rounded-2xl border border-slate-200/80 bg-white">
				{#each notifications as n (n.id)}
					<div class="flex items-start justify-between gap-4 px-5 py-4 {n.is_read ? 'opacity-65' : ''}">
						<div class="space-y-1 text-sm">
							<span class="inline-block rounded bg-slate-100 px-1.5 py-0.5 text-[11px] font-semibold text-slate-600">
								{n.type}
							</span>
							<p class="text-slate-800">{n.content ?? '有一条新动态'}</p>
							{#if n.post_id}
								<a href="/post/{n.post_id}" class="inline-block text-xs text-pink-600 hover:underline">
									查看帖子 →
								</a>
							{/if}
						</div>
						{#if !n.is_read}
							<button
								type="button"
								onclick={() => handleMarkRead(n.id)}
								class="shrink-0 cursor-pointer rounded-lg bg-pink-50 px-2.5 py-1 text-xs font-medium text-pink-700 hover:bg-pink-100"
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
