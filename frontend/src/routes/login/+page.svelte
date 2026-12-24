<script lang="ts">
	import { goto } from '$app/navigation';
	import {
		ApiError,
		loginWithPassword,
		registerByEmail,
		resetPasswordByCode,
		sendEmailCode
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';

	type Mode = 'login' | 'register' | 'reset';

	let mode = $state<Mode>('login');
	let identifier = $state('');
	let email = $state('');
	let username = $state('');
	let password = $state('');
	let code = $state('');
	let busy = $state(false);
	let sendingCode = $state(false);
	let cooldown = $state(0);
	let errorMsg = $state('');
	let noticeMsg = $state('');

	let timer: ReturnType<typeof setInterval> | null = null;

	function startCooldown(seconds: number) {
		cooldown = seconds;
		if (timer) clearInterval(timer);
		timer = setInterval(() => {
			cooldown -= 1;
			if (cooldown <= 0 && timer) {
				clearInterval(timer);
				timer = null;
			}
		}, 1000);
	}

	function switchMode(next: Mode, keepNotice = false) {
		mode = next;
		errorMsg = '';
		if (!keepNotice) noticeMsg = '';
	}

	async function handleSendCode() {
		errorMsg = '';
		noticeMsg = '';
		if (!email.trim()) {
			errorMsg = '请先填写邮箱';
			return;
		}
		sendingCode = true;
		try {
			const purpose = mode === 'register' ? 'register' : 'reset_password';
			const res = await sendEmailCode(email.trim(), purpose);
			startCooldown(60);
			noticeMsg = res.debug_code
				? `${res.message}（开发调试码：${res.debug_code}）`
				: res.message;
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '验证码发送失败';
			if (err instanceof ApiError && err.retryAfter > 0) {
				startCooldown(err.retryAfter);
			}
		} finally {
			sendingCode = false;
		}
	}

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		errorMsg = '';
		noticeMsg = '';
		busy = true;
		try {
			if (mode === 'login') {
				const user = await loginWithPassword(identifier.trim(), password);
				auth.setUser(user);
				await goto('/');
			} else if (mode === 'register') {
				const user = await registerByEmail({
					email: email.trim(),
					username: username.trim(),
					password,
					code: code.trim()
				});
				auth.setUser(user);
				await goto('/profile');
			} else {
				const res = await resetPasswordByCode({
					email: email.trim(),
					code: code.trim(),
					new_password: password
				});
				password = '';
				code = '';
				noticeMsg = res.message;
				switchMode('login', true);
			}
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '操作失败，请稍后重试';
		} finally {
			busy = false;
		}
	}
</script>

<svelte:head>
	<title>登录 / 注册 | LNSY 动漫社</title>
</svelte:head>

<section class="mx-auto max-w-md">
	<div class="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-xs sm:p-8">
		<div class="mb-6 flex rounded-xl bg-slate-100 p-1 text-xs font-semibold">
			<button
				type="button"
				onclick={() => switchMode('login')}
				class="flex-1 cursor-pointer rounded-lg py-2 transition {mode === 'login'
					? 'bg-white text-pink-600 shadow-xs'
					: 'text-slate-600 hover:text-slate-900'}"
			>
				密码登录
			</button>
			<button
				type="button"
				onclick={() => switchMode('register')}
				class="flex-1 cursor-pointer rounded-lg py-2 transition {mode === 'register'
					? 'bg-white text-pink-600 shadow-xs'
					: 'text-slate-600 hover:text-slate-900'}"
			>
				邮箱注册
			</button>
			<button
				type="button"
				onclick={() => switchMode('reset')}
				class="flex-1 cursor-pointer rounded-lg py-2 transition {mode === 'reset'
					? 'bg-white text-pink-600 shadow-xs'
					: 'text-slate-600 hover:text-slate-900'}"
			>
				找回密码
			</button>
		</div>

		{#if noticeMsg}
			<div class="mb-4 rounded-xl border border-emerald-200 bg-emerald-50 px-3.5 py-2.5 text-xs text-emerald-700">
				{noticeMsg}
			</div>
		{/if}

		{#if errorMsg}
			<div class="mb-4 rounded-xl border border-rose-200 bg-rose-50 px-3.5 py-2.5 text-xs text-rose-700">
				{errorMsg}
			</div>
		{/if}

		<form onsubmit={handleSubmit} class="space-y-4">
			{#if mode === 'login'}
				<label class="block text-sm">
					<span class="font-medium text-slate-700">用户名或邮箱</span>
					<input
						bind:value={identifier}
						required
						autocomplete="username"
						placeholder="请输入用户名或邮箱"
						class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2.5 text-sm outline-none focus:border-pink-500"
					/>
				</label>
			{:else}
				<label class="block text-sm">
					<span class="font-medium text-slate-700">邮箱</span>
					<input
						type="email"
						bind:value={email}
						required
						autocomplete="email"
						placeholder="you@example.com"
						class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2.5 text-sm outline-none focus:border-pink-500"
					/>
				</label>

				<div class="text-sm">
					<span class="font-medium text-slate-700">邮箱验证码</span>
					<div class="mt-1 flex gap-2">
						<input
							bind:value={code}
							required
							maxlength={6}
							placeholder="6 位验证码"
							class="w-full rounded-xl border border-slate-200 px-3.5 py-2.5 text-sm outline-none focus:border-pink-500"
						/>
						<button
							type="button"
							disabled={sendingCode || cooldown > 0}
							onclick={handleSendCode}
							class="shrink-0 cursor-pointer rounded-xl bg-slate-900 px-3.5 py-2.5 text-xs font-semibold text-white transition hover:bg-slate-800 disabled:cursor-not-allowed disabled:opacity-50"
						>
							{#if cooldown > 0}
								{cooldown}s
							{:else if sendingCode}
								发送中...
							{:else}
								获取验证码
							{/if}
						</button>
					</div>
				</div>

				{#if mode === 'register'}
					<label class="block text-sm">
						<span class="font-medium text-slate-700">昵称 / 用户名</span>
						<input
							bind:value={username}
							required
							maxlength={50}
							placeholder="社区展示昵称"
							class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2.5 text-sm outline-none focus:border-pink-500"
						/>
					</label>
				{/if}
			{/if}

			<label class="block text-sm">
				<span class="font-medium text-slate-700">{mode === 'reset' ? '新密码' : '密码'}</span>
				<input
					type="password"
					bind:value={password}
					required
					minlength={8}
					maxlength={128}
					autocomplete={mode === 'login' ? 'current-password' : 'new-password'}
					placeholder={mode === 'login' ? '请输入密码' : '至少 8 位，含大小写字母与数字'}
					class="mt-1 w-full rounded-xl border border-slate-200 px-3.5 py-2.5 text-sm outline-none focus:border-pink-500"
				/>
			</label>

			<button
				type="submit"
				disabled={busy}
				class="w-full cursor-pointer rounded-xl bg-pink-600 py-2.5 text-sm font-semibold text-white transition hover:bg-pink-700 disabled:cursor-not-allowed disabled:opacity-60"
			>
				{#if busy}
					处理中...
				{:else if mode === 'login'}
					登录
				{:else if mode === 'register'}
					完成注册
				{:else}
					重置密码
				{/if}
			</button>
		</form>
	</div>
</section>
