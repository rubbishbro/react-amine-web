<script lang="ts">
	let {
		onSelect,
		align = 'left',
		placement = 'bottom'
	}: {
		onSelect: (text: string) => void;
		align?: 'left' | 'right';
		placement?: 'bottom' | 'top';
	} = $props();

	let open = $state(false);
	let activeTab = $state<'kaomoji' | 'emoji'>('kaomoji');
	let containerEl = $state<HTMLElement | null>(null);

	const KAOMOJIS = [
		'(´・ω・`)',
		'(｡･ω･｡)',
		'(๑•̀ㅂ•́)و✧',
		'(ﾉ>ω<)ﾉ',
		'(つ´ω`)つ',
		'(〃∀〃)',
		'(o゜▽゜)o☆',
		'(╯°□°)╯︵ ┻━┻',
		'Σ(っ °Д °;)っ',
		'_(´ཀ`」 ∠)_',
		'( ˘•ω•˘ )',
		'orz'
	];

	const EMOJIS = [
		'👍',
		'❤️',
		'😂',
		'🔥',
		'✨',
		'🎉',
		'👏',
		'🤔',
		'😭',
		'🙏',
		'⭐',
		'🌸',
		'🎬',
		'🎮',
		'💻',
		'📌'
	];

	function pick(item: string) {
		onSelect(item);
		open = false;
	}

	$effect(() => {
		if (!open) return;
		const onDocClick = (e: MouseEvent) => {
			if (containerEl && !containerEl.contains(e.target as Node)) {
				open = false;
			}
		};
		const onKey = (e: KeyboardEvent) => {
			if (e.key === 'Escape') open = false;
		};
		document.addEventListener('click', onDocClick);
		window.addEventListener('keydown', onKey);
		return () => {
			document.removeEventListener('click', onDocClick);
			window.removeEventListener('keydown', onKey);
		};
	});
</script>

<div bind:this={containerEl} class="relative inline-block">
	<button
		type="button"
		onclick={() => (open = !open)}
		aria-expanded={open}
		title="插入颜文字或表情"
		class="cursor-pointer rounded-lg px-2 py-1 text-xs font-medium text-slate-600 transition hover:bg-white hover:text-[#F04E7C] {open
			? 'bg-[#FFF0F5] text-[#F04E7C] ring-1 ring-[#FF6B93]/25'
			: ''}"
	>
		(｡･ω･｡) 表情
	</button>

	{#if open}
		<div
			class="absolute z-50 w-72 rounded-2xl border border-slate-200 bg-white p-2.5 shadow-xl {placement === 'top'
				? 'bottom-full mb-2'
				: 'mt-1.5'} {align === 'right' ? 'right-0' : 'left-0'}"
		>
			<div class="mb-2 flex items-center gap-1 border-b border-slate-100 pb-1.5 text-[11px] font-bold">
				<button
					type="button"
					onclick={() => (activeTab = 'kaomoji')}
					class="cursor-pointer rounded-lg px-2.5 py-1 transition {activeTab === 'kaomoji'
						? 'bg-[#FFF0F5] text-[#F04E7C]'
						: 'text-slate-500 hover:text-slate-800'}"
				>
					颜文字
				</button>
				<button
					type="button"
					onclick={() => (activeTab = 'emoji')}
					class="cursor-pointer rounded-lg px-2.5 py-1 transition {activeTab === 'emoji'
						? 'bg-[#FFF0F5] text-[#F04E7C]'
						: 'text-slate-500 hover:text-slate-800'}"
				>
					常用表情
				</button>
			</div>

			{#if activeTab === 'kaomoji'}
				<div class="grid grid-cols-2 gap-1">
					{#each KAOMOJIS as item (item)}
						<button
							type="button"
							onclick={() => pick(item)}
							class="cursor-pointer truncate rounded-lg px-2 py-1.5 text-left text-xs text-slate-700 transition hover:bg-[#FFF0F5] hover:text-[#F04E7C]"
						>
							{item}
						</button>
					{/each}
				</div>
			{:else}
				<div class="grid grid-cols-8 gap-1">
					{#each EMOJIS as item (item)}
						<button
							type="button"
							onclick={() => pick(item)}
							class="flex h-8 w-8 cursor-pointer items-center justify-center rounded-lg text-base transition hover:bg-[#FFF0F5]"
						>
							{item}
						</button>
					{/each}
				</div>
			{/if}
		</div>
	{/if}
</div>
