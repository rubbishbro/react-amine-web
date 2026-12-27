<script lang="ts">
	export type TocItem = {
		id: string;
		text: string;
		level: number;
	};

	let {
		items,
		activeId = '',
		variant = 'desktop'
	}: {
		items: TocItem[];
		activeId?: string;
		variant?: 'desktop' | 'mobile';
	} = $props();
</script>

{#if items.length >= 2}
	{#if variant === 'mobile'}
		<details class="amine-surface px-4 py-3 text-xs xl:hidden">
			<summary class="cursor-pointer font-bold text-slate-700 select-none">
				📑 本文目录（{items.length} 节）
			</summary>
			<nav class="mt-2.5 space-y-1 border-t border-slate-100 pt-2">
				{#each items as item (item.id)}
					<a
						href="#{item.id}"
						class="block truncate rounded-lg py-1 text-slate-600 transition hover:text-[#F04E7C] {item.level === 3
							? 'pl-5'
							: item.level === 2
								? 'pl-2.5'
								: 'pl-1 font-semibold'}"
					>
						{item.text}
					</a>
				{/each}
			</nav>
		</details>
	{:else}
		<aside aria-label="文章目录" class="amine-surface sticky top-20 hidden p-4 xl:block">
			<div class="mb-2.5 flex items-center gap-1.5 text-xs font-extrabold text-slate-700">
				<span class="h-3.5 w-1 rounded-full bg-[#FF6B93]"></span>
				<span>本文目录</span>
			</div>
			<nav class="space-y-1 text-xs">
				{#each items as item (item.id)}
					<a
						href="#{item.id}"
						class="block truncate rounded-lg py-1 transition {item.level === 3
							? 'pl-5'
							: item.level === 2
								? 'pl-2.5'
								: 'pl-1.5 font-semibold'} {activeId === item.id
							? 'bg-[#FFF0F5] font-bold text-[#F04E7C]'
							: 'text-slate-500 hover:bg-slate-50 hover:text-slate-800'}"
					>
						{item.text}
					</a>
				{/each}
			</nav>
		</aside>
	{/if}
{/if}
