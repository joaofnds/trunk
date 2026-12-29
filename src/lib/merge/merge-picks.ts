import { untrack } from "svelte";
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import { flattened } from "../display-text.js";
import { displayPath, type FileKey } from "../files/file-status.js";
import type { TakenLines } from "./taken-lines.js";

export interface MergePosition {
	readonly conflict: number;
	readonly fullFile: boolean;
	readonly expanded: readonly number[];
	readonly sourceTop: number;
	readonly sourceLeft: number;
	readonly outputTop: number;
	readonly outputLeft: number;
	readonly start: number;
	readonly end: number;
	readonly direction: "forward" | "backward" | "none";
}

/** The text is kept whole, since the file can change under the lines it was
 *  taken from. */
export interface OutputDraft {
	readonly text: string;
	readonly typed: boolean;
}

export interface MergePicks {
	readonly taken: TakenLines;
	readonly draft: OutputDraft | null;
	readonly position?: MergePosition | undefined;
}

export interface FilePlace {
	readonly repo: string;
	readonly path: FileKey;
}

interface FileDraft {
	readonly place: FilePlace;
	readonly revision: string;
	readonly refusalReason?: string;
	readonly picks: MergePicks;
}

interface RefusedOutput {
	readonly revision: string;
	readonly text: string;
	readonly reason: string;
}

export class MergePicksStore {
	readonly #kept = new SvelteMap<string, FileDraft>();
	readonly #saving = new SvelteSet<string>();

	get(place: FilePlace): FileDraft | undefined {
		return this.#kept.get(keyOf(place));
	}

	draftText(place: FilePlace): string | undefined {
		return this.get(place)?.picks.draft?.text;
	}

	draftPaths(repo: string): FileKey[] {
		return Array.from(this.#kept.values())
			.filter(({ place, picks }) => place.repo === repo && picks.draft)
			.map(({ place }) => place.path);
	}

	isSaving(place: FilePlace): boolean {
		return this.#saving.has(keyOf(place));
	}

	startSave(place: FilePlace): (() => void) | undefined {
		const key = keyOf(place);
		if (this.#saving.has(key)) return undefined;

		this.#saving.add(key);

		return () => {
			this.#saving.delete(key);
		};
	}

	refused(place: FilePlace, { revision, text, reason }: RefusedOutput): void {
		const entry = this.#at(place, revision);
		if (entry === undefined) return;

		this.#kept.set(keyOf(place), {
			place,
			revision,
			refusalReason: reason,
			picks: { ...entry.picks, draft: { text, typed: true } },
		});
	}

	set(place: FilePlace, revision: string, picks: MergePicks): void {
		const position = this.#at(place, revision)?.picks.position;
		this.#kept.set(keyOf(place), {
			place,
			revision,
			picks: { ...picks, position },
		});
	}

	rememberPosition(
		place: FilePlace,
		revision: string,
		position: MergePosition,
	): void {
		const entry = this.#at(place, revision);
		if (entry === undefined) return;

		this.#kept.set(keyOf(place), {
			...entry,
			picks: { ...entry.picks, position },
		});
	}

	forget(place: FilePlace): void {
		this.#kept.delete(keyOf(place));
	}

	/** Untracked, since an effect that writes a file's picks reads them here
	 *  first and would run again on its own write. */
	#at(place: FilePlace, revision: string): FileDraft | undefined {
		const entry = untrack(() => this.get(place));
		return entry?.revision === revision ? entry : undefined;
	}
}

function keyOf({ repo, path }: FilePlace): string {
	return JSON.stringify([repo, path]);
}

export function mergeDraftBlocker(
	picks: MergePicksStore,
	repo: string,
	action: "restarting" | "closing this repository",
): string | null {
	const paths = picks.draftPaths(repo);
	return paths.length > 0
		? `Save or discard edited Output for ${paths.map(displayPath).map(flattened).join(", ")} in ${flattened(repo)} before ${action}.`
		: null;
}
