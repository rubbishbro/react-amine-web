<script lang="ts">
	import { lightbox } from '$lib/stores/lightbox.svelte';

	$effect(() => {
		if (!lightbox.current) return;
		const onKey = (e: KeyboardEvent) => {
			if (e.key === 'Escape') lightbox.close();
		};
		window.addEventListener('keydown', onKey);
		return () => window.removeEventListener('keydown', onKey);
	});
</script>

{#if lightbox.current}
	<div
		role="dialog"
		aria-modal="true"
		aria-label="图片放大预览"
		tabindex="-1"
		onclick={(e) => {
			if (e.target === e.currentTarget) lightbox.close();
		}}
		onkeydown={(e) => {
			if (e.key === 'Escape') lightbox.close();
		}}
		class="fixed inset-0 z-[100] flex flex-col items-center justify-center bg-slate-950/88 p-4 backdrop-blur-sm"
	>
		<div class="mb-3 flex w-full max-w-5xl items-center justify-between text-xs text-white/90">
			<span class="truncate pr-4 font-medium">{lightbox.current.alt}</span>
			<div class="flex shrink-0 items-center gap-2">
				<a
					href={lightbox.current.src}
					target="_blank"
					rel="noopener noreferrer"
					class="rounded-full bg-white/15 px-3 py-1 font-semibold transition hover:bg-white/25"
				>
					新窗口查看原图 ↗
				</a>
				<button
					type="button"
					onclick={() => lightbox.close()}
					class="flex h-8 w-8 cursor-pointer items-center justify-center rounded-full bg-white/15 text-sm font-bold transition hover:bg-white/30"
					aria-label="关闭预览"
				>
					✕
				</button>
			</div>
		</div>
		<img
			src={lightbox.current.src}
			alt={lightbox.current.alt}
			class="max-h-[84vh] max-w-[92vw] rounded-2xl object-contain shadow-2xl"
		/>
	</div>
{/if}
