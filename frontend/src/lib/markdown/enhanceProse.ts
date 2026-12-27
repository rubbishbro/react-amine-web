/**
 * Enhances server-rendered `.prose-amine` blocks with:
 * 1. One-click copy buttons on every `<pre>` code block.
 * 2. Lightbox click handlers on embedded images.
 */
export function enhanceProseElement(
	root: HTMLElement | null,
	onImageClick?: (src: string, alt: string) => void
): () => void {
	if (!root) return () => {};

	const cleanups: Array<() => void> = [];

	// 1. Code block copy buttons
	const preBlocks = root.querySelectorAll<HTMLPreElement>('pre');
	for (const pre of preBlocks) {
		if (pre.dataset.copyEnhanced === '1') continue;
		pre.dataset.copyEnhanced = '1';
		pre.classList.add('prose-code-block');

		const btn = document.createElement('button');
		btn.type = 'button';
		btn.className = 'prose-copy-btn';
		btn.textContent = '复制';
		btn.setAttribute('aria-label', '复制代码');

		let timer: ReturnType<typeof setTimeout> | null = null;
		const onClick = async () => {
			const codeText = pre.querySelector('code')?.textContent ?? pre.textContent ?? '';
			try {
				await navigator.clipboard.writeText(codeText);
				btn.textContent = '✓ 已复制';
				btn.dataset.copied = '1';
			} catch {
				btn.textContent = '复制失败';
			}
			if (timer) clearTimeout(timer);
			timer = setTimeout(() => {
				btn.textContent = '复制';
				delete btn.dataset.copied;
			}, 1600);
		};

		btn.addEventListener('click', onClick);
		pre.appendChild(btn);
		cleanups.push(() => {
			if (timer) clearTimeout(timer);
			btn.removeEventListener('click', onClick);
		});
	}

	// 2. Image lightbox zoom
	if (onImageClick) {
		const imgs = root.querySelectorAll<HTMLImageElement>('img');
		for (const img of imgs) {
			img.classList.add('cursor-zoom-in');
			const onClick = (e: MouseEvent) => {
				if (!img.src) return;
				e.preventDefault();
				onImageClick(img.src, img.alt || '图片预览');
			};
			img.addEventListener('click', onClick);
			cleanups.push(() => img.removeEventListener('click', onClick));
		}
	}

	return () => {
		for (const fn of cleanups) fn();
	};
}
