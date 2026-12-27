<script lang="ts">
	import { tick } from 'svelte';
	import { goto } from '$app/navigation';
	import {
		ApiError,
		createComment,
		deleteComment,
		toggleCommentLike,
		type CommentWithAuthor
	} from '$lib/api/client';
	import { auth } from '$lib/stores/auth.svelte';
	import { formatExactTime, formatRelativeTime } from '$lib/time';
	import UserAvatar from '$lib/components/UserAvatar.svelte';
	import KaomojiPicker from '$lib/components/KaomojiPicker.svelte';

	let {
		postId,
		postAuthorId = null,
		comments = $bindable([]),
		onReplyCountDelta,
		onError
	}: {
		postId: number;
		postAuthorId?: number | null;
		comments: CommentWithAuthor[];
		onReplyCountDelta?: (delta: number) => void;
		onError?: (msg: string) => void;
	} = $props();

	let commentText = $state('');
	let commentInputEl = $state<HTMLTextAreaElement | null>(null);
	let commentSort = $state<'asc' | 'desc'>('asc');
	let replyToId = $state<number | null>(null);
	let replyText = $state('');
	let submitting = $state(false);

	let topLevelComments = $derived(comments.filter((c) => c.parent_id == null));
	let numberedTopComments = $derived(
		topLevelComments.map((comment, idx) => ({ comment, floor: idx + 1 }))
	);
	let displayedTopComments = $derived(
		commentSort === 'asc' ? numberedTopComments : [...numberedTopComments].reverse()
	);

	let repliesByParent = $derived.by(() => {
		const map = new Map<number, CommentWithAuthor[]>();
		for (const c of comments) {
			if (c.parent_id != null) {
				const arr = map.get(c.parent_id) ?? [];
				arr.push(c);
				map.set(c.parent_id, arr);
			}
		}
		return map;
	});

	function quoteComment(c: CommentWithAuthor, floor: number) {
		const snippet = c.content.replace(/\s+/g, ' ').trim().slice(0, 72);
		const quote = `> 引用 #${floor} @${c.author_name}：${snippet}${c.content.length > 72 ? '…' : ''}\n\n`;
		commentText = commentText.trim() ? `${commentText.trimEnd()}\n\n${quote}` : quote;
		void tick().then(() => {
			commentInputEl?.scrollIntoView({ behavior: 'smooth', block: 'center' });
			commentInputEl?.focus();
		});
	}

	function insertKaomoji(text: string) {
		const el = commentInputEl;
		if (!el) {
			commentText = `${commentText}${text}`;
			return;
		}
		const start = el.selectionStart ?? commentText.length;
		const end = el.selectionEnd ?? commentText.length;
		commentText = commentText.slice(0, start) + text + commentText.slice(end);
		const pos = start + text.length;
		void tick().then(() => {
			el.focus();
			el.setSelectionRange(pos, pos);
		});
	}

	async function handleSubmit(parentId: number | null = null) {
		if (!auth.user) {
			await goto('/login');
			return;
		}
		const raw = parentId ? replyText : commentText;
		const content = raw.trim();
		if (!content) return;

		submitting = true;
		onError?.('');
		try {
			const created = await createComment({
				post_id: postId,
				content,
				parent_id: parentId
			});
			comments = [...comments, created];
			onReplyCountDelta?.(1);
			if (parentId) {
				replyText = '';
				replyToId = null;
			} else {
				commentText = '';
			}
		} catch (err) {
			onError?.(err instanceof ApiError ? err.message : '评论发布失败');
		} finally {
			submitting = false;
		}
	}

	async function handleLike(commentId: number) {
		if (!auth.user) {
			await goto('/login');
			return;
		}
		try {
			const res = await toggleCommentLike(commentId);
			comments = comments.map((c) => (c.id === commentId ? { ...c, likes: res.likes } : c));
		} catch (err) {
			onError?.(err instanceof ApiError ? err.message : '操作失败');
		}
	}

	async function handleDelete(commentId: number) {
		if (!confirm('确认删除这条评论吗？')) return;
		try {
			await deleteComment(commentId);
			comments = comments.filter((c) => c.id !== commentId);
			onReplyCountDelta?.(-1);
		} catch (err) {
			onError?.(err instanceof ApiError ? err.message : '删除评论失败');
		}
	}
