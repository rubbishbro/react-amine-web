<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { page } from '$app/state';
	import { returnLink } from '$lib/pagination';
	import { goto } from '$app/navigation';
	import type { PageData } from './$types';
	import { renderMathInElement } from '$lib/markdown/renderMath';
	import { enhanceProseElement } from '$lib/markdown/enhanceProse';
	import { formatExactTime, formatRelativeTime, parseServerDate } from '$lib/time';
	import { lightbox } from '$lib/stores/lightbox.svelte';
	import UserAvatar from '$lib/components/UserAvatar.svelte';
	import KaomojiPicker from '$lib/components/KaomojiPicker.svelte';
	import {
		ApiError,
		createComment,
		deleteComment,
		deletePost,
		fetchMyPostInteraction,
		fetchPostById,
		setPostPinned,
		toggleCommentLike,
		togglePostFavorite,
		togglePostLike,
		type CommentWithAuthor
	} from '$lib/api/client';
	import { getCategoryStyle } from '$lib/config/categories';
	import { auth } from '$lib/stores/auth.svelte';

	let { data }: { data: PageData } = $props();

	let back = $derived(returnLink(page.url));
	let backLabel = $derived(back.startsWith('/user/') ? '返回个人主页' : back.startsWith('/search') ? '返回搜索结果' : '返回帖子列表');

	let post = $state<PageData['post']>(null);
	let comments = $state<CommentWithAuthor[]>([]);
	let liked = $state(false);
	let favorited = $state(false);
	type TocItem = { id: string; text: string; level: number };

	let commentText = $state('');
	let commentInputEl = $state<HTMLTextAreaElement | null>(null);
	let commentSort = $state<'asc' | 'desc'>('asc');
	let replyToId = $state<number | null>(null);
	let replyText = $state('');
	let submittingComment = $state(false);
	let actionError = $state('');
	let contentEl = $state<HTMLElement | null>(null);
	let tocItems = $state<TocItem[]>([]);
	let activeHeadingId = $state('');

	let wasEdited = $derived.by(() => {
		if (!post) return false;
		const created = parseServerDate(post.created_at);
		const updated = parseServerDate(post.updated_at);
		return Boolean(created && updated && updated.getTime() - created.getTime() > 120_000);
	});

	$effect(() => {
		const html = post?.content_html;
		const el = contentEl;
		if (!html || !el) {
			tocItems = [];
			activeHeadingId = '';
			return;
		}
		let cleanup: (() => void) | undefined;
		let observer: IntersectionObserver | null = null;
		let active = true;
		void tick().then(() => {
			if (!active) return;
			void renderMathInElement(el);
			cleanup = enhanceProseElement(el, (src, alt) => {
				lightbox.open(src, alt);
			});

			const headings = Array.from(el.querySelectorAll<HTMLElement>('h1, h2, h3'));
			if (headings.length >= 2) {
				const items: TocItem[] = [];
				headings.forEach((h, i) => {
					const text = (h.textContent ?? '').trim();
					if (!text) return;
					const id = `heading-${i}`;
					h.id = id;
					h.classList.add('scroll-mt-24');
					items.push({ id, text, level: Number(h.tagName.slice(1)) });
				});
				tocItems = items.length >= 2 ? items : [];
				activeHeadingId = tocItems[0]?.id ?? '';

				if (tocItems.length >= 2 && typeof IntersectionObserver !== 'undefined') {
					observer = new IntersectionObserver(
						(entries) => {
							for (const entry of entries) {
								if (entry.isIntersecting) {
									activeHeadingId = entry.target.id;
									break;
								}
							}
						},
						{ rootMargin: '-80px 0px -65% 0px', threshold: 0.1 }
					);
					for (const h of headings) observer.observe(h);
				}
			} else {
				tocItems = [];
				activeHeadingId = '';
			}
		});
		return () => {
			active = false;
			cleanup?.();
			observer?.disconnect();
		};
	});

	// Only count a real view when the user actually navigates onto the page (not on hover preload)
	onMount(() => {
		if (data.post?.is_published) {
			void fetchPostById(data.post.id, fetch, true)
				.then((fresh) => {
					if (post && post.id === fresh.id) {
						post = { ...post, views: fresh.views };
					}
				})
				.catch(() => {});
		}
	});

	$effect(() => {
		post = data.post;
		comments = data.comments;
		liked = false;
		favorited = false;
		actionError = '';
		if (data.post && auth.user) {
			const pid = data.post.id;
			void fetchMyPostInteraction(pid)
				.then((st) => {
					liked = st.liked;
					favorited = st.favorited;
				})
				.catch(() => {});
		}
	});

	let topLevelComments = $derived(comments.filter((c) => c.parent_id == null));
	let numberedTopComments = $derived(
		topLevelComments.map((comment, idx) => ({ comment, floor: idx + 1 }))
	);
	let displayedTopComments = $derived(
		commentSort === 'asc' ? numberedTopComments : [...numberedTopComments].reverse()
	);

	function quoteComment(c: CommentWithAuthor, floor: number) {
		const snippet = c.content.replace(/\s+/g, ' ').trim().slice(0, 72);
		const quote = `> 引用 #${floor} @${c.author_name}：${snippet}${c.content.length > 72 ? '…' : ''}\n\n`;
		commentText = commentText.trim() ? `${commentText.trimEnd()}\n\n${quote}` : quote;
		void tick().then(() => {
			commentInputEl?.scrollIntoView({ behavior: 'smooth', block: 'center' });
			commentInputEl?.focus();
		});
	}

	function insertCommentKaomoji(text: string) {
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

	let canManagePost = $derived(
		Boolean(
			auth.user &&
				post &&
				(auth.user.is_superuser || post.author?.id === auth.user.id)
		)
	);

	// 0ms Optimistic UI like toggle
	async function handleToggleLike() {
		if (!post) return;
		if (!auth.user) {
			await goto('/login');
			return;
		}
		const prevLiked = liked;
		const prevCount = post.likes;
		liked = !prevLiked;
		post = { ...post, likes: Math.max(0, prevCount + (liked ? 1 : -1)) };
		try {
			const res = await togglePostLike(post.id);
			liked = res.liked;
			post = { ...post, likes: res.likes };
		} catch (err) {
			liked = prevLiked;
			post = { ...post, likes: prevCount };
			actionError = err instanceof ApiError ? err.message : '点赞失败';
		}
	}

	// 0ms Optimistic UI favorite toggle
	async function handleToggleFavorite() {
		if (!post) return;
		if (!auth.user) {
			await goto('/login');
			return;
		}
		const prevFav = favorited;
		const prevCount = post.favorites;
		favorited = !prevFav;
		post = { ...post, favorites: Math.max(0, prevCount + (favorited ? 1 : -1)) };
		try {
			const res = await togglePostFavorite(post.id);
			favorited = res.favorited;
			post = { ...post, favorites: res.favorites };
		} catch (err) {
			favorited = prevFav;
			post = { ...post, favorites: prevCount };
			actionError = err instanceof ApiError ? err.message : '收藏失败';
		}
	}

	async function handleTogglePin() {
		if (!post || !auth.user?.is_superuser) return;
		try {
			post = await setPostPinned(post.id, !post.is_pinned);
		} catch (err) {
			actionError = err instanceof ApiError ? err.message : '置顶操作失败';
		}
	}

	async function handleDeletePost() {
		if (!post || !confirm('确认删除这篇帖子吗？删除后无法恢复。')) return;
		try {
			await deletePost(post.id);
			await goto(back);
		} catch (err) {
			actionError = err instanceof ApiError ? err.message : '删除失败';
		}
	}

	async function handleSubmitComment(parentId: number | null = null) {
		if (!post) return;
		if (!auth.user) {
			await goto('/login');
			return;
		}
		const raw = parentId ? replyText : commentText;
		const content = raw.trim();
		if (!content) return;

		submittingComment = true;
		actionError = '';
		try {
			const created = await createComment({
				post_id: post.id,
				content,
				parent_id: parentId
			});
			comments = [...comments, created];
			post = { ...post, replies: post.replies + 1 };
			if (parentId) {
				replyText = '';
				replyToId = null;
			} else {
				commentText = '';
			}
		} catch (err) {
			actionError = err instanceof ApiError ? err.message : '评论发布失败';
		} finally {
			submittingComment = false;
		}
	}

	async function handleLikeComment(commentId: number) {
		if (!auth.user) {
			await goto('/login');
			return;
		}
		try {
			const res = await toggleCommentLike(commentId);
			comments = comments.map((c) => (c.id === commentId ? { ...c, likes: res.likes } : c));
		} catch (err) {
			actionError = err instanceof ApiError ? err.message : '操作失败';
		}
	}

	async function handleDeleteComment(commentId: number) {
		if (!post || !confirm('确认删除这条评论吗？')) return;
		try {
			await deleteComment(commentId);
			comments = comments.filter((c) => c.id !== commentId);
			post = { ...post, replies: Math.max(0, post.replies - 1) };
		} catch (err) {
			actionError = err instanceof ApiError ? err.message : '删除评论失败';
		}
	}
</script>

<svelte:head>
	<title>{post ? `${post.title} | E=mc² 动漫社` : '帖子详情 | 动漫社'}</title>
</svelte:head>

{#if data.error || !post}
	<div class="amine-surface mx-auto max-w-2xl p-10 text-center">
		<p class="text-sm text-slate-500">{data.error ?? '帖子不存在'}</p>
		<a
			href={back}
			class="amine-btn-primary mt-4 inline-block rounded-full px-5 py-2 text-xs font-bold"
		>
			{backLabel}
		</a>
	</div>
{:else}
	<div
		class="mx-auto w-full {tocItems.length >= 2
			? 'max-w-[1140px] xl:grid xl:grid-cols-[minmax(0,1fr)_224px] xl:items-start xl:gap-6'
			: 'max-w-4xl'}"
	>
		<div class="min-w-0 space-y-6">
			{#if actionError}
				<div class="rounded-xl border border-rose-200 bg-rose-50 px-4 py-2.5 text-xs text-rose-700">
					{actionError}
				</div>
			{/if}

			{#if tocItems.length >= 2}
				<details class="amine-surface px-4 py-3 text-xs xl:hidden">
					<summary class="cursor-pointer font-bold text-slate-700 select-none">
						📑 本文目录（{tocItems.length} 节）
					</summary>
					<nav class="mt-2.5 space-y-1 border-t border-slate-100 pt-2">
						{#each tocItems as item (item.id)}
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
			{/if}

		<!-- Editorial Post Card -->
		<article class="amine-surface p-6 sm:p-9">
			<!-- Top Navigation & Manage Bar -->
			<div class="mb-5 flex flex-wrap items-center justify-between gap-2 text-xs">
				<a
					href={back}
					class="inline-flex items-center gap-1 rounded-full bg-[#FFF0F5] px-3 py-1 font-bold text-[#F04E7C] transition hover:bg-pink-100"
				>
					<span>←</span>
					<span>{backLabel}</span>
				</a>

				{#if canManagePost}
					<div class="flex items-center gap-1.5">
						{#if auth.user?.is_superuser}
							<button
								type="button"
								onclick={handleTogglePin}
								class="cursor-pointer rounded-lg border border-slate-200 px-2.5 py-1 font-medium text-slate-600 transition hover:bg-slate-50"
							>
								{post.is_pinned ? '取消置顶' : '置顶'}
							</button>
						{/if}
						<a
							href="/editor/{post.id}"
							class="rounded-lg border border-slate-200 px-2.5 py-1 font-medium text-slate-600 transition hover:bg-slate-50"
						>
							编辑
						</a>
						<button
							type="button"
							onclick={handleDeletePost}
							class="cursor-pointer rounded-lg border border-rose-200 px-2.5 py-1 font-medium text-rose-600 transition hover:bg-rose-50"
						>
							删除
						</button>
					</div>
				{/if}
			</div>

			<!-- Category + Title -->
			<div class="space-y-3">
				<div class="flex flex-wrap items-center gap-2">
					{#if post.category}
						<a
							href="/posts?category={encodeURIComponent(post.category)}"
							style="background:{getCategoryStyle(post.category).bg};color:{getCategoryStyle(post.category).text}"
							class="rounded-lg px-2.5 py-0.5 text-xs font-bold transition hover:opacity-90"
						>
							{post.category}
						</a>
					{/if}
					{#if post.is_pinned}
						<span class="rounded-lg bg-[#FFF0F5] px-2.5 py-0.5 text-xs font-bold text-[#F04E7C] ring-1 ring-[#FF6B93]/25">
							置顶
						</span>
					{/if}
				</div>

				<h1 class="text-2xl font-extrabold leading-snug tracking-tight text-slate-900 sm:text-3xl">
					{post.title}
				</h1>

				<!-- Author & Publish Metadata Row -->
				<div class="flex flex-wrap items-center gap-x-3 gap-y-2 pt-1 text-xs text-slate-500">
					{#if post.author}
						<a
							href="/user/{post.author.id}"
							class="group inline-flex items-center gap-2 font-semibold text-slate-700 transition hover:text-[#F04E7C]"
						>
							<UserAvatar
								src={post.author.avatar_url}
								name={post.author.username}
								size={24}
								className="ring-1 ring-slate-200"
							/>
							<span>{post.author.username}</span>
						</a>
						{#if post.author.is_superuser}
							<span class="rounded-md bg-[#FFF0F5] px-1.5 py-0.5 text-[10px] font-bold text-[#F04E7C] ring-1 ring-[#FF6B93]/20">
								管理员
							</span>
						{:else if post.author.title}
							<span class="rounded-md bg-indigo-50 px-1.5 py-0.5 text-[10px] font-semibold text-indigo-600 ring-1 ring-indigo-200/60">
								{post.author.title}
							</span>
						{/if}
					{:else}
						<span class="font-semibold text-slate-700">匿名社员</span>
					{/if}

					<span class="text-slate-300">·</span>
					<span title={formatExactTime(post.created_at)}>
						发布于 {formatRelativeTime(post.created_at)}
					</span>
					{#if wasEdited}
						<span title="最后编辑：{formatExactTime(post.updated_at)}" class="text-slate-400">
							(已编辑)
						</span>
					{/if}
					<span class="text-slate-300">·</span>
					<span>👁 {post.views} 次浏览</span>
				</div>

				{#if post.tags.length > 0}
					<div class="flex flex-wrap gap-1.5 pt-1">
						{#each post.tags as tag (tag)}
							<a
								href="/search?q={encodeURIComponent(`#${tag}`)}"
								class="rounded-full bg-[#FFF0F5] px-2.5 py-0.5 text-xs font-medium text-[#F04E7C] ring-1 ring-[#FF6B93]/20 transition hover:bg-pink-100"
							>
								#{tag}
							</a>
						{/each}
					</div>
				{/if}
			</div>

			<!-- Server-side pre-rendered and ammonia-sanitized HTML -->
			<div
				bind:this={contentEl}
				class="prose-amine mt-7 border-t border-slate-100 pt-7 text-[15px] text-slate-800"
			>
				{@html post.content_html}
			</div>

			<!-- Interaction Action Bar -->
			<div class="mt-8 flex flex-wrap items-center justify-between gap-3 border-t border-slate-100 pt-5">
				<div class="flex flex-wrap items-center gap-2.5">
					<button
						type="button"
						onclick={handleToggleLike}
						class="inline-flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-2 text-xs font-bold transition {liked
							? 'amine-btn-primary'
							: 'border border-slate-200 bg-slate-50 text-slate-700 hover:border-[#FF6B93]/40 hover:bg-[#FFF0F5] hover:text-[#F04E7C]'}"
					>
						<span>♥</span>
						<span>{liked ? '已点赞' : '点赞'} ({post.likes})</span>
					</button>
					<button
						type="button"
						onclick={handleToggleFavorite}
						class="inline-flex cursor-pointer items-center gap-1.5 rounded-full px-4 py-2 text-xs font-bold transition {favorited
							? 'bg-amber-500 text-white shadow-xs'
							: 'border border-slate-200 bg-slate-50 text-slate-700 hover:border-amber-300 hover:bg-amber-50 hover:text-amber-700'}"
					>
						<span>★</span>
						<span>{favorited ? '已收藏' : '收藏'} ({post.favorites})</span>
					</button>
				</div>

				<span class="text-xs font-medium text-slate-400">共 {post.replies} 条评论</span>
			</div>
		</article>

		<!-- Comments Section -->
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
						void handleSubmitComment(null);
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
						<KaomojiPicker onSelect={insertCommentKaomoji} />
						<button
							type="submit"
							disabled={submittingComment || !commentText.trim()}
							class="amine-btn-primary cursor-pointer rounded-xl px-5 py-2 text-xs font-bold disabled:opacity-50"
						>
							{submittingComment ? '发送中...' : '发表评论'}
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
									<a
										href="/user/{c.author_id}"
										class="font-bold text-slate-800 hover:text-[#F04E7C]"
									>
										{c.author_name}
									</a>
									{#if post.author && post.author.id === c.author_id}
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
										onclick={() => handleLikeComment(c.id)}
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
											onclick={() => handleDeleteComment(c.id)}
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
										void handleSubmitComment(c.id);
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
										disabled={submittingComment || !replyText.trim()}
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
													{#if post.author && post.author.id === r.author_id}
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
														onclick={() => handleLikeComment(r.id)}
														class="cursor-pointer transition hover:text-[#F04E7C]"
													>
														♥ {r.likes}
													</button>
													{#if auth.user && (auth.user.id === r.author_id || auth.user.is_superuser)}
														<button
															type="button"
															onclick={() => handleDeleteComment(r.id)}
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
		</div>

		{#if tocItems.length >= 2}
			<aside aria-label="文章目录" class="amine-surface sticky top-20 hidden p-4 xl:block">
				<div class="mb-2.5 flex items-center gap-1.5 text-xs font-extrabold text-slate-700">
					<span class="h-3.5 w-1 rounded-full bg-[#FF6B93]"></span>
					<span>本文目录</span>
				</div>
				<nav class="space-y-1 text-xs">
					{#each tocItems as item (item.id)}
						<a
							href="#{item.id}"
							class="block truncate rounded-lg py-1 transition {item.level === 3
								? 'pl-5'
								: item.level === 2
									? 'pl-2.5'
									: 'pl-1.5 font-semibold'} {activeHeadingId === item.id
								? 'bg-[#FFF0F5] font-bold text-[#F04E7C]'
								: 'text-slate-500 hover:bg-slate-50 hover:text-slate-800'}"
						>
							{item.text}
						</a>
					{/each}
				</nav>
			</aside>
		{/if}
	</div>
{/if}
