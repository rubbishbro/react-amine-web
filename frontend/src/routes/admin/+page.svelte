<script lang="ts">
	import {
		ApiError,
		adminCreateAnnouncement,
		adminDeleteAnnouncement,
		adminListUsers,
		adminSetBan,
		adminSetMute,
		adminSetTitle,
		fetchAnnouncements,
		type AnnouncementOut,
		type UserMe
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';
	import MascotSettingsPanel from '$lib/components/MascotSettingsPanel.svelte';

	let users = $state<UserMe[]>([]);
	let announcements = $state<AnnouncementOut[]>([]);
	let search = $state('');
	let annTitle = $state('');
	let annContent = $state('');
	let errorMsg = $state('');
	let noticeMsg = $state('');

	async function loadAll() {
		errorMsg = '';
		try {
			const [u, a] = await Promise.all([adminListUsers(search), fetchAnnouncements()]);
			users = u;
			announcements = a;
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '加载管理数据失败';
		}
	}

	$effect(() => {
		if (auth.user?.is_superuser) {
			void loadAll();
		}
	});

	async function toggleMute(u: UserMe) {
		try {
			const updated = await adminSetMute(u.id, !u.is_muted);
			users = users.map((x) => (x.id === u.id ? updated : x));
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '操作失败';
		}
	}

	async function toggleBan(u: UserMe) {
		try {
			const updated = await adminSetBan(u.id, !u.is_banned);
			users = users.map((x) => (x.id === u.id ? updated : x));
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '操作失败';
		}
	}

	async function editTitle(u: UserMe) {
		const next = prompt(`设置 ${u.username} 的头衔（留空清除）：`, u.title ?? '');
		if (next === null) return;
		try {
			const updated = await adminSetTitle(u.id, next);
			users = users.map((x) => (x.id === u.id ? updated : x));
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '设置头衔失败';
		}
	}

	async function publishAnnouncement(event: SubmitEvent) {
		event.preventDefault();
		errorMsg = '';
		noticeMsg = '';
		try {
			const created = await adminCreateAnnouncement(annTitle.trim(), annContent.trim());
			announcements = [created, ...announcements];
			annTitle = '';
			annContent = '';
			noticeMsg = '公告已发布';
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '发布公告失败';
		}
	}

	async function removeAnnouncement(id: number) {
		await adminDeleteAnnouncement(id);
		announcements = announcements.filter((a) => a.id !== id);
	}
</script>

<svelte:head>
	<title>管理后台 | LNSY 动漫社</title>
</svelte:head>

{#if !auth.user?.is_superuser}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
		仅管理员可访问此页面。
	</div>
{:else}
	<section class="space-y-6">
		<h1 class="text-2xl font-bold text-slate-900">管理后台</h1>

		<MascotSettingsPanel />

		{#if noticeMsg}
			<div class="rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-2 text-xs text-emerald-700">
				{noticeMsg}
			</div>
		{/if}
		{#if errorMsg}
			<div class="rounded-xl border border-rose-200 bg-rose-50 px-4 py-2 text-xs text-rose-700">
				{errorMsg}
			</div>
		{/if}

		<div class="amine-surface space-y-4 p-6">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<h2 class="text-base font-bold text-slate-900">用户管理 ({users.length})</h2>
				<form
					onsubmit={(e) => {
						e.preventDefault();
						void loadAll();
					}}
					class="flex gap-2"
				>
					<input
						id="admin-user-search"
						name="search"
						bind:value={search}
						placeholder="按用户名或邮箱筛选"
						class="amine-input rounded-lg px-3 py-1.5 text-xs"
					/>
					<button
						type="submit"
						class="cursor-pointer rounded-lg bg-slate-900 px-3 py-1.5 text-xs font-semibold text-white"
					>
						筛选
					</button>
				</form>
			</div>

			<div class="overflow-x-auto">
				<table class="w-full text-left text-xs">
					<thead class="border-b border-slate-100 text-slate-500">
						<tr>
							<th class="py-2 pr-3">ID</th>
							<th class="py-2 pr-3">用户</th>
							<th class="py-2 pr-3">头衔/状态</th>
							<th class="py-2 text-right">操作</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each users as u (u.id)}
							<tr>
								<td class="py-2.5 pr-3 text-slate-400">#{u.id}</td>
								<td class="py-2.5 pr-3">
									<a href="/user/{u.id}" class="font-semibold text-slate-900 hover:text-[#F04E7C]">
										{u.username}
									</a>
									<div class="text-slate-400">{u.email}</div>
								</td>
								<td class="py-2.5 pr-3 space-x-1">
									{#if u.is_superuser}
										<span class="rounded bg-pink-100 px-1.5 py-0.5 text-pink-700">管理员</span>
									{/if}
									{#if u.title}
										<span class="rounded bg-indigo-50 px-1.5 py-0.5 text-indigo-700">{u.title}</span>
									{/if}
									{#if u.is_muted}
										<span class="rounded bg-amber-100 px-1.5 py-0.5 text-amber-800">已禁言</span>
									{/if}
									{#if u.is_banned}
										<span class="rounded bg-rose-100 px-1.5 py-0.5 text-rose-700">已封禁</span>
									{/if}
								</td>
								<td class="py-2.5 text-right space-x-1.5">
									<button
										type="button"
										onclick={() => editTitle(u)}
										class="cursor-pointer rounded border border-slate-200 px-2 py-1 hover:bg-slate-50"
									>
										头衔
									</button>
									{#if !u.is_superuser}
										<button
											type="button"
											onclick={() => toggleMute(u)}
											class="cursor-pointer rounded border border-amber-200 px-2 py-1 text-amber-700 hover:bg-amber-50"
										>
											{u.is_muted ? '解禁' : '禁言'}
										</button>
										<button
											type="button"
											onclick={() => toggleBan(u)}
											class="cursor-pointer rounded border border-rose-200 px-2 py-1 text-rose-600 hover:bg-rose-50"
										>
											{u.is_banned ? '解封' : '封禁'}
										</button>
									{/if}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		</div>

		<div class="amine-surface space-y-4 p-6">
			<h2 class="text-base font-bold text-slate-900">发布全站公告</h2>
			<form onsubmit={publishAnnouncement} class="space-y-3">
				<input
					id="ann-title"
					name="title"
					bind:value={annTitle}
					required
					maxlength={120}
					placeholder="公告标题"
					class="amine-input w-full rounded-xl px-3.5 py-2 text-sm"
				/>
				<textarea
					id="ann-content"
					name="content"
					bind:value={annContent}
					required
					rows={3}
					maxlength={5000}
					placeholder="公告正文..."
					class="amine-input w-full rounded-xl px-3.5 py-2 text-sm"
				></textarea>
				<button
					type="submit"
					class="amine-btn-primary cursor-pointer rounded-xl px-5 py-2 text-xs font-bold"
				>
					发布公告
				</button>
			</form>

			{#if announcements.length > 0}
				<div class="divide-y divide-slate-100 border-t border-slate-100 pt-3">
					{#each announcements as a (a.id)}
						<div class="flex items-center justify-between py-2.5 text-xs">
							<span class="font-medium text-slate-800">{a.title}</span>
							<button
								type="button"
								onclick={() => removeAnnouncement(a.id)}
								class="cursor-pointer text-rose-500 hover:underline"
							>
								删除
							</button>
						</div>
					{/each}
				</div>
			{/if}
		</div>
	</section>
{/if}
