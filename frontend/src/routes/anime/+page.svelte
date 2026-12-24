<script lang="ts">
	import type { PageData } from './$types';

	let { data }: { data: PageData } = $props();

	// Default to today's weekday (Bangumi: 1=Mon .. 7=Sun -> index 0..6)
	function todayWeekdayIndex(days: PageData['days']): number {
		const jsDay = new Date().getDay(); // 0=Sun..6=Sat
		const bgmId = jsDay === 0 ? 7 : jsDay;
		const found = days.findIndex((d) => d.weekday_id === bgmId);
		return found >= 0 ? found : 0;
	}

	let selectedIdx = $state<number | null>(null);
	let todayIdx = $derived(todayWeekdayIndex(data.days));
	let activeDay = $derived(selectedIdx ?? todayIdx);
	let currentDay = $derived(data.days[activeDay] ?? null);

	// Track landscape 16:9 covers so we use object-contain over a blurred backdrop instead of cropping title text
	let wideCovers = $state<Record<string, boolean>>({});
	let failedCovers = $state<Record<string, boolean>>({});

	function coverKeyOf(item: { id?: number | null; name?: string | null }): string {
		return String(item.id ?? item.name ?? '');
	}

	function isWideCover(item: { id?: number | null; name?: string | null }): boolean {
		return Boolean(wideCovers[coverKeyOf(item)]);
	}

	function handleCoverLoad(item: { id?: number | null; name?: string | null }, event: Event) {
		const key = coverKeyOf(item);
		const img = event.currentTarget as HTMLImageElement;
		if (img.naturalWidth > img.naturalHeight * 1.05 && !wideCovers[key]) {
			wideCovers = { ...wideCovers, [key]: true };
		}
	}
</script>

<svelte:head>
	<title>季度新番 | E=mc² 动漫社</title>
</svelte:head>

<section class="space-y-6">
	<!-- Hero Banner -->
	<div class="amine-welcome-banner px-6 py-7 text-white sm:px-9 sm:py-8">
		<div class="relative z-10 flex flex-wrap items-center justify-between gap-4">
			<div>
				<div class="mb-2 inline-flex items-center gap-1.5 rounded-full bg-white/18 px-3 py-0.5 text-[11px] font-bold text-white ring-1 ring-white/30">
					<span>📺</span>
					<span>放送资料来自 <a class="underline" href="https://daily.animecat.top/" target="_blank" rel="noreferrer">Animecat</a> 与 <a class="underline" href="https://bgm.tv/" target="_blank" rel="noreferrer">Bangumi 番组计划</a></span>
				</div>
				<h1 class="text-2xl font-extrabold tracking-tight drop-shadow-xs sm:text-3xl">
					季度新番放送表
				</h1>
				<p class="mt-1.5 text-sm text-white/92">
					选择星期查看当天放送的作品，点击海报查看番剧详情。
				</p>
			</div>

			{#if currentDay}
				<div class="rounded-2xl bg-white/16 px-4 py-2.5 text-right ring-1 ring-white/30 backdrop-blur-xs">
					<div class="text-lg font-extrabold leading-tight">{currentDay.weekday_cn}</div>
					<div class="text-[11px] text-white/90">共 {currentDay.items.length} 部新番放送</div>
				</div>
			{/if}
		</div>
	</div>

	{#if data.error}
		<div class="rounded-2xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-800">
			{data.error}
		</div>
	{:else if data.days.length > 0}
		<!-- Weekday Tabs -->
		<div class="flex flex-wrap items-center gap-2" role="tablist" aria-label="按星期筛选新番">
			{#each data.days as day, idx (day.weekday_id ?? idx)}
				<button
					type="button"
					role="tab"
					aria-selected={activeDay === idx}
					onclick={() => (selectedIdx = idx)}
					class="inline-flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-bold transition-all duration-150 {activeDay === idx
						? 'amine-btn-primary'
						: 'border border-slate-200 bg-white text-slate-600 hover:border-[#FF6B93]/40 hover:bg-[#FFF0F5] hover:text-[#F04E7C]'}"
				>
					{#if idx === todayIdx}
						<span
							class="h-1.5 w-1.5 rounded-full {activeDay === idx ? 'bg-white' : 'bg-[#FF6B93]'}"
							title="今日放送"
						></span>
					{/if}
					<span>{day.weekday_cn || `周${idx + 1}`}</span>
					<span class="opacity-75">({day.items.length})</span>
				</button>
			{/each}
		</div>

		{#if currentDay}
			{#key activeDay}
				<div class="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4">
					{#each currentDay.items as item, idx (item.id ?? item.name)}
						<a
							href={item.url}
							target="_blank"
							rel="noopener noreferrer"
							style="--stagger:{idx}"
							class="amine-post-card amine-card-enter group flex flex-col overflow-hidden"
						>
							<div class="relative aspect-[3/4] w-full overflow-hidden bg-slate-100">
								{#if item.image && !failedCovers[coverKeyOf(item)]}
									{#if isWideCover(item)}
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
										fetchpriority={idx < 4 ? 'high' : 'auto'}
										decoding="async"
										referrerpolicy="no-referrer"
										onload={(e) => handleCoverLoad(item, e)}
										onerror={() => (failedCovers[coverKeyOf(item)] = true)}
										class="relative z-10 h-full w-full transition-transform duration-300 group-hover:scale-[1.04] {isWideCover(item)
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

							<div class="flex flex-1 flex-col p-3.5">
								<h2 class="line-clamp-2 text-[13px] font-bold leading-snug text-slate-800 transition-colors group-hover:text-[#F04E7C]">
									{item.name_cn}
								</h2>
								{#if item.name && item.name !== item.name_cn}
									<p class="mt-1 line-clamp-1 text-[11px] text-slate-400">{item.name}</p>
								{/if}
								<div class="mt-auto flex items-center justify-between pt-2.5 text-[11px]">
									<span class="font-medium text-sky-600">{item.air_date || '热播中'}</span>
									<span class="text-slate-400 transition group-hover:translate-x-0.5 group-hover:text-[#F04E7C]">
										详情 →
									</span>
								</div>
							</div>
						</a>
					{/each}
				</div>
			{/key}
		{/if}
	{/if}

	{#if data.posts.length > 0}
		<div class="space-y-3.5 pt-2">
			<div class="flex items-center justify-between">
				<h2 class="text-base font-extrabold text-slate-800">💬 社团新番讨论</h2>
				<a
					href="/?category={encodeURIComponent('季度新番')}"
					class="text-xs font-semibold text-[#F04E7C] hover:underline"
				>
					查看全部 →
				</a>
			</div>
			<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each data.posts as post (post.id)}
					<a href="/post/{post.id}" class="amine-post-card group flex flex-col p-4">
						<h3 class="line-clamp-2 text-sm font-bold text-slate-800 transition-colors group-hover:text-[#F04E7C]">
							{post.title}
						</h3>
						{#if post.summary}
							<p class="mt-1.5 line-clamp-2 flex-1 text-xs leading-relaxed text-slate-500">
								{post.summary}
							</p>
						{/if}
						<div class="mt-3 flex items-center justify-between border-t border-slate-100 pt-2.5 text-[11px] text-slate-400">
							<span class="font-semibold text-slate-600">{post.author?.username ?? '匿名社员'}</span>
							<span>♥ {post.likes} · 💬 {post.replies}</span>
						</div>
					</a>
				{/each}
			</div>
		</div>
	{/if}
</section>
