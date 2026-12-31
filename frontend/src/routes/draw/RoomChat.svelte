<script lang="ts">
	import { tick, untrack } from 'svelte';
	import { frequencies, type Room, type Play } from './game';

	let {room, uid, play}: {room: Room; uid: number; play: Play} = $props();
	let draft = $state('');
	let pending = $state(false);
	let feed = $state<HTMLDivElement>();
	let input = $state<HTMLInputElement>();
	let pinned = $state(true);
	let unread = $state(false);
	let target = $state(0);
	let bots = $derived(room.players.filter(p => p.bot));
	// Only a host can incur a paid mention. Prefer the longest matching
	// nickname, so @画友 10 never goes to 画友 1.
	let mention = $derived(uid === room.host && target === 0
		? bots.filter(p => draft.trimStart().startsWith('@' + p.name) &&
			/^[\s，,:：]/.test(draft.trimStart().slice(p.name.length + 1)))
			.sort((a,b) => b.name.length - a.name.length)[0]
		: undefined);
	let selected = $derived(mention ?? bots.find(p => p.id === target));
	let waiting = $derived(bots.find(p => p.id === room.replying));
	let cooldown = $state(false);
	let limit = $derived(selected && !mention ? 118 - selected.name.length : 120);
	const reactions = ['画得好！', '再来一笔', '哈哈哈', '👏', '🤔'];
	let latest = $derived(room.chat?.at(-1)?.id);

	function bottom() {
		if (!feed) return;
		feed.scrollTop = feed.scrollHeight;
		pinned = true;
		unread = false;
	}

	$effect(() => {
		if (!latest) return;
		if (untrack(() => pinned)) bottom();
		else unread = true;
	});

	async function send(text: string, quick = false) {
		text = text.trim();
		const original = text;
		const ask = quick ? undefined : selected?.id;
		if (mention && !quick) text = text.slice(mention.name.length + 1).replace(/^[\s，,:：]+/, '');
		if (pending || !text || (ask && (waiting || cooldown || text.length > limit))) return;
		pending = true;
		const ok = await play({type:'chat', turn:room.turn, text, ask});
		if (ok) {
			if (ask) {
				target = 0;
				cooldown = true;
				setTimeout(() => cooldown = false, 10000);
			}
			if (!quick && draft.trim() === original) draft = '';
			await tick();
			if (feed) bottom();
			if (!quick && window.matchMedia('(pointer: fine)').matches) input?.focus();
			await new Promise(resolve => setTimeout(resolve, 820));
		}
		pending = false;
	}
</script>

<section class="amine-surface min-w-0 p-4" aria-label="房间聊天">
	<div class="mb-2 flex items-center justify-between">
		<h2 class="font-bold">房间聊天</h2>
		{#if unread}
			<button class="text-xs font-bold text-pink-600" onclick={bottom}>有新消息 ↓</button>
		{:else}
			<span class="text-xs text-slate-500">发言不扣猜词次数</span>
		{/if}
	</div>
	{#if bots.length && room.rules.banter !== 'off'}
		<p class="mb-2 text-xs leading-5 text-violet-700">AI 主动聊天 · {frequencies[room.rules.banter]}。近期公开聊天会发给房主配置的 AI 服务商。</p>
	{/if}
	{#if room.chat}
		<div bind:this={feed} role="log" aria-label="房间消息" aria-live="polite"
			class="h-40 space-y-2 overflow-y-auto overscroll-contain rounded-xl bg-slate-50/90 px-2.5 py-3 text-sm lg:h-48"
			onscroll={(e) => {
				const feed = e.currentTarget;
				pinned = feed.scrollHeight - feed.scrollTop - feed.clientHeight < 24;
				if (pinned) unread = false;
			}}>
			{#each room.chat as line (line.id)}
				{#if line.notice}
					<p class="break-all text-center text-xs text-slate-500">{line.name} {line.text}</p>
				{:else}
					<div class="break-all leading-5">
						<span class="mr-1 text-[11px] text-slate-400">{line.round ? '第' + line.round + '轮' : '准备'}</span>
						<strong class={line.player_id === uid ? 'text-pink-600' : 'text-violet-700'}>{line.player_id < 0 ? 'AI · ' : ''}{line.player_id === uid ? '我' : line.name}</strong>
						<span class="ml-1 whitespace-pre-wrap text-slate-700">{line.text}</span>
					</div>
				{/if}
			{/each}
			{#if waiting}<p class="text-xs text-violet-600">{waiting.name} 正在回复…</p>{/if}
		</div>
		<div class="my-2 flex flex-wrap gap-1.5">
			{#each reactions as reaction}
				<button type="button" class="rounded-lg bg-violet-50 px-2 py-1.5 text-xs font-semibold text-violet-700 hover:bg-violet-100" disabled={pending} onclick={() => send(reaction, true)}>{reaction}</button>
			{/each}
		</div>
		{#if uid === room.host && bots.length}
			<select class="amine-input mb-2 w-full rounded-lg px-2 py-1.5 text-xs text-violet-700" aria-label="聊天对象" bind:value={target} disabled={pending}>
				<option value={0}>普通聊天 · 全房可见</option>
				{#each bots as bot}
					<option value={bot.id}>@{bot.name} · 邀请回复</option>
				{/each}
			</select>
			{#if selected}
				{#if mention}<p class="text-xs font-bold text-violet-700">将邀请 @{mention.name} 回复</p>{/if}
				<p class="mb-2 text-xs leading-5 text-amber-700">{waiting || cooldown ? '请稍候，每 10 秒最多邀请一次。' : '本条消息将发给对应的服务商，额外调用 1 次，可能计费。回复全房可见。'}</p>
			{/if}
		{/if}
		<form class="flex gap-2" onsubmit={(e) => {e.preventDefault(); void send(draft);}}>
			<input class="amine-input min-w-0 flex-1 rounded-xl px-3 py-2 text-base sm:text-sm" aria-label="聊天内容" maxlength={limit} autocomplete="off" placeholder={uid === room.host && bots.length ? '聊两句，或 @昵称 加空格…' : '聊两句…'} bind:this={input} bind:value={draft} />
			<button class="shrink-0 rounded-xl bg-violet-600 px-4 py-2 text-sm font-bold text-white hover:bg-violet-700" disabled={pending || !draft.trim() || draft.length > limit || !!(selected && (waiting || cooldown))}>{selected ? '问 AI' : '发送'}</button>
		</form>
		{#if draft.length > limit}<p class="mt-1 text-xs text-rose-600">还需减少 {draft.length - limit} 个字符。</p>{/if}
		<p class="mt-2 text-xs leading-5 text-slate-500">作画时，含题词或别名的消息仅自己可见。请用猜词框提交答案。</p>
	{:else}
		<p class="text-sm text-slate-500">请重启 START.bat 以启用新版聊天。</p>
	{/if}
</section>
