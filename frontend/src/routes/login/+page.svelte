<script lang="ts">
	import { goto } from '$app/navigation';
	import { onMount } from 'svelte';
	import {
		ApiError,
		loginWithPassword,
		registerByEmail,
		resetPasswordByCode,
		sendEmailCode
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';

	type Mode = 'login' | 'register' | 'reset';

	function afterLogin(fallback: string) {
		const room = new URLSearchParams(location.search).get('draw');
		if (room === null) return fallback;
		return /^[A-Z0-9]{6}$/.test(room) ? '/draw?room=' + room : '/draw';
	}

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
	onMount(() => {
		if (new URLSearchParams(location.search).get('changed') === 'email') {
			noticeMsg = '邮箱换绑成功，所有设备已退出，请使用新邮箱重新登录。';
		}
	});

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
				await goto(afterLogin('/'));
			} else if (mode === 'register') {
				const user = await registerByEmail({
					email: email.trim(),
					username: username.trim(),
					password,
					code: code.trim()
				});
				auth.setUser(user);
				await goto(afterLogin('/profile'));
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
	<title>登录 / 注册 | E=mc² 动漫社</title>
</svelte:head>

<section class="flex flex-1 items-center justify-center py-6">
	<div class="w-full max-w-md space-y-5">
		<!-- Brand Header -->
		<div class="text-center">
			<img
				src="/logo.webp"
				alt="E=mc² 动漫社"
				width="56"
				height="56"
				class="mx-auto h-14 w-14 rounded-2xl object-cover shadow-md ring-2 ring-[#FF6B93]/35"
			/>
			<h1 class="mt-3 text-xl font-extrabold tracking-tight text-slate-800">
				欢迎来到 E=mc² 动漫社
			</h1>
			<p class="mt-1 text-xs text-slate-500">
				登录社团账号，发帖、追番讨论与结识同好
			</p>
		</div>

		<div class="amine-surface p-6 sm:p-8">
			<!-- Segmented Mode Switcher -->
			<div class="mb-6 grid grid-cols-3 rounded-xl bg-slate-100/90 p-1 text-xs font-bold">
				<button
					type="button"
					onclick={() => switchMode('login')}
					class="cursor-pointer rounded-lg py-2 transition-all duration-150 {mode === 'login'
						? 'bg-white text-[#F04E7C] shadow-xs'
						: 'text-slate-500 hover:text-slate-800'}"
				>
					密码登录
				</button>
				<button
					type="button"
					onclick={() => switchMode('register')}
					class="cursor-pointer rounded-lg py-2 transition-all duration-150 {mode === 'register'
						? 'bg-white text-[#F04E7C] shadow-xs'
						: 'text-slate-500 hover:text-slate-800'}"
				>
					邮箱注册
				</button>
				<button
					type="button"
					onclick={() => switchMode('reset')}
					class="cursor-pointer rounded-lg py-2 transition-all duration-150 {mode === 'reset'
						? 'bg-white text-[#F04E7C] shadow-xs'
						: 'text-slate-500 hover:text-slate-800'}"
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

			{#key mode}
				<form onsubmit={handleSubmit} class="amine-page-enter space-y-4">
					{#if mode === 'login'}
						<div class="text-sm">
							<label for="auth-identifier" class="block font-semibold text-slate-700">
								用户名或邮箱
							</label>
							<input
								id="auth-identifier"
								name="identifier"
								bind:value={identifier}
								required
								autocomplete="username"
								placeholder="请输入用户名或邮箱"
								class="amine-input mt-1.5 w-full rounded-xl px-3.5 py-2.5 text-sm"
							/>
						</div>
					{:else}
						<div class="text-sm">
							<label for="auth-email" class="block font-semibold text-slate-700">邮箱</label>
							<input
								id="auth-email"
								name="email"
								type="email"
								bind:value={email}
								required
								autocomplete="email"
								placeholder="you@example.com"
								class="amine-input mt-1.5 w-full rounded-xl px-3.5 py-2.5 text-sm"
							/>
						</div>

						<div class="text-sm">
							<label for="auth-code" class="block font-semibold text-slate-700">邮箱验证码</label>
							<div class="mt-1.5 flex gap-2">
								<input
									id="auth-code"
									name="code"
									bind:value={code}
									required
									maxlength={6}
									autocomplete="one-time-code"
									placeholder="6 位验证码"
									class="amine-input w-full rounded-xl px-3.5 py-2.5 text-sm"
								/>
								<button
									type="button"
									disabled={sendingCode || cooldown > 0}
									onclick={handleSendCode}
									class="shrink-0 cursor-pointer rounded-xl bg-slate-800 px-3.5 py-2.5 text-xs font-bold text-white transition hover:bg-slate-900 disabled:cursor-not-allowed disabled:opacity-50"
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
							<div class="text-sm">
								<label for="auth-username" class="block font-semibold text-slate-700">
									昵称 / 用户名
								</label>
								<input
									id="auth-username"
									name="username"
									bind:value={username}
									required
									maxlength={50}
									autocomplete="nickname"
									placeholder="社区展示昵称"
									class="amine-input mt-1.5 w-full rounded-xl px-3.5 py-2.5 text-sm"
								/>
							</div>
						{/if}
					{/if}

					<div class="text-sm">
						<label for="auth-password" class="block font-semibold text-slate-700">
							{mode === 'reset' ? '新密码' : '密码'}
						</label>
						<input
							id="auth-password"
							name="password"
							type="password"
							bind:value={password}
							required
							minlength={8}
							maxlength={128}
							autocomplete={mode === 'login' ? 'current-password' : 'new-password'}
							placeholder={mode === 'login' ? '请输入密码' : '至少 8 位，含大小写字母与数字'}
							class="amine-input mt-1.5 w-full rounded-xl px-3.5 py-2.5 text-sm"
						/>
					</div>

					<button
						type="submit"
						disabled={busy}
						class="amine-btn-primary w-full cursor-pointer rounded-xl py-2.5 text-sm font-bold disabled:cursor-not-allowed disabled:opacity-60"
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
			{/key}
		</div>
	</div>
</section>
