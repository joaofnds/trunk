import { join } from "node:path";
import { root } from "./source-files.js";
import { layeredInForeignObjects, readSource } from "./webkit-layers.js";

const WRITTEN = "Scratch.svelte";

/** `markup` inside the only `foreignObject` of a component. */
export const framed = (
	markup: string,
	{ script = "", style = "" }: { script?: string; style?: string } = {},
) =>
	`<script>${script}</script><svg><foreignObject>${markup}</foreignObject></svg><style>${style}</style>`;

/** The layers in a component written as `source`. `beside` holds the text of each file
 *  it reads that is not the one on disk. */
export function layeredIn(
	source: string,
	beside: Readonly<Record<string, string>> = {},
): string[] {
	const written = new Map(
		Object.entries({ [WRITTEN]: source, ...beside }).map(([file, text]) => [
			join(root, file),
			text,
		]),
	);

	return layeredInForeignObjects(
		join(root, WRITTEN),
		(file) => written.get(file) ?? readSource(file),
	);
}
