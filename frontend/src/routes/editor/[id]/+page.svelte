<script lang="ts">
	import type { PageData } from './$types';
	import PostEditorForm from '$lib/components/PostEditorForm.svelte';

	let { data }: { data: PageData } = $props();
</script>

<svelte:head>
	<title>编辑帖子 | LNSY 动漫社</title>
</svelte:head>

{#if data.error || !data.post}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
		{data.error ?? '帖子不存在'}
	</div>
{:else}
	<PostEditorForm initialPost={data.post} />
{/if}
