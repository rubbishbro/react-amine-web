<script lang="ts">
	import '../app.css';
	import { onMount, untrack } from 'svelte';
	import { afterNavigate, goto, onNavigate } from '$app/navigation';
	import { navigating, page } from '$app/state';
	import MascotWidget from '$lib/components/MascotWidget.svelte';
	import BackToTop from '$lib/components/BackToTop.svelte';
	import ImageLightbox from '$lib/components/ImageLightbox.svelte';
	import NotificationMenu from '$lib/components/NotificationMenu.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import { notificationsStore } from '$lib/stores/notifications.svelte';
	import { realtime } from '$lib/stores/realtime.svelte';
	import { fetchDmPresence } from '$lib/api/client';

	let { children } = $props();
	let searchInput = $state('');
	let searchInputEl = $state<HTMLInputElement | null>(null);
	let searchFocused = $state(false);
	let mobileMenuOpen = $state(false);

	let isTagMode = $derived(searchInput.trim().startsWith('#'));
	let routeKey = $derived(page.url.pathname);

	const navItems = [
		{ href: '/', label: '社区首页' },
		{ href: '/posts', label: '帖子' },
		{ href: '/anime', label: '季度新番' },
		{ href: '/draw', label: '你画我猜' },
		{ href: '/about', label: '社团介绍' }
	];

	function isActive(href: string) {
		return page.url.pathname === href || (href === '/posts' && page.url.pathname.startsWith('/post/'));
	}

	// Smooth cross-route transitions using native View Transitions API where available
	onNavigate((navigation) => {
		if (!document.startViewTransition) return;
		if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
		if (navigation.from?.url.pathname === navigation.to?.url.pathname) return;

		return new Promise((resolve) => {
			document.startViewTransition(async () => {
				resolve();
				await navigation.complete;
			});
		});
	});

	afterNavigate(() => {
		mobileMenuOpen = false;
	});

	$effect(() => {
		if (!auth.initialized) return;
		const uid = auth.user?.id ?? null;
		untrack(() => {
			if (uid) {
				void notificationsStore.refreshCounts(true);
				realtime.connect(uid);
			} else {
				notificationsStore.reset();
				realtime.disconnect();
				void fetchDmPresence()
					.then((res) => realtime.seedPresence(res.online_user_ids))
					.catch(() => {});
			}
		});
	});

	onMount(() => {
		void auth.init();
		const onExpired = () => {
			auth.setUser(null);
			notificationsStore.reset();
			realtime.disconnect();
		};
		const onOnline = () => {
			if (auth.unavailable) void auth.init();
			else if (auth.user) void notificationsStore.refreshCounts();
		};
		const onVisible = () => {
			if (document.visibilityState === 'visible' && auth.user) {
				void notificationsStore.refreshCounts();
			}
		};
		const onKeyDown = (e: KeyboardEvent) => {
			if (e.key !== '/' || e.altKey || e.ctrlKey || e.metaKey) return;
			const target = e.target as HTMLElement | null;
			if (
				target &&
				(target.tagName === 'INPUT' ||
					target.tagName === 'TEXTAREA' ||
					target.tagName === 'SELECT' ||
					target.isContentEditable)
			) {
				return;
			}
			if (searchInputEl) {
				e.preventDefault();
				searchInputEl.focus();
				searchInputEl.select();
			}
		};
		window.addEventListener('aw:session-expired', onExpired);
		window.addEventListener('online', onOnline);
		document.addEventListener('visibilitychange', onVisible);
		window.addEventListener('keydown', onKeyDown);
		return () => {
			realtime.disconnect();
			window.removeEventListener('aw:session-expired', onExpired);
			window.removeEventListener('online', onOnline);
			document.removeEventListener('visibilitychange', onVisible);
			window.removeEventListener('keydown', onKeyDown);
		};
	});

	async function handleSearch(event: SubmitEvent) {
		event.preventDefault();
		const q = searchInput.trim();
		if (!q) return;
		mobileMenuOpen = false;
		await goto(`/search?q=${encodeURIComponent(q)}`);
	}
