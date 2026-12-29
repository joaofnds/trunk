export const letter = (text: string) => ({
	text,
	glyph: "",
	isInvisible: false,
	isTrailing: false,
});

export const blank = (
	text: string,
	glyph: string,
	{ isTrailing } = { isTrailing: false },
) => ({
	text,
	glyph,
	isInvisible: true,
	isTrailing,
});
