<script lang="ts">
	import { onMount } from 'svelte';
	import {
		ApiError,
		getMascotSettings,
		resetMascotSettings,
		saveMascotSettings,
		testMascotSettings,
		type MascotSettings,
		type MascotSettingsInput
	} from '$lib/api/client';

	const providers: Record<string, string> = {
		'api.deepseek.com': 'DeepSeek',
		'dashscope.aliyuncs.com': '阿里云百炼',
		'api.siliconflow.cn': '硅基流动',
		'api.openai.com': 'OpenAI'
	};

	let saved = $state<MascotSettings | null>(null);
	let baseUrl = $state('');
	let custom = $state(false);
	let name = $state('');
	let model = $state('');
	let maxTokens = $state(1024);
	let enabled = $state(true);
	let apiKey = $state('');
	let action = $state<'load' | 'test' | 'save' | 'reset' | null>(null);
	let error = $state('');
	let notice = $state('');
	let address = $derived(normalizeAddress(baseUrl));
	let changedProvider = $derived(address !== saved?.base_url);
	let needsKey = $derived(changedProvider || (enabled && !saved?.has_key));
	let online = $derived(saved?.configured ?? (saved?.enabled && saved?.has_key && saved.allowed_base_urls.includes(saved.base_url)));

	onMount(() => { void run('load'); });

	function normalizeAddress(url: string) {
		return url.trim().replace(/\/+$/, '').replace(/\/chat\/completions$/, '').replace(/\/+$/, '');
	}

	function selectProvider(value: string) {
		custom = value === 'custom';
		baseUrl = custom
			? (saved && !saved.allowed_base_urls.includes(saved.base_url) ? saved.base_url : '')
			: value;
		apiKey = '';
		model = baseUrl === saved?.base_url ? saved.model : '';
		error = notice = '';
	}

	function editAddress(value: string) {
		if (normalizeAddress(value) !== address) apiKey = '';
		baseUrl = value;
	}

	function apply(settings: MascotSettings) {
		saved = settings;
		name = settings.name;
		baseUrl = settings.base_url;
		custom = !settings.allowed_base_urls.includes(baseUrl);
		model = settings.model;
		maxTokens = settings.max_tokens;
		enabled = settings.enabled;
		apiKey = '';
	}

	async function run(operation: 'load' | 'test' | 'save' | 'reset') {
		if (action) return;
		if (operation === 'reset' && !confirm('删除在线配置和已保存的密钥，恢复服务器默认设置？')) return;
		action = operation;
		error = notice = '';
		try {
			if (operation === 'load') {
				apply(await getMascotSettings());
				return;
			}
			if (operation === 'reset') {
				apply(await resetMascotSettings());
				notice = '已恢复服务器默认设置。';
			} else {
				const input: MascotSettingsInput = {
					name: name.trim(),
					base_url: address,
					model: model.trim(),
					max_tokens: maxTokens,
					enabled,
					api_key: apiKey.trim() || undefined
				};
				if (operation === 'test') {
					notice = (await testMascotSettings(input)).message;
					return;
				}
				apply(await saveMascotSettings(input));
				notice = '配置已保存，下一次对话即生效。';
			}
			window.dispatchEvent(new Event('mascotsettingschange'));
		} catch (err) {
			error = err instanceof ApiError ? err.message : '请求失败，请检查网络后重试。';
		} finally {
			action = null;
		}
	}

	function submit(event: SubmitEvent) {
		event.preventDefault();
		void run(event.submitter?.getAttribute('value') === 'test' ? 'test' : 'save');
	}
</script>

