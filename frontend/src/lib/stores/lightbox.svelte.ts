export type LightboxImage = {
	src: string;
	alt: string;
};

let current = $state<LightboxImage | null>(null);

export const lightbox = {
	get current() {
		return current;
	},
	open(src: string, alt = '图片预览') {
		current = { src, alt };
	},
	close() {
		current = null;
	}
};
