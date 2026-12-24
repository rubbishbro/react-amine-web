<script lang="ts">
	import { fly } from 'svelte/transition';
	import { onMount } from 'svelte';
	import {
		ApiError,
		chatWithMascot,
		fetchMascotInfo,
		type MascotTurn
	} from '$lib/api/client';

	let open = $state(false);
	let name = $state('小安');
	let configured = $state(false);
	let messages = $state<MascotTurn[]>([
		{ role: 'assistant', content: '你好呀～我是站娘小安，想逛哪里都可以问我哦！' }
	]);
	let input = $state('');
	let sending = $state(false);
	let revision = 0;

	onMount(() => {
		void refreshInfo();
		window.addEventListener('mascotsettingschange', refreshInfo);
		return () => window.removeEventListener('mascotsettingschange', refreshInfo);
	});

	async function refreshInfo() {
		const request = ++revision;
		try {
			const info = await fetchMascotInfo();
			if (request !== revision) return;
			name = info.name;
			configured = info.configured;
			if (messages.length <= 1) {
				messages = [{ role: 'assistant', content: info.greeting }];
			}
		} catch {
			if (request === revision) configured = false;
		}
	}

	function toggleOpen() {
		open = !open;
		if (open) void refreshInfo();
	}

	async function handleSend(event: SubmitEvent) {
		event.preventDefault();
		const text = input.trim();
		if (!text || sending || !configured) return;
		const history = messages.slice(-8);
		messages = [...messages, { role: 'user', content: text }];
		input = '';
		sending = true;
		try {
			const res = await chatWithMascot(text, history);
			name = res.name;
			messages = [...messages, { role: 'assistant', content: res.reply }];
		} catch (err) {
			if (err instanceof ApiError && err.status === 503) void refreshInfo();
			const detail = err instanceof ApiError ? err.message : '站娘暂时离线啦';
			messages = [...messages, { role: 'assistant', content: detail }];
		} finally {
			sending = false;
		}
	}
</script>

<div class="vt-mascot fixed right-4 bottom-4 z-40 sm:right-6 sm:bottom-6">
	{#if open}
		<div
			transition:fly={{ y: 12, duration: 180 }}
			class="mb-2.5 flex h-[400px] w-80 flex-col overflow-hidden rounded-2xl border border-pink-100 bg-white/95 shadow-2xl backdrop-blur-md"
		>
			<div class="flex items-center justify-between bg-gradient-to-r from-[#FF6B93] to-[#8B7CF6] px-4 py-3 text-white">
				<div class="flex items-center gap-2">
					<span class="inline-flex h-6 w-6 items-center justify-center rounded-full bg-white/20 text-xs">
						✦
					</span>
					<span class="text-xs font-bold tracking-wide">站娘 · {name}</span>
				</div>
				<button
					type="button"
					onclick={() => (open = false)}
					class="cursor-pointer rounded-lg px-2 py-0.5 text-xs text-white/90 transition hover:bg-white/20 hover:text-white"
				>
					收起
				</button>
			</div>

			<div class="flex-1 space-y-2.5 overflow-y-auto p-3.5 text-xs">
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
			</div>

			<form onsubmit={handleSend} class="flex gap-1.5 border-t border-slate-100 bg-white/90 p-2.5">
				<input
					id="mascot-input"
					name="mascot_message"
					bind:value={input}
					disabled={!configured || sending}
					placeholder={configured ? '向站娘提问...' : '站娘暂时休息中'}
					class="amine-input flex-1 rounded-xl px-3 py-1.5 text-xs disabled:bg-slate-50"
				/>
				<button
					type="submit"
					disabled={!configured || sending || !input.trim()}
					class="amine-btn-primary cursor-pointer rounded-xl px-3.5 py-1.5 text-xs font-semibold disabled:opacity-50"
				>
					发
				</button>
			</form>
		</div>
	{/if}

	<button
		type="button"
		onclick={toggleOpen}
		aria-label="打开站娘对话"
		class="amine-btn-primary ml-auto flex cursor-pointer items-center gap-1.5 rounded-full px-3.5 py-2 text-xs font-bold ring-2 ring-white/80"
	>
		<span class="text-sm leading-none">✦</span>
		<span class="hidden sm:inline">站娘{name}</span>
	</button>
</div>
