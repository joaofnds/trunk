import type { ComponentProps } from "svelte";
import type TextArea from "./TextArea.svelte";

type Props = ComponentProps<typeof TextArea>;

/** Props TextArea refuses. svelte-check fails the moment one of them compiles,
 *  so prose cannot be asked to hide its text. */
export const refused: Props[] = [
	// @ts-expect-error A field paints its own text.
	{ painted: true },
	// @ts-expect-error A bare area paints its own text.
	{ variant: "bare", painted: true },
];
