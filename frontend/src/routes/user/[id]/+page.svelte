<script lang="ts">
	import { goto } from '$app/navigation';
	import type { PageData } from './$types';
	import {
		ApiError,
		blockUser,
		fetchRelationStatus,
		followUser,
		unblockUser,
		unfollowUser,
		type RelationStatus
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';

	let { data }: { data: PageData } = $props();

	let stats = $state({ follower_count: 0, following_count: 0 });
	let relation = $state<RelationStatus>({
		is_following: false,
		is_blocked: false,
		is_muted: false,
		is_followed_by: false
	});
	let errorMsg = $state('');

	let isSelf = $derived(Boolean(auth.user && data.user && auth.user.id === data.user.id));

	$effect(() => {
		stats = { ...data.stats };
		errorMsg = '';
		relation = { is_following: false, is_blocked: false, is_muted: false, is_followed_by: false };
		if (data.user && auth.user && auth.user.id !== data.user.id) {
			void fetchRelationStatus(data.user.id)
				.then((r) => (relation = r))
				.catch(() => {});
		}
	});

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
	<title>{data.user ? `${data.user.username} 的主页 | 动漫社` : '用户主页 | 动漫社'}</title>
</svelte:head>

{#if data.error || !data.user}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
		{data.error ?? '用户不存在'}
	</div>
{:else}
	<section class="mx-auto max-w-2xl space-y-4">
		{#if errorMsg}
			<div class="rounded-xl border border-rose-200 bg-rose-50 px-4 py-2 text-xs text-rose-700">
				{errorMsg}
			</div>
		{/if}

		<div class="rounded-2xl border border-slate-200/80 bg-white p-6 space-y-4">
			<div class="flex flex-wrap items-start justify-between gap-4">
				<div class="space-y-1">
					<div class="flex items-center gap-2">
						<h1 class="text-2xl font-bold text-slate-900">{data.user.username}</h1>
						{#if data.user.is_superuser}
							<span class="rounded-full bg-pink-100 px-2.5 py-0.5 text-xs font-semibold text-pink-700">
								管理员
							</span>
						{/if}
						{#if data.user.title}
							<span class="rounded-full bg-indigo-50 px-2.5 py-0.5 text-xs font-medium text-indigo-700">
								{data.user.title}
							</span>
						{/if}
					</div>
					{#if data.user.userSchool || data.user.userClass}
						<p class="text-xs text-slate-500">
							{[data.user.userSchool, data.user.userClass].filter(Boolean).join(' · ')}
						</p>
					{/if}
				</div>

				{#if !isSelf}
					<div class="flex flex-wrap gap-2">
						<button
							type="button"
							onclick={handleToggleFollow}
							disabled={relation.is_blocked}
							class="cursor-pointer rounded-xl px-4 py-2 text-xs font-semibold transition {relation.is_following
								? 'border border-slate-200 bg-white text-slate-700 hover:bg-slate-50'
								: 'bg-pink-600 text-white hover:bg-pink-700'} disabled:opacity-40"
						>
							{relation.is_following ? '已关注' : '+ 关注'}
						</button>

						{#if !relation.is_blocked}
							<a
								href="/messages/{data.user.id}"
								class="rounded-xl border border-slate-200 bg-white px-4 py-2 text-xs font-semibold text-slate-700 transition hover:bg-slate-50"
							>
								发私信
							</a>
						{/if}

						<button
							type="button"
							onclick={handleToggleBlock}
							class="cursor-pointer rounded-xl border border-rose-200 px-3 py-2 text-xs text-rose-600 transition hover:bg-rose-50"
						>
							{relation.is_blocked ? '取消拉黑' : '拉黑'}
						</button>
					</div>
				{:else}
					<a
						href="/profile"
						class="rounded-xl border border-slate-200 px-4 py-2 text-xs font-semibold text-slate-700 hover:bg-slate-50"
					>
						编辑资料
					</a>
				{/if}
			</div>

			{#if data.user.bio}
				<p class="text-sm leading-relaxed text-slate-600">{data.user.bio}</p>
			{/if}

			<div class="flex gap-6 border-t border-slate-100 pt-4 text-sm">
				<span><strong class="text-slate-900">{stats.follower_count}</strong> <span class="text-slate-500">粉丝</span></span>
				<span><strong class="text-slate-900">{stats.following_count}</strong> <span class="text-slate-500">关注</span></span>
				{#if relation.is_followed_by}
					<span class="rounded-full bg-slate-100 px-2.5 py-0.5 text-xs text-slate-600">TA 关注了你</span>
				{/if}
			</div>
		</div>
	</section>
{/if}
