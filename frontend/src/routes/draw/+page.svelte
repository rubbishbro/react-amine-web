<script lang="ts">
	import { replaceState } from '$app/navigation';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import { apiJson, ApiError } from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';
	import Lobby from './Lobby.svelte';
	import Match from './Match.svelte';
	import PhoneInvite from './PhoneInvite.svelte';
	import type { Action, Room, Setup } from './game';

	const root = '/api/v1/draw/rooms';
	let room = $state.raw<Room | null>(null);
	let busy = $state(false);
	let loading = $state(true);
	let error = $state('');
	let disconnected = $state(false);
	let until = $state(0);
	let now = $state(0);
	let seconds = $derived(Math.max(0, Math.ceil((until - now) / 1000)));
	let phone = $state('');
	onMount(async () => {
		if (!import.meta.env.DEV || !['localhost','127.0.0.1'].includes(location.hostname)) return;
		try {
			const res = await fetch('/__amine/phone', {headers:{'X-Amine-Preview':'1'}, cache:'no-store'});
			if (!res.ok || !res.headers.get('content-type')?.includes('application/json')) return;
			const {origin, pair} = await res.json();
			if (origin && pair) phone = origin + '/draw?pair=' + encodeURIComponent(pair);
		} catch { /* Plain vite dev has no phone preview. */ }
	});

	function update(next: Room | null) {
		if (next && room?.code === next.code && next.revision < room.revision) return;
		if (next?.code !== room?.code) {
			replaceState(next ? '/draw?room=' + next.code : '/draw', page.state);
			window.scrollTo(0, 0);
		}
		now = Date.now();
		until = now + (next?.remaining_ms ?? 0);
		room = next;
		disconnected = false;
	}

	function report(e: unknown) {
		if (e instanceof ApiError && e.status === 404 && room) update(null);
		error = e instanceof ApiError ? e.message : '连接失败，请检查网络后重试';
		if (!room) window.scrollTo(0, 0);
	}

	$effect(() => {
		if (!auth.initialized) return;
		const uid = auth.user?.id;
		let disposed = false;
		loading = !!uid;
		room = null;
		if (uid) {
			apiJson<Room | null>(root, {cache:'no-store'}).then((result) => {
				if (!disposed && result) update(result);
			}).catch((e) => { if (!disposed) report(e); })
				.finally(() => { if (!disposed) loading = false; });
		}
		return () => { disposed = true; };
	});

	let roomCode = $derived(room?.code);
	$effect(() => {
		const code = roomCode;
		if (!code) return;
		let disposed = false;
		let timer: ReturnType<typeof setTimeout>;
		const clock = setInterval(() => now = Date.now(), 250);
		async function poll() {
			if (!room || disposed) return;
			try {
				const next = await apiJson<Room | null>(root + '/' + code + '?since=' + room.revision, {cache:'no-store'});
				if (disposed || room?.code !== code) return;
				disconnected = false;
				if (next) update(next);
			} catch (e) {
				if (disposed || room?.code !== code) return;
				if (e instanceof ApiError && e.status === 404) return report(e);
				disconnected = true;
			}
			if (!disposed) timer = setTimeout(poll, disconnected ? 3000 : room?.phase === 'drawing' ? 700 : 1200);
		}
		timer = setTimeout(poll, 750);
		return () => {
			disposed = true;
			clearInterval(clock);
			clearTimeout(timer);
		};
	});

	async function send(path: string, data?: Action | Setup) {
		const code = room?.code;
		const uid = auth.user?.id;
		const background = data && 'type' in data && (data.type === 'stroke' || data.type === 'chat');
		if (!background) busy = true;
		error = '';
		try {
			const result = await apiJson<Room | null>(root + path, {
				method: 'POST', body: data ? JSON.stringify(data) : undefined
			});
			if (room?.code !== code || uid !== auth.user?.id) return false;
			update(result);
			return true;
		} catch (e) {
			if (room?.code === code) report(e);
			return false;
		} finally {
			if (!background) busy = false;
		}
	}

	async function create(input: Setup) { await send('', input); }
	async function join(code: string) { await send('/' + encodeURIComponent(code) + '/join'); }
	async function play(action: Action) { return room ? send('/' + room.code, action) : false; }
</script>

<svelte:head><title>你画我猜 · E=mc² 动漫社</title></svelte:head>

<div class="game mx-auto w-full max-w-6xl">
	{#if error || disconnected}
		<div class="mb-4 flex items-center justify-between gap-3 rounded-xl bg-rose-50 px-4 py-3 text-sm text-rose-700" role="alert">
			{disconnected ? '房间连接中断，正在重连…' : error}
			{#if !disconnected}<button onclick={() => error = ''}>关闭</button>{/if}
		</div>
	{/if}
	{#if loading}
		<p class="p-8 text-center text-sm text-slate-500">正在连接游戏室…</p>
	{:else if room && auth.user}
		<Match {room} uid={auth.user.id} {seconds} {play} {busy} {phone} />
	{:else}
		{#if phone}
			<div class="mb-3 flex justify-end"><PhoneInvite url={phone} /></div>
		{/if}
		<Lobby {busy} {create} {join} />
	{/if}
</div>

<style>
	.game :global(button) { cursor: pointer; transition: background-color .15s, color .15s, opacity .15s; }
	.game :global(button:disabled) { cursor: not-allowed; opacity: .48; }
</style>
