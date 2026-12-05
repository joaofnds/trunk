import type { ComponentProps, Snippet } from "svelte";
import type TextField from "./TextField.svelte";

type Props = ComponentProps<typeof TextField>;

declare const glyph: Snippet;

/** Props TextField refuses. svelte-check fails the moment one of them compiles,
 *  so a variant that would drop a glyph, a mark, a size or a non-text type
 *  cannot be asked for. */
export const refused: Props[] = [
	// @ts-expect-error A title draws no glyph.
	{ variant: "title", leading: glyph },
	// @ts-expect-error A bare field draws no mark.
	{ variant: "bare", trailing: glyph },
	// @ts-expect-error A palette field draws no glyph.
	{ variant: "palette", leading: glyph },
	// @ts-expect-error A palette field runs at its own height.
	{ variant: "palette", size: "sm" },
	// @ts-expect-error A bare field takes its caller's height.
	{ variant: "bare", size: "lg" },
	// @ts-expect-error A checkbox is no text field.
	{ type: "checkbox" },
];
