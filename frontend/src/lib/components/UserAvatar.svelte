<script lang="ts">
	const AVATAR_PALETTE = [
		'#f43f5e',
		'#8b5cf6',
		'#0ea5e9',
		'#10b981',
		'#f59e0b',
		'#ec4899',
		'#6366f1'
	];

	let {
		src = null,
		name = '匿',
		size = 32,
		className = ''
	}: {
		src?: string | null;
		name?: string | null;
		size?: number;
		className?: string;
	} = $props();

	let broken = $state(false);

	$effect(() => {
		void src;
		broken = false;
	});

	let displayName = $derived((name ?? '').trim() || '匿');
	let initial = $derived(displayName.slice(0, 1).toUpperCase());
	let bgColor = $derived.by(() => {
		let hash = 0;
		for (let i = 0; i < displayName.length; i++) {
			hash = (hash * 31 + displayName.charCodeAt(i)) >>> 0;
		}
		return AVATAR_PALETTE[hash % AVATAR_PALETTE.length];
	});
	let fontSize = $derived(Math.max(8, Math.round(size * 0.42)));
</script>

{#if src && !broken}
	<img
		{src}
		alt={displayName}
		width={size}
		height={size}
		loading="lazy"
		onerror={() => (broken = true)}
		style="width:{size}px;height:{size}px"
		class="shrink-0 rounded-full object-cover {className}"
	/>
{:else}
	<span
		aria-hidden="true"
		style="width:{size}px;height:{size}px;background:{bgColor};font-size:{fontSize}px"
		class="inline-flex shrink-0 items-center justify-center rounded-full font-extrabold text-white select-none {className}"
	>
		{initial}
	</span>
{/if}
