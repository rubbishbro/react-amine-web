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
	let activeDay = $derived(selectedIdx ?? todayWeekdayIndex(data.days));
	let currentDay = $derived(data.days[activeDay] ?? null);
</script>

<svelte:head>
	<title>季度新番 | E=mc² 动漫社</title>
</svelte:head>

<section class="space-y-6">
	<div class="amine-welcome-banner px-6 py-6 text-white sm:px-8">
		<h1 class="text-2xl font-extrabold tracking-wide sm:text-3xl">📺 季度新番放送表</h1>
		<p class="mt-1.5 text-sm text-white/95">
			高清番剧海报按日按需加载，极速切换 · 数据来源：Bangumi 番组计划（服务端 Moka 毫秒缓存）
		</p>
	</div>

	{#if data.error}
		<div class="rounded-2xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-800">
			{data.error}
		</div>
	{:else if data.days.length > 0}
		<div class="flex flex-wrap gap-2">
			{#each data.days as day, idx (day.weekday_id ?? idx)}
				<button
					type="button"
					onclick={() => (selectedIdx = idx)}
					class="cursor-pointer rounded-full px-4 py-1.5 text-xs font-bold transition {activeDay === idx
						? 'bg-[#FF85A1] text-white shadow-xs'
						: 'bg-white text-[#4A4A4A] ring-1 ring-slate-200/80 hover:bg-[#FFF0F3] hover:text-[#FF85A1]'}"
				>
					{day.weekday_cn || `周${idx + 1}`}
					<span class="ml-1 opacity-75">({day.items.length})</span>
				</button>
			{/each}
		</div>

		{#if currentDay}
			<div class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4">
				{#each currentDay.items as item, idx (item.id ?? item.name)}
					<a
						href={item.url}
						target="_blank"
						rel="noopener noreferrer"
						class="amine-post-card group overflow-hidden"
					>
						<div class="relative aspect-[3/4] w-full overflow-hidden bg-slate-100">
							{#if item.image}
								<img
									src={item.image}
									alt={item.name_cn}
									loading={idx < 4 ? 'eager' : 'lazy'}
									fetchpriority={idx < 4 ? 'high' : 'auto'}
									decoding="async"
									referrerpolicy="no-referrer"
									class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-105"
								/>
							{/if}

							{#if item.score}
								<span class="absolute top-2 right-2 rounded-full bg-black/65 px-2 py-0.5 text-[11px] font-bold text-amber-300 backdrop-blur-xs">
									★ {item.score.toFixed(1)}
								</span>
							{/if}
						</div>

						<div class="p-3">
							<h2 class="line-clamp-2 text-sm font-bold text-[#4A4A4A] transition-colors group-hover:text-[#FF85A1]">
								{item.name_cn}
							</h2>
							{#if item.name && item.name !== item.name_cn}
								<p class="mt-0.5 line-clamp-1 text-[11px] text-slate-400">{item.name}</p>
							{/if}
							{#if item.air_date}
								<p class="mt-1 text-[11px] text-[#4CC9F0] font-medium">{item.air_date}</p>
							{/if}
						</div>
					</a>
				{/each}
			</div>
		{/if}
	{/if}

	{#if data.posts.length > 0}
		<div class="space-y-3 pt-2">
			<h2 class="text-lg font-bold text-[#4A4A4A]">💬 社团新番讨论</h2>
			<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each data.posts as post (post.id)}
					<a href="/post/{post.id}" class="amine-post-card group flex flex-col p-4">
						<h3 class="line-clamp-2 text-sm font-bold text-[#4A4A4A] group-hover:text-[#FF85A1]">
							{post.title}
						</h3>
						{#if post.summary}
							<p class="mt-1.5 line-clamp-2 flex-1 text-xs text-slate-500">{post.summary}</p>
						{/if}
						<div class="mt-3 flex items-center justify-between text-[11px] text-slate-400">
							<span>{post.author?.username ?? '匿名社员'}</span>
							<span>♥ {post.likes} · 💬 {post.replies}</span>
						</div>
					</a>
				{/each}
			</div>
		</div>
	{/if}
</section>
