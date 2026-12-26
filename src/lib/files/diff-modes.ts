import type { DiffRequestOptions } from "../command-arguments.js";

export type ContentMode = "hunk" | "full";
export type LayoutMode = "inline" | "split";
export type RenderMode = "source" | "rendered";

export function modeFor(options: DiffRequestOptions): ContentMode {
	return options.showFullFile ? "full" : "hunk";
}
