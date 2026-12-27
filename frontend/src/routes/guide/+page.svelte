<script lang="ts">
	import { onMount } from 'svelte';
	import { renderMathInElement } from '$lib/markdown/renderMath';

	let guideEl = $state<HTMLElement | null>(null);
	let copiedKey = $state('');

	interface GuideSnippet {
		id: string;
		title: string;
		desc: string;
		code: string;
	}

	const snippets: GuideSnippet[] = [
		{
			id: 'headings',
			title: '1. 标题与强调',
			desc: '使用 # 表示层级标题，使用星号或波浪线进行文字强调。',
			code: `## 二级标题\n### 三级标题\n\n**粗体文字**、*斜体文字*、~~删除线~~、\`行内代码\``
		},
		{
			id: 'lists',
			title: '2. 列表、待办与引用',
			desc: '适合整理番剧推荐清单、活动流程或摘录台词。',
			code: `- 列表项一\n- 列表项二\n\n- [x] 已完成事项\n- [ ] 待办事项\n\n> 这是一段引用内容`
		},
		{
			id: 'links',
			title: '3. 链接与图片',
			desc: '也可以直接点击发帖页的「插入图片或附件」按钮自动生成图片代码。',
			code: `[访问 E=mc² 动漫社](https://www.lnssy-cykj.online)\n![图片说明](图片地址)`
		},
		{
			id: 'code',
			title: '4. 代码块与表格',
			desc: '用三个反引号包裹多行代码，并可注明语言；使用竖线创建表格。',
			code:
				'```python\nprint("Hello E=mc^2!")\n```\n\n| 板块 | 推荐内容 |\n| --- | --- |\n| 季度新番 | 追番讨论与安利 |\n| 同人/杂谈 | 插画与作品感想 |'
		},
		{
			id: 'math-inline',
			title: '5. 行内数学公式（LaTeX）',
			desc: '用单个美元符号 $ ... $ 包裹公式，支持在正文句中自然混排。',
			code: `经典质能方程 $E = mc^2$，或者分式 $ test = \\frac{test}{test} $。`
		},
		{
			id: 'math-block',
			title: '6. 独立块级公式（LaTeX）',
			desc: '用双美元符号 $$ ... $$ 单独成行居中展示复杂公式、积分或矩阵。',
			code: `$$\n\\int_0^\\infty e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2}\n$$`
		}
	];

	async function copyCode(id: string, code: string) {
		try {
			await navigator.clipboard.writeText(code);
			copiedKey = id;
			setTimeout(() => {
				if (copiedKey === id) copiedKey = '';
			}, 1800);
		} catch {
			// ignore clipboard error
		}
	}

	onMount(() => {
		void renderMathInElement(guideEl);
	});
</script>

<svelte:head>
	<title>Markdown 与公式排版指南 | E=mc² 动漫社</title>
</svelte:head>

<article bind:this={guideEl} class="mx-auto w-full max-w-4xl space-y-6">
	<div class="amine-welcome-banner px-6 py-6 text-white sm:px-8 sm:py-7">
		<div class="relative z-10 flex flex-wrap items-center justify-between gap-4">
			<div>
				<div class="mb-2 inline-flex items-center gap-1.5 rounded-full bg-white/20 px-3 py-0.5 text-[11px] font-bold text-white ring-1 ring-white/30">
					<span>📌</span>
					<span>社区排版公告</span>
				</div>
				<h1 class="text-2xl font-extrabold tracking-tight sm:text-3xl">
					Markdown 与 LaTeX 公式排版指南
				</h1>
				<p class="mt-1.5 text-sm text-white/92">
					发帖、写个人简介都支持 Markdown 语法与数学公式渲染，点击任意示例可一键复制。
				</p>
			</div>

			<a
				href="/editor"
				class="rounded-full bg-white px-4 py-2 text-xs font-extrabold text-[#F04E7C] shadow-sm transition hover:-translate-y-0.5 hover:shadow-md"
			>
				去发帖试试 →
			</a>
		</div>
	</div>

	<div class="amine-surface space-y-6 p-6 sm:p-8">
		<div class="rounded-2xl border border-pink-100 bg-[#FFF8FA] p-4 text-xs leading-relaxed text-slate-600">
			<strong class="text-[#F04E7C]">小提示：</strong>
			在发帖编辑页顶部可以直接点击快捷工具栏自动插入标题、粗体、代码块与公式模板，也可以随时切到「效果预览」查看最终呈现效果。
		</div>

		{#each snippets as item (item.id)}
			<section class="space-y-2.5 border-b border-slate-100 pb-6 last:border-b-0 last:pb-0">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div>
						<h2 class="text-base font-extrabold text-slate-800">{item.title}</h2>
						<p class="mt-0.5 text-xs text-slate-500">{item.desc}</p>
					</div>
					<button
						type="button"
						onclick={() => copyCode(item.id, item.code)}
						class="cursor-pointer rounded-lg border border-slate-200 bg-slate-50 px-3 py-1 text-xs font-semibold text-slate-600 transition hover:border-[#FF6B93]/40 hover:bg-[#FFF0F5] hover:text-[#F04E7C]"
					>
						{copiedKey === item.id ? '已复制 ✓' : '复制写法'}
					</button>
				</div>

				<pre class="overflow-x-auto rounded-xl bg-slate-900 p-3.5 font-mono text-xs leading-relaxed text-slate-100">{item.code}</pre>

				<div class="prose-amine rounded-xl border border-slate-100 bg-slate-50/70 px-4 py-3 text-sm">
					{#if item.id === 'headings'}
						<h2 style="margin-top:0">二级标题</h2>
						<h3>三级标题</h3>
						<p>
							<strong>粗体文字</strong>、<em>斜体文字</em>、<del>删除线</del>、<code>行内代码</code>
						</p>
					{:else if item.id === 'lists'}
						<ul>
							<li>列表项一</li>
							<li>列表项二</li>
						</ul>
						<blockquote>这是一段引用内容</blockquote>
					{:else if item.id === 'links'}
						<p>
							<a href="https://www.lnssy-cykj.online" target="_blank" rel="noopener noreferrer">
								访问 E=mc² 动漫社
							</a>
						</p>
					{:else if item.id === 'code'}
						<table class="w-full border-collapse text-xs">
							<thead>
								<tr class="border-b border-slate-200 text-left text-slate-600">
									<th class="py-1.5 pr-4">板块</th>
									<th class="py-1.5">推荐内容</th>
								</tr>
							</thead>
							<tbody>
								<tr class="border-b border-slate-100">
									<td class="py-1.5 pr-4 font-semibold">季度新番</td>
									<td class="py-1.5">追番讨论与安利</td>
								</tr>
								<tr>
									<td class="py-1.5 pr-4 font-semibold">同人/杂谈</td>
									<td class="py-1.5">插画与作品感想</td>
								</tr>
							</tbody>
						</table>
					{:else if item.id === 'math-inline'}
						<p>
							经典质能方程 <span class="math-inline" data-math="E = mc^2">E = mc^2</span>，或者分式
							<span class="math-inline" data-math={'test = \\frac{test}{test}'}>
								{'test = \\frac{test}{test}'}
							</span>。
						</p>
					{:else if item.id === 'math-block'}
						<div
							class="math-display"
							data-math={'\\int_0^\\infty e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2}'}
						>
							{'\\int_0^\\infty e^{-x^2}\\,dx = \\frac{\\sqrt{\\pi}}{2}'}
						</div>
					{/if}
				</div>
			</section>
		{/each}
	</div>
</article>
