<script lang="ts">
	import { apiJson, ApiError } from '$lib/api/client';
	import { page } from '$app/state';
	import { auth } from '$lib/stores/auth.svelte';
	import { themes, seats, frequencies, type Rules, type Setup } from './game';

	let { busy, create, join }: {
		busy: boolean;
		create: (input: Setup) => Promise<void>;
		join: (code: string) => Promise<void>;
	} = $props();

	const providers = [
		{ label: '阿里云百炼', url: 'https://dashscope.aliyuncs.com/compatible-mode/v1', model: 'qwen-vl-plus', vision: true },
		{ label: '硅基流动', url: 'https://api.siliconflow.cn/v1', model: '', vision: true },
		{ label: 'DeepSeek', url: 'https://api.deepseek.com/v1', model: 'deepseek-chat', vision: false },
		{ label: 'OpenAI', url: 'https://api.openai.com/v1', model: 'gpt-4o-mini', vision: true },
		{ label: '自定义服务商', url: '', model: '', vision: true }
	];

	function preset(index: number, name: string) {
		const p = providers[index];
		return { index, name, base_url: p.url, model: p.model, vision: p.vision, api_key: '', testing: false, result: '', connected: false };
	}

	let code = $state('');
	let theme = $state<Setup['theme']>('mixed');
	let rules = $state<Rules>({ cycles: 1, choose_seconds: 20, draw_seconds: 60, reveal_seconds: 8, banter: 'lively' });
	let interval = $derived(rules.banter === 'lively' ? 6 : rules.banter === 'relaxed' ? 18 : 0);
	const timings = [
		{ key: 'cycles', label: '游戏局数', min: 1, max: 10 },
		{ key: 'choose_seconds', label: '选词秒数', min: 5, max: 90 },
		{ key: 'draw_seconds', label: '作画秒数', min: 15, max: 300 },
		{ key: 'reveal_seconds', label: '揭晓秒数', min: 2, max: 60 }
	] as const;
	let bots = $state<ReturnType<typeof preset>[]>([]);
	let invitation = $derived(page.url.searchParams.get('room')?.toUpperCase() ?? '');
	let login = $derived('/login?draw=' + (/^[A-Z0-9]{6}$/.test(code) ? code : ''));

	$effect(() => { code = invitation.slice(0, 6); });

	function resize(count: number) {
		bots = Array.from({ length: count }, (_, i) => bots[i] ?? preset(0, '画友 ' + (i + 1)));
	}

	function settings(bot: ReturnType<typeof preset>) {
		const { name, model, base_url, api_key, vision } = bot;
		return { name, model, base_url, api_key, vision };
	}

	async function check(bot: ReturnType<typeof preset>) {
		if (bot.testing) return;
		bot.connected = false;
		bot.result = '';
		if (!bot.name.trim() || !bot.base_url.trim() || !bot.model.trim() || !bot.api_key.trim()) {
			bot.result = '请先填好昵称、接口地址、模型和 API Key。';
			return;
		}
		bot.testing = true;
		try {
			await apiJson<boolean>('/api/v1/draw/test', { method: 'POST', body: JSON.stringify(settings(bot)) });
			bot.connected = true;
			bot.result = '已收到模型的文字回复。作画还需要模型能输出 JSON 笔画。';
		} catch (e) {
			bot.result = e instanceof ApiError ? e.message : '测试失败，请检查网络连接。';
		} finally {
			bot.testing = false;
		}
	}

	function submit(e: SubmitEvent) {
		e.preventDefault();
		void create({
			theme, rules: { ...rules, banter: bots.length ? rules.banter : 'off' },
			bots: bots.map(settings)
		});
	}
</script>

