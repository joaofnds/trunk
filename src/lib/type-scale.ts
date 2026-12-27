/** What `src/tokens.css` declares, for code that measures text before it is drawn. */
export const TEXT_STEPS = {
	caption: 10,
	small: 11,
	callout: 12,
	body: 13,
	title: 15,
	display: 22,
} as const;

export const TEXT_WEIGHTS = {
	regular: 400,
	medium: 500,
	semibold: 600,
} as const;

export type TextStep = keyof typeof TEXT_STEPS;
export type TextWeight = keyof typeof TEXT_WEIGHTS;
