<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { auth } from '$lib/stores/auth.svelte';

	let { children } = $props();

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
</script>

<div class="min-h-screen flex flex-col">
	<header class="sticky top-0 z-30 border-b border-slate-200/80 bg-white/85 backdrop-blur">
		<div class="mx-auto flex h-14 max-w-5xl items-center justify-between px-4">
			<a href="/" class="flex items-center gap-2 font-bold tracking-tight text-pink-600">
				<span class="inline-block h-2.5 w-2.5 rounded-full bg-pink-500"></span>
				LNSY 动漫社
			</a>

			<div class="flex items-center gap-2">
				<nav class="flex items-center gap-1 text-sm">
					{#each navItems as item (item.href)}
						<a
							href={item.href}
							class="rounded-lg px-3 py-1.5 font-medium transition-colors {page.url.pathname === item.href
								? 'bg-pink-50 text-pink-600'
								: 'text-slate-600 hover:bg-slate-100 hover:text-slate-900'}"
						>
							{item.label}
						</a>
					{/each}
				</nav>

				{#if auth.user}
					<a
						href="/profile"
						class="ml-1 flex items-center gap-1.5 rounded-full bg-pink-50 px-3 py-1.5 text-xs font-semibold text-pink-700 transition hover:bg-pink-100"
					>
						<span class="inline-flex h-5 w-5 items-center justify-center rounded-full bg-pink-600 text-[11px] text-white">
							{auth.user.username.slice(0, 1).toUpperCase()}
						</span>
						<span class="max-w-24 truncate">{auth.user.username}</span>
					</a>
				{:else}
					<a
						href="/login"
						class="ml-1 rounded-full bg-pink-600 px-3.5 py-1.5 text-xs font-semibold text-white transition hover:bg-pink-700"
					>
						登录
					</a>
				{/if}
			</div>
		</div>
	</header>

	<main class="mx-auto w-full max-w-5xl flex-1 px-4 py-6">
		{@render children()}
	</main>

	<footer class="border-t border-slate-200/80 py-5 text-center text-xs text-slate-400">
		Amine Web v2 · Svelte 5 + Rust Axum
	</footer>
</div>
