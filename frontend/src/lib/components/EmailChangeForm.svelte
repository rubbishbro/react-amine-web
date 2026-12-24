<script lang="ts">
	import { goto } from '$app/navigation';
	import { ApiError, requestEmailChange, confirmEmailChange } from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';

	let { email }: { email: string } = $props();
	let open = $state(false);
	let target = $state('');
	let password = $state('');
	let oldCode = $state('');
	let newCode = $state('');
	let sent = $state(false);
	let busy = $state(false);
	let cooldown = $state(0);
	let info = $state('');
	let error = $state('');

	$effect(() => {
		if (cooldown > 0) {
			const timer = setTimeout(() => cooldown--, 1000);
			return () => clearTimeout(timer);
		}
	});

	function restart() {
		sent = false;
		password = oldCode = newCode = info = error = '';
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (busy) return;
		error = '';
		busy = true;
		try {
			if (!sent) {
				if (target.trim().toLowerCase() === email.trim().toLowerCase()) {
					error = '新邮箱与当前邮箱相同';
					return;
				}
				const result = await requestEmailChange(target.trim(), password);
				password = '';
				cooldown = result.cooldown_seconds;
				info = `两封验证码已发送，请在 ${Math.ceil(result.expires_in_seconds / 60)} 分钟内完成验证。`;
				if (result.debug_codes) info += ` 开发调试码（原邮箱 / 新邮箱）${result.debug_codes.join(' / ')}`;
				sent = true;
			} else {
				await confirmEmailChange(target.trim(), oldCode, newCode);
				auth.setUser(null);
				await goto('/login?changed=email', { replaceState: true });
			}
		} catch (err) {
			error = err instanceof ApiError ? err.message : '操作失败，请检查网络后重试';
			if (err instanceof ApiError && err.retryAfter) cooldown = err.retryAfter;
		} finally {
			busy = false;
		}
	}
</script>

<section class="amine-surface space-y-3 p-5">
	<div class="flex items-center justify-between gap-3">
		<h2 class="text-sm font-bold text-slate-800">绑定邮箱</h2>
		<button type="button" class="cursor-pointer text-xs font-bold text-[#d63468]" disabled={busy}
			aria-expanded={open} onclick={() => { restart(); target = ''; open = !open; }}>
			{open ? '取消' : '更换邮箱'}
		</button>
	</div>
	{#if open}
		<p class="text-xs leading-5 text-slate-500">
			请先保存其他资料。换绑需要验证当前密码、原邮箱和新邮箱，成功后所有设备将退出登录。
		</p>
		<form onsubmit={submit}>
			<fieldset disabled={busy} class="space-y-3 text-sm text-slate-700">
				{#if sent}
					<p role="status" class="text-xs text-emerald-700">{info}</p>
					<label class="block break-all">原邮箱验证码 · {email}
						<input class="amine-input mt-1 w-full rounded-xl px-3 py-2" required pattern={'[0-9]{6}'} maxlength="6" inputmode="numeric" autocomplete="off" bind:value={oldCode} />
					</label>
					<label class="block break-all">新邮箱验证码 · {target}
						<input class="amine-input mt-1 w-full rounded-xl px-3 py-2" required pattern={'[0-9]{6}'} maxlength="6" inputmode="numeric" autocomplete="off" bind:value={newCode} />
					</label>
				{:else}
					<label class="block">新邮箱
						<input class="amine-input mt-1 w-full rounded-xl px-3 py-2" required type="email" maxlength="254" autocomplete="email" bind:value={target} />
					</label>
					<label class="block">当前密码
						<input class="amine-input mt-1 w-full rounded-xl px-3 py-2" required type="password" autocomplete="current-password" bind:value={password} />
					</label>
				{/if}
				{#if error}<p class="text-xs text-rose-600" role="alert">{error}</p>{/if}
				<div class="flex flex-wrap items-center gap-3">
					<button type="submit" disabled={!sent && cooldown > 0} class="amine-btn-primary rounded-xl px-4 py-2 text-xs font-bold disabled:opacity-50">
						{busy ? '处理中…' : sent ? '确认换绑并重新登录' : cooldown ? `${cooldown} 秒后可重发` : '向新旧邮箱发送验证码'}
					</button>
					{#if sent}
						<button type="button" class="cursor-pointer text-xs text-slate-600" onclick={restart}>修改邮箱或重新发送</button>
					{/if}
				</div>
			</fieldset>
		</form>
	{/if}
</section>
