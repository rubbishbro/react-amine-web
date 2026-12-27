<script lang="ts">
	import { onMount, tick } from 'svelte';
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
	import { renderMathInElement } from '$lib/markdown/renderMath';
	import KaomojiPicker from '$lib/components/KaomojiPicker.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import { CATEGORIES } from '$lib/config/categories';

	type SavedDraft = {
		title: string;
		category: string;
		summary: string;
		content: string;
		tagsInput: string;
		savedAt: number;
	};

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
	let uploadHint = $state('');
	let dragActive = $state(false);
	let saving = $state(false);
	let errorMsg = $state('');
	let showQuickHelp = $state(false);
	let draftStatus = $state('');
	let pendingEditDraft = $state<SavedDraft | null>(null);
	let draftReady = $state(false);
	let textareaEl = $state<HTMLTextAreaElement | null>(null);
	let previewEl = $state<HTMLElement | null>(null);

	const categories = CATEGORIES;

	let draftKey = $derived(initialPost ? `amine_draft_edit_${initialPost.id}` : 'amine_draft_new');

	type FormatAction = {
		label: string;
		title: string;
		prefix: string;
		suffix?: string;
		placeholder: string;
		block?: boolean;
	};

	const TOOLBAR_ACTIONS: FormatAction[] = [
		{ label: 'H2', title: '二级标题', prefix: '## ', placeholder: '小节标题', block: true },
		{ label: 'B', title: '加粗', prefix: '**', suffix: '**', placeholder: '重点文字' },
		{ label: 'I', title: '斜体', prefix: '*', suffix: '*', placeholder: '强调文字' },
		{ label: '引用', title: '引用块', prefix: '> ', placeholder: '引用内容', block: true },
		{ label: '列表', title: '无序列表', prefix: '- ', placeholder: '列表条目', block: true },
		{ label: '代码', title: '行内代码', prefix: '`', suffix: '`', placeholder: 'code' },
		{
			label: '代码块',
			title: '多行代码块',
			prefix: '```\n',
			suffix: '\n```',
			placeholder: '在这里粘贴代码',
			block: true
		},
		{ label: '链接', title: '超链接', prefix: '[', suffix: '](https://)', placeholder: '链接文字' },
		{
			label: '$ 公式',
			title: '行内 LaTeX 公式',
			prefix: '$ ',
			suffix: ' $',
			placeholder: 'E = mc^2'
		},
		{
			label: '$$ 块公式',
			title: '居中块级 LaTeX 公式',
			prefix: '$$\n',
			suffix: '\n$$',
			placeholder: '\\frac{a}{b} = c',
			block: true
		}
	];

	function formatClock(ts: number): string {
		const d = new Date(ts);
		const pad = (n: number) => String(n).padStart(2, '0');
		return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
	}

	function readDraft(key: string): SavedDraft | null {
		try {
			const raw = localStorage.getItem(key);
			if (!raw) return null;
			const parsed = JSON.parse(raw) as Partial<SavedDraft>;
			if (typeof parsed.content !== 'string' && typeof parsed.title !== 'string') return null;
			return {
				title: parsed.title ?? '',
				category: parsed.category ?? '论坛闲聊',
				summary: parsed.summary ?? '',
				content: parsed.content ?? '',
				tagsInput: parsed.tagsInput ?? '',
				savedAt: typeof parsed.savedAt === 'number' ? parsed.savedAt : Date.now()
			};
		} catch {
			return null;
		}
	}

	function clearDraftStorage() {
		try {
			localStorage.removeItem(draftKey);
		} catch {
			// ignore
		}
		draftStatus = '';
		pendingEditDraft = null;
	}

	function handleClearDraft() {
		clearDraftStorage();
		if (!initialPost) {
			title = '';
			summary = '';
			content = '';
			tagsInput = '';
		}
	}

	function applyPendingEditDraft() {
		if (!pendingEditDraft) return;
		title = pendingEditDraft.title;
		category = pendingEditDraft.category;
		summary = pendingEditDraft.summary;
		content = pendingEditDraft.content;
		tagsInput = pendingEditDraft.tagsInput;
		draftStatus = `已恢复草稿 · ${formatClock(pendingEditDraft.savedAt)}`;
		pendingEditDraft = null;
	}

	function insertTextAtCursor(snippet: string) {
		const el = textareaEl;
		if (!el) {
			content = `${content}${snippet}`;
			return;
		}
		const start = el.selectionStart ?? content.length;
		const end = el.selectionEnd ?? content.length;
		content = content.slice(0, start) + snippet + content.slice(end);
		const pos = start + snippet.length;
		void tick().then(() => {
			el.focus();
			el.setSelectionRange(pos, pos);
		});
	}

	function applyFormat(action: FormatAction) {
		const el = textareaEl;
		const suffix = action.suffix ?? '';
		if (!el) {
			content = `${content}${content && !content.endsWith('\n') ? '\n' : ''}${action.prefix}${action.placeholder}${suffix}`;
			return;
		}
		const start = el.selectionStart ?? content.length;
		const end = el.selectionEnd ?? content.length;
		const selected = content.slice(start, end) || action.placeholder;
		const needsLeadingNewline =
			action.block && start > 0 && content[start - 1] !== '\n' ? '\n' : '';
		const needsTrailingNewline =
			action.block && end < content.length && content[end] !== '\n' ? '\n' : '';
		const inserted = `${needsLeadingNewline}${action.prefix}${selected}${suffix}${needsTrailingNewline}`;
		content = content.slice(0, start) + inserted + content.slice(end);
		const selStart = start + needsLeadingNewline.length + action.prefix.length;
		const selEnd = selStart + selected.length;
		void tick().then(() => {
			el.focus();
			el.setSelectionRange(selStart, selEnd);
		});
	}

	async function uploadAndInsertFile(file: File, sourceLabel = '文件') {
		uploading = true;
		uploadHint = `正在上传${sourceLabel}…`;
		errorMsg = '';
		try {
			const res = await uploadPublicMedia(file);
			const label = res.mime_type.startsWith('image/') ? '![图片]' : '[查看附件]';
			const prefix = content && !content.endsWith('\n') ? '\n' : '';
			insertTextAtCursor(`${prefix}${label}(${res.url})\n`);
		} catch (err) {
			errorMsg = err instanceof ApiError ? err.message : '图片上传失败';
		} finally {
			uploading = false;
			uploadHint = '';
		}
	}

	async function handleImageUpload(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;
		await uploadAndInsertFile(file, '附件');
		input.value = '';
	}

	function handlePaste(event: ClipboardEvent) {
		const items = event.clipboardData?.items;
		if (!items) return;
		for (const item of items) {
			if (item.kind === 'file' && item.type.startsWith('image/')) {
				const file = item.getAsFile();
				if (file) {
					event.preventDefault();
					void uploadAndInsertFile(file, '剪贴板图片');
					return;
				}
			}
		}
	}

	function handleDrop(event: DragEvent) {
		dragActive = false;
		const file = event.dataTransfer?.files?.[0];
		if (!file) return;
		if (!file.type.startsWith('image/') && !file.type.startsWith('audio/') && !file.type.startsWith('video/')) {
			return;
		}
		event.preventDefault();
		void uploadAndInsertFile(file, '拖入文件');
	}

	onMount(() => {
		const saved = readDraft(draftKey);
		if (!initialPost && saved && (saved.title.trim() || saved.content.trim())) {
			title = saved.title;
			if (categories.some((c) => c.key === saved.category)) {
				category = saved.category;
			}
			summary = saved.summary;
			content = saved.content;
			tagsInput = saved.tagsInput;
			draftStatus = `已恢复草稿 · ${formatClock(saved.savedAt)}`;
		} else if (
			initialPost &&
			saved &&
			(saved.title !== initialPost.title || saved.content !== initialPost.content)
		) {
			pendingEditDraft = saved;
		}
		draftReady = true;
	});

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

	// Debounced localStorage draft autosave
	$effect(() => {
		if (!draftReady) return;
		const snapshot: SavedDraft = {
			title,
			category,
			summary,
			content,
			tagsInput,
			savedAt: Date.now()
		};
		const hasData = Boolean(snapshot.title.trim() || snapshot.content.trim() || snapshot.summary.trim());
		const key = draftKey;
		const isUnchangedEdit =
			Boolean(initialPost) &&
			snapshot.title === initialPost?.title &&
			snapshot.content === initialPost?.content &&
			snapshot.summary === (initialPost?.summary ?? '');

		const timer = setTimeout(() => {
			if (!hasData || isUnchangedEdit) return;
			try {
				localStorage.setItem(key, JSON.stringify(snapshot));
				draftStatus = `已自动保存草稿 · ${formatClock(snapshot.savedAt)}`;
			} catch {
				// ignore quota errors
			}
		}, 650);

		return () => clearTimeout(timer);
	});

	$effect(() => {
		if (tab !== 'preview' || !previewHtml || !previewEl) return;
		const el = previewEl;
		void tick().then(() => renderMathInElement(el));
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
				clearDraftStorage();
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
				clearDraftStorage();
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
	<div class="amine-surface mx-auto max-w-md space-y-3 p-8 text-center">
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
		class="amine-surface mx-auto w-full max-w-4xl space-y-4 p-6 sm:p-7"
	>
		<div class="flex flex-wrap items-center justify-between gap-2">
			<div class="flex flex-wrap items-center gap-3">
				<h1 class="text-xl font-extrabold text-slate-800">
					{initialPost ? '编辑帖子' : '发布新帖'}
				</h1>
				<a
					href="/guide"
					target="_blank"
					rel="noopener noreferrer"
					class="inline-flex items-center gap-1 rounded-full bg-[#FFF0F5] px-3 py-1 text-xs font-semibold text-[#F04E7C] ring-1 ring-[#FF6B93]/25 transition hover:bg-pink-100"
				>
					<span>📖 Markdown 与公式排版指南</span>
					<span aria-hidden="true">↗</span>
				</a>
			</div>
			<div class="flex flex-wrap items-center gap-3">
				{#if draftStatus}
					<span class="inline-flex items-center gap-1.5 text-[11px] font-medium text-emerald-600">
						<span class="h-1.5 w-1.5 rounded-full bg-emerald-500"></span>
						<span>{draftStatus}</span>
						{#if !initialPost}
							<button
								type="button"
								onclick={handleClearDraft}
								class="ml-1 cursor-pointer text-slate-400 underline-offset-2 hover:text-rose-500 hover:underline"
							>
								清空
							</button>
						{/if}
					</span>
				{/if}
				<label class="flex items-center gap-2 text-xs font-medium text-slate-600">
					<input type="checkbox" bind:checked={isPublished} class="accent-[#F04E7C]" />
					立即公开发布
				</label>
			</div>
		</div>

		{#if pendingEditDraft}
			<div class="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-amber-200 bg-amber-50 px-3.5 py-2 text-xs text-amber-800">
				<span>发现上次未提交的本地编辑草稿（{formatClock(pendingEditDraft.savedAt)}），是否恢复？</span>
				<div class="flex items-center gap-2">
					<button
						type="button"
						onclick={applyPendingEditDraft}
						class="cursor-pointer rounded-lg bg-amber-500 px-2.5 py-1 font-bold text-white hover:bg-amber-600"
					>
						恢复草稿
					</button>
					<button
						type="button"
						onclick={clearDraftStorage}
						class="cursor-pointer rounded-lg px-2 py-1 font-medium text-amber-700 hover:bg-amber-100"
					>
						忽略
					</button>
				</div>
			</div>
		{/if}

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

		<div
			class="overflow-visible rounded-2xl border bg-white transition {dragActive
				? 'border-[#FF6B93] ring-2 ring-[#FF6B93]/25'
				: 'border-slate-200'}"
		>
			<div class="flex flex-wrap items-center justify-between gap-2 rounded-t-2xl border-b border-slate-200 bg-slate-50 px-3 py-2 text-xs">
				<div class="flex items-center gap-1">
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
						效果预览
					</button>
				</div>
				<div class="flex flex-wrap items-center gap-2">
					<button
						type="button"
						onclick={() => (showQuickHelp = !showQuickHelp)}
						class="cursor-pointer rounded-lg px-2.5 py-1 font-medium text-slate-600 transition hover:bg-white hover:text-[#F04E7C]"
					>
						{showQuickHelp ? '收起语法速查' : '语法速查'}
					</button>
					<label class="cursor-pointer rounded-lg bg-white px-2.5 py-1 font-semibold text-slate-600 ring-1 ring-slate-200 transition hover:text-[#F04E7C]">
						{uploading ? uploadHint || '上传中…' : '插入图片或附件'}
						<input
							type="file"
							accept="image/jpeg,image/png,image/gif,image/webp,audio/mpeg,audio/wav,video/mp4"
							onchange={handleImageUpload}
							disabled={uploading}
							class="hidden"
						/>
					</label>
					<span class="hidden text-slate-400 md:inline">支持 Ctrl+V 粘贴/拖入图片 · ≤ 10 MB</span>
				</div>
			</div>

			{#if tab === 'write'}
				<div class="flex flex-wrap items-center gap-1 border-b border-slate-100 bg-slate-50/50 px-2.5 py-1.5">
					{#each TOOLBAR_ACTIONS as action (action.label)}
						<button
							type="button"
							title={action.title}
							onclick={() => applyFormat(action)}
							class="cursor-pointer rounded-md px-2 py-1 text-xs font-medium text-slate-600 transition hover:bg-white hover:text-[#F04E7C] hover:shadow-2xs {action.label === 'B'
								? 'font-extrabold'
								: action.label === 'I'
									? 'italic'
									: ''}"
						>
							{action.label}
						</button>
					{/each}
					<span class="mx-0.5 h-3.5 w-px bg-slate-200" aria-hidden="true"></span>
					<KaomojiPicker onSelect={(text) => insertTextAtCursor(text)} />
				</div>
			{/if}

			{#if showQuickHelp}
				<div class="grid gap-2 border-b border-pink-100 bg-[#FFF8FB] px-3.5 py-3 text-xs text-slate-600 sm:grid-cols-2 lg:grid-cols-3">
					<div>
						<span class="font-semibold text-slate-700">标题 / 加粗：</span>
						<code class="rounded bg-white px-1 py-0.5 text-[11px] text-[#F04E7C]">## 标题</code>
						<code class="ml-1 rounded bg-white px-1 py-0.5 text-[11px] text-[#F04E7C]">**粗体**</code>
					</div>
					<div>
						<span class="font-semibold text-slate-700">引用 / 列表：</span>
						<code class="rounded bg-white px-1 py-0.5 text-[11px] text-[#F04E7C]">&gt; 引用</code>
						<code class="ml-1 rounded bg-white px-1 py-0.5 text-[11px] text-[#F04E7C]">- 项目</code>
					</div>
					<div>
						<span class="font-semibold text-slate-700">粘贴传图：</span>
						<span class="text-slate-500">截图后直接 <code class="rounded bg-white px-1 py-0.5 text-[11px] text-[#F04E7C]">Ctrl+V</code> 或拖入</span>
					</div>
					<div>
						<span class="font-semibold text-slate-700">行内公式：</span>
						<code class="rounded bg-white px-1 py-0.5 text-[11px] text-[#F04E7C]">$ \frac&#123;a&#125;&#123;b&#125; $</code>
					</div>
					<div>
						<span class="font-semibold text-slate-700">块级公式：</span>
						<code class="rounded bg-white px-1 py-0.5 text-[11px] text-[#F04E7C]">$$ E = mc^2 $$</code>
					</div>
					<div>
						<a
							href="/guide"
							target="_blank"
							rel="noopener noreferrer"
							class="font-bold text-[#F04E7C] underline-offset-2 hover:underline"
						>
							查看完整公告指南（含表格、代码与公式示例）→
						</a>
					</div>
				</div>
			{/if}

			{#if tab === 'write'}
				<textarea
					bind:this={textareaEl}
					id="post-content"
					name="content"
					bind:value={content}
					onpaste={handlePaste}
					ondragover={(e) => {
						e.preventDefault();
						dragActive = true;
					}}
					ondragleave={() => (dragActive = false)}
					ondrop={handleDrop}
					required
					rows={13}
					placeholder="支持 Markdown、LaTeX 公式（$ E = mc^2 $）以及 Ctrl+V 直接粘贴截图上传，内容会自动保存本地草稿..."
					class="block w-full resize-y rounded-b-2xl p-4 font-mono text-sm leading-relaxed outline-none"
				></textarea>
			{:else}
				<div bind:this={previewEl} class="prose-amine min-h-64 rounded-b-2xl p-4 text-sm text-slate-800">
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
