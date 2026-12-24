<script lang="ts">
	import { goto } from '$app/navigation';
	import { ApiError, updateMyProfile } from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';

	let username = $state('');
	let userSchool = $state('');
	let userClass = $state('');
	let bio = $state('');
	let syncedUserId = $state<number | null>(null);
	let saving = $state(false);
	let errorMsg = $state('');
	let successMsg = $state('');

	$effect(() => {
		if (auth.user && syncedUserId !== auth.user.id) {
			username = auth.user.username;
			userSchool = auth.user.userSchool ?? '';
			userClass = auth.user.userClass ?? '';
			bio = auth.user.bio ?? '';
			syncedUserId = auth.user.id;
		}
	});

	async function handleSave(event: SubmitEvent) {
		event.preventDefault();
		errorMsg = '';
		successMsg = '';
		saving = true;
		try {
			// Empty strings explicitly clear optional profile fields on the backend
			const updated = await updateMyProfile({
				username: username.trim(),
				userSchool: userSchool.trim(),
				userClass: userClass.trim(),
				bio: bio.trim()
			});
			auth.setUser(updated);
			successMsg = '个人资料已保存';
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '保存失败';
		} finally {
			saving = false;
		}
	}

	async function handleLogout() {
		await auth.logout();
		await goto('/login');
	}
</script>

<svelte:head>
	<title>个人中心 | LNSY 动漫社</title>
</svelte:head>

{#if !auth.initialized}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
		正在验证登录状态...
	</div>
{:else if !auth.user}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center space-y-3">
		<p class="text-sm text-slate-600">请先登录后查看和编辑个人资料。</p>
		<a
			href="/login"
			class="inline-block rounded-xl bg-pink-600 px-5 py-2 text-sm font-semibold text-white hover:bg-pink-700"
		>
			前往登录
		</a>
	</div>
{:else}
	<section class="mx-auto max-w-2xl space-y-5">
		<div class="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-slate-200/80 bg-white p-6">
			<div>
				<div class="flex items-center gap-2">
					<h1 class="text-xl font-bold text-slate-900">{auth.user.username}</h1>
					{#if auth.user.is_superuser}
						<span class="rounded-full bg-pink-100 px-2.5 py-0.5 text-xs font-semibold text-pink-700">
							管理员
						</span>
					{/if}
					{#if auth.user.title}
						<span class="rounded-full bg-indigo-50 px-2.5 py-0.5 text-xs font-medium text-indigo-700">
							{auth.user.title}
						</span>
					{/if}
				</div>
				<p class="mt-1 text-xs text-slate-500">{auth.user.email}</p>
			</div>

			<button
				type="button"
				onclick={handleLogout}
				class="cursor-pointer rounded-xl border border-slate-200 px-4 py-2 text-xs font-semibold text-slate-700 transition hover:bg-slate-100"
			>
				退出登录
			</button>
		</div>

		<form
			onsubmit={handleSave}
			class="space-y-4 rounded-2xl border border-slate-200/80 bg-white p-6"
		>
			<h2 class="text-base font-semibold text-slate-900">编辑资料</h2>

			{#if successMsg}
				<div class="rounded-xl border border-emerald-200 bg-emerald-50 px-3.5 py-2 text-xs text-emerald-700">
					{successMsg}
				</div>
			{/if}
			{#if errorMsg}
				<div class="rounded-xl border border-rose-200 bg-rose-50 px-3.5 py-2 text-xs text-rose-700">
					{errorMsg}
				</div>
			{/if}

			<label class="block text-sm">
				<span class="font-medium text-slate-700">用户名</span>
				<input
					bind:value={username}
					required
					maxlength={50}
					class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2 text-sm outline-none focus:border-pink-500"
				/>
			</label>

			<div class="grid gap-4 sm:grid-cols-2">
				<label class="block text-sm">
					<span class="font-medium text-slate-700">学校</span>
					<input
						bind:value={userSchool}
						maxlength={200}
						placeholder="留空保存即可清除"
						class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2 text-sm outline-none focus:border-pink-500"
					/>
				</label>

				<label class="block text-sm">
					<span class="font-medium text-slate-700">班级</span>
					<input
						bind:value={userClass}
						maxlength={100}
						placeholder="留空保存即可清除"
						class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2 text-sm outline-none focus:border-pink-500"
					/>
				</label>
			</div>

			<label class="block text-sm">
				<span class="font-medium text-slate-700">个人简介</span>
				<textarea
					bind:value={bio}
					rows={3}
					maxlength={500}
					placeholder="介绍一下你的入坑作或社团方向～"
					class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2 text-sm outline-none focus:border-pink-500"
				></textarea>
			</label>

			<button
				type="submit"
				disabled={saving}
				class="cursor-pointer rounded-xl bg-pink-600 px-5 py-2.5 text-sm font-semibold text-white transition hover:bg-pink-700 disabled:opacity-60"
			>
				{saving ? '保存中...' : '保存修改'}
			</button>
		</form>
	</section>
{/if}
