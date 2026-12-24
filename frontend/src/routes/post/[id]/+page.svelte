<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import type { PageData } from './$types';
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
	import { auth } from '$lib/stores/auth.svelte';

	let { data }: { data: PageData } = $props();

	let post = $state<PageData['post']>(null);
	let comments = $state<CommentWithAuthor[]>([]);
	let liked = $state(false);
	let favorited = $state(false);
	let commentText = $state('');
	let replyToId = $state<number | null>(null);
	let replyText = $state('');
	let submittingComment = $state(false);
	let actionError = $state('');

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
			await goto('/');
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
	<title>{post ? `${post.title} | 动漫社` : '帖子详情 | 动漫社'}</title>
</svelte:head>

{#if data.error || !post}
	<div class="rounded-2xl border border-slate-200 bg-white p-8 text-center">
		<p class="text-sm text-slate-500">{data.error ?? '帖子不存在'}</p>
		<a href="/" class="mt-4 inline-block text-sm font-medium text-pink-600 hover:underline">
			返回社区首页
		</a>
	</div>
{:else}
	<div class="space-y-6">
		{#if actionError}
			<div class="rounded-xl border border-rose-200 bg-rose-50 px-4 py-2.5 text-xs text-rose-700">
				{actionError}
			</div>
		{/if}

		<article class="rounded-2xl border border-slate-200/80 bg-white p-6 md:p-8">
			<div class="mb-4 flex flex-wrap items-center justify-between gap-2 text-xs text-slate-500">
				<div class="flex flex-wrap items-center gap-2">
					<a href="/" class="text-[#FF85A1] font-semibold hover:underline">← 返回列表</a>
					<span>·</span>
					{#if post.author}
						<a href="/user/{post.author.id}" class="font-semibold text-slate-700 hover:text-[#FF85A1]">
							{post.author.username}
						</a>
					{:else}
						<span class="font-semibold text-slate-700">匿名社员</span>
					{/if}
					<span>·</span>
					<span>浏览 {post.views}</span>
				</div>

				{#if canManagePost}
					<div class="flex items-center gap-2">
						{#if auth.user?.is_superuser}
							<button
								type="button"
								onclick={handleTogglePin}
								class="cursor-pointer rounded-lg border border-slate-200 px-2.5 py-1 text-xs hover:bg-slate-100"
							>
								{post.is_pinned ? '取消置顶' : '置顶'}
							</button>
						{/if}
						<a
							href="/editor/{post.id}"
							class="rounded-lg border border-slate-200 px-2.5 py-1 text-xs hover:bg-slate-100"
						>
							编辑
						</a>
						<button
							type="button"
							onclick={handleDeletePost}
							class="cursor-pointer rounded-lg border border-rose-200 px-2.5 py-1 text-xs text-rose-600 hover:bg-rose-50"
						>
							删除
						</button>
					</div>
				{/if}
			</div>

			<h1 class="text-2xl font-bold text-slate-900">
				{#if post.is_pinned}
					<span class="mr-2 inline-block rounded bg-pink-100 px-2 py-0.5 text-xs font-semibold text-pink-700">
						置顶
					</span>
				{/if}
				{post.title}
			</h1>

			{#if post.tags.length > 0}
				<div class="mt-3 flex flex-wrap gap-1.5">
					{#each post.tags as tag (tag)}
						<a
							href="/search?q={encodeURIComponent(`#${tag}`)}"
							class="rounded-full bg-pink-50 px-2.5 py-0.5 text-xs text-pink-700 transition hover:bg-pink-100"
						>
							#{tag}
						</a>
					{/each}
				</div>
			{/if}

			<!-- Server-side pre-rendered and ammonia-sanitized HTML -->
			<div class="prose-amine mt-6 border-t border-slate-100 pt-6 text-slate-800">
				{@html post.content_html}
			</div>

			<div class="mt-8 flex flex-wrap items-center gap-3 border-t border-slate-100 pt-5">
				<button
					type="button"
					onclick={handleToggleLike}
					class="cursor-pointer rounded-full px-4 py-1.5 text-xs font-semibold transition {liked
						? 'bg-pink-600 text-white'
						: 'bg-slate-100 text-slate-700 hover:bg-pink-50 hover:text-pink-600'}"
				>
					♥ 点赞 ({post.likes})
				</button>
				<button
					type="button"
					onclick={handleToggleFavorite}
					class="cursor-pointer rounded-full px-4 py-1.5 text-xs font-semibold transition {favorited
						? 'bg-amber-500 text-white'
						: 'bg-slate-100 text-slate-700 hover:bg-amber-50 hover:text-amber-700'}"
				>
					★ 收藏 ({post.favorites})
				</button>
				<span class="text-xs text-slate-400">评论 {post.replies}</span>
			</div>
		</article>

		<section class="rounded-2xl border border-slate-200/80 bg-white p-6 space-y-5">
			<h2 class="text-base font-bold text-slate-900">评论区 ({comments.length})</h2>

			{#if auth.user}
				<form
					onsubmit={(e) => {
						e.preventDefault();
						void handleSubmitComment(null);
					}}
					class="space-y-2.5"
				>
					<textarea
						bind:value={commentText}
						rows={3}
						maxlength={2000}
						placeholder="发一条友善的评论..."
						class="w-full rounded-xl border border-slate-200 p-3 text-sm outline-none focus:border-pink-500"
					></textarea>
					<div class="flex justify-end">
						<button
							type="submit"
							disabled={submittingComment || !commentText.trim()}
							class="cursor-pointer rounded-xl bg-pink-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-pink-700 disabled:opacity-50"
						>
							{submittingComment ? '发送中...' : '发表评论'}
						</button>
					</div>
				</form>
			{:else}
				<p class="text-xs text-slate-500">
					<a href="/login" class="font-medium text-pink-600 hover:underline">登录后</a> 即可参与讨论。
				</p>
			{/if}

			{#if topLevelComments.length === 0}
				<p class="py-6 text-center text-xs text-slate-400">还没有评论，快来抢沙发～</p>
			{:else}
				<div class="divide-y divide-slate-100">
					{#each topLevelComments as c (c.id)}
						<div class="py-4 space-y-2.5">
							<div class="flex items-center justify-between text-xs text-slate-500">
								<span class="font-semibold text-slate-800">{c.author_name}</span>
								<div class="flex items-center gap-3">
									<button
										type="button"
										onclick={() => handleLikeComment(c.id)}
										class="cursor-pointer hover:text-pink-600"
									>
										♥ {c.likes}
									</button>
									{#if auth.user}
										<button
											type="button"
											onclick={() => (replyToId = replyToId === c.id ? null : c.id)}
											class="cursor-pointer hover:text-pink-600"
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
								</div>
							</div>

							<p class="whitespace-pre-wrap text-sm leading-relaxed text-slate-700">{c.content}</p>

							{#if replyToId === c.id}
								<form
									onsubmit={(e) => {
										e.preventDefault();
										void handleSubmitComment(c.id);
									}}
									class="flex gap-2 pt-1"
								>
									<input
										bind:value={replyText}
										placeholder="回复 {c.author_name}..."
										class="flex-1 rounded-xl border border-slate-200 px-3 py-1.5 text-xs outline-none focus:border-pink-500"
									/>
									<button
										type="submit"
										disabled={submittingComment || !replyText.trim()}
										class="cursor-pointer rounded-xl bg-slate-900 px-3.5 py-1.5 text-xs font-semibold text-white disabled:opacity-50"
									>
										回复
									</button>
								</form>
							{/if}

							{#if (repliesByParent.get(c.id) ?? []).length > 0}
								<div class="ml-4 space-y-2 border-l-2 border-slate-100 pl-3.5">
									{#each repliesByParent.get(c.id) ?? [] as r (r.id)}
										<div class="rounded-xl bg-slate-50 px-3 py-2 text-xs space-y-1">
											<div class="flex items-center justify-between text-slate-500">
												<span class="font-semibold text-slate-700">{r.author_name}</span>
												<div class="flex items-center gap-2.5">
													<button
														type="button"
														onclick={() => handleLikeComment(r.id)}
														class="cursor-pointer hover:text-pink-600"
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
{/if}