<header class="amine-welcome-banner relative mb-5 flex min-h-40 items-center justify-between px-6 py-7 text-white sm:min-h-48 sm:px-10">
	<div class="relative z-10">
		<span class="text-xs font-bold tracking-[0.18em] text-white/90">社团游戏室</span>
		<h1 class="mt-2 text-3xl font-black tracking-wider sm:text-5xl">你画我猜</h1>
		<p class="mt-3 text-sm font-medium text-white/95">和好友、AI 比比谁最懂你的画。</p>
	</div>
	<svg class="absolute right-0 hidden h-[95%] w-2/5 sm:block" viewBox="0 0 440 200" fill="none" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
		<g stroke="white" stroke-width="3.5">
			<path d="M58 112q-25-28-39 1t48 16c29-5 9 36 48 30" stroke-dasharray="6 10" opacity=".75"/>
			<g transform="rotate(-8 205 105)">
				<rect x="109" y="33" width="186" height="137" rx="17" fill="#5854bc" stroke="none" opacity=".55"/>
				<rect x="103" y="26" width="186" height="137" rx="17" fill="#fffaf4"/>
				<path d="M126 23v14m28-14v14m28-14v14m28-14v14m28-14v14m28-14v14" stroke="#484880" stroke-width="6"/>
				<path d="M149 89l-2-32 30 17q20-8 37 1l29-18-3 36q21 44-46 45t-45-49Z" stroke="#494378" stroke-width="5"/>
				<path d="M172 96v5m43-5v5m-32 9q5 10 11 0 4 10 10 0" stroke="#494378" stroke-width="5"/>
				<path d="M159 110h9m51 0h9" stroke="#ff8da6" stroke-width="7"/>
			</g>
			<g transform="rotate(38 295 106)" stroke="#454377" stroke-width="4">
				<path d="M278 55q0-10 10-10h13q10 0 10 10v93l-17 32-16-32Z" fill="#ffdb64"/>
				<path d="M278 72h33V55q0-10-10-10h-13q-10 0-10 10Z" fill="#ff91aa"/>
				<path d="M278 148l16 32 17-32-8-6-9 6-9-6Z" fill="#ffe9cf"/>
				<path d="M290 171h9l-5 9Z" fill="#454377"/><path d="M288 83v47" stroke="#fff1a1"/>
			</g>
			<path d="M370 95q-6 21-22 23 20 5 22 23 5-20 23-23-18-5-23-23ZM67 39q-1 12-14 16 13 2 14 15 3-13 15-15-13-3-15-16Z" fill="#ffe07d" stroke="#ffe07d"/>
			<path d="M323 34l3-14m18 24 14-8m-7 26 15 3M81 153l-11 13" stroke-width="5"/>
		</g>
	</svg>
</header>

