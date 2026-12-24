<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import MascotWidget from '$lib/components/MascotWidget.svelte';
	import { auth } from '$lib/stores/auth.svelte';

	let { children } = $props();
	let searchInput = $state('');
	let mobileMenuOpen = $state(false);

	let isTagMode = $derived(searchInput.trim().startsWith('#'));

	const navItems = [
		{ href: '/', label: '社区首页' },
		{ href: '/anime', label: '季度新番' },
		{ href: '/about', label: '社团介绍' }
	];

	onMount(() => {
		void auth.init();
		const onExpired = () => auth.setUser(null);
		window.addEventListener('aw:session-expired', onExpired);
		return () => window.removeEventListener('aw:session-expired', onExpired);
	});

	async function handleSearch(event: SubmitEvent) {
		event.preventDefault();
		const q = searchInput.trim();
		if (!q) return;
		mobileMenuOpen = false;
		await goto(`/search?q=${encodeURIComponent(q)}`);
	}
</script>

<div class="min-h-screen px-3 py-4 sm:px-6 sm:py-8">
	<div class="amine-main-card mx-auto flex min-h-[calc(100vh-4rem)] max-w-6xl flex-col overflow-hidden">
		<header class="border-b border-black/5 bg-white/75 px-4 py-3.5 sm:px-8">
			<div class="flex flex-wrap items-center justify-between gap-3">
				<a href="/" class="flex shrink-0 items-center gap-2.5 group">
					<img
						src="/logo.webp"
						alt="E=mc² 动漫社 Logo"
						width="40"
						height="40"
						decoding="async"
						class="h-10 w-10 rounded-xl object-cover shadow-sm ring-2 ring-[#FF85A1]/30 transition group-hover:scale-105"
					/>
					<div class="leading-tight">
						<div class="text-lg font-extrabold tracking-wide text-[#FF85A1]">E=mc² 动漫社</div>
						<div class="text-[11px] font-medium text-slate-400">LNSY · 辽宁省实验中学</div>
					</div>
				</a>

				<form
					onsubmit={handleSearch}
					class="order-3 flex w-full items-center gap-1.5 rounded-2xl bg-white px-3.5 py-1.5 shadow-xs ring-1 ring-slate-200/80 transition focus-within:ring-[#4CC9F0] md:order-2 md:w-72"
				>
					{#if isTagMode}
						<span class="shrink-0 rounded-full bg-[#4CC9F0] px-2 py-0.5 text-[11px] font-bold text-white">
							标签
						</span>
					{/if}
					<input
						id="global-search"
						name="q"
						bind:value={searchInput}
						type="search"
						placeholder="搜索帖子、用户或 #标签..."
						class="w-full bg-transparent text-xs text-slate-700 outline-none placeholder:text-slate-400"
					/>
				</form>

				<div class="order-2 flex items-center gap-1.5 md:order-3">
					<nav class="hidden items-center gap-1 text-sm sm:flex">
						{#each navItems as item (item.href)}
							<a
								href={item.href}
								class="rounded-xl px-3 py-1.5 font-semibold transition-colors {page.url.pathname === item.href
									? 'bg-[#FFF0F3] text-[#FF85A1]'
									: 'text-[#4A4A4A] hover:bg-[#FFF0F3] hover:text-[#FF85A1]'}"
							>
								{item.label}
							</a>
						{/each}
					</nav>

					{#if auth.user}
						<a
							href="/messages"
							class="hidden rounded-xl px-2.5 py-1.5 text-xs font-semibold text-[#4A4A4A] hover:bg-[#FFF0F3] hover:text-[#FF85A1] sm:inline-block"
						>
							私信
						</a>
						<a
							href="/notifications"
							class="hidden rounded-xl px-2.5 py-1.5 text-xs font-semibold text-[#4A4A4A] hover:bg-[#FFF0F3] hover:text-[#FF85A1] sm:inline-block"
						>
							通知
						</a>
						{#if auth.user.is_superuser}
							<a
								href="/admin"
								class="hidden rounded-xl px-2.5 py-1.5 text-xs font-semibold text-[#FF85A1] hover:bg-[#FFF0F3] sm:inline-block"
							>
								管理
							</a>
						{/if}
						<a
							href="/editor"
							class="rounded-full bg-[#FF85A1] px-3.5 py-1.5 text-xs font-bold text-white shadow-xs transition hover:bg-[#f46688]"
						>
							+ 发帖
						</a>
						<a
							href="/user/{auth.user.id}"
							class="flex items-center gap-1.5 rounded-full bg-[#FFF0F3] px-2.5 py-1 text-xs font-bold text-[#FF85A1] transition hover:bg-pink-100"
						>
							{#if auth.user.avatar_url}
								<img
									src={auth.user.avatar_url}
									alt={auth.user.username}
									width="20"
									height="20"
									class="h-5 w-5 rounded-full object-cover"
								/>
							{:else}
								<span class="inline-flex h-5 w-5 items-center justify-center rounded-full bg-[#FF85A1] text-[11px] text-white">
									{auth.user.username.slice(0, 1).toUpperCase()}
								</span>
							{/if}
							<span class="hidden max-w-20 truncate lg:inline">{auth.user.username}</span>
						</a>
					{:else}
						<a
							href="/login"
							class="rounded-full bg-[#FF85A1] px-4 py-1.5 text-xs font-bold text-white shadow-xs transition hover:bg-[#f46688]"
						>
							登录 / 注册
						</a>
					{/if}

					<button
						type="button"
						aria-label="展开导航菜单"
						onclick={() => (mobileMenuOpen = !mobileMenuOpen)}
						class="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-xl bg-white text-[#FF85A1] ring-1 ring-slate-200 sm:hidden"
					>
						☰
					</button>
				</div>
			</div>

			{#if mobileMenuOpen}
				<nav class="mt-3 flex flex-wrap gap-1.5 border-t border-slate-100 pt-3 text-xs font-semibold sm:hidden">
					{#each navItems as item (item.href)}
						<a
							href={item.href}
							onclick={() => (mobileMenuOpen = false)}
							class="rounded-xl px-3 py-1.5 {page.url.pathname === item.href
								? 'bg-[#FFF0F3] text-[#FF85A1]'
								: 'bg-white text-slate-600'}"
						>
							{item.label}
						</a>
					{/each}
					{#if auth.user}
						<a href="/messages" onclick={() => (mobileMenuOpen = false)} class="rounded-xl bg-white px-3 py-1.5 text-slate-600">私信</a>
						<a href="/notifications" onclick={() => (mobileMenuOpen = false)} class="rounded-xl bg-white px-3 py-1.5 text-slate-600">通知</a>
						<a href="/blacklist" onclick={() => (mobileMenuOpen = false)} class="rounded-xl bg-white px-3 py-1.5 text-slate-600">黑名单</a>
						{#if auth.user.is_superuser}
							<a href="/admin" onclick={() => (mobileMenuOpen = false)} class="rounded-xl bg-[#FFF0F3] px-3 py-1.5 text-[#FF85A1]">管理后台</a>
						{/if}
					{/if}
				</nav>
			{/if}
		</header>

		<main class="flex-1 px-4 py-6 sm:px-8 sm:py-7">
			{@render children()}
		</main>

		<footer class="border-t border-black/5 bg-white/50 px-6 py-4 text-center text-xs text-slate-400">
			E=mc² 动漫社 · 辽宁省实验中学 · Powered by Svelte 5 & Rust Axum
		</footer>
	</div>

	<MascotWidget />
</div>
