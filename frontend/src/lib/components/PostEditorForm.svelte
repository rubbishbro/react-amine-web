<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import {
		ApiError,
		createPost,
		previewMarkdown,
		updatePost,
		uploadPublicMedia,
		type PostPublic
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';

	import { CATEGORIES } from '$lib/config/categories';

	let { initialPost = null }: { initialPost?: PostPublic | null } = $props();

	let title = $state('');
	let category = $state('论坛闲聊');
	let summary = $state('');
	let content = $state('');
	let tagsInput = $state('');
	let isPublished = $state(true);
	let initializedForId = $state<number | null>(null);

	let tab = $state<'write' | 'preview'>('write');
	let previewHtml = $state('');
	let loadingPreview = $state(false);
	let uploading = $state(false);
	let saving = $state(false);
	let errorMsg = $state('');

	const categories = CATEGORIES;

	async function handleImageUpload(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;
		uploading = true;
		errorMsg = '';
		try {
			const res = await uploadPublicMedia(file);
			const label = res.mime_type.startsWith('image/') ? '![图片]' : '[查看附件]';
			content = `${content}${content.endsWith('\n') || !content ? '' : '\n'}${label}(${res.url})\n`;
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '图片上传失败';
		} finally {
			uploading = false;
			input.value = '';
		}
	}

	$effect(() => {
		if (initialPost && initializedForId !== initialPost.id) {
			title = initialPost.title;
			category = initialPost.category ?? '论坛闲聊';
			summary = initialPost.summary ?? '';
			content = initialPost.content;
			tagsInput = initialPost.tags.join(', ');
			isPublished = initialPost.is_published;
			initializedForId = initialPost.id;
		} else if (!initialPost && initializedForId === null) {
			const preset = page.url.searchParams.get('category')?.trim();
			if (preset && categories.some((c) => c.key === preset)) {
				category = preset;
			}
		}
	});

	async function switchToPreview() {
		tab = 'preview';
		loadingPreview = true;
		try {
			const res = await previewMarkdown(content);
			previewHtml = res.html;
		} catch {
			previewHtml = '<p>预览渲染失败</p>';
		} finally {
			loadingPreview = false;
		}
	}

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		errorMsg = '';
		const tags = tagsInput
			.split(/[,，\s]+/)
			.map((t) => t.trim().replace(/^#/, ''))
			.filter(Boolean);

		saving = true;
		try {
			if (initialPost) {
				const updated = await updatePost(initialPost.id, {
					title: title.trim(),
					category,
					summary: summary.trim(),
					content,
					tags,
					is_published: isPublished
				});
				await goto(`/post/${updated.id}`);
			} else {
				const created = await createPost({
					title: title.trim(),
					category,
					summary: summary.trim() || null,
					content,
					tags,
					is_published: isPublished
				});
				await goto(`/post/${created.id}`);
			}
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '提交失败，请稍后重试';
		} finally {
			saving = false;
		}
	}
</script>

{#if !auth.initialized}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
		正在验证登录状态...
	</div>
{:else if !auth.user}
	<div class="amine-surface mx-auto max-w-md p-8 text-center space-y-3">
		<p class="text-sm text-slate-600">发帖或编辑帖子前请先登录。</p>
		<a
			href="/login"
			class="amine-btn-primary inline-block rounded-xl px-5 py-2 text-sm font-bold"
		>
			前往登录
		</a>
	</div>
{:else}
	<form
		onsubmit={handleSubmit}
		class="amine-surface mx-auto w-full max-w-3xl space-y-4 p-6 sm:p-7"
	>
		<div class="flex items-center justify-between">
			<h1 class="text-xl font-extrabold text-slate-800">
				{initialPost ? '编辑帖子' : '发布新帖'}
			</h1>
			<label class="flex items-center gap-2 text-xs font-medium text-slate-600">
				<input type="checkbox" bind:checked={isPublished} class="accent-[#F04E7C]" />
				立即公开发布
			</label>
		</div>

		{#if errorMsg}
			<div class="rounded-xl border border-rose-200 bg-rose-50 px-3.5 py-2 text-xs text-rose-700">
				{errorMsg}
			</div>
		{/if}

		<input
			id="post-title"
			name="title"
			bind:value={title}
			required
			maxlength={200}
			placeholder="请输入帖子标题..."
			class="amine-input w-full rounded-xl px-4 py-2.5 text-base font-semibold"
		/>

		<div class="grid gap-3 sm:grid-cols-2">
			<select
				id="post-category"
				name="category"
				bind:value={category}
				class="amine-input rounded-xl px-3.5 py-2 text-sm"
			>
				{#each categories as cat (cat.key)}
					<option value={cat.key}>{cat.label}</option>
				{/each}
			</select>

			<input
				id="post-tags"
				name="tags"
				bind:value={tagsInput}
				placeholder="标签（逗号或空格分隔，如 番剧, 同人）"
				class="amine-input rounded-xl px-3.5 py-2 text-sm"
			/>
		</div>

		<input
			id="post-summary"
			name="summary"
			bind:value={summary}
			maxlength={300}
			placeholder="一句话摘要（选填，展示在社区列表）"
			class="amine-input w-full rounded-xl px-3.5 py-2 text-sm"
		/>

		<div class="overflow-hidden rounded-2xl border border-slate-200">
			<div class="flex items-center justify-between border-b border-slate-200 bg-slate-50 px-3 py-1.5 text-xs">
				<div class="flex gap-1">
					<button
						type="button"
						onclick={() => (tab = 'write')}
						class="cursor-pointer rounded-lg px-2.5 py-1 font-semibold transition {tab === 'write'
							? 'bg-white text-[#F04E7C] shadow-2xs'
							: 'text-slate-600 hover:text-slate-900'}"
					>
						Markdown 编辑
					</button>
					<button
						type="button"
						onclick={switchToPreview}
						class="cursor-pointer rounded-lg px-2.5 py-1 font-semibold transition {tab === 'preview'
							? 'bg-white text-[#F04E7C] shadow-2xs'
							: 'text-slate-600 hover:text-slate-900'}"
					>
						服务端实时预览
					</button>
				</div>
				<div class="flex items-center gap-2">
					<label class="cursor-pointer rounded-lg bg-white px-2.5 py-1 font-semibold text-slate-600 ring-1 ring-slate-200 transition hover:text-[#F04E7C]">
						{uploading ? '上传中…' : '插入图片或附件'}
						<input
							type="file"
							accept="image/jpeg,image/png,image/gif,image/webp,audio/mpeg,audio/wav,video/mp4"
							onchange={handleImageUpload}
							disabled={uploading}
							class="hidden"
						/>
					</label>
					<span class="hidden text-slate-400 sm:inline">单个文件最多 10 MB</span>
				</div>
			</div>

			{#if tab === 'write'}
				<textarea
					id="post-content"
					name="content"
					bind:value={content}
					required
					rows={12}
					placeholder="支持 Markdown 语法..."
					class="block w-full resize-y p-4 font-mono text-sm leading-relaxed outline-none"
				></textarea>
			{:else}
				<div class="prose-amine min-h-64 p-4 text-sm text-slate-800">
					{#if loadingPreview}
						<p class="text-slate-400">正在渲染预览...</p>
					{:else if previewHtml}
						{@html previewHtml}
					{:else}
						<p class="text-slate-400">暂无正文内容</p>
					{/if}
				</div>
			{/if}
		</div>

		<div class="flex justify-end gap-3">
			<a
				href={initialPost ? `/post/${initialPost.id}` : '/'}
				class="rounded-xl border border-slate-200 px-4 py-2 text-sm font-medium text-slate-600 transition hover:bg-slate-50"
			>
				取消
			</a>
			<button
				type="submit"
				disabled={saving || uploading}
				class="amine-btn-primary cursor-pointer rounded-xl px-5 py-2 text-sm font-bold disabled:opacity-60"
			>
				{saving ? '提交中...' : initialPost ? '保存修改' : '发布帖子'}
			</button>
		</div>
	</form>
{/if}
