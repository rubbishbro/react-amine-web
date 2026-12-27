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
	import CommentSection from '$lib/components/post/CommentSection.svelte';
	import PostToc, { type TocItem } from '$lib/components/post/PostToc.svelte';
	import {
		ApiError,
		deletePost,
		fetchMyPostInteraction,
		fetchPostById,
		setPostPinned,
		togglePostFavorite,
		togglePostLike,
		type CommentWithAuthor
	} from '$lib/api/client';
	import { getCategoryStyle } from '$lib/config/categories';
	import { auth } from '$lib/stores/auth.svelte';

	let { data }: { data: PageData } = $props();

	let back = $derived(returnLink(page.url));
	let backLabel = $derived(
		back.startsWith('/user/')
			? '返回个人主页'
			: back.startsWith('/search')
				? '返回搜索结果'
				: '返回帖子列表'
	);

	let post = $state<PageData['post']>(null);
	let comments = $state<CommentWithAuthor[]>([]);
	let liked = $state(false);
	let favorited = $state(false);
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

	let canManagePost = $derived(
		Boolean(
			auth.user && post && (auth.user.is_superuser || post.author?.id === auth.user.id)
		)
	);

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

			<PostToc items={tocItems} activeId={activeHeadingId} variant="mobile" />

			<article class="amine-surface p-6 sm:p-9">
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

				<div
					bind:this={contentEl}
					class="prose-amine mt-7 border-t border-slate-100 pt-7 text-[15px] text-slate-800"
				>
					{@html post.content_html}
				</div>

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

			<CommentSection
				postId={post.id}
				postAuthorId={post.author?.id ?? null}
				bind:comments
				onReplyCountDelta={(delta) => {
					if (post) post = { ...post, replies: Math.max(0, post.replies + delta) };
				}}
				onError={(msg) => (actionError = msg)}
			/>
		</div>

		<PostToc items={tocItems} activeId={activeHeadingId} variant="desktop" />
	</div>
{/if}