</script>

<section class="amine-surface space-y-5 p-6 sm:p-8">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div class="flex items-center gap-2">
			<span class="h-4 w-1 rounded-full bg-[#FF6B93]"></span>
			<h2 class="text-base font-extrabold text-slate-800">评论区 ({comments.length})</h2>
		</div>
		{#if topLevelComments.length >= 2}
			<div class="inline-flex rounded-xl bg-slate-100/90 p-0.5 text-[11px] font-bold">
				<button
					type="button"
					onclick={() => (commentSort = 'asc')}
					class="cursor-pointer rounded-lg px-2.5 py-1 transition {commentSort === 'asc'
						? 'bg-white text-[#F04E7C] shadow-2xs'
						: 'text-slate-500 hover:text-slate-800'}"
				>
					正序 ↑
				</button>
				<button
					type="button"
					onclick={() => (commentSort = 'desc')}
					class="cursor-pointer rounded-lg px-2.5 py-1 transition {commentSort === 'desc'
						? 'bg-white text-[#F04E7C] shadow-2xs'
						: 'text-slate-500 hover:text-slate-800'}"
				>
					倒序 ↓
				</button>
			</div>
		{/if}
	</div>

	{#if auth.user}
		<form
			onsubmit={(e) => {
				e.preventDefault();
				void handleSubmit(null);
			}}
			class="space-y-3"
		>
			<textarea
				bind:this={commentInputEl}
				id="comment-input"
				name="comment"
				bind:value={commentText}
				rows={3}
				maxlength={2000}
				placeholder="发一条友善的评论，参与社员讨论..."
				class="amine-input w-full rounded-2xl p-3.5 text-sm leading-relaxed"
			></textarea>
			<div class="flex items-center justify-between gap-2">
				<KaomojiPicker onSelect={insertKaomoji} />
				<button
					type="submit"
					disabled={submitting || !commentText.trim()}
					class="amine-btn-primary cursor-pointer rounded-xl px-5 py-2 text-xs font-bold disabled:opacity-50"
				>
					{submitting ? '发送中...' : '发表评论'}
				</button>
			</div>
		</form>
	{:else}
		<div class="rounded-2xl border border-dashed border-slate-200 bg-slate-50/70 px-4 py-4 text-center text-xs text-slate-500">
			<a href="/login" class="font-bold text-[#F04E7C] hover:underline">登录后</a> 即可参与讨论。
		</div>
	{/if}

	{#if topLevelComments.length === 0}
		<p class="py-6 text-center text-xs text-slate-400">还没有评论，快来抢沙发～</p>
	{:else}
		<div class="divide-y divide-slate-100">
			{#each displayedTopComments as { comment: c, floor } (c.id)}
				<div id="floor-{floor}" class="scroll-mt-24 space-y-2.5 py-4">
					<div class="flex flex-wrap items-center justify-between gap-2 text-xs text-slate-500">
						<div class="flex flex-wrap items-center gap-2">
							<UserAvatar
								src={c.author_avatar}
								name={c.author_name}
								size={28}
								className="ring-1 ring-slate-200"
							/>
							<a href="/user/{c.author_id}" class="font-bold text-slate-800 hover:text-[#F04E7C]">
								{c.author_name}
							</a>
							{#if postAuthorId != null && postAuthorId === c.author_id}
								<span class="rounded-md border border-[#FF6B93]/45 bg-[#FFF0F5] px-1.5 py-0.2 text-[10px] font-extrabold text-[#F04E7C]">
									楼主
								</span>
							{/if}
							{#if c.author_is_superuser}
								<span class="rounded-md bg-rose-50 px-1.5 py-0.2 text-[10px] font-bold text-rose-600">
									管理员
								</span>
							{:else if c.author_title}
								<span class="rounded-md bg-indigo-50 px-1.5 py-0.2 text-[10px] font-semibold text-indigo-600">
									{c.author_title}
								</span>
							{/if}
							<span class="text-slate-300">·</span>
							<span title={formatExactTime(c.created_at)} class="text-[11px] text-slate-400">
								{formatRelativeTime(c.created_at)}
							</span>
						</div>

						<div class="flex items-center gap-3">
							<button
								type="button"
								onclick={() => handleLike(c.id)}
								class="cursor-pointer font-medium transition hover:text-[#F04E7C]"
							>
								♥ {c.likes}
							</button>
							{#if auth.user}
								<button
									type="button"
									onclick={() => quoteComment(c, floor)}
									class="cursor-pointer font-medium transition hover:text-[#F04E7C]"
								>
									引用
								</button>
								<button
									type="button"
									onclick={() => (replyToId = replyToId === c.id ? null : c.id)}
									class="cursor-pointer font-medium transition hover:text-[#F04E7C]"
								>
									回复
								</button>
							{/if}
							{#if auth.user && (auth.user.id === c.author_id || auth.user.is_superuser)}
								<button
									type="button"
									onclick={() => handleDelete(c.id)}
									class="cursor-pointer text-rose-500 hover:underline"
								>
									删除
								</button>
							{/if}
							<a
								href="#floor-{floor}"
								class="rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-bold text-slate-500 tabular-nums transition hover:bg-[#FFF0F5] hover:text-[#F04E7C]"
							>
								#{floor}
							</a>
						</div>
					</div>

					<p class="pl-9 whitespace-pre-wrap text-sm leading-relaxed text-slate-700">
						{c.content}
					</p>

					{#if replyToId === c.id}
						<form
							onsubmit={(e) => {
								e.preventDefault();
								void handleSubmit(c.id);
							}}
							class="flex gap-2 pt-1 pl-9"
						>
							<input
								id="reply-input-{c.id}"
								name="reply"
								bind:value={replyText}
								placeholder="回复 {c.author_name}..."
								class="amine-input flex-1 rounded-xl px-3 py-1.5 text-xs"
							/>
							<button
								type="submit"
								disabled={submitting || !replyText.trim()}
								class="amine-btn-primary cursor-pointer rounded-xl px-3.5 py-1.5 text-xs font-bold disabled:opacity-50"
							>
								回复
							</button>
						</form>
					{/if}

					{#if (repliesByParent.get(c.id) ?? []).length > 0}
						<div class="ml-9 space-y-2 border-l-2 border-pink-100 pl-3.5">
							{#each repliesByParent.get(c.id) ?? [] as r (r.id)}
								<div class="space-y-1 rounded-xl bg-slate-50/90 px-3.5 py-2.5 text-xs">
									<div class="flex flex-wrap items-center justify-between gap-2 text-slate-500">
										<div class="flex flex-wrap items-center gap-1.5">
											<UserAvatar src={r.author_avatar} name={r.author_name} size={20} />
											<a
												href="/user/{r.author_id}"
												class="font-bold text-slate-700 hover:text-[#F04E7C]"
											>
												{r.author_name}
											</a>
											{#if postAuthorId != null && postAuthorId === r.author_id}
												<span class="rounded border border-[#FF6B93]/45 bg-[#FFF0F5] px-1 py-0.2 text-[9px] font-extrabold text-[#F04E7C]">
													楼主
												</span>
											{/if}
											{#if r.author_is_superuser}
												<span class="rounded bg-rose-50 px-1 py-0.2 text-[9px] font-bold text-rose-600">
													管理员
												</span>
											{:else if r.author_title}
												<span class="rounded bg-indigo-50 px-1 py-0.2 text-[9px] font-semibold text-indigo-600">
													{r.author_title}
												</span>
											{/if}
											<span class="text-slate-300">·</span>
											<span title={formatExactTime(r.created_at)} class="text-[10px] text-slate-400">
												{formatRelativeTime(r.created_at)}
											</span>
										</div>
										<div class="flex items-center gap-2.5">
											<button
												type="button"
												onclick={() => handleLike(r.id)}
												class="cursor-pointer transition hover:text-[#F04E7C]"
											>
												♥ {r.likes}
											</button>
											{#if auth.user && (auth.user.id === r.author_id || auth.user.is_superuser)}
												<button
													type="button"
													onclick={() => handleDelete(r.id)}
													class="cursor-pointer text-rose-500 hover:underline"
												>
													删除
												</button>
											{/if}
										</div>
									</div>
									<p class="whitespace-pre-wrap text-slate-700">{r.content}</p>
								</div>
							{/each}
						</div>
					{/if}
				</div>
			{/each}
		</div>
	{/if}
</section>
