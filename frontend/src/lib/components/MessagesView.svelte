<script lang="ts">
	import { tick } from 'svelte';
	import {
		ApiError,
		DM_PAGE_SIZE,
		fetchDmThread,
		fetchDmThreads,
		fetchPublicUser,
		markDmRead,
		recallDmMessage,
		sendDmMessage,
		type DmMessageOut,
		type DmThreadSummary,
		type UserPublic
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';
	import { notificationsStore } from '$lib/stores/notifications.svelte';
	import { realtime } from '$lib/stores/realtime.svelte';
	import {
		formatChatClock,
		formatChatDivider,
		formatExactTime,
		formatRelativeTime,
		parseServerDate
	} from '$lib/time';
	import UserAvatar from '$lib/components/UserAvatar.svelte';
	import KaomojiPicker from '$lib/components/KaomojiPicker.svelte';

	let { initialPeerId = null }: { initialPeerId?: number | null } = $props();

	let threads = $state<DmThreadSummary[]>([]);
	let activePeerId = $state<number | null>(null);
	let fetchedPeer = $state<UserPublic | null>(null);
	let messages = $state<DmMessageOut[]>([]);
	let draft = $state('');
	let searchQuery = $state('');
	let mobileShowChat = $state(false);
	let errorMsg = $state('');
	let scroller = $state<HTMLDivElement>();
	let composerEl = $state<HTMLTextAreaElement | null>(null);
	let loading = $state(false);
	let loadingOlder = $state(false);
	let hasOlder = $state(false);
	let sending = $state(false);
	let pageVisible = $state(typeof document === 'undefined' || !document.hidden);
	let generation = 0;
	let threadVersion = 0;
	const reading = new Set<number>();

	let filteredThreads = $derived.by(() => {
		const q = searchQuery.trim().toLowerCase();
		if (!q) return threads;
		return threads.filter(
			(t) =>
				t.other_name.toLowerCase().includes(q) ||
				t.last_message.content.toLowerCase().includes(q)
		);
	});

	let totalUnread = $derived(threads.reduce((sum, t) => sum + t.unread_count, 0));

	let activeThread = $derived(
		activePeerId ? (threads.find((t) => t.other_id === activePeerId) ?? null) : null
	);

	let activePeerInfo = $derived.by(() => {
		if (!activePeerId) return null;
		if (activeThread) {
			return {
				id: activeThread.other_id,
				name: activeThread.other_name,
				avatar: activeThread.other_avatar ?? null,
				title: activeThread.other_title ?? null,
				isSuperuser: activeThread.other_is_superuser,
				fallbackOnline: activeThread.other_online,
				fallbackLastSeen: activeThread.other_last_seen ?? null
			};
		}
		if (fetchedPeer && fetchedPeer.id === activePeerId) {
			return {
				id: fetchedPeer.id,
				name: fetchedPeer.username,
				avatar: fetchedPeer.avatar_url ?? null,
				title: fetchedPeer.title ?? null,
				isSuperuser: fetchedPeer.is_superuser,
				fallbackOnline: false,
				fallbackLastSeen: null
			};
		}
		return {
			id: activePeerId,
			name: `用户 #${activePeerId}`,
			avatar: null,
			title: null,
			isSuperuser: false,
			fallbackOnline: false,
			fallbackLastSeen: null
		};
	});

	function isPeerOnline(userId: number, fallback = false): boolean {
		if (realtime.status === 'connected') return realtime.isOnline(userId);
		return realtime.isOnline(userId) || fallback;
	}

	function peerLastSeen(userId: number, fallback: string | null = null): string | null {
		return realtime.lastSeen(userId) ?? fallback;
	}

	function shouldShowDivider(index: number): boolean {
		if (index === 0) return true;
		const prev = parseServerDate(messages[index - 1]?.created_at);
		const curr = parseServerDate(messages[index]?.created_at);
		if (!prev || !curr) return false;
		return curr.getTime() - prev.getTime() > 5 * 60_000;
	}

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

	function selectPeer(peerId: number) {
		activePeerId = peerId;
		mobileShowChat = true;
	}

	function append(msg: DmMessageOut, own = false) {
		if (messages.some((m) => m.id === msg.id)) return;
		const bottom =
			scroller && scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop < 72;
		messages = [...messages, msg];
		if (bottom || own) void tick().then(() => scroller?.scrollTo(0, scroller.scrollHeight));
	}

	$effect(() => {
		if (initialPeerId) {
			activePeerId = initialPeerId;
			mobileShowChat = true;
		}
	});

	// Load thread list when logged in
	$effect(() => {
		if (!auth.user) return;
		void refreshThreads();
		return () => {
			threadVersion++;
		};
	});

	// Fetch peer profile if starting a brand-new conversation not yet in thread list
	$effect(() => {
		const pid = activePeerId;
		if (!pid || threads.some((t) => t.other_id === pid)) {
			if (!pid) fetchedPeer = null;
			return;
		}
		let active = true;
		void fetchPublicUser(pid)
			.then((u) => {
				if (active && activePeerId === pid) fetchedPeer = u;
			})
			.catch(() => {});
		return () => {
			active = false;
		};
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
				const live = new Set(messages.map((m) => m.id));
				messages = [...list.filter((m) => !live.has(m.id)), ...messages];
				hasOlder = list.length === DM_PAGE_SIZE;
				await tick();
				if (current === generation && scroller) scroller.scrollTop = scroller.scrollHeight;
			})
			.catch((err) => {
				if (current === generation) errorMsg = err instanceof ApiError ? err.message : '加载消息失败';
			})
			.finally(() => {
				if (current === generation) loading = false;
			});
		return () => {
			generation++;
		};
	});

	// Subscribe to shared global realtime WebSocket events
	$effect(() => {
		const uid = auth.user?.id;
		if (!uid) return;
		return realtime.subscribe({
			onMessage(msg) {
				const peer = msg.sender_id === uid ? msg.receiver_id : msg.sender_id;
				if (peer === activePeerId) append(msg, msg.sender_id === uid);
				void refreshThreads();
			},
			onRecall(recalled) {
				messages = messages.map((m) => (m.id === recalled.id ? recalled : m));
				void refreshThreads();
			},
			onRead(ev) {
				if (ev.reader_id === activePeerId && ev.message_ids.length > 0) {
					const readSet = new Set(ev.message_ids);
					messages = messages.map((m) => (readSet.has(m.id) ? { ...m, is_read: true } : m));
				}
			}
		});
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

	// Mark incoming messages read only when actually visible in an active tab
	$effect(() => {
		const peer = activePeerId;
		const current = generation;
		if (!peer || !scroller || !pageVisible || loading || !messages.length) return;
		const observer = new IntersectionObserver((entries) => {
			if (current !== generation || document.hidden) return;
			const ids = entries
				.filter((e) => e.isIntersecting && e.intersectionRatio > 0)
				.map((e) => Number((e.target as HTMLElement).dataset.unread))
				.filter((id) => id && !reading.has(id));
			if (!ids.length) return;
			ids.forEach((id) => reading.add(id));
			void markDmRead(peer, ids)
				.then(() => {
					if (current === generation) {
						messages = messages.map((m) => (ids.includes(m.id) ? { ...m, is_read: true } : m));
					}
					void refreshThreads();
					void notificationsStore.refreshCounts(true);
				})
				.catch(() => {
					if (current === generation) errorMsg = '已读状态同步失败，请重新打开会话';
				})
				.finally(() => ids.forEach((id) => reading.delete(id)));
		});
		scroller.querySelectorAll('[data-unread]').forEach((el) => observer.observe(el));
		return () => observer.disconnect();
	});

	function insertKaomoji(text: string) {
		const el = composerEl;
		if (!el) {
			draft = `${draft}${text}`;
			return;
		}
		const start = el.selectionStart ?? draft.length;
		const end = el.selectionEnd ?? draft.length;
		draft = draft.slice(0, start) + text + draft.slice(end);
		const pos = start + text.length;
		void tick().then(() => {
			el.focus();
			el.setSelectionRange(pos, pos);
		});
	}

	function handleComposerInput() {
		if (activePeerId && draft.trim()) {
			realtime.sendTyping(activePeerId);
		}
	}

	function handleComposerKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
			event.preventDefault();
			void submitMessage();
		}
	}

	async function submitMessage() {
		if (!activePeerId || !draft.trim() || sending) return;
		errorMsg = '';
		const text = draft.trim();
		const current = generation;
		draft = '';
		sending = true;
		try {
			const sent = await sendDmMessage(activePeerId, text);
			if (current === generation) append(sent, true);
			void refreshThreads();
		} catch (err) {
			if (current !== generation) return;
			draft = text;
			errorMsg = err instanceof ApiError ? err.message : '发送失败';
		} finally {
			sending = false;
		}
	}

	async function handleRecall(id: number) {
		try {
			const updated = await recallDmMessage(id);
			messages = messages.map((m) => (m.id === id ? updated : m));
			void refreshThreads();
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '撤回失败';
		}
	}
