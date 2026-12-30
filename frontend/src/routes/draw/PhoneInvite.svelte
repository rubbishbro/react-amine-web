<script lang="ts">
	let {url, room = false}: {url: string; room?: boolean} = $props();
	let dialog: HTMLDialogElement;
	let image = $state('');
	let failed = $state(false);
	async function show() {
		dialog.showModal();
		try {
			const {renderSVG} = await import('uqr');
			image = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(renderSVG(url, {border:4, pixelSize:6, ecc:'M'}));
		} catch {
			failed = true;
		}
	}
</script>

<button type="button" class="inline-flex items-center gap-1.5 rounded-full bg-violet-100 px-3 py-1.5 text-xs font-bold text-violet-700 hover:bg-violet-200" onclick={show}>
	<svg viewBox="0 0 20 20" class="size-4" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
		<path d="M2 2h6v6H2zM12 2h6v6h-6zM2 12h6v6H2zM12 11v4h4v4m2-8v2m-7 5h2"/>
	</svg>
	{room ? '扫码邀请' : '手机预览'}
</button>
<dialog bind:this={dialog} class="m-auto w-[min(92vw,350px)] rounded-3xl bg-white p-6 text-center text-slate-800 shadow-xl backdrop:bg-slate-900/50" aria-label="手机扫码">
	<h2 class="text-lg font-extrabold">{room ? '扫码加入房间' : '手机扫码预览'}</h2>
	<p class="mt-1 text-sm text-slate-500">让手机与电脑连接同一局域网</p>
	{#if image}
		<img src={image} width="236" height="236" class="mx-auto" alt="本次局域网测试二维码" />
	{:else if failed}
		<p class="my-6 text-sm">请使用启动窗口中的地址和配对码</p>
	{:else}
		<p class="my-6 text-sm">正在生成二维码…</p>
	{/if}
	{#if room}<p class="mb-2 text-sm font-semibold text-violet-700">一起玩时，请在手机上登录另一个测试账号。</p>{/if}
	<p class="text-xs leading-5 text-slate-500">二维码含本次启动的配对码，仅分享给可信设备。请勿在手机测试站输入真实 API Key。</p>
	<button class="amine-btn-primary mt-4 w-full rounded-xl py-2 text-sm font-bold" onclick={() => dialog.close()}>关闭</button>
</dialog>
