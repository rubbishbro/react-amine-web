<script lang="ts">
	import Board from './Board.svelte';
	import RoomChat from './RoomChat.svelte';
	import Replay from './Replay.svelte';
	import PhoneInvite from './PhoneInvite.svelte';
	import { themes, seats, type Room, type Play } from './game';

	let { room, uid, seconds, play, busy, phone }: {
		room: Room; uid: number; seconds: number; play: Play; busy: boolean; phone: string;
	} = $props();
	let me = $derived(room.players.find((p) => p.id === uid));
	let host = $derived(room.host === uid);
	let drawer = $derived(room.players.find((p) => p.id === room.drawer));
	let painting = $derived(room.drawer === uid);
	let active = $derived(room.phase === 'drawing');
	let choosing = $derived(room.phase === 'choosing');
	let finished = $derived(room.phase === 'finished');
	let lobby = $derived(room.phase === 'lobby');
	let ranked = $derived([...room.players].sort((a,b) => b.score - a.score));
	let canGuess = $derived(active && !painting && (!drawer?.bot || room.strokes.length > 0) && me && !me.solved && me.guesses < 3);
	let answer = $state('');
	let copied = $state('');
	let sending = $state(false);
	let confirming = $state(false);
	let replaying = $state(false);
	let invite = $derived(phone ? phone + '&room=' + room.code : window.location.origin + '/draw?room=' + room.code);
	let manualCopy = $state(false);

	$effect(() => {
		if (!active) answer = '';
		if (!finished) replaying = false;
	});

	async function copy() {
		try {
			await navigator.clipboard.writeText(invite);
			copied = '链接已复制';
		} catch {
			manualCopy = !manualCopy;
			copied = manualCopy ? '长按下方链接复制' : '';
		}
		setTimeout(() => copied = '', 2500);
	}

	async function guess(e: SubmitEvent) {
		e.preventDefault();
		if (!answer.trim() || sending || !canGuess) return;
		sending = true;
		if (await play({ type: 'guess', turn: room.turn, text: answer.trim() })) answer = '';
		sending = false;
	}
</script>