<div class="grid grid-cols-1 items-start gap-5 lg:grid-cols-[minmax(0,1.65fr)_minmax(300px,1fr)]">
	<form class="amine-surface p-5 max-[360px]:p-4 sm:p-7" onsubmit={submit} autocomplete="off">
		<div class="mb-5 flex flex-wrap items-center justify-between gap-2">
			<h2 class="text-xl font-extrabold">创建房间</h2>
			<span class="rounded-full bg-pink-50 px-3 py-1 text-xs font-semibold text-pink-600">2～{seats} 人 · 含 AI</span>
		</div>
		<fieldset disabled={busy} class="min-w-0">
			<legend>选择词库</legend>
			<div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
				{#each Object.entries(themes) as [value, label]}
					<button type="button" class="option" aria-pressed={theme === value} onclick={() => theme = value as Setup['theme']}>{label}</button>
				{/each}
			</div>
		</fieldset>
		<fieldset disabled={busy} class="mt-5 min-w-0">
			<legend>对局设置</legend>
			<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
				{#each timings as t}
					<label>{t.label}
						<input class="amine-input" type="number" inputmode="numeric" required min={t.min} max={t.max} step="1" bind:value={rules[t.key]} />
						<span class="mt-1 block text-xs font-normal text-slate-500">{t.min}～{t.max} {t.key === 'cycles' ? '局' : '秒'}</span>
					</label>
				{/each}
			</div>
			<p class="mt-2 text-xs leading-5 text-slate-500">每局所有玩家各画一次，跨局累计得分。选词超时会自动选第一个词。</p>
		</fieldset>
		<fieldset disabled={busy} class="mt-5 min-w-0">
			<legend>AI 玩家数量</legend>
			<div class="grid grid-cols-6 gap-2">
				{#each Array(seats) as _, n}
					<button type="button" class="option" aria-pressed={bots.length === n} onclick={() => resize(n)}>{n}</button>
				{/each}
			</div>
			<p class="mt-2 text-xs leading-5 text-slate-500">
				{bots.length ? '还可邀请 ' + (seats - 1 - bots.length) + ' 位好友。每位 AI 单独配置，支持 OpenAI 兼容接口。' : '纯真人房间，至少邀请 1 位好友。添加 AI 后可以单人开局。'}
			</p>
		</fieldset>
		{#if bots.length}
			<fieldset disabled={busy} class="mt-5 min-w-0">
				<legend>AI 主动聊天</legend>
				<div class="grid grid-cols-3 gap-2">
					{#each Object.entries(frequencies) as [value, label]}
						<button type="button" class="option" aria-pressed={rules.banter === value} onclick={() => rules.banter = value as Rules['banter']}>{label}</button>
					{/each}
				</div>
				<p class="mt-2 text-xs leading-5 text-slate-500">同一位 AI 在整场比赛中会记得自己的作画、猜词和聊天，重开后清空。</p>
				{#if interval}
					<p class="mt-2 rounded-xl bg-amber-50 p-3 text-xs leading-5 text-amber-800">
						作画时 AI 轮流接话，全房约每 {interval} 秒一次。每轮最多额外调用 {Math.ceil((rules.draw_seconds || 0) / interval)} 次，可能计费。近期公开聊天会发给房主配置的 AI 服务商。
					</p>
				{:else}
					<p class="mt-2 text-xs leading-5 text-slate-500">AI 只在房主点名时回复，普通聊天不发给模型。</p>
				{/if}
			</fieldset>
		{/if}
		{#if bots.length && auth.user}
			{#each bots as bot, i}
				<fieldset disabled={busy || bot.testing} oninput={() => bot.result = ''} class="mt-4 grid min-w-0 gap-3 rounded-2xl border border-violet-100 bg-violet-50/45 p-4 sm:grid-cols-2">
					<h3 class="font-bold text-violet-700 sm:col-span-2">AI 玩家 {i + 1}</h3>
					<label>昵称<input class="amine-input" required maxlength="16" bind:value={bot.name} /></label>
					<label>服务商
						<select class="amine-input" value={bot.index} onchange={(e) => bots[i] = preset(+e.currentTarget.value, bot.name)}>
							{#each providers as p, index}<option value={index}>{p.label}</option>{/each}
						</select>
					</label>
					{#if !providers[bot.index].url}
						<label class="sm:col-span-2">API 基础地址
							<input class="amine-input" type="url" required pattern="https://.+" placeholder="https://example.com/v1" bind:value={bot.base_url} oninput={() => bot.api_key = ''} />
						</label>
						<p class="-mt-2 text-xs leading-5 text-slate-500 sm:col-span-2">只填域名时自动补全 /v1/chat/completions。也可填写带路径的 API 基础地址或完整接口地址。</p>
					{/if}
					<label>模型名称<input class="amine-input" required maxlength="128" placeholder="输入模型 ID" bind:value={bot.model} /></label>
					<label>猜词方式
						<select class="amine-input" bind:value={bot.vision}>
							<option value={true}>看图 · 需视觉模型</option>
							<option value={false}>读笔画 · 纯文本模型</option>
						</select>
					</label>
					<label class="sm:col-span-2">API Key
						<input class="amine-input" required maxlength="1024" autocomplete="new-password" type="password" placeholder="仅供这位 AI 使用" bind:value={bot.api_key} />
					</label>
					<div class="flex flex-wrap items-center gap-2 text-xs sm:col-span-2">
						<button type="button" class="rounded-xl border border-violet-200 bg-white px-4 py-2 font-bold text-violet-700" onclick={() => check(bot)}>{bot.testing ? '测试中…' : '测试连接'}</button>
						<span class="text-slate-500">仅发送一条测试消息，可能计费。</span>
						{#if bot.result}
							<p role="status" class="w-full leading-5 {bot.connected ? 'text-emerald-700' : 'text-rose-700'}">{bot.result}</p>
						{/if}
					</div>
				</fieldset>
			{/each}
			<p class="mt-3 text-xs leading-5 text-slate-500">密钥仅在服务端内存中临时使用，解散房间后清除。每位 AI 每局作画调用 1 次，每轮猜词最多 3 次。题词或画布会发送给对应服务商，可能产生费用。</p>
		{/if}
		{#if auth.user}
			<button class="amine-btn-primary mt-5 w-full rounded-xl py-3 text-sm font-bold" disabled={busy}>{busy ? '正在连接…' : '创建房间'}</button>
		{:else}
			<a class="amine-btn-primary mt-5 block rounded-xl py-3 text-center text-sm font-bold" href={login}>登录后开房</a>
		{/if}
	</form>

	<div class="space-y-5 {invitation ? 'max-lg:-order-1' : ''}">
		<form class="amine-surface p-5 max-[360px]:p-4 sm:p-6" onsubmit={(e) => {e.preventDefault(); void join(code.trim().toUpperCase());}}>
			<h2 class="mb-4 text-lg font-extrabold">加入房间</h2>
			<div class="flex gap-2">
				<input class="amine-input min-w-0 flex-1 rounded-xl px-3 text-sm font-semibold tracking-wider uppercase" aria-label="房间号" required minlength="6" maxlength="6" pattern={'[A-Za-z0-9]{6}'} placeholder="输入 6 位房间号" spellcheck="false" bind:value={code} oninput={(e) => code = e.currentTarget.value.toUpperCase()} />
				{#if auth.user}
					<button class="rounded-xl bg-violet-600 px-5 py-3 text-sm font-bold text-white hover:bg-violet-700" disabled={busy}>加入</button>
				{:else}
					<a class="shrink-0 rounded-xl bg-violet-600 px-4 py-3 text-sm font-bold text-white max-[360px]:px-2" href={login}>登录加入</a>
				{/if}
			</div>
		</form>
		<section class="amine-surface p-5 sm:p-6">
			<h2 class="mb-4 text-lg font-extrabold">怎么玩</h2>
			<ol class="space-y-3 text-sm leading-6 text-slate-600">
				<li><b>1</b>每局每人画一轮。真人从三个词中选一个，画图时不能写字。</li>
				<li><b>2</b>每轮可猜三次。首位猜中得 5 分，之后逐位递减，最低 1 分，画手每被猜中一次得 1 分。</li>
				<li><b>3</b>所有人猜完或时间到，公布答案。所有局结束后，总分最高者获胜。</li>
			</ol>
			<p class="mt-4 border-t border-slate-100 pt-3 text-xs leading-5 text-slate-500">有 AI 参加时，画布会发给房主选择的服务商。开启主动聊天还会分享近期公开消息，请勿发送隐私信息。</p>
		</section>
	</div>
</div>

<style>
	legend { margin-bottom: .6rem; font-size: .875rem; font-weight: 700; }
	label { font-size: .8rem; font-weight: 600; color: #475569; min-width: 0; }
	label :is(input, select) { display: block; margin-top: .35rem; width: 100%; padding: .6rem; font-weight: 400; border-radius: .7rem; font-size: .875rem; }
	.option { border: 1px solid #e2e8f0; border-radius: .8rem; padding: .68rem 0; font-weight: 600; font-size: .9rem; color: #475569; }
	.option:hover { background: #f8fafc; }
	.option[aria-pressed="true"] { background: #fff0f5; color: #da3868; border-color: #ff86a5; box-shadow: inset 0 0 0 .5px #ff86a5; }
	li { display: flex; gap: .75rem; }
	li b { flex: none; border-radius: 50%; background: #f3efff; color: #7855da; width: 1.5rem; height: 1.5rem; text-align: center; }
</style>