<section class="rounded-2xl border border-slate-200/80 bg-white p-5 sm:p-6">
	<div class="flex flex-wrap items-center gap-2">
		<h2 class="text-base font-bold text-slate-900">站娘 API 设置</h2>
		{#if saved}
			<span class="rounded-full px-2.5 py-1 text-xs font-medium {online ? 'bg-emerald-50 text-emerald-700' : 'bg-slate-100 text-slate-600'}">
				{online ? '已启用' : saved.enabled ? '待配置' : '已停用'}
			</span>
			<span class="text-xs text-slate-500">{saved.overridden ? '在线配置' : '服务器默认'}</span>
		{/if}
	</div>
	{#if saved}
		<form onsubmit={submit} oninput={() => { error = notice = ''; }} autocomplete="off">
			<fieldset disabled={action !== null} class="mt-4 grid min-w-0 gap-4 text-sm text-slate-700 sm:grid-cols-2">
				<label>
					站娘名称
					<input required maxlength="32" bind:value={name} />
				</label>
				<label>
					每次回复的最大 Token 数
					<input type="number" min="1" max="32768" step="1" required bind:value={maxTokens} />
				</label>
				<label class="min-w-0 sm:col-span-2">
					服务商（兼容 OpenAI Chat Completions）
					<select required value={custom ? 'custom' : baseUrl} onchange={(e) => selectProvider(e.currentTarget.value)}>
						{#each saved.allowed_base_urls as url (url)}
							<option value={url}>{providers[new URL(url).hostname] ?? '服务器预设'} · {url}</option>
						{/each}
						<option value="custom">自定义服务商</option>
					</select>
				</label>
				{#if custom}
					<div class="min-w-0 space-y-1.5 sm:col-span-2">
						<label class="block">
							自定义 API 地址
							<input type="url" inputmode="url" required maxlength="2048" spellcheck="false"
								placeholder="https://api.example.com/v1" autocomplete="off"
								value={baseUrl} oninput={(e) => editAddress(e.currentTarget.value)}
								aria-describedby="mascot-url-hint" />
						</label>
						<p id="mascot-url-hint" class="text-xs leading-5 text-slate-500">
							填写公网 HTTPS 基础地址，或粘贴以 /chat/completions 结尾的完整接口地址。密钥请单独填写。
						</p>
						{#if typeof saved.configured !== 'boolean'}
							<p class="text-xs text-amber-700">当前后端版本尚不支持自定义服务商，请更新并重启后端。</p>
						{/if}
					</div>
				{/if}
				<label>
					模型 ID
					<input required maxlength="128" bind:value={model} placeholder="填写服务商提供的模型 ID" />
				</label>
				<label>
					API Key
					<input type="password" maxlength="2048" autocomplete="new-password" spellcheck="false"
						bind:value={apiKey} required={needsKey}
						placeholder={changedProvider ? '切换服务后需填写新密钥' : saved.has_key ? '已设置，留空保留原密钥' : '粘贴服务商的密钥'} />
				</label>
				<div class="space-y-2 sm:col-span-2">
					<label class="inline-flex items-center gap-2 font-medium">
						<input type="checkbox" bind:checked={enabled} class="accent-pink-600" />
						启用站娘对话
					</label>
					<p class="text-xs leading-5 text-slate-500">
						测试会向所选模型发送一条简短请求，可能产生费用。保存后，站娘会将用户消息和近期对话发送给所选服务商。
					</p>
				</div>
				<div class="flex flex-wrap items-center gap-2 border-t border-slate-100 pt-4 sm:col-span-2">
					<button type="submit" value="save" class="bg-pink-600 text-white hover:bg-pink-700">
						{action === 'save' ? '保存中…' : '保存配置'}
					</button>
					<button type="submit" value="test" class="border border-slate-200 hover:bg-slate-50">
						{action === 'test' ? '测试中…' : '测试连接'}
					</button>
					{#if saved.overridden}
						<button type="button" onclick={() => run('reset')} class="text-slate-500 hover:text-rose-600 sm:ml-auto">
							恢复服务器默认
						</button>
					{/if}
				</div>
			</fieldset>
		</form>
	{:else if action === 'load'}
		<p class="mt-3 text-xs text-slate-500">正在读取设置…</p>
	{:else}
		<button type="button" class="mt-3 bg-slate-100" onclick={() => run('load')}>重新加载</button>
	{/if}
	{#if error}<p role="alert" class="mt-3 text-sm text-rose-600">{error}</p>{/if}
	{#if notice}<p role="status" class="mt-3 text-sm text-emerald-700">{notice}</p>{/if}
</section>

<style>
	input:not([type="checkbox"]), select {
		margin-top: 0.375rem;
		width: 100%;
		padding: 0.625rem 0.75rem;
		border: 1px solid #e2e8f0;
		border-radius: 0.75rem;
		background: white;
	}
	input:focus-visible, select:focus-visible {
		outline: 2px solid var(--primary-color);
	}
	button {
		cursor: pointer;
		border-radius: 0.75rem;
		padding: 0.5rem 1rem;
		font-size: 0.75rem;
		font-weight: 600;
	}
	fieldset:disabled button {
		cursor: wait;
		opacity: 0.6;
	}
</style>