<header class="mb-4 flex flex-wrap items-center justify-between gap-3">
	<div class="flex flex-wrap items-center gap-3">
		<h1 class="text-xl font-extrabold">你画我猜</h1>
		<span class="rounded-full bg-violet-100 px-3 py-1 text-xs font-bold text-violet-700">{themes[room.theme]}</span>
		<span class="text-xs text-slate-500">房间号 <strong class="select-all font-mono text-base tracking-wider text-slate-700">{room.code}</strong></span>
		{#if lobby || finished}
			<button class="link" onclick={copy}>{copied || (phone ? '复制局域网邀请链接' : '复制邀请链接')}</button>
			{#if phone}<PhoneInvite url={invite} room />{/if}
		{/if}
	</div>
	{#if confirming}
		<div class="flex items-center gap-3 text-sm">
			<span>{host ? '将结束所有人的对局' : '本场将无法再加入'}</span>
			<button class="link" onclick={() => confirming = false}>取消</button>
			<button class="link text-rose-600" disabled={busy} onclick={() => play({type:'leave'})}>确认{host ? '解散' : '退出'}</button>
		</div>
	{:else}
		<button class="link text-slate-500" onclick={() => confirming = true}>{host ? '解散房间' : '退出房间'}</button>
	{/if}
</header>
{#if manualCopy && (lobby || finished)}
	<input aria-label="邀请链接" class="amine-input mb-3 w-full rounded-xl px-3 py-2 text-sm" readonly value={invite} onclick={(e) => e.currentTarget.select()} />
{/if}
{#if finished && room.can_replay && replaying}
	<Replay {room} close={() => replaying = false} />
{/if}

<div class="grid grid-cols-1 items-start gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(270px,29%)]">
	<section class="amine-surface min-w-0 p-3 sm:p-5">
		{#if lobby}
			<div class="paper grid min-h-72 place-items-center rounded-2xl px-4 py-10 text-center sm:min-h-96">
				<div>
					<p class="text-sm font-bold text-violet-600">{room.players.length} / {seats} 位玩家已入座</p>
					<h2 class="mt-3 text-2xl font-black">{room.players.length < 2 ? '等一位画友加入' : host ? '准备好了吗？' : '等待房主开始'}</h2>
					<p class="mb-6 mt-2 text-sm text-slate-500">分享房间号 <strong class="select-all font-mono text-base">{room.code}</strong>，开局后停止加入。</p>
					{#if host}
						<button class="amine-btn-primary rounded-xl px-10 py-3 font-bold" disabled={busy || room.players.length < 2} onclick={() => play({type:'start',turn:room.turn})}>开始游戏</button>
					{:else}
						<button class="link" onclick={copy}>{copied || '邀请好友一起玩'}</button>
					{/if}
				</div>
			</div>
			<p class="mt-3 text-center text-xs leading-5 text-slate-500">共 {room.rules.cycles} 局，每局每人画一次。选词 {room.rules.choose_seconds} 秒，作画 {room.rules.draw_seconds} 秒，揭晓 {room.rules.reveal_seconds} 秒。房主离开页面 15 分钟后房间自动解散。</p>
		{:else}
			<div class="mb-3 flex flex-wrap items-center justify-between gap-2">
				<h2 class="flex flex-wrap items-center gap-2 font-bold">
					<span class="text-sm text-violet-600">第 {room.cycle} / {room.rules.cycles} 局 · 第 {room.round} / {room.total} 轮</span>
					{#if finished}全场结束
					{:else if room.phase === 'break'}本轮结束
					{:else if painting}{choosing ? '轮到你选词' : '请画「' + room.answer + '」'}
					{:else}{drawer?.name} {choosing ? '正在选词' : '正在画画'}{/if}
				</h2>
				<div class="flex items-center gap-3">
					{#if host && (active || choosing)}
						<button class="link text-slate-500" disabled={busy} onclick={() => play({type:'skip',turn:room.turn})}>跳过本轮</button>
					{/if}
					{#if !finished}
						<strong class="rounded-full bg-pink-50 px-3 py-1 text-sm tabular-nums text-pink-600">{room.phase === 'break' ? '下一轮 ' : ''}{seconds} 秒</strong>
					{/if}
				</div>
			</div>
			{#if finished || room.phase === 'break'}
				<div class="mb-3 flex flex-wrap items-center justify-between gap-3 rounded-xl bg-violet-50 p-3 text-sm font-bold text-violet-800">
					<div>
						{#if finished}
							<p class="mb-1 text-base">{ranked[0].score ? '优胜 · ' + ranked.filter((p) => p.score === ranked[0].score).map((p) => p.name).join('、') : '全场无人得分'}</p>
						{/if}
						{room.answer ? '答案是「' + room.answer + '」' : '本轮已跳过'}
					</div>
					<div class="flex flex-wrap gap-2">
						{#if room.can_replay}
							<button class="rounded-lg border border-violet-200 bg-white px-4 py-2" onclick={() => replaying = true}>全场回放</button>
						{/if}
						{#if finished && host}
							<button class="amine-btn-primary rounded-lg px-5 py-2" disabled={busy || room.players.length < 2} onclick={() => play({type:'start',turn:room.turn})}>再来一场</button>
						{/if}
					</div>
				</div>
			{/if}
			{#if choosing}
				<div class="paper grid aspect-[8/5] min-h-56 place-items-center rounded-xl px-3 text-center">
					{#if painting}
						<div>
							<p class="mb-4 font-bold">选一个词，画给大家猜</p>
							<div class="flex flex-wrap justify-center gap-2">
								{#each room.choices as word, index}
									<button class="rounded-xl border border-violet-200 bg-white px-4 py-3 font-bold text-violet-700 shadow-sm hover:bg-violet-50" disabled={busy} onclick={() => play({type:'choose',turn:room.turn,index})}>{word}</button>
								{/each}
							</div>
							<p class="mt-4 text-xs text-slate-500">倒计时结束后自动选择第一个词</p>
						</div>
					{:else}
						<p class="font-bold text-violet-600">画手正在选词，准备好猜三次！</p>
					{/if}
				</div>
			{:else}
				{#key room.turn}
					<Board {room} enabled={active && painting} {play} />
				{/key}
				{#if canGuess}
					<form class="mt-3 flex gap-2" onsubmit={guess}>
						<input class="amine-input min-w-0 flex-1 rounded-xl px-3 py-2.5 text-sm" aria-label="猜词" bind:value={answer} maxlength="32" placeholder={'输入答案，还可猜 ' + (3 - (me?.guesses ?? 0)) + ' 次'} autocomplete="off" />
						<button class="amine-btn-primary rounded-xl px-5 py-2 text-sm font-bold" disabled={sending || !answer.trim()}>猜一下</button>
					</form>
				{:else if active}
					<p class="mt-3 text-center text-sm text-slate-500">{painting ? '松手同步笔画，请不要写字。' : drawer?.bot && !room.strokes.length ? 'AI 正在生成笔画，落笔后即可猜词。' : me?.solved ? '猜对啦！等其他人作答。' : '本轮机会已用完，等待揭晓。'}</p>
				{/if}
			{/if}
		{/if}
	</section>
	<aside class="flex min-w-0 flex-col gap-4">
		<div class="lg:order-1"><RoomChat {room} {uid} {play} /></div>
		<section class="amine-surface max-h-80 overflow-y-auto px-4 pb-4 sm:px-5">
			<h2 class="sticky top-0 z-10 bg-white py-3 font-bold">{lobby ? '房间成员' : '积分榜'}</h2>
			{#each (lobby ? room.players : ranked) as player (player.id)}
				<div class="flex items-center gap-2 border-t border-slate-100 py-2.5 text-sm">
					<span class="grid h-8 w-8 shrink-0 place-items-center rounded-full bg-violet-100 text-xs font-black text-violet-700">{player.bot ? 'AI' : player.name.slice(0,1)}</span>
					<span class="min-w-0 flex-1 truncate font-semibold" title={player.name}>{player.name}{player.id === uid ? '（我）' : ''}</span>
					{#if lobby}
						<span class="text-xs text-violet-600">{player.id === room.host ? '房主' : '已加入'}</span>
					{:else}
						<span class="text-xs text-slate-500">{player.id === room.drawer ? '画手' : player.solved ? '已猜中' : player.guesses + '/3'}</span>
						<strong class="min-w-8 text-right text-pink-600">{player.score} 分</strong>
					{/if}
				</div>
			{/each}
		</section>
		{#if !lobby}
			<section class="amine-surface order-first p-4 lg:order-2">
				<h2 class="mb-3 font-bold">本轮动态</h2>
				<div aria-live="polite" class="max-h-24 space-y-2 overflow-y-auto text-sm">
					{#each [...room.events].reverse() as event}
						<p class="break-all {event.correct ? 'text-emerald-600' : 'text-slate-500'}"><b>{event.name}</b>　{event.text}</p>
					{:else}
						<p class="text-slate-400">{drawer?.bot && choosing ? 'AI 正在三选一并构思画面…' : drawer?.bot && active && !room.strokes.length ? 'AI 正在生成笔画…' : '还没有人猜词'}</p>
					{/each}
				</div>
			</section>
		{/if}
		{#if room.players.some((p) => p.bot)}
			<p class="order-last px-2 text-xs leading-5 text-slate-500">本房间有 AI 参与，画布会发给房主指定的服务商。请勿透露个人隐私。</p>
		{/if}
	</aside>
</div>

<style>
	.link { font-size: .8125rem; font-weight: 600; }
	.link:not(.text-slate-500, .text-rose-600) { color: #7350ce; }
	.link:hover { text-decoration: underline; }
	.paper { background: radial-gradient(#e2dcfa 1px, transparent 1px) 0 0 / 18px 18px, #faf9ff; }
</style>
