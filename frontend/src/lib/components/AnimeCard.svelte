<script lang="ts">
	import type { AnimeWeekday } from '$lib/api/client';

	let { item, idx, preview = false }: {
		item: AnimeWeekday['items'][number];
		idx: number;
		preview?: boolean;
	} = $props();
	let wide = $state(false);
	let failed = $state(false);

	function measure(event: Event) {
		const image = event.currentTarget as HTMLImageElement;
		wide = image.naturalWidth > 1.05 * image.naturalHeight;
	}
</script>

<a
	href={item.url}
	target="_blank"
	rel="noopener noreferrer"
	style="--stagger:{idx}"
	class="amine-post-card amine-card-enter group flex min-w-0 flex-col overflow-hidden"
>
	<div class="relative aspect-[3/4] w-full overflow-hidden bg-slate-100">
		{#if item.image && !failed}
			{#if wide}
				<img
					src={item.image}
					alt=""
					aria-hidden="true"
					referrerpolicy="no-referrer"
					class="absolute inset-0 h-full w-full scale-110 object-cover opacity-55 blur-md"
				/>
			{/if}
			<img
				src={item.image}
				alt={item.name_cn}
				loading={idx < 4 ? 'eager' : 'lazy'}
				fetchpriority={!preview && idx < 4 ? 'high' : 'auto'}
				decoding="async"
				referrerpolicy="no-referrer"
				onload={measure}
				onerror={() => (failed = true)}
				class="relative z-10 h-full w-full transition-transform duration-300 group-hover:scale-[1.04] {wide
					? 'object-contain p-1.5 drop-shadow-sm'
					: 'object-cover'}"
			/>
		{:else}
			<div class="flex h-full flex-col items-center justify-center gap-2 bg-gradient-to-br from-pink-50 to-sky-100 p-4 text-center">
				<span class="line-clamp-3 text-sm font-bold text-slate-700">{item.name_cn}</span>
				<span class="text-xs text-slate-500">暂无封面</span>
			</div>
		{/if}

		{#if item.score}
			<span class="absolute top-2.5 right-2.5 z-20 rounded-full bg-slate-900/75 px-2.5 py-0.5 text-[11px] font-bold text-amber-300 shadow-xs backdrop-blur-xs">
				★ {item.score.toFixed(1)}
			</span>
		{/if}
	</div>

	<div class="flex flex-1 flex-col {preview ? 'p-2.5' : 'p-3.5'}">
		<h3 class="line-clamp-2 [overflow-wrap:anywhere] text-[13px] font-bold leading-snug text-slate-800 transition-colors group-hover:text-[#F04E7C]">
			{item.name_cn}
		</h3>
		{#if !preview && item.name && item.name !== item.name_cn}
			<p class="mt-1 line-clamp-1 text-[11px] text-slate-400">{item.name}</p>
		{/if}
		{#if !preview}
			<div class="mt-auto flex items-center justify-between pt-2.5 text-[11px]">
				<span class="font-medium text-sky-600">{item.air_date || '热播中'}</span>
				<span class="text-slate-400 transition group-hover:translate-x-0.5 group-hover:text-[#F04E7C]">
					详情 →
				</span>
			</div>
		{/if}
	</div>
</a>
