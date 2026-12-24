<script lang="ts">
	import { page } from '$app/state';
	import MessagesView from '$lib/components/MessagesView.svelte';

	let peerId = $derived.by(() => {
		const n = Number(page.params.id);
		return Number.isInteger(n) && n > 0 ? n : null;
	});
</script>

<svelte:head>
	<title>私信会话 | LNSY 动漫社</title>
</svelte:head>

<MessagesView initialPeerId={peerId} />
