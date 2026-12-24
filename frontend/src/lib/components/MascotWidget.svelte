<script lang="ts">
	import { onDestroy, onMount, tick } from 'svelte';
	import { fly, fade } from 'svelte/transition';
	import { ApiError, chatWithMascot, fetchMascotInfo, type MascotTurn } from '$lib/api/client';
	import {
		getCharacterMeta,
		MOOD_LABEL,
		normalizeMood,
		TOUHOU_CHARACTERS,
		type MascotMood,
		type TouhouCharacterId
	} from '$lib/live2d/characters';
	import type { Live2DStageController } from '$lib/live2d/engine';

	const STORAGE_CHAR_KEY = 'amine_live2d_char';
	const STORAGE_HIDDEN_KEY = 'amine_live2d_hidden';

	const QUICK_PROMPTS = [
		{ label: '摸摸头', text: '摸头，你好可爱' },
		{ label: '本季新番', text: '推荐我去看看本季新番吧' },
		{ label: '怎么发帖', text: '社区怎么发帖呀？' },
		{ label: '说晚安', text: '有点困了，晚安' }
	];

	let characterId = $state<TouhouCharacterId>('reimu');
	let stageVisible = $state(false);
	let chatOpen = $state(false);
	let loadingModel = $state(false);
	let modelReady = $state(false);
	let loadMs = $state<number | null>(null);
	let loadError = $state('');

	let currentMood = $state<MascotMood>('normal');
	let speechBubble = $state('');
	let bubbleTimer: ReturnType<typeof setTimeout> | null = null;

	let messages = $state<MascotTurn[]>([
		{ role: 'assistant', content: getCharacterMeta('reimu').greeting }
	]);
	let input = $state('');
	let sending = $state(false);
	let configured = $state(false);
	let mascotName = $state('');
	let infoRevision = 0;

	async function refreshInfo() {
		const revision = ++infoRevision;
		try {
			const info = await fetchMascotInfo();
			if (revision !== infoRevision) return;
			configured = info.configured;
			mascotName = info.name;
		} catch {
			if (revision === infoRevision) configured = false;
		}
	}

	onMount(() => {
		window.addEventListener('mascotsettingschange', refreshInfo);
		return () => window.removeEventListener('mascotsettingschange', refreshInfo);
	});

	$effect(() => {
		if (chatOpen) void refreshInfo();
	});

	let canvasEl = $state<HTMLCanvasElement | null>(null);
	let chatListEl = $state<HTMLDivElement | null>(null);
	let controller: Live2DStageController | null = null;
	let mountPromise: Promise<void> | null = null;

	let activeChar = $derived(getCharacterMeta(characterId));

	function showBubble(text: string, durationMs = 3800) {
		speechBubble = text;
		if (bubbleTimer) clearTimeout(bubbleTimer);
		bubbleTimer = setTimeout(() => {
			speechBubble = '';
		}, durationMs);
	}

	async function scrollChatBottom() {
		await tick();
		if (chatListEl) {
			chatListEl.scrollTop = chatListEl.scrollHeight;
		}
	}

	async function ensureStageMounted(targetId: TouhouCharacterId = characterId) {
		if (!stageVisible) {
			stageVisible = true;
			await tick();
		}
		if (!canvasEl) return;

		if (controller) {
			loadingModel = true;
			loadError = '';
			try {
				const meta = getCharacterMeta(targetId);
				const res = await controller.loadCharacter(meta.modelUrl);
				loadMs = res.loadMs;
				modelReady = true;
				currentMood = 'happy';
			} catch (err) {
				loadError = err instanceof Error ? err.message : '模型加载失败';
			} finally {
				loadingModel = false;
			}
			return;
		}

		if (mountPromise) {
			await mountPromise;
			return;
		}

		mountPromise = (async () => {
			loadingModel = true;
			loadError = '';
			const startTotal = performance.now();
			try {
				// Dynamic import keeps PixiJS + Live2D completely out of the initial entry bundle!
				const { createLive2DStage } = await import('$lib/live2d/engine');
				if (!canvasEl) return;

				const meta = getCharacterMeta(targetId);
				controller = await createLive2DStage({
					canvas: canvasEl,
					width: 216,
					height: 244,
					initialModelUrl: meta.modelUrl,
					onHit: (area) => {
						const active = getCharacterMeta(characterId);
						const pool = area === 'Head' ? active.headTapLines : active.bodyTapLines;
						const pick = pool[Math.floor(Math.random() * pool.length)];
						if (pick) {
							currentMood = pick.mood;
							controller?.performReaction(
								pick.mood,
								area === 'Head' ? 'Tap_Head' : 'Tap_Body',
								Math.min(3200, Math.max(1100, pick.text.length * 75))
							);
							showBubble(pick.text);
						}
					}
				});

				await controller.loadCharacter(meta.modelUrl);
				loadMs = Math.round(performance.now() - startTotal);
				modelReady = true;
				currentMood = 'happy';
				showBubble(meta.greeting, 4200);
			} catch (err) {
				loadError = err instanceof Error ? err.message : 'Live2D 初始化失败';
			} finally {
				loadingModel = false;
				mountPromise = null;
			}
		})();

		await mountPromise;
	}

	async function switchCharacter(nextId: TouhouCharacterId) {
		if (nextId === characterId && modelReady) return;
		characterId = nextId;
		try {
			localStorage.setItem(STORAGE_CHAR_KEY, nextId);
		} catch {
			// ignore storage errors
		}
		const meta = getCharacterMeta(nextId);
		messages = [{ role: 'assistant', content: meta.greeting }];
		currentMood = 'happy';
		if (stageVisible) {
			await ensureStageMounted(nextId);
			showBubble(meta.greeting, 3600);
		}
	}

	function hideStage() {
		stageVisible = false;
		chatOpen = false;
		speechBubble = '';
		modelReady = false;
		if (controller) {
			controller.destroy();
			controller = null;
		}
		try {
			localStorage.setItem(STORAGE_HIDDEN_KEY, '1');
		} catch {
			// ignore
		}
	}

	async function wakeStage(openChat = false) {
		try {
			localStorage.removeItem(STORAGE_HIDDEN_KEY);
		} catch {
			// ignore
		}
		if (openChat) chatOpen = true;
		await ensureStageMounted(characterId);
	}

	async function sendText(rawText: string) {
		const text = rawText.trim();
		if (!text || sending || !configured) return;

		const history = messages.slice(-8);
		messages = [...messages, { role: 'user', content: text }];
		input = '';
		sending = true;
		await scrollChatBottom();

		// Subtle attentive reaction while waiting
		controller?.setExpression('normal');
		controller?.playMotion('Tap');

		try {
			const res = await chatWithMascot(text, history, characterId);
			const mood = normalizeMood(res.mood);
			currentMood = mood;
			messages = [...messages, { role: 'assistant', content: res.reply }];
			await scrollChatBottom();

			const speakMs = Math.min(4800, Math.max(1200, res.reply.length * 70));
			controller?.performReaction(mood, res.motion || 'Tap_Head', speakMs);
			if (!chatOpen) {
				showBubble(res.reply, 4500);
			}
		} catch (err) {
			if (err instanceof ApiError && err.status === 503) void refreshInfo();
			const detail = err instanceof ApiError ? err.message : '看板娘暂时走神啦，稍后再试试～';
			messages = [...messages, { role: 'assistant', content: detail }];
			currentMood = 'sad';
			controller?.performReaction('sad', 'Tap_Body', 1600);
			await scrollChatBottom();
		} finally {
			sending = false;
		}
	}

	async function handleSend(event: SubmitEvent) {
		event.preventDefault();
		await sendText(input);
	}

	onMount(() => {
		try {
			const saved = localStorage.getItem(STORAGE_CHAR_KEY) as TouhouCharacterId | null;
			if (saved && TOUHOU_CHARACTERS.some((c) => c.id === saved)) {
				characterId = saved;
				messages = [{ role: 'assistant', content: getCharacterMeta(saved).greeting }];
			}
		} catch {
			// ignore
		}

		const isDesktop = window.innerWidth >= 1024;
		let hiddenPref = false;
		try {
			hiddenPref = localStorage.getItem(STORAGE_HIDDEN_KEY) === '1';
		} catch {
			// ignore
		}

		// Desktop auto-loads after browser idle so first paint stays instant; mobile stays a compact button
		if (isDesktop && !hiddenPref) {
			const schedule = () => {
				void ensureStageMounted(characterId);
			};
			if ('requestIdleCallback' in window) {
				const id = window.requestIdleCallback(schedule, { timeout: 1400 });
				return () => window.cancelIdleCallback(id);
			} else {
				const timer = setTimeout(schedule, 900);
				return () => clearTimeout(timer);
			}
		}
	});

	onDestroy(() => {
		if (bubbleTimer) clearTimeout(bubbleTimer);
		if (controller) {
			controller.destroy();
			controller = null;
		}
	});
