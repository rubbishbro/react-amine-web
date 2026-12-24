import type { Live2DModel as Live2DModelType } from 'pixi-live2d-display-lipsyncpatch/cubism4';
import { MOOD_TO_EXPRESSION, type MascotMood } from './characters';

const CUBISM_CORE_URL = '/live2d/core/live2dcubismcore.min.js';

let cubismCorePromise: Promise<void> | null = null;
let tickerRegistered = false;
const preloadedUrls = new Set<string>();

function ensureCubismCoreLoaded(): Promise<void> {
	if (typeof window === 'undefined') return Promise.resolve();
	const win = window as unknown as Record<string, unknown>;
	if (win.Live2DCubismCore) return Promise.resolve();
	if (cubismCorePromise) return cubismCorePromise;

	cubismCorePromise = new Promise<void>((resolve, reject) => {
		const existing = document.querySelector<HTMLScriptElement>(
			`script[src="${CUBISM_CORE_URL}"]`
		);
		if (existing) {
			if (win.Live2DCubismCore) {
				resolve();
				return;
			}
			existing.addEventListener('load', () => resolve(), { once: true });
			existing.addEventListener('error', () => reject(new Error('Cubism Core 加载失败')), {
				once: true
			});
			return;
		}

		const script = document.createElement('script');
		script.src = CUBISM_CORE_URL;
		script.async = true;
		script.onload = () => resolve();
		script.onerror = () => {
			cubismCorePromise = null;
			reject(new Error('Cubism Core 加载失败'));
		};
		document.head.appendChild(script);
	});

	return cubismCorePromise;
}

interface Model3JsonShape {
	FileReferences?: {
		Moc?: string;
		Textures?: string[];
		Physics?: string;
		Pose?: string;
		Expressions?: Array<{ File?: string }>;
		Motions?: Record<string, Array<{ File?: string }>>;
	};
}

/**
 * Speculatively warm the browser HTTP cache for model3.json + its moc3, WebP texture,
 * physics, pose, initial idle motion, and normal expression in parallel with PixiJS & Cubism Core!
 */
async function preloadModelBundle(modelUrl: string): Promise<void> {
	if (typeof window === 'undefined' || preloadedUrls.has(modelUrl)) return;
	preloadedUrls.add(modelUrl);
	try {
		const res = await fetch(modelUrl, { cache: 'force-cache' });
		if (!res.ok) return;
		const data = (await res.json()) as Model3JsonShape;
		const refs = data.FileReferences;
		if (!refs) return;

		const base = new URL(modelUrl, window.location.origin);
		const files: string[] = [];
		if (refs.Moc) files.push(refs.Moc);
		if (refs.Textures) files.push(...refs.Textures);
		if (refs.Physics) files.push(refs.Physics);
		if (refs.Pose) files.push(refs.Pose);
		const idleFile = refs.Motions?.Idle?.[0]?.File;
		if (idleFile) files.push(idleFile);
		const tapHeadFile = refs.Motions?.Tap_Head?.[0]?.File;
		if (tapHeadFile) files.push(tapHeadFile);
		const normalExp = refs.Expressions?.[0]?.File;
		if (normalExp) files.push(normalExp);

		await Promise.allSettled(
			files.map((rel) => fetch(new URL(rel, base).toString(), { cache: 'force-cache' }))
		);
	} catch {
		// Non-fatal speculative preload
	}
}

export interface Live2DStageController {
	loadCharacter: (modelUrl: string) => Promise<{ loadMs: number }>;
	performReaction: (mood: MascotMood, motion: string, speechDurationMs?: number) => void;
	setExpression: (mood: MascotMood) => void;
	playMotion: (group: string) => void;
	destroy: () => void;
}

export interface Live2DStageOptions {
	canvas: HTMLCanvasElement;
	width: number;
	height: number;
	initialModelUrl?: string;
	onHit?: (area: 'Head' | 'Body') => void;
}

