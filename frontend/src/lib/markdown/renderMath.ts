let katexModulePromise: Promise<typeof import('katex')> | null = null;

async function loadKatex() {
	if (!katexModulePromise) {
		katexModulePromise = Promise.all([
			import('katex'),
			import('katex/dist/katex.min.css')
		]).then(([mod]) => mod);
	}
	return katexModulePromise;
}

export async function renderMathInElement(container: HTMLElement | null): Promise<void> {
	if (!container || typeof window === 'undefined') return;
	const nodes = container.querySelectorAll<HTMLElement>(
		'.math-inline:not([data-math-rendered="1"]), .math-display:not([data-math-rendered="1"])'
	);
	if (nodes.length === 0) return;

	const katexMod = await loadKatex();
	const katex = katexMod.default ?? katexMod;

	for (const el of nodes) {
		const tex = el.dataset.math ?? el.textContent ?? '';
		const displayMode = el.classList.contains('math-display');
		try {
			katex.render(tex, el, {
				displayMode,
				throwOnError: false,
				strict: 'ignore'
			});
			el.dataset.mathRendered = '1';
		} catch {
			// Keep readable fallback text
		}
	}
}
