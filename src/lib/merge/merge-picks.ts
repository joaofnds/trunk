import { SvelteSet } from "svelte/reactivity";
import { flattened } from "../display-text.js";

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

/** The lines taken in one conflicted file, or the output typed over them. */
export interface MergePicks {
	readonly taken: ReadonlySet<string>;
	readonly typed: string | null;
	readonly selectedOutput?: string | undefined;
	readonly position?: MergePosition | undefined;
}

/** A conflicted file in one of the open repositories. */
export interface FilePlace {
	readonly repo: string;
	readonly path: string;
}

interface FileDraft {
	/** What the file's sides read as when the picks were made. */
	readonly revision: string;
	readonly refusalReason?: string;
	readonly picks: MergePicks;
}

/** Output that could not be saved, and why. */
interface RefusedOutput {
	readonly revision: string;
	readonly text: string;
	readonly reason: string;
}

/**
 * The picks made in each conflicted file, kept while the user looks at another
 * file and for only as long as the file's sides read as they did.
 */
export class MergePicksStore {
	readonly #kept = new Map<string, FileDraft>();
	readonly #drafts = new SvelteSet<string>();
	readonly #saving = new SvelteSet<string>();

	get(place: FilePlace): FileDraft | undefined {
		return this.#kept.get(keyOf(place));
	}

	/** The output an unsaved draft of the file would write. */
	draftText(place: FilePlace): string | undefined {
		const picks = this.get(place)?.picks;
		return picks?.typed ?? picks?.selectedOutput;
	}

	draftPaths(repo: string): string[] {
		const prefix = keyOf({ repo, path: "" });
		return Array.from(this.#drafts)
			.filter((key) => key.startsWith(prefix))
			.map((key) => key.slice(prefix.length));
	}

	isSaving(place: FilePlace): boolean {
		return this.#saving.has(keyOf(place));
	}

	/** Holds the file until the function it returns is called, or returns
	 *  nothing when a save already holds it. */
	startSave(place: FilePlace): (() => void) | undefined {
		const key = keyOf(place);
		if (this.#saving.has(key)) return undefined;

		this.#saving.add(key);
		return () => {
			this.#saving.delete(key);
		};
	}

	/** Keeps output that was refused as a draft, unless the file moved on. */
	refused(place: FilePlace, { revision, text, reason }: RefusedOutput): void {
		const key = keyOf(place);
		const entry = this.#kept.get(key);
		if (entry?.revision !== revision) return;

		this.#drafts.add(key);
		this.#kept.set(key, {
			revision,
			refusalReason: reason,
			picks: { ...entry.picks, typed: text },
		});
	}

	set(place: FilePlace, revision: string, picks: MergePicks): void {
		const key = keyOf(place);
		const previous = this.#kept.get(key);
		const position =
			previous?.revision === revision ? previous.picks.position : undefined;
		this.#kept.set(key, { revision, picks: { ...picks, position } });

		if (picks.typed !== null || picks.selectedOutput !== undefined) {
			this.#drafts.add(key);
		} else {
			this.#drafts.delete(key);
		}
	}

	rememberPosition(
		place: FilePlace,
		revision: string,
		position: MergePosition,
	): void {
		const key = keyOf(place);
		const entry = this.#kept.get(key);
		if (entry?.revision !== revision) return;

		this.#kept.set(key, { ...entry, picks: { ...entry.picks, position } });
	}

	forget(place: FilePlace): void {
		const key = keyOf(place);
		this.#kept.delete(key);
		this.#drafts.delete(key);
	}
}

/** Neither a repository's path nor a file's can hold a NUL. */
function keyOf({ repo, path }: FilePlace): string {
	return `${repo}\0${path}`;
}

export function mergeDraftBlocker(
	picks: MergePicksStore,
	repo: string,
	action: "restarting" | "closing this repository",
): string | null {
	const paths = picks.draftPaths(repo);
	return paths.length > 0
		? `Save or discard edited Output for ${paths.map(flattened).join(", ")} in ${flattened(repo)} before ${action}.`
		: null;
}
