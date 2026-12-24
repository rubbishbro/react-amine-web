<script lang="ts">
	import { fetchMyBlockedUsers, unblockUser, type UserPublic } from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';

	let blocked = $state<UserPublic[]>([]);
	let loading = $state(true);

	$effect(() => {
		if (!auth.initialized) return;
		if (!auth.user) {
			loading = false;
			return;
		}
		loading = true;
		void fetchMyBlockedUsers()
			.then((list) => (blocked = list))
			.catch(() => (blocked = []))
			.finally(() => (loading = false));
	});

	async function handleUnblock(id: number) {
		await unblockUser(id);
		blocked = blocked.filter((u) => u.id !== id);
	}
</script>

<svelte:head>
	<title>黑名单管理 | LNSY 动漫社</title>
</svelte:head>

<section class="mx-auto max-w-2xl space-y-4">
	<h1 class="text-xl font-bold text-slate-900">黑名单管理</h1>

	{#if !auth.user}
		<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
			请先 <a href="/login" class="text-pink-600 hover:underline">登录</a>。
		</div>
	{:else if loading}
		<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-400">
			加载中...
		</div>
	{:else if blocked.length === 0}
		<div class="rounded-2xl border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500">
			黑名单为空。
		</div>
	{:else}
		<div class="divide-y divide-slate-100 rounded-2xl border border-slate-200/80 bg-white">
			{#each blocked as u (u.id)}
				<div class="flex items-center justify-between px-5 py-4">
					<div>
						<a href="/user/{u.id}" class="font-semibold text-slate-900 hover:text-pink-600">
							{u.username}
						</a>
					</div>
					<button
						type="button"
						onclick={() => handleUnblock(u.id)}
						class="cursor-pointer rounded-xl border border-slate-200 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50"
					>
						移除黑名单
					</button>
				</div>
			{/each}
		</div>
	{/if}
</section>
