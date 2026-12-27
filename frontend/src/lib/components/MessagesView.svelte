<script lang="ts">
	import { tick } from 'svelte';
	import {
		ApiError,
		DM_PAGE_SIZE,
		fetchDmThread,
		fetchDmThreads,
		markDmRead,
		issueDmWsTicket,
		recallDmMessage,
		sendDmMessage,
		type DmMessageOut,
		type DmThreadSummary
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';
	import { notificationsStore } from '$lib/stores/notifications.svelte';

	let { initialPeerId = null }: { initialPeerId?: number | null } = $props();

	let threads = $state<DmThreadSummary[]>([]);
	let activePeerId = $state<number | null>(null);
	let messages = $state<DmMessageOut[]>([]);
	let draft = $state('');
	let wsStatus = $state<'disconnected' | 'connecting' | 'connected'>('disconnected');
	let errorMsg = $state('');
	let scroller = $state<HTMLDivElement>();
	let loading = $state(false);
	let loadingOlder = $state(false);
	let hasOlder = $state(false);
	let pageVisible = $state(typeof document === 'undefined' || !document.hidden);
	let generation = 0;
	let threadVersion = 0;
	const reading = new Set<number>();

	async function refreshThreads() {
		const version = ++threadVersion;
		try {
			const list = await fetchDmThreads();
			if (version !== threadVersion) return;
			threads = list;
			if (!activePeerId && list.length) activePeerId = list[0].other_id;
		} catch {
			if (version === threadVersion) errorMsg = '会话列表加载失败，请稍后重试';
		}
	}

	function append(msg: DmMessageOut, own = false) {
		if (messages.some((m) => m.id === msg.id)) return;
		const bottom = scroller && scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop < 60;
		messages = [...messages, msg];
		if (bottom || own) void tick().then(() => scroller?.scrollTo(0, scroller.scrollHeight));
	}

	$effect(() => {
		if (initialPeerId) {
			activePeerId = initialPeerId;
		}
	});

	// Load thread list when logged in
	$effect(() => {
		if (!auth.user) return;
		void refreshThreads();
		return () => { threadVersion++; };
	});

	// Load active conversation history
	$effect(() => {
		const current = ++generation;
		messages = [];
		hasOlder = loadingOlder = false;
		draft = errorMsg = '';
		if (!auth.user || !activePeerId) return;
		const peer = activePeerId;
		loading = true;
		void fetchDmThread(peer)
			.then(async (list) => {
				if (current !== generation) return;
				// Keep live messages received while the request was in flight.
				const live = new Set(messages.map((m) => m.id));
				messages = [...list.filter((m) => !live.has(m.id)), ...messages];
				hasOlder = list.length === DM_PAGE_SIZE;
				await tick();
				if (current === generation && scroller) scroller.scrollTop = scroller.scrollHeight;
			})
			.catch((err) => {
				if (current === generation) errorMsg = err instanceof ApiError ? err.message : '加载消息失败';
			})
			.finally(() => { if (current === generation) loading = false; });
		return () => { generation++; };
	});

	async function loadOlder() {
		if (!activePeerId || !messages.length || !scroller || loadingOlder) return;
		const current = generation;
		loadingOlder = true;
		errorMsg = '';
		try {
			const older = await fetchDmThread(activePeerId, messages[0].id);
			if (current !== generation) return;
			const distance = scroller.scrollHeight - scroller.scrollTop;
			messages = [...older, ...messages];
			hasOlder = older.length === DM_PAGE_SIZE;
			await tick();
			if (current === generation && scroller) scroller.scrollTop = scroller.scrollHeight - distance;
		} catch {
			if (current === generation) errorMsg = '历史消息加载失败，请重试';
		} finally {
			if (current === generation) loadingOlder = false;
		}
	}

	// A history fetch or a hidden tab must never mark unseen messages as read.
	$effect(() => {
		const peer = activePeerId;
		const current = generation;
		if (!peer || !scroller || !pageVisible || loading || !messages.length) return;
		const observer = new IntersectionObserver((entries) => {
			if (current !== generation || document.hidden) return;
			const ids = entries.filter((e) => e.isIntersecting && e.intersectionRatio > 0)
				.map((e) => Number((e.target as HTMLElement).dataset.unread))
				.filter((id) => id && !reading.has(id));
			if (!ids.length) return;
			ids.forEach((id) => reading.add(id));
			void markDmRead(peer, ids).then(() => {
				if (current === generation) {
					messages = messages.map((m) => ids.includes(m.id) ? { ...m, is_read: true } : m);
				}
				void refreshThreads();
				void notificationsStore.refreshCounts(true);
			}).catch(() => {
				if (current === generation) errorMsg = '已读状态同步失败，请重新打开会话';
			}).finally(() => ids.forEach((id) => reading.delete(id)));
		});
		scroller.querySelectorAll('[data-unread]').forEach((el) => observer.observe(el));
		return () => observer.disconnect();
	});

	// Realtime WebSocket connection via 60s single-use ticket (zero JWT in URL)
	$effect(() => {
		if (!auth.user || typeof window === 'undefined') return;
		const uid = auth.user.id;
		let disposed = false;
		let socket: WebSocket | null = null;
		let pingTimer: ReturnType<typeof setInterval> | null = null;
		let reconnectTimer: ReturnType<typeof setTimeout> | null = null;

		const connect = async () => {
			if (disposed) return;
			wsStatus = 'connecting';
			try {
				const { ticket } = await issueDmWsTicket();
				if (disposed) return;
				const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
				const wsUrl = `${proto}//${window.location.host}/api/v1/dm/ws/${uid}?ticket=${encodeURIComponent(ticket)}`;
				socket = new WebSocket(wsUrl);

				socket.onopen = () => {
					wsStatus = 'connected';
					pingTimer = setInterval(() => {
						if (socket?.readyState === WebSocket.OPEN) {
							socket.send(JSON.stringify({ event: 'ping' }));
						}
					}, 25000);
				};

				socket.onmessage = (ev) => {
					try {
						const parsed = JSON.parse(String(ev.data)) as {
							event?: string;
							data?: DmMessageOut;
						};
						if (parsed.event === 'new_message' && parsed.data) {
							const msg = parsed.data;
							const peer = msg.sender_id === uid ? msg.receiver_id : msg.sender_id;
							if (peer === activePeerId) append(msg, msg.sender_id === uid);
							void refreshThreads();
				void notificationsStore.refreshCounts(true);
						} else if (parsed.event === 'message_recalled' && parsed.data) {
							const recalled = parsed.data;
							messages = messages.map((m) => (m.id === recalled.id ? recalled : m));
						}
					} catch {
						// ignore malformed frames
					}
				};

				socket.onclose = () => {
					wsStatus = 'disconnected';
					if (pingTimer) clearInterval(pingTimer);
					if (!disposed) {
						reconnectTimer = setTimeout(() => void connect(), 3000);
					}
				};
			} catch {
				wsStatus = 'disconnected';
				if (!disposed) {
					reconnectTimer = setTimeout(() => void connect(), 5000);
				}
			}
		};

		void connect();

		return () => {
			disposed = true;
			if (pingTimer) clearInterval(pingTimer);
			if (reconnectTimer) clearTimeout(reconnectTimer);
			socket?.close();
		};
	});

	async function handleSend(event: SubmitEvent) {
		event.preventDefault();
		if (!activePeerId || !draft.trim()) return;
		errorMsg = '';
		const text = draft.trim();
		const current = generation;
		draft = '';
		try {
			const sent = await sendDmMessage(activePeerId, text);
			if (current === generation) append(sent, true);
			void refreshThreads();
		} catch (err) {
			if (current !== generation) return;
			draft = text;
			errorMsg = err instanceof ApiError ? err.message : '发送失败';
		}
	}

	async function handleRecall(id: number) {
		try {
			const updated = await recallDmMessage(id);
			messages = messages.map((m) => (m.id === id ? updated : m));
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '撤回失败';
		}
	}
</script>

<svelte:document onvisibilitychange={() => (pageVisible = !document.hidden)} />

{#if !auth.user}
	<div class="amine-surface p-8 text-center text-sm text-slate-500">
		请先 <a href="/login" class="font-bold text-[#F04E7C] hover:underline">登录</a> 后使用私信功能。
	</div>
{:else}
	<section class="grid gap-4 md:grid-cols-[260px_1fr]">
		<aside class="amine-surface space-y-2 p-3">
			<div class="flex items-center justify-between px-2 py-1">
				<h1 class="text-sm font-bold text-slate-900">私信会话</h1>
				<span
					class="inline-flex items-center gap-1 text-[11px] {wsStatus === 'connected'
						? 'text-emerald-600'
						: 'text-slate-400'}"
				>
					<span
						class="h-2 w-2 rounded-full {wsStatus === 'connected'
							? 'bg-emerald-500'
							: 'bg-slate-300'}"
					></span>
					{wsStatus === 'connected' ? '实时在线' : '重连中'}
				</span>
			</div>

			{#if threads.length === 0}
				<p class="px-2 py-6 text-center text-xs text-slate-400">暂无私信记录</p>
			{:else}
				<div class="space-y-1">
					{#each threads as t (t.other_id)}
						<button
							type="button"
							onclick={() => (activePeerId = t.other_id)}
							class="w-full cursor-pointer rounded-xl px-3 py-2.5 text-left transition {activePeerId === t.other_id
								? 'bg-[#FFF0F5] text-[#be185d] ring-1 ring-[#FF6B93]/25'
								: 'hover:bg-slate-50'}"
						>
							<div class="flex items-center justify-between text-xs font-bold">
								<span class="truncate">{t.other_name}</span>
								{#if t.unread_count > 0}
									<span class="rounded-full bg-[#F04E7C] px-1.5 py-0.5 text-[10px] text-white">
										{t.unread_count}
									</span>
								{/if}
							</div>
							<p class="mt-0.5 truncate text-[11px] text-slate-500">{t.last_message.content}</p>
						</button>
					{/each}
				</div>
			{/if}
		</aside>

		<div class="amine-surface flex min-h-[460px] flex-col">
			{#if errorMsg}
				<div class="border-b border-rose-200 bg-rose-50 px-4 py-2 text-xs text-rose-700">
					{errorMsg}
				</div>
			{/if}

			{#if !activePeerId}
				<div class="flex flex-1 items-center justify-center text-sm text-slate-400">
					选择一个会话开始聊天，或从用户主页点击「发私信」。
				</div>
			{:else}
				<div bind:this={scroller} class="max-h-[60vh] flex-1 space-y-3 overflow-y-auto p-4 [overflow-anchor:none]">
					{#if loading}
						<p class="text-center text-xs text-slate-400">正在加载…</p>
					{:else if hasOlder}
						<button type="button" disabled={loadingOlder} onclick={loadOlder}
							class="mx-auto block cursor-pointer text-xs text-pink-600 disabled:opacity-50">
							{loadingOlder ? '加载中…' : '加载更早的消息'}
						</button>
					{/if}
					{#each messages as msg (msg.id)}
						<div data-unread={!msg.is_read && msg.receiver_id === auth.user.id ? msg.id : undefined}
							class="flex flex-col {msg.sender_id === auth.user.id ? 'items-end' : 'items-start'}">
							<div
								class="max-w-[78%] rounded-2xl px-3.5 py-2 text-sm {msg.sender_id === auth.user.id
									? 'bg-gradient-to-br from-[#FF7399] to-[#F04E7C] text-white shadow-xs'
									: 'bg-slate-100 text-slate-800'} {msg.recalled ? 'italic opacity-65' : ''}"
							>
								<p class="whitespace-pre-wrap break-words">{msg.content}</p>
							</div>
							{#if msg.sender_id === auth.user.id && !msg.recalled}
								<button
									type="button"
									onclick={() => handleRecall(msg.id)}
									class="mt-0.5 cursor-pointer text-[11px] text-slate-400 hover:text-rose-500"
								>
									撤回
								</button>
							{/if}
						</div>
					{/each}
				</div>

				<form onsubmit={handleSend} class="flex gap-2 border-t border-slate-100 p-3">
					<input
						id="dm-draft"
						name="message"
						bind:value={draft}
						maxlength={2000}
						placeholder="输入消息，回车发送..."
						class="amine-input flex-1 rounded-xl px-3.5 py-2 text-sm"
					/>
					<button
						type="submit"
						disabled={!draft.trim()}
						class="amine-btn-primary cursor-pointer rounded-xl px-4 py-2 text-xs font-bold disabled:opacity-50"
					>
						发送
					</button>
				</form>
			{/if}
		</div>
	</section>
{/if}
