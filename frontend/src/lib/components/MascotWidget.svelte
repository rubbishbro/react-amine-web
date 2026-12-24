<script lang="ts">
	import {
		ApiError,
		chatWithMascot,
		fetchMascotInfo,
		type MascotTurn
	} from '$lib/api/client';

	let open = $state(false);
	let name = $state('小安');
	let configured = $state(true);
	let messages = $state<MascotTurn[]>([
		{ role: 'assistant', content: '你好呀～我是站娘小安，想逛哪里都可以问我哦！' }
	]);
	let input = $state('');
	let sending = $state(false);
	let loadedInfo = $state(false);

	async function toggleOpen() {
		open = !open;
		if (open && !loadedInfo) {
			loadedInfo = true;
			try {
				const info = await fetchMascotInfo();
				name = info.name;
				configured = info.configured;
				messages = [{ role: 'assistant', content: info.greeting }];
			} catch {
				// keep default greeting
			}
		}
	}

	async function handleSend(event: SubmitEvent) {
		event.preventDefault();
		const text = input.trim();
		if (!text || sending) return;
		const history = messages.slice(-8);
		messages = [...messages, { role: 'user', content: text }];
		input = '';
		sending = true;
		try {
			const res = await chatWithMascot(text, history);
			messages = [...messages, { role: 'assistant', content: res.reply }];
		} catch (err) {
			const detail = err instanceof ApiError ? err.message : '站娘暂时离线啦';
			messages = [...messages, { role: 'assistant', content: detail }];
		} finally {
			sending = false;
		}
	}
</script>

<div class="fixed right-4 bottom-4 z-40">
	{#if open}
		<div class="mb-2 flex h-96 w-80 flex-col overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-xl">
			<div class="flex items-center justify-between bg-pink-600 px-4 py-2.5 text-white">
				<span class="text-xs font-bold">站娘 · {name}</span>
				<button
					type="button"
					onclick={() => (open = false)}
					class="cursor-pointer text-xs opacity-80 hover:opacity-100"
				>
					收起
				</button>
			</div>

			<div class="flex-1 space-y-2.5 overflow-y-auto p-3 text-xs">
				{#each messages as msg, i (i)}
					<div class="flex {msg.role === 'user' ? 'justify-end' : 'justify-start'}">
						<div
							class="max-w-[85%] rounded-xl px-3 py-2 leading-relaxed {msg.role === 'user'
								? 'bg-pink-600 text-white'
								: 'bg-slate-100 text-slate-800'}"
						>
							{msg.content}
						</div>
					</div>
				{/each}
			</div>

			<form onsubmit={handleSend} class="flex gap-1.5 border-t border-slate-100 p-2.5">
				<input
					bind:value={input}
					disabled={!configured || sending}
					placeholder={configured ? '向站娘提问...' : '站娘 AI 未配置密钥'}
					class="flex-1 rounded-lg border border-slate-200 px-2.5 py-1.5 text-xs outline-none focus:border-pink-500 disabled:bg-slate-50"
				/>
				<button
					type="submit"
					disabled={!configured || sending || !input.trim()}
					class="cursor-pointer rounded-lg bg-pink-600 px-3 py-1.5 text-xs font-semibold text-white disabled:opacity-50"
				>
					发
				</button>
			</form>
		</div>
	{/if}

	<button
		type="button"
		onclick={toggleOpen}
		class="ml-auto flex cursor-pointer items-center gap-1.5 rounded-full bg-pink-600 px-4 py-2 text-xs font-semibold text-white shadow-md transition hover:bg-pink-700"
	>
		✦ 站娘{name}
	</button>
</div>