</script>

<svelte:document onvisibilitychange={() => (pageVisible = !document.hidden)} />

{#if !auth.user}
	<div class="amine-surface mx-auto max-w-md p-10 text-center text-sm text-slate-500">
		请先 <a href="/login" class="font-bold text-[#F04E7C] hover:underline">登录</a> 后使用私信功能。
	</div>
{:else}
	<section class="grid gap-4 md:grid-cols-[296px_1fr]">
		<!-- Thread Sidebar -->
		<aside
			class="amine-surface flex flex-col overflow-hidden md:h-[640px] {mobileShowChat && activePeerId
				? 'hidden md:flex'
				: 'flex'}"
		>
			<div class="border-b border-slate-100 px-3.5 py-3">
				<div class="flex items-center justify-between gap-2">
					<div class="flex items-center gap-2">
						<h1 class="text-sm font-extrabold text-slate-900">私信会话</h1>
						{#if totalUnread > 0}
							<span class="rounded-full bg-[#F04E7C] px-2 py-0.5 text-[10px] font-bold text-white tabular-nums">
								{totalUnread}
							</span>
						{/if}
					</div>
					<span
						class="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-[11px] font-semibold {realtime.status === 'connected'
							? 'bg-emerald-50 text-emerald-700'
							: realtime.status === 'connecting'
								? 'bg-amber-50 text-amber-700'
								: 'bg-slate-100 text-slate-500'}"
					>
						<span
							class="h-2 w-2 rounded-full {realtime.status === 'connected'
								? 'bg-emerald-500'
								: realtime.status === 'connecting'
									? 'animate-pulse bg-amber-400'
									: 'bg-slate-400'}"
						></span>
						{realtime.status === 'connected'
							? '实时在线'
							: realtime.status === 'connecting'
								? '连接中'
								: '重连中'}
					</span>
				</div>

				{#if threads.length > 0}
					<div class="mt-2.5 flex items-center gap-1.5 rounded-xl border border-slate-200/80 bg-slate-50/80 px-2.5 py-1.5 focus-within:border-[#FF6B93] focus-within:bg-white">
						<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" class="h-3.5 w-3.5 shrink-0 text-slate-400">
							<circle cx="9" cy="9" r="6" />
							<path d="m14 14 4 4" stroke-linecap="round" />
						</svg>
						<input
							type="search"
							bind:value={searchQuery}
							placeholder="搜索联系人或消息..."
							class="w-full bg-transparent text-xs text-slate-700 outline-none placeholder:text-slate-400"
						/>
					</div>
				{/if}
			</div>

			<div class="flex-1 overflow-y-auto p-2">
				{#if threads.length === 0}
					<div class="px-3 py-12 text-center text-xs text-slate-400">
						暂无私信记录，去社员主页点「发私信」发起聊天吧～
					</div>
				{:else if filteredThreads.length === 0}
					<div class="px-3 py-8 text-center text-xs text-slate-400">没有匹配的会话</div>
				{:else}
					<div class="space-y-1">
						{#each filteredThreads as t (t.other_id)}
							<button
								type="button"
								onclick={() => selectPeer(t.other_id)}
								class="flex w-full cursor-pointer items-center gap-3 rounded-xl px-2.5 py-2.5 text-left transition {activePeerId === t.other_id
									? 'bg-[#FFF0F5] ring-1 ring-[#FF6B93]/25'
									: 'hover:bg-slate-50'}"
							>
								<div class="relative shrink-0">
									<UserAvatar src={t.other_avatar} name={t.other_name} size={38} />
									{#if isPeerOnline(t.other_id, t.other_online)}
										<span
											title="当前在线"
											class="absolute right-0 bottom-0 h-2.5 w-2.5 rounded-full bg-emerald-500 ring-2 ring-white"
										></span>
									{/if}
								</div>

								<div class="min-w-0 flex-1">
									<div class="flex items-center justify-between gap-2">
										<span
											class="truncate text-xs font-bold {activePeerId === t.other_id
												? 'text-[#be185d]'
												: 'text-slate-800'}"
										>
											{t.other_name}
										</span>
										<span class="shrink-0 text-[10px] text-slate-400">
											{formatRelativeTime(t.last_message.created_at)}
										</span>
									</div>

									<div class="mt-0.5 flex items-center justify-between gap-2">
										{#if realtime.isTyping(t.other_id)}
											<span class="truncate text-[11px] font-semibold text-[#F04E7C]">
												正在输入…
											</span>
										{:else}
											<p class="truncate text-[11px] text-slate-500">
												{t.last_message.sender_id === auth.user.id ? '我：' : ''}{t.last_message.content}
											</p>
										{/if}
										{#if t.unread_count > 0}
											<span class="shrink-0 rounded-full bg-[#F04E7C] px-1.5 py-0.2 text-[10px] font-bold text-white tabular-nums">
												{t.unread_count > 99 ? '99+' : t.unread_count}
											</span>
										{/if}
									</div>
								</div>
							</button>
						{/each}
					</div>
				{/if}
			</div>
		</aside>

		<!-- Chat Conversation Pane -->
		<div
			class="amine-surface flex min-h-[540px] flex-col md:h-[640px] {!mobileShowChat && activePeerId
				? 'hidden md:flex'
				: 'flex'}"
		>
			{#if errorMsg}
				<div class="border-b border-rose-200 bg-rose-50 px-4 py-2 text-xs text-rose-700">
					{errorMsg}
				</div>
			{/if}

			{#if !activePeerId || !activePeerInfo}
				<div class="flex flex-1 flex-col items-center justify-center gap-2 p-8 text-center">
					<span class="flex h-12 w-12 items-center justify-center rounded-2xl bg-[#FFF0F5] text-2xl">
						💬
					</span>
					<p class="text-sm font-bold text-slate-700">选择一个会话开始聊天</p>
					<p class="text-xs text-slate-400">
						或前往任意社员个人主页点击「发私信」，支持实时收发、输入提示与已读回执。
					</p>
				</div>
			{:else}
				<!-- Peer Header -->
				<div class="flex items-center justify-between gap-3 rounded-t-[20px] border-b border-slate-100 bg-slate-50/60 px-4 py-3">
					<div class="flex min-w-0 items-center gap-3">
						<button
							type="button"
							onclick={() => (mobileShowChat = false)}
							class="inline-flex h-8 w-8 shrink-0 cursor-pointer items-center justify-center rounded-xl border border-slate-200 bg-white text-xs font-bold text-slate-600 md:hidden"
							aria-label="返回会话列表"
						>
							←
						</button>
						<a href="/user/{activePeerInfo.id}" class="relative shrink-0">
							<UserAvatar src={activePeerInfo.avatar} name={activePeerInfo.name} size={36} />
							{#if isPeerOnline(activePeerInfo.id, activePeerInfo.fallbackOnline)}
								<span class="absolute right-0 bottom-0 h-2.5 w-2.5 rounded-full bg-emerald-500 ring-2 ring-white"></span>
							{/if}
						</a>
						<div class="min-w-0">
							<div class="flex flex-wrap items-center gap-1.5">
								<a
									href="/user/{activePeerInfo.id}"
									class="truncate text-sm font-extrabold text-slate-800 hover:text-[#F04E7C]"
								>
									{activePeerInfo.name}
								</a>
								{#if activePeerInfo.isSuperuser}
									<span class="rounded bg-[#FFF0F5] px-1.5 py-0.2 text-[10px] font-bold text-[#F04E7C]">
										管理员
									</span>
								{:else if activePeerInfo.title}
									<span class="rounded bg-indigo-50 px-1.5 py-0.2 text-[10px] font-semibold text-indigo-600">
										{activePeerInfo.title}
									</span>
								{/if}
							</div>
							<div class="mt-0.5 text-[11px]">
								{#if realtime.isTyping(activePeerInfo.id)}
									<span class="font-semibold text-[#F04E7C]">对方正在输入…</span>
								{:else if isPeerOnline(activePeerInfo.id, activePeerInfo.fallbackOnline)}
									<span class="inline-flex items-center gap-1 font-medium text-emerald-600">
										<span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
										<span>当前在线</span>
									</span>
								{:else if peerLastSeen(activePeerInfo.id, activePeerInfo.fallbackLastSeen)}
									<span class="text-slate-400">
										离线 · 最近在线 {formatRelativeTime(peerLastSeen(activePeerInfo.id, activePeerInfo.fallbackLastSeen))}
									</span>
								{:else}
									<span class="text-slate-400">当前离线</span>
								{/if}
							</div>
						</div>
					</div>

					<a
						href="/user/{activePeerInfo.id}"
						class="shrink-0 rounded-xl border border-slate-200 bg-white px-3 py-1.5 text-xs font-semibold text-slate-600 transition hover:border-[#FF6B93]/40 hover:bg-[#FFF0F5] hover:text-[#F04E7C]"
					>
						查看主页
					</a>
				</div>

				<!-- Message History -->
				<div
					bind:this={scroller}
					class="flex-1 space-y-3 overflow-y-auto bg-slate-50/35 p-4 [overflow-anchor:none]"
				>
					{#if loading}
						<p class="py-10 text-center text-xs text-slate-400">正在加载聊天记录…</p>
					{:else}
						{#if hasOlder}
							<button
								type="button"
								disabled={loadingOlder}
								onclick={loadOlder}
								class="mx-auto block cursor-pointer rounded-full bg-white px-3.5 py-1 text-xs font-semibold text-[#F04E7C] ring-1 ring-slate-200 transition hover:bg-[#FFF0F5] disabled:opacity-50"
							>
								{loadingOlder ? '加载中…' : '加载更早的消息'}
							</button>
						{/if}

						{#if messages.length === 0}
							<div class="py-12 text-center text-xs text-slate-400">
								还没有聊天记录，发第一条消息打个招呼吧 (｡･ω･｡)
							</div>
						{/if}

						{#each messages as msg, idx (msg.id)}
							{#if shouldShowDivider(idx)}
								<div class="py-1 text-center">
									<span class="rounded-full bg-slate-200/70 px-2.5 py-0.5 text-[10px] font-medium text-slate-500">
										{formatChatDivider(msg.created_at)}
									</span>
								</div>
							{/if}

							<div
								data-unread={!msg.is_read && msg.receiver_id === auth.user.id ? msg.id : undefined}
								class="group flex items-end gap-2 {msg.sender_id === auth.user.id
									? 'justify-end'
									: 'justify-start'}"
							>
								{#if msg.sender_id !== auth.user.id}
									<UserAvatar
										src={activePeerInfo.avatar}
										name={activePeerInfo.name}
										size={28}
										className="mb-4"
									/>
								{/if}

								<div
									class="flex max-w-[76%] flex-col {msg.sender_id === auth.user.id
										? 'items-end'
										: 'items-start'}"
								>
									<div
										class="rounded-2xl px-3.5 py-2 text-sm leading-relaxed {msg.sender_id === auth.user.id
											? 'rounded-br-md bg-gradient-to-br from-[#FF7399] to-[#F04E7C] text-white shadow-xs'
											: 'rounded-bl-md border border-slate-200/80 bg-white text-slate-800 shadow-2xs'} {msg.recalled
											? 'italic opacity-65'
											: ''}"
									>
										<p class="whitespace-pre-wrap break-words">{msg.content}</p>
									</div>

									<div class="mt-1 flex items-center gap-2 px-1 text-[10px] text-slate-400">
										<span title={formatExactTime(msg.created_at)}>
											{formatChatClock(msg.created_at)}
										</span>
										{#if msg.sender_id === auth.user.id && !msg.recalled}
											<span class={msg.is_read ? 'text-emerald-600' : 'text-slate-400'}>
												{msg.is_read ? '已读' : '未读'}
											</span>
											<button
												type="button"
												onclick={() => handleRecall(msg.id)}
												class="cursor-pointer opacity-0 transition group-hover:opacity-100 hover:text-rose-500 focus:opacity-100"
											>
												撤回
											</button>
										{/if}
									</div>
								</div>
							</div>
						{/each}
					{/if}
				</div>

				<!-- Composer -->
				<form
					onsubmit={(e) => {
						e.preventDefault();
						void submitMessage();
					}}
					class="rounded-b-[20px] border-t border-slate-100 bg-white p-3"
				>
					<div class="mb-2 flex items-center justify-between">
						<KaomojiPicker placement="top" onSelect={insertKaomoji} />
						<span class="text-[11px] text-slate-400">
							{#if draft.length > 1500}
								<span class="font-semibold text-amber-600">{draft.length} / 2000</span>
							{:else}
								Enter 发送 · Shift+Enter 换行
							{/if}
						</span>
					</div>
					<div class="flex items-end gap-2">
						<textarea
							bind:this={composerEl}
							id="dm-draft"
							name="message"
							bind:value={draft}
							oninput={handleComposerInput}
							onkeydown={handleComposerKeydown}
							rows={2}
							maxlength={2000}
							placeholder="发一条私信给 {activePeerInfo.name}..."
							class="amine-input max-h-32 flex-1 resize-none rounded-2xl px-3.5 py-2 text-sm leading-relaxed"
						></textarea>
						<button
							type="submit"
							disabled={sending || !draft.trim()}
							class="amine-btn-primary shrink-0 cursor-pointer rounded-xl px-4 py-2.5 text-xs font-bold disabled:opacity-50"
						>
							{sending ? '发送中' : '发送'}
						</button>
					</div>
				</form>
			{/if}
		</div>
	</section>
{/if}
