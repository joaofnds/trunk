import type { DiffRequestOptions } from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
import { type FileKey, fileKey } from "../files/file-status.js";
import type { ContentMode } from "../types.js";

export interface LoadedDiff {
	readonly diff: FileDiff | undefined;
	readonly options: Readonly<DiffRequestOptions>;
}

export interface LoadedDiffs<Source> {
	readonly source: Source | null;
	readonly byPath: ReadonlyMap<string, LoadedDiff>;
}

export interface DiffSlot<Source> {
	readonly source: Source | null;
	readonly path: FileKey;
}

export function noLoadedDiffs<Source>(): LoadedDiffs<Source> {
	return { source: null, byPath: new Map() };
}

export function withLoadedDiff<Source>(
	loaded: LoadedDiffs<Source>,
	slot: DiffSlot<Source> & { readonly source: Source },
	diff: LoadedDiff,
): LoadedDiffs<Source> {
	const byPath = new Map(loaded.source === slot.source ? loaded.byPath : []);
	byPath.set(slot.path, diff);

	return { source: slot.source, byPath };
}

export function loadedDiffFor<Source>(
	loaded: LoadedDiffs<Source>,
	slot: DiffSlot<Source>,
): LoadedDiff | undefined {
	return loaded.source === slot.source
		? loaded.byPath.get(slot.path)
		: undefined;
}

export function modeFor(options: DiffRequestOptions): ContentMode {
	return options.showFullFile ? "full" : "hunk";
}

export function loadedModeFor<Source>(
	loaded: LoadedDiffs<Source>,
	slot: DiffSlot<Source>,
): ContentMode | null {
	const diff = loadedDiffFor(loaded, slot);

	return diff ? modeFor(diff.options) : null;
}

export function shownDiff<Source>(
	list: readonly FileDiff[],
	loaded: LoadedDiffs<Source>,
	slot: DiffSlot<Source>,
): FileDiff[] {
	const shown = loadedDiffFor(loaded, slot);
	if (shown) return shown.diff ? [shown.diff] : [];

	return list.filter((file) => fileKey(file) === slot.path);
}
