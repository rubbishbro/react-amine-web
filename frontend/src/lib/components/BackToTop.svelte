<script lang="ts">
	import { onMount } from 'svelte';

	let visible = $state(false);

	onMount(() => {
		const onScroll = () => {
			visible = window.scrollY > 360;
		};
		onScroll();
		window.addEventListener('scroll', onScroll, { passive: true });
		return () => window.removeEventListener('scroll', onScroll);
	});

	function scrollToTop() {
		window.scrollTo({ top: 0, behavior: 'smooth' });
	}
</script>

{#if visible}
	<button
		type="button"
		onclick={scrollToTop}
		aria-label="回到顶部"
		title="回到顶部"
		class="fixed bottom-5 left-5 z-40 flex h-11 w-11 cursor-pointer items-center justify-center rounded-full border border-white/80 bg-white/92 text-slate-600 shadow-lg backdrop-blur-md transition duration-200 hover:-translate-y-0.5 hover:border-[#FF6B93]/45 hover:bg-[#FFF0F5] hover:text-[#F04E7C]"
	>
		<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2.1" class="h-5 w-5">
			<path d="M10 15.5V4.5M5 9.5L10 4.5l5 5" stroke-linecap="round" stroke-linejoin="round" />
		</svg>
	</button>
{/if}
