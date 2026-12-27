<script lang="ts">
	import { goto } from '$app/navigation';
	import {
		ApiError,
		activateAdminRole,
		updateMyProfile,
		uploadPublicMedia
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';
	import EmailChangeForm from '$lib/components/EmailChangeForm.svelte';

	let username = $state('');
	let userSchool = $state('');
	let userClass = $state('');
	let bio = $state('');
	let avatarUrl = $state('');
	let coverUrl = $state('');
	let syncedUserId = $state<number | null>(null);

	let uploadingAvatar = $state(false);
	let uploadingCover = $state(false);
	let saving = $state(false);
	let errorMsg = $state('');
	let successMsg = $state('');

	let adminOpen = $state(false);
	let adminKey = $state('');
	let adminPassword = $state('');
	let adminMsg = $state('');

	$effect(() => {
		if (auth.user && syncedUserId !== auth.user.id) {
			username = auth.user.username;
			userSchool = auth.user.userSchool ?? '';
			userClass = auth.user.userClass ?? '';
			bio = auth.user.bio ?? '';
			avatarUrl = auth.user.avatar_url ?? '';
			coverUrl = auth.user.cover_url ?? '';
			syncedUserId = auth.user.id;
		}
	});

	async function handleMediaUpload(event: Event, kind: 'avatar' | 'cover') {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;
		errorMsg = '';
		if (kind === 'avatar') uploadingAvatar = true;
		else uploadingCover = true;

		try {
			const res = await uploadPublicMedia(file);
			if (kind === 'avatar') avatarUrl = res.url;
			else coverUrl = res.url;
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '图片上传失败';
		} finally {
			if (kind === 'avatar') uploadingAvatar = false;
			else uploadingCover = false;
			input.value = '';
		}
	}

	async function handleSave(event: SubmitEvent) {
		event.preventDefault();
		errorMsg = '';
		successMsg = '';
		saving = true;
		try {
			const updated = await updateMyProfile({
				username: username.trim(),
				userSchool: userSchool.trim(),
				userClass: userClass.trim(),
				bio: bio.trim(),
				avatar_url: avatarUrl.trim(),
				cover_url: coverUrl.trim()
			});
			auth.setUser(updated);
			successMsg = '个人资料已保存';
			await goto(`/user/${updated.id}`);
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '保存失败';
		} finally {
			saving = false;
		}
	}

	async function handleActivateAdmin() {
		adminMsg = '';
		if (!adminKey.trim() || !adminPassword) {
			adminMsg = '请输入管理员密钥和当前账号密码';
			return;
		}
		try {
			const updated = await activateAdminRole(adminKey.trim(), adminPassword);
			auth.setUser(updated);
			adminKey = '';
			adminPassword = '';
			adminMsg = '已成功激活管理员权限！';
		} catch (err) {
			adminMsg = err instanceof ApiError ? err.message : '激活失败，请检查密钥或密码';
		}
	}

	async function handleLogout() {
		try {
			await auth.logout();
			await goto('/');
		} catch {
			errorMsg = '退出登录失败，请检查网络后重试。';
		}
	}
</script>

<svelte:head>
	<title>个人信息编辑 | E=mc² 动漫社</title>
</svelte:head>

{#if !auth.initialized}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
		正在验证登录状态...
	</div>
{:else if !auth.user}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center space-y-3">
		<p class="text-sm text-slate-600">请先登录后编辑个人资料。</p>
		<a
			href="/login"
			class="inline-block rounded-xl bg-[#FF85A1] px-5 py-2 text-sm font-bold text-white hover:bg-[#f46688]"
		>
			前往登录
		</a>
	</div>
{:else}
	<section class="mx-auto max-w-2xl space-y-5">
		<div class="amine-surface flex flex-wrap items-center justify-between gap-3 p-5">
			<div>
				<h1 class="text-xl font-extrabold text-slate-800">个人信息编辑</h1>
				<p class="mt-0.5 text-xs text-slate-500">{auth.user.email}</p>
			</div>
			<div class="flex gap-2">
				<a
					href="/user/{auth.user.id}"
					class="rounded-xl border border-slate-200 px-3.5 py-2 text-xs font-semibold text-slate-600 transition hover:bg-slate-50"
				>
					查看我的主页
				</a>
				<button
					type="button"
					onclick={handleLogout}
					class="cursor-pointer rounded-xl border border-rose-200 px-3.5 py-2 text-xs font-semibold text-rose-600 transition hover:bg-rose-50"
				>
					退出登录
				</button>
			</div>
		</div>

		{#key auth.user.id}
			<EmailChangeForm email={auth.user.email} />
		{/key}

		<form
			onsubmit={handleSave}
			class="amine-surface space-y-5 p-6 sm:p-7"
		>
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

			<!-- Avatar & Cover Upload -->
			<div class="grid gap-4 sm:grid-cols-2">
				<div class="flex items-center gap-3">
					<div class="h-16 w-16 shrink-0 overflow-hidden rounded-full bg-[#FFF0F3] ring-2 ring-[#FF85A1]/30">
						{#if avatarUrl}
							<img src={avatarUrl} alt="头像预览" class="h-full w-full object-cover" />
						{:else}
							<div class="flex h-full w-full items-center justify-center text-xl font-bold text-[#FF85A1]">
								{username.slice(0, 1).toUpperCase()}
							</div>
						{/if}
					</div>
					<div class="space-y-1 text-xs">
						<label class="inline-block cursor-pointer rounded-lg bg-[#FFF0F3] px-3 py-1.5 font-semibold text-[#FF85A1] hover:bg-pink-100">
							{uploadingAvatar ? '上传中...' : '上传头像'}
							<input
								type="file"
								accept="image/jpeg,image/png,image/gif,image/webp"
								onchange={(e) => handleMediaUpload(e, 'avatar')}
								disabled={uploadingAvatar}
								class="hidden"
							/>
						</label>
						{#if avatarUrl}
							<button
								type="button"
								onclick={() => (avatarUrl = '')}
								class="ml-1.5 cursor-pointer text-slate-400 hover:text-rose-500"
							>
								清除
							</button>
						{/if}
						<p class="text-[11px] text-slate-400">支持 JPG / PNG / WebP</p>
					</div>
				</div>

				<div class="space-y-1.5">
					<div
						class="h-16 w-full overflow-hidden rounded-xl bg-gradient-to-r from-[#ff9a9e] via-[#a1c4fd] to-[#c2e9fb]"
						style={coverUrl ? `background:url('${coverUrl}') center/cover no-repeat` : ''}
					></div>
					<div class="flex items-center gap-2 text-xs">
						<label class="cursor-pointer rounded-lg bg-slate-100 px-3 py-1 font-semibold text-slate-700 hover:bg-slate-200">
							{uploadingCover ? '上传中...' : '上传主页头图'}
							<input
								type="file"
								accept="image/jpeg,image/png,image/gif,image/webp"
								onchange={(e) => handleMediaUpload(e, 'cover')}
								disabled={uploadingCover}
								class="hidden"
							/>
						</label>
						{#if coverUrl}
							<button
								type="button"
								onclick={() => (coverUrl = '')}
								class="cursor-pointer text-slate-400 hover:text-rose-500"
							>
								清除头图
							</button>
						{/if}
					</div>
				</div>
			</div>

			<label class="block text-sm">
				<span class="font-semibold text-slate-700">昵称 / 用户名</span>
				<input
					bind:value={username}
					required
					maxlength={50}
					class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2 text-sm outline-none focus:border-[#FF85A1]"
				/>
			</label>

			<div class="grid gap-4 sm:grid-cols-2">
				<label class="block text-sm">
					<span class="font-semibold text-slate-700">学校（不公开）</span>
					<input
						bind:value={userSchool}
						maxlength={200}
						placeholder="留空保存即可清除"
						class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2 text-sm outline-none focus:border-[#FF85A1]"
					/>
				</label>

				<label class="block text-sm">
					<span class="font-semibold text-slate-700">班级（不公开）</span>
					<input
						bind:value={userClass}
						maxlength={100}
						placeholder="留空保存即可清除"
						class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2 text-sm outline-none focus:border-[#FF85A1]"
					/>
				</label>
			</div>

			<label class="block text-sm">
				<span class="font-semibold text-slate-700">个人简介（支持 Markdown）</span>
				<textarea
					bind:value={bio}
					rows={4}
					maxlength={500}
					placeholder="介绍一下你自己，比如入坑作、擅长领域等，支持 Markdown 语法..."
					class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2 text-sm outline-none focus:border-[#FF85A1]"
				></textarea>
			</label>

			<div class="rounded-xl border border-slate-100 bg-slate-50/80 p-3.5 text-xs">
				<button
					type="button"
					onclick={() => (adminOpen = !adminOpen)}
					class="cursor-pointer font-semibold text-slate-600 hover:text-[#FF85A1]"
				>
					管理员密钥激活 {adminOpen ? '▲' : '▼'}
				</button>
				{#if adminOpen}
					<div class="mt-3 space-y-2.5">
						<p class="text-slate-500">
							当前身份：<strong>{auth.user.is_superuser ? '管理员' : '普通社员'}</strong>
						</p>
						<div class="grid gap-2 sm:grid-cols-2">
							<input
								bind:value={adminKey}
								placeholder="输入管理员密钥"
								class="rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs outline-none focus:border-[#FF85A1]"
							/>
							<input
								type="password"
								bind:value={adminPassword}
								placeholder="输入当前账号密码"
								class="rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs outline-none focus:border-[#FF85A1]"
							/>
						</div>
						<button
							type="button"
							onclick={handleActivateAdmin}
							class="cursor-pointer rounded-lg bg-slate-900 px-3.5 py-1.5 font-semibold text-white hover:bg-slate-800"
						>
							确认激活
						</button>
						{#if adminMsg}
							<p class="text-[#FF85A1]">{adminMsg}</p>
						{/if}
					</div>
				{/if}
			</div>

			<button
				type="submit"
				disabled={saving || uploadingAvatar || uploadingCover}
				class="amine-btn-primary cursor-pointer rounded-xl px-6 py-2.5 text-sm font-bold disabled:opacity-60"
			>
				{saving ? '保存中...' : '保存并返回我的主页'}
			</button>
		</form>
	</section>
{/if}