</script>

<div class="vt-mascot pointer-events-none fixed right-3 bottom-3 z-40 flex flex-col items-end gap-1.5 sm:right-4 sm:bottom-4 sm:flex-row sm:items-end sm:gap-2">
	<!-- Chat Drawer (docked snugly to the LEFT of Live2D on desktop, stacked tightly on mobile) -->
	{#if chatOpen}
		<div
			transition:fly={{ x: 14, y: 8, duration: 180 }}
			class="pointer-events-auto flex h-[384px] w-[312px] max-w-[calc(100vw-1.5rem)] flex-col overflow-hidden rounded-2xl border border-pink-100 bg-white/95 shadow-2xl backdrop-blur-md sm:mb-1"
		>
			<!-- Drawer Header -->
			<div class="bg-gradient-to-r from-[#FF6B93] via-[#8B7CF6] to-[#38BDF8] px-3.5 py-2.5 text-white">
				<div class="flex items-center justify-between gap-2">
					<div class="flex items-center gap-2">
						<span class="inline-flex h-6 w-6 items-center justify-center rounded-full bg-white/20 text-xs font-bold">
							✦
						</span>
						<div class="leading-tight">
							<div class="flex items-center gap-1.5 text-xs font-extrabold">
								<span class="max-w-40 truncate">{mascotName ? mascotName + ' · ' : ''}{activeChar.name}</span>
								<span class="rounded-full bg-white/22 px-1.5 py-0.2 text-[10px] font-semibold">
									{MOOD_LABEL[currentMood]}
								</span>
							</div>
							<div class="text-[10px] text-white/85">
								{activeChar.title}{loadMs !== null ? ` · ${loadMs}ms` : ''}
							</div>
						</div>
					</div>
					<button
						type="button"
						onclick={() => (chatOpen = false)}
						class="cursor-pointer rounded-lg px-2 py-0.5 text-xs text-white/90 transition hover:bg-white/20 hover:text-white"
					>
						收起
					</button>
				</div>

				<!-- Character Switcher inside Drawer -->
				<div class="mt-2 flex items-center gap-1">
					{#each TOUHOU_CHARACTERS as ch (ch.id)}
						<button
							type="button"
							onclick={() => switchCharacter(ch.id)}
							class="flex-1 cursor-pointer rounded-lg py-1 text-[11px] font-bold transition {characterId === ch.id
								? 'bg-white text-[#F04E7C] shadow-xs'
								: 'bg-white/15 text-white/90 hover:bg-white/25'}"
						>
							{ch.shortName}
						</button>
					{/each}
				</div>
			</div>

			<!-- Messages -->
			<div bind:this={chatListEl} class="flex-1 space-y-2.5 overflow-y-auto p-3 text-xs">
				{#each messages as msg, i (i)}
					<div class="flex {msg.role === 'user' ? 'justify-end' : 'justify-start'}">
						<div
							class="max-w-[85%] rounded-2xl px-3 py-2 leading-relaxed {msg.role === 'user'
								? 'bg-gradient-to-br from-[#FF6B93] to-[#F04E7C] text-white shadow-xs'
								: 'bg-slate-100 text-slate-700'}"
						>
							{msg.content}
						</div>
					</div>
				{/each}
				{#if sending}
					<div class="flex justify-start">
						<div class="rounded-2xl bg-slate-100 px-3 py-1.5 text-[11px] text-slate-400">
							{activeChar.shortName}正在思考...
						</div>
					</div>
				{/if}
			</div>

			<!-- Quick Interactive Chips -->
			<div class="flex flex-wrap gap-1 border-t border-slate-100 bg-slate-50/70 px-2.5 py-1.5">
				{#each QUICK_PROMPTS as chip (chip.label)}
					<button
						type="button"
						disabled={sending || !configured}
						onclick={() => sendText(chip.text)}
						class="cursor-pointer rounded-full border border-slate-200 bg-white px-2.5 py-0.5 text-[10px] font-semibold text-slate-600 transition hover:border-[#FF6B93]/50 hover:bg-[#FFF0F5] hover:text-[#F04E7C] disabled:opacity-50"
					>
						{chip.label}
					</button>
				{/each}
			</div>

			<!-- Input -->
			<form onsubmit={handleSend} class="flex gap-1.5 border-t border-slate-100 bg-white p-2.5">
				<input
					id="mascot-input"
					name="mascot_message"
					bind:value={input}
					disabled={sending || !configured}
					placeholder={configured ? `和${activeChar.shortName}聊聊（触发动作表情）...` : '站娘暂时休息中'}
					class="amine-input flex-1 rounded-xl px-3 py-1.5 text-xs disabled:bg-slate-50"
				/>
				<button
					type="submit"
					disabled={!configured || sending || !input.trim()}
					class="amine-btn-primary cursor-pointer rounded-xl px-3.5 py-1.5 text-xs font-bold disabled:opacity-50"
				>
					发
				</button>
			</form>
		</div>
	{/if}

	<!-- Live2D Stage (Desktop idle auto-fade / Mobile on-demand) -->
	{#if stageVisible}
		<div transition:fade={{ duration: 220 }} class="relative flex shrink-0 flex-col items-end">
			<!-- Speech Bubble snugly above character -->
			{#if speechBubble && !chatOpen}
				<div
					transition:fly={{ y: 6, duration: 160 }}
					class="pointer-events-auto -mb-2 max-w-[224px] rounded-2xl border border-pink-100 bg-white/95 px-3 py-2 text-[11px] leading-relaxed text-slate-700 shadow-lg backdrop-blur-md"
				>
					<span class="mr-1 font-bold text-[#F04E7C]">{activeChar.shortName}：</span>
					{speechBubble}
				</div>
			{/if}

			<!-- Live2D WebGL Canvas (trimmed headroom so zero awkward whitespace) -->
			<div class="relative h-[244px] w-[216px]">
				<canvas
					bind:this={canvasEl}
					width="216"
					height="244"
					title="点击{activeChar.shortName}互动"
					class="pointer-events-auto block h-full w-full cursor-pointer transition-opacity duration-300 {modelReady
						? 'opacity-100'
						: 'opacity-0'}"
				></canvas>

				{#if loadingModel}
					<div class="pointer-events-none absolute inset-0 flex items-center justify-center">
						<span class="rounded-full bg-white/90 px-3 py-1 text-[11px] font-semibold text-[#F04E7C] shadow-sm ring-1 ring-pink-100">
							正在召唤{activeChar.shortName}...
						</span>
					</div>
				{:else if loadError}
					<div class="pointer-events-auto absolute inset-x-2 bottom-4 rounded-xl border border-amber-200 bg-amber-50/95 p-2.5 text-center text-[11px] text-amber-800 shadow-sm">
						{loadError}
					</div>
				{/if}
			</div>

			<!-- Sleek Mini Control Pill -->
			<div class="pointer-events-auto -mt-2 flex items-center gap-1 rounded-full border border-pink-100/90 bg-white/92 px-2 py-1 shadow-md backdrop-blur-md">
				{#each TOUHOU_CHARACTERS as ch (ch.id)}
					<button
						type="button"
						onclick={() => switchCharacter(ch.id)}
						class="cursor-pointer rounded-full px-2 py-0.5 text-[11px] font-bold transition focus:outline-none focus-visible:ring-2 focus-visible:ring-[#FF6B93]/50 {characterId === ch.id
							? 'bg-[#FFF0F5] text-[#F04E7C] ring-1 ring-[#FF6B93]/30'
							: 'text-slate-500 hover:text-[#F04E7C]'}"
					>
						{ch.shortName}
					</button>
				{/each}
				<span class="mx-0.5 h-3 w-px bg-slate-200" aria-hidden="true"></span>
				<button
					type="button"
					onclick={() => (chatOpen = !chatOpen)}
					class="amine-btn-primary cursor-pointer rounded-full px-2.5 py-0.5 text-[11px] font-bold focus:outline-none focus-visible:ring-2 focus-visible:ring-[#FF6B93]/60"
				>
					{chatOpen ? '隐藏聊天' : '对话'}
				</button>
				<button
					type="button"
					title="收起看板娘"
					aria-label="收起看板娘"
					onclick={hideStage}
					class="inline-flex h-5 w-5 cursor-pointer items-center justify-center rounded-full text-[11px] text-slate-400 transition hover:bg-slate-100 hover:text-slate-700 focus:outline-none focus-visible:ring-2 focus-visible:ring-slate-300"
				>
					×
				</button>
			</div>
		</div>
	{:else}
		<!-- Compact Wake Button (Mobile default / Desktop minimized) -->
		<button
			type="button"
			onclick={() => wakeStage(true)}
			aria-label="唤醒东方看板娘"
			class="amine-btn-primary pointer-events-auto ml-auto flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-bold ring-2 ring-white/80"
		>
			<span class="text-sm leading-none">✦</span>
			<span>{activeChar.shortName}</span>
		</button>
	{/if}
</div>
