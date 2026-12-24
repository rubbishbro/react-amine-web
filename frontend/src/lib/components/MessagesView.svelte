<script lang="ts">
	import {
		ApiError,
		fetchDmThread,
		fetchDmThreads,
		issueDmWsTicket,
		recallDmMessage,
		sendDmMessage,
		type DmMessageOut,
		type DmThreadSummary
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';

	let { initialPeerId = null }: { initialPeerId?: number | null } = $props();

	let threads = $state<DmThreadSummary[]>([]);
	let activePeerId = $state<number | null>(null);
	let messages = $state<DmMessageOut[]>([]);
	let draft = $state('');
	let wsStatus = $state<'disconnected' | 'connecting' | 'connected'>('disconnected');
	let errorMsg = $state('');

	$effect(() => {
		if (initialPeerId) {
			activePeerId = initialPeerId;
		}
	});

	// Load thread list when logged in
	$effect(() => {
		if (!auth.user) return;
		void fetchDmThreads()
			.then((list) => {
				threads = list;
				if (!activePeerId && list.length > 0) {
					activePeerId = list[0].other_id;
				}
			})
			.catch(() => {});
	});

	// Load active conversation history
	$effect(() => {
		if (!auth.user || !activePeerId) return;
		const peer = activePeerId;
		errorMsg = '';
		void fetchDmThread(peer)
			.then((list) => {
				messages = list;
				threads = threads.map((t) => (t.other_id === peer ? { ...t, unread_count: 0 } : t));
			})
			.catch((err) => {
				errorMsg = err instanceof ApiError ? err.message : '加载消息失败';
			});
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
							if (peer === activePeerId && !messages.some((m) => m.id === msg.id)) {
								messages = [...messages, msg];
							}
							void fetchDmThreads().then((list) => (threads = list)).catch(() => {});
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
		draft = '';
		try {
			const sent = await sendDmMessage(activePeerId, text);
			if (!messages.some((m) => m.id === sent.id)) {
				messages = [...messages, sent];
			}
		} catch (err) {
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

{#if !auth.user}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
		请先 <a href="/login" class="font-medium text-pink-600 hover:underline">登录</a> 后使用私信功能。
	</div>
{:else}
	<section class="grid gap-4 md:grid-cols-[260px_1fr]">
		<aside class="rounded-2xl border border-slate-200/80 bg-white p-3 space-y-2">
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
								? 'bg-pink-50 text-pink-900'
								: 'hover:bg-slate-50'}"
						>
							<div class="flex items-center justify-between text-xs font-semibold">
								<span class="truncate">{t.other_name}</span>
								{#if t.unread_count > 0}
									<span class="rounded-full bg-pink-600 px-1.5 py-0.5 text-[10px] text-white">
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

		<div class="flex min-h-[460px] flex-col rounded-2xl border border-slate-200/80 bg-white">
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
				<div class="flex-1 space-y-3 overflow-y-auto p-4">
					{#each messages as msg (msg.id)}
						<div class="flex flex-col {msg.sender_id === auth.user.id ? 'items-end' : 'items-start'}">
							<div
								class="max-w-[78%] rounded-2xl px-3.5 py-2 text-sm {msg.sender_id === auth.user.id
									? 'bg-pink-600 text-white'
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
						bind:value={draft}
						maxlength={2000}
						placeholder="输入消息，回车发送..."
						class="flex-1 rounded-xl border border-slate-200 px-3.5 py-2 text-sm outline-none focus:border-pink-500"
					/>
					<button
						type="submit"
						disabled={!draft.trim()}
						class="cursor-pointer rounded-xl bg-pink-600 px-4 py-2 text-xs font-semibold text-white hover:bg-pink-700 disabled:opacity-50"
					>
						发送
					</button>
				</form>
			{/if}
		</div>
	</section>
{/if}