export async function createLive2DStage(options: Live2DStageOptions): Promise<Live2DStageController> {
	// Wave 1 (parallel!): load Cubism 4 Core script + PixiJS chunks + initial model assets concurrently
	const [, PIXI] = await Promise.all([
		ensureCubismCoreLoaded(),
		import('pixi.js'),
		options.initialModelUrl ? preloadModelBundle(options.initialModelUrl) : Promise.resolve()
	]);

	const win = window as unknown as Record<string, unknown>;
	if (!win.PIXI) {
		win.PIXI = PIXI;
	}

	// Wave 2: safely evaluate cubism4 plugin now that window.Live2DCubismCore and window.PIXI exist
	const { Live2DModel, MotionPriority } = await import(
		'pixi-live2d-display-lipsyncpatch/cubism4'
	);

	if (!tickerRegistered) {
		Live2DModel.registerTicker(PIXI.Ticker);
		tickerRegistered = true;
	}

	const app = new PIXI.Application({
		view: options.canvas,
		width: options.width,
		height: options.height,
		backgroundAlpha: 0,
		antialias: true,
		autoDensity: true,
		resolution: Math.min(window.devicePixelRatio || 1, 2)
	});

	let currentModel: Live2DModelType | null = null;
	let disposed = false;
	let mouthEndAt = 0;
	let expressionResetTimer: ReturnType<typeof setTimeout> | null = null;
	let loadSeq = 0;

	// Lip-sync ticker: smoothly modulates ParamMouthOpenY while character is speaking
	const lipSyncTick = () => {
		if (!currentModel || disposed) return;
		const coreModel = currentModel.internalModel?.coreModel as
			| { setParameterValueById?: (id: string, value: number) => void }
			| undefined;
		if (!coreModel?.setParameterValueById) return;

		const now = performance.now();
		if (now < mouthEndAt) {
			const remainRatio = Math.min(1, (mouthEndAt - now) / 280);
			const wave =
				0.42 +
				0.32 * Math.sin(now * 0.022) +
				0.2 * Math.sin(now * 0.047) +
				0.08 * Math.cos(now * 0.013);
			coreModel.setParameterValueById(
				'ParamMouthOpenY',
				Math.max(0, Math.min(1, wave * remainRatio))
			);
		} else if (mouthEndAt > 0) {
			coreModel.setParameterValueById('ParamMouthOpenY', 0);
			mouthEndAt = 0;
		}
	};
	app.ticker.add(lipSyncTick);

	// Lightweight gaze tracking toward cursor on desktop
	const onPointerMove = (e: PointerEvent) => {
		if (!currentModel || disposed) return;
		const rect = options.canvas.getBoundingClientRect();
		if (rect.width <= 0 || rect.height <= 0) return;
		const localX = e.clientX - rect.left;
		const localY = e.clientY - rect.top;
		currentModel.focus(localX, localY);
	};
	window.addEventListener('pointermove', onPointerMove, { passive: true });

	// Interactive tap detection (upper 44% = Head, lower = Body)
	const onCanvasClick = (e: MouseEvent) => {
		if (!currentModel || disposed) return;
		const rect = options.canvas.getBoundingClientRect();
		const relY = (e.clientY - rect.top) / Math.max(1, rect.height);
		const area: 'Head' | 'Body' = relY < 0.44 ? 'Head' : 'Body';
		void currentModel.motion(
			area === 'Head' ? 'Tap_Head' : 'Tap_Body',
			undefined,
			MotionPriority.FORCE
		);
		options.onHit?.(area);
	};
	options.canvas.addEventListener('click', onCanvasClick);

	function fitModel(model: Live2DModelType) {
		const naturalW = model.width || 1;
		const naturalH = model.height || 1;
		const scale = Math.min((options.width * 0.94) / naturalW, (options.height * 0.96) / naturalH);
		model.scale.set(scale);
		model.anchor.set(0.5, 1);
		model.position.set(options.width * 0.5, options.height * 1.02);
	}

	async function loadCharacter(modelUrl: string): Promise<{ loadMs: number }> {
		const seq = ++loadSeq;
		const startedAt = performance.now();

		// Preload assets in parallel if switching to a new character
		await preloadModelBundle(modelUrl);

		const nextModel = await Live2DModel.from(modelUrl, {
			autoHitTest: false,
			autoFocus: false
		});

		if (disposed || seq !== loadSeq) {
			nextModel.destroy();
			return { loadMs: Math.round(performance.now() - startedAt) };
		}

		if (currentModel) {
			app.stage.removeChild(currentModel);
			currentModel.destroy();
			currentModel = null;
		}

		fitModel(nextModel);
		app.stage.addChild(nextModel);
		currentModel = nextModel;
		mouthEndAt = 0;

		void nextModel.expression(MOOD_TO_EXPRESSION.normal);
		void nextModel.motion('Tap_Head', undefined, MotionPriority.NORMAL);

		return { loadMs: Math.round(performance.now() - startedAt) };
	}

	function setExpression(mood: MascotMood) {
		if (!currentModel || disposed) return;
		const exprName = MOOD_TO_EXPRESSION[mood] ?? MOOD_TO_EXPRESSION.normal;
		void currentModel.expression(exprName);
	}

	function playMotion(group: string) {
		if (!currentModel || disposed) return;
		void currentModel.motion(group, undefined, MotionPriority.FORCE);
	}

	function performReaction(mood: MascotMood, motion: string, speechDurationMs = 2200) {
		if (!currentModel || disposed) return;
		if (expressionResetTimer) clearTimeout(expressionResetTimer);

		setExpression(mood);
		playMotion(motion || 'Tap');

		if (speechDurationMs > 0) {
			mouthEndAt = performance.now() + Math.min(5500, Math.max(900, speechDurationMs));
		}

		if (mood !== 'normal' && mood !== 'sleep') {
			expressionResetTimer = setTimeout(() => {
				setExpression('normal');
			}, 6000);
		}
	}

	function destroy() {
		disposed = true;
		if (expressionResetTimer) clearTimeout(expressionResetTimer);
		window.removeEventListener('pointermove', onPointerMove);
		options.canvas.removeEventListener('click', onCanvasClick);
		app.ticker.remove(lipSyncTick);
		if (currentModel) {
			app.stage.removeChild(currentModel);
			currentModel.destroy();
			currentModel = null;
		}
		app.destroy(false, { children: true, texture: true, baseTexture: true });
	}

	return {
		loadCharacter,
		performReaction,
		setExpression,
		playMotion,
		destroy
	};
}