</script>

{#if navigating.to}
	<div class="pointer-events-none fixed inset-x-0 top-0 z-50 h-0.5 overflow-hidden bg-pink-100/70">
		<div class="amine-nav-progress h-full w-1/2 rounded-full bg-gradient-to-r from-[#FF6B93] via-[#8B7CF6] to-[#38BDF8]"></div>
	</div>
{/if}

<div class="min-h-screen px-2 py-2.5 sm:px-4 sm:py-5 lg:px-6">
	<div class="amine-main-card mx-auto flex min-h-[calc(100vh-2.5rem)] max-w-[1360px] flex-col">
		<header
			class="vt-header sticky top-0 z-30 rounded-t-[28px] border-b border-slate-200/75 bg-white/85 px-4 py-3 backdrop-blur-md max-[350px]:px-2.5 sm:px-5 lg:px-8"
		>
			<div class="flex flex-wrap items-center justify-between gap-2.5 lg:flex-nowrap lg:gap-4">
				<a href="/" class="group flex shrink-0 items-center gap-2.5 max-[350px]:gap-1.5">
					<img
						src="/logo.webp"
						alt="E=mc² 动漫社 Logo"
						width="40"
						height="40"
						decoding="async"
						class="h-10 w-10 rounded-xl object-cover shadow-xs ring-2 ring-[#FF6B93]/30 transition duration-200 group-hover:scale-105 group-hover:ring-[#FF6B93]/60"
					/>
					<div class="leading-tight">
						<div class="text-[17px] font-extrabold tracking-wide text-[#F04E7C] max-[380px]:text-sm">E=mc² 动漫社</div>
						<div class="text-[11px] font-medium text-slate-400 max-[380px]:hidden">LNSY · 辽宁省实验中学</div>
					</div>
				</a>

				<form
					onsubmit={handleSearch}
					class="order-3 flex w-full min-w-0 items-center gap-1.5 rounded-full border border-slate-200/90 bg-slate-50/90 px-3.5 py-1.5 transition focus-within:border-[#FF6B93] focus-within:bg-white focus-within:ring-2 focus-within:ring-[#FF6B93]/20 lg:order-2 lg:w-52 xl:w-64"
				>
					<svg
						viewBox="0 0 20 20"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						class="h-3.5 w-3.5 shrink-0 text-slate-400"
						aria-hidden="true"
					>
						<circle cx="9" cy="9" r="6" />
						<path d="m14 14 4 4" stroke-linecap="round" />
					</svg>
					{#if isTagMode}
						<span class="shrink-0 rounded-full bg-[#38BDF8] px-2 py-0.5 text-[10px] font-bold text-white">
							标签
						</span>
					{/if}
					<input
						bind:this={searchInputEl}
						id="global-search"
						name="q"
						bind:value={searchInput}
						onfocus={() => (searchFocused = true)}
						onblur={() => (searchFocused = false)}
						onkeydown={(e) => {
							if (e.key === 'Escape') searchInputEl?.blur();
						}}
						type="search"
						placeholder="搜索帖子、用户或 #标签..."
						class="w-full bg-transparent text-xs text-slate-700 outline-none placeholder:text-slate-400"
					/>
					{#if !searchFocused && !searchInput}
						<kbd
							title="按 / 键快速聚焦搜索框"
							class="hidden shrink-0 rounded border border-slate-200/90 bg-white px-1.5 py-0.5 text-[10px] font-bold text-slate-400 shadow-2xs lg:inline-block"
						>
							/
						</kbd>
					{/if}
				</form>

				<div class="order-2 flex shrink-0 items-center gap-1.5 lg:order-3">
					<nav class="hidden shrink-0 items-center gap-1 text-sm md:flex" aria-label="主导航">
						{#each navItems as item (item.href)}
							<a
								href={item.href}
								aria-current={isActive(item.href) ? 'page' : undefined}
								class="relative shrink-0 whitespace-nowrap rounded-xl px-2 py-1.5 text-[13px] font-semibold transition-all duration-150 xl:px-3 {isActive(item.href)
									? 'bg-[#FFF0F5] text-[#F04E7C] shadow-2xs ring-1 ring-[#FF6B93]/20'
									: 'text-slate-600 hover:bg-slate-100/80 hover:text-[#F04E7C]'}"
							>
								{item.label}
							</a>
						{/each}
					</nav>

					<span class="mx-1 hidden h-4 w-px shrink-0 bg-slate-200 md:inline-block" aria-hidden="true"></span>

					{#if auth.user}
						<div class="hidden shrink-0 items-center gap-1 md:flex">
							<a
								href="/messages"
								title="私信会话"
								aria-label={notificationsStore.dmUnreadCount > 0
									? `私信（${notificationsStore.dmUnreadCount} 条未读）`
									: '私信'}
								class="relative inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-xl transition {page.url.pathname.startsWith('/messages')
									? 'bg-[#FFF0F5] text-[#F04E7C] ring-1 ring-[#FF6B93]/20'
									: 'text-slate-500 hover:bg-slate-100 hover:text-[#F04E7C]'}"
							>
								<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" class="h-4 w-4">
									<path d="M3 5.5A2.5 2.5 0 0 1 5.5 3h9A2.5 2.5 0 0 1 17 5.5v6A2.5 2.5 0 0 1 14.5 14H8l-4 3v-3.2A2.5 2.5 0 0 1 3 11.5v-6Z" stroke-linejoin="round" />
								</svg>
								{#if notificationsStore.dmUnreadCount > 0}
									<span
										class="pointer-events-none absolute -top-1 -right-1 flex h-4 min-w-4 items-center justify-center rounded-full bg-sky-500 px-1 text-[9px] font-extrabold text-white ring-2 ring-white tabular-nums"
									>
										{notificationsStore.dmUnreadCount > 99 ? '99+' : notificationsStore.dmUnreadCount}
									</span>
								{/if}
							</a>

							<NotificationMenu />

							{#if auth.user.is_superuser}
								<a
									href="/admin"
									title="管理后台"
									aria-label="管理后台"
									class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-xl transition {page.url.pathname.startsWith('/admin')
										? 'bg-[#FFF0F5] text-[#F04E7C] ring-1 ring-[#FF6B93]/20'
										: 'text-slate-500 hover:bg-slate-100 hover:text-[#F04E7C]'}"
								>
									<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" class="h-4 w-4">
										<path d="M10 2.5 16.5 5v4.8c0 3.7-2.6 6.6-6.5 7.7-3.9-1.1-6.5-4-6.5-7.7V5L10 2.5Z" stroke-linejoin="round" />
									</svg>
								</a>
							{/if}
						</div>

						<a
							href="/editor"
							class="amine-btn-primary inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-full px-3.5 py-1.5 text-xs font-bold max-[380px]:px-2"
						>
							<span class="text-sm leading-none max-[380px]:hidden">+</span>
							<span>发帖</span>
						</a>

						<a
							href="/user/{auth.user.id}"
							title="{auth.user.username} 的个人主页"
							class="flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full bg-[#FFF0F5] p-1 text-xs font-bold text-[#F04E7C] ring-1 ring-[#FF6B93]/25 transition hover:bg-pink-100 xl:pr-3"
						>
							{#if auth.user.avatar_url}
								<img
									src={auth.user.avatar_url}
									alt={auth.user.username}
									width="24"
									height="24"
									class="h-6 w-6 rounded-full object-cover"
								/>
							{:else}
								<span class="inline-flex h-6 w-6 items-center justify-center rounded-full bg-gradient-to-br from-[#FF7399] to-[#F04E7C] text-[11px] font-bold text-white">
									{auth.user.username.slice(0, 1).toUpperCase()}
								</span>
							{/if}
							<span class="hidden max-w-24 truncate xl:inline">{auth.user.username}</span>
						</a>
					{:else}
						<a
							href="/login"
							class="amine-btn-primary shrink-0 whitespace-nowrap rounded-full px-4 py-1.5 text-xs font-bold"
						>
							登录 / 注册
						</a>
					{/if}

					<button
						type="button"
						aria-label="展开导航菜单"
						aria-expanded={mobileMenuOpen}
						onclick={() => (mobileMenuOpen = !mobileMenuOpen)}
						class="inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-xl border border-slate-200 bg-white text-[#F04E7C] transition hover:bg-[#FFF0F5] md:hidden"
					>
						{mobileMenuOpen ? '✕' : '☰'}
					</button>
				</div>
			</div>

			{#if mobileMenuOpen}
				<nav aria-label="移动导航" class="amine-page-enter mt-3 flex flex-wrap gap-1.5 border-t border-slate-100 pt-3 text-xs font-semibold md:hidden">
					{#each navItems as item (item.href)}
						<a
							href={item.href}
							aria-current={isActive(item.href) ? 'page' : undefined}
							class="rounded-xl px-3 py-1.5 transition {isActive(item.href)
								? 'bg-[#FFF0F5] text-[#F04E7C] ring-1 ring-[#FF6B93]/25'
								: 'bg-slate-50 text-slate-600'}"
						>
							{item.label}
						</a>
					{/each}
					{#if auth.user}
						<a href="/messages" class="inline-flex items-center gap-1 rounded-xl bg-slate-50 px-3 py-1.5 text-slate-600">
							<span>私信</span>
							{#if notificationsStore.dmUnreadCount > 0}
								<span class="rounded-full bg-sky-500 px-1.5 text-[10px] font-bold text-white">
									{notificationsStore.dmUnreadCount}
								</span>
							{/if}
						</a>
						<a href="/notifications" class="inline-flex items-center gap-1 rounded-xl bg-slate-50 px-3 py-1.5 text-slate-600">
							<span>通知</span>
							{#if notificationsStore.unreadCount > 0}
								<span class="rounded-full bg-[#F04E7C] px-1.5 text-[10px] font-bold text-white">
									{notificationsStore.unreadCount}
								</span>
							{/if}
						</a>
						<a href="/blacklist" class="rounded-xl bg-slate-50 px-3 py-1.5 text-slate-600">黑名单</a>
						{#if auth.user.is_superuser}
							<a href="/admin" class="rounded-xl bg-[#FFF0F5] px-3 py-1.5 text-[#F04E7C]">管理后台</a>
						{/if}
					{/if}
				</nav>
			{/if}
		</header>

		<main class="flex flex-1 flex-col px-4 py-6 sm:px-8 sm:py-7">
			{#if auth.unavailable}
				<div role="status" class="mb-4 flex items-center justify-between gap-3 rounded-2xl bg-amber-50 px-4 py-3 text-sm text-amber-900">
					暂时无法确认登录状态，请检查网络连接。
					<button type="button" class="shrink-0 cursor-pointer font-bold underline" disabled={auth.loading}
						onclick={() => auth.init()}>{auth.loading ? '重试中…' : '重新验证'}</button>
				</div>
			{/if}
			{#key routeKey}
				<div class="amine-page-enter flex flex-1 flex-col">
					{@render children()}
				</div>
			{/key}
		</main>

		<footer class="rounded-b-[28px] border-t border-slate-200/70 bg-white/60 px-6 py-4 text-center text-xs text-slate-400">
			<span>E=mc² 动漫社 · 辽宁省实验中学</span>
		</footer>
	</div>

	<BackToTop />
	{#if !page.url.pathname.startsWith('/messages') && page.url.pathname !== '/draw'}
		<MascotWidget />
	{/if}
	<ImageLightbox />
</div>
