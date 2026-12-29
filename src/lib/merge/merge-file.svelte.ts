import { onDestroy, untrack } from "svelte";
import type { MergeRegion, MergeSides } from "../command-replies.js";
import { ask } from "../dialog.js";
import { flattened } from "../display-text.js";
import {
	errorMessage,
	type FailureWords,
	failureWords,
} from "../error-report.js";
import {
	displayPath,
	type FileKey,
	gitPathArgument,
} from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";
import { plural } from "../plural.js";
import { TrunkError } from "../trunk-error.js";
import type {
	FilePlace,
	MergePicksStore,
	MergePosition,
} from "./merge-picks.js";
import type { MergeResolution } from "./merge-resolution.svelte.js";
import { reportUnsaved } from "./report-unsaved.js";
import { TakenLines } from "./taken-lines.js";

interface MergeFileView {
	readonly resolution: MergeResolution;
	picks(): MergePicksStore;
	repoPath(): string;
	filePath(): FileKey;
	unlistedDraft(): boolean;
	position(): MergePosition | null;
	onleave(): void;
	onopen(position: MergePosition | undefined): void;
	onclose(): void;
	onresolved(): void;
}

interface OpenConflict extends FilePlace {
	readonly kind: "ready";
	readonly sides: MergeSides;
	readonly revision: string;
}

export interface KeptDraft extends FilePlace {
	readonly kind: "recover";
	readonly text: string;
	readonly reason: string;
	readonly retryable: boolean;
}

interface FailedLoad extends FilePlace {
	readonly kind: "error";
	readonly failure: FailureWords;
	readonly retryable: boolean;
}

/** A side that is binary, deleted or a link is a fact about the file, so
 *  loading it again gets the same refusal. */
const UNRESOLVABLE_HERE: ReadonlySet<string> = new Set([
	"binary_conflict",
	"delete_conflict",
	"link_conflict",
]);

/** The file on show stays until the next one is ready. */
export class MergeFile {
	#shown = $state.raw<OpenConflict | KeptDraft | FailedLoad | null>(null);
	#loading = $state(true);
	#load = 0;

	// Derived, since a host's object can change without its path changing, and
	// loading again would drop the reader's place.
	readonly #repo = $derived.by(() => this.view.repoPath());
	readonly #path = $derived.by(() => this.view.filePath());
	readonly #unlisted = $derived.by(() => this.view.unlistedDraft());

	readonly open: OpenConflict | null = $derived.by(() =>
		this.#shown?.kind === "ready" ? this.#shown : null,
	);

	readonly regions: readonly MergeRegion[] = $derived.by(
		() => this.open?.sides.regions ?? [],
	);

	readonly saving: boolean = $derived.by(
		() => this.open !== null && this.view.picks().isSaving(this.open),
	);

	constructor(private readonly view: MergeFileView) {
		$effect(() => {
			const place = { repo: this.#repo, path: this.#path };
			const unlisted = this.#unlisted;
			untrack(() => this.#start(place, unlisted));
		});

		$effect(() => {
			const open = this.open;
			if (!open || this.#loading) return;

			this.view.picks().set(open, open.revision, this.view.resolution.picks);
		});

		onDestroy(() => {
			this.#keepPosition();
			this.#load++;
		});
	}

	get shown(): OpenConflict | KeptDraft | FailedLoad | null {
		return this.#shown;
	}

	get loading(): boolean {
		return this.#loading;
	}

	get held(): boolean {
		return this.#loading || this.saving;
	}

	retry(): void {
		void this.#read({ repo: this.#repo, path: this.#path });
	}

	discardDraft(draft: KeptDraft): void {
		const gone = this.#unlisted;
		this.view.picks().forget(draft);
		if (gone) this.view.onclose();
		else void this.#read(draft);
	}

	async save(): Promise<void> {
		const open = this.open;
		const resolution = this.view.resolution;
		if (!open || this.held || !resolution.settled) return;

		const picks = this.view.picks();
		const finish = picks.startSave(open);
		if (!finish) return;

		const load = this.#load;
		const output = resolution.output;
		try {
			if (resolution.needsReview) {
				const approved = await this.#askToStageAsShown(open.path);
				if (!approved || load !== this.#load) return;
			}

			await safeInvoke("save_merge_result", {
				path: open.repo,
				filePath: gitPathArgument(open.path),
				expectedRevision: open.revision,
				content: output,
			});
			picks.forget(open);
			if (load === this.#load) this.view.onresolved();
		} catch (error) {
			this.#keepUnsaved(open, output, error);
			reportUnsaved(open.path, error);
		} finally {
			finish();
		}
	}

	#start(place: FilePlace, unlisted: boolean): void {
		const draft = unlisted ? this.view.picks().draftText(place) : undefined;
		if (draft === undefined) {
			void this.#read(place);
			return;
		}

		this.#leave();
		this.#offerDraft(place, {
			text: draft,
			reason: "This file is no longer conflicted.",
		});
	}

	#leave(): number {
		if (!this.#loading) this.#keepPosition();
		this.view.onleave();

		return ++this.#load;
	}

	async #read(place: FilePlace): Promise<void> {
		const load = this.#leave();
		const stale = () =>
			load !== this.#load ||
			place.path !== this.#path ||
			place.repo !== this.#repo;

		this.#loading = true;
		if (this.#shown?.repo !== place.repo) this.#shown = null;

		try {
			const sides = await safeInvoke("get_merge_sides", {
				path: place.repo,
				filePath: gitPathArgument(place.path),
				purpose: "editor",
			});
			if (!stale()) this.#show(place, sides);
		} catch (error) {
			if (!stale()) this.#explain(place, error);
		}
	}

	#show(place: FilePlace, sides: MergeSides): void {
		const picks = this.view.picks();
		const kept = picks.get(place);
		const text = picks.draftText(place);
		const fits =
			kept?.refusalReason === undefined && kept?.revision === sides.revision;
		if (kept && text !== undefined && !fits) {
			this.#offerDraft(place, {
				text,
				reason:
					kept.refusalReason ??
					"This conflict changed after you edited Output.",
			});
			return;
		}

		const own = kept?.revision === sides.revision ? kept.picks : undefined;
		this.#shown = {
			kind: "ready",
			repo: place.repo,
			path: place.path,
			sides,
			revision: sides.revision,
		};
		this.view.resolution.open(own);
		this.view.onopen(own?.position);
		this.#loading = false;
	}

	#explain(place: FilePlace, error: unknown): void {
		const code = error instanceof TrunkError ? error.code : null;
		const settled = code === "not_conflicted";
		const retryable = code === null || !UNRESOLVABLE_HERE.has(code);
		const text = this.view.picks().draftText(place);
		if (text !== undefined) {
			this.#offerDraft(place, {
				text,
				reason: errorMessage(error, "Could not open this conflict again"),
				retryable: retryable && !settled,
			});
			return;
		}

		if (settled) {
			this.view.onclose();
			return;
		}

		this.#shown = {
			kind: "error",
			repo: place.repo,
			path: place.path,
			failure: failureWords(error, "Could not load this conflict"),
			retryable,
		};
		this.#loading = false;
	}

	#offerDraft(
		{ repo, path }: FilePlace,
		draft: Pick<KeptDraft, "text" | "reason"> & { retryable?: boolean },
	): void {
		this.#shown = {
			kind: "recover",
			repo,
			path,
			text: draft.text,
			reason: draft.reason,
			retryable: draft.retryable ?? false,
		};
		this.#loading = false;
	}

	#askToStageAsShown(path: FileKey): Promise<boolean> {
		return ask(
			`${plural(this.view.resolution.unresolved, "conflict")} had no lines selected before you edited Output. Stage ${flattened(displayPath(path))} exactly as shown and mark it resolved?`,
			{
				title: "Review Manual Resolution",
				kind: "warning",
				okLabel: "Stage This Output",
			},
		);
	}

	#keepUnsaved(saved: OpenConflict, output: string, error: unknown): void {
		if (!(error instanceof TrunkError)) return;

		const picks = this.view.picks();
		const written = error.workingRevision;
		if (written !== null) {
			picks.set(saved, written, {
				taken: TakenLines.NONE,
				draft: { text: output, typed: true },
			});
			if (!this.#stillShows(saved)) return;

			this.#shown = { ...saved, revision: written };
			this.view.resolution.keepAsTyped(output);
			return;
		}

		if (error.code !== "conflict_changed") return;

		const refusal = { text: output, reason: error.message };
		picks.refused(saved, { revision: saved.revision, ...refusal });
		if (!this.#loading && this.#stillShows(saved)) {
			this.#offerDraft(saved, refusal);
		}
	}

	#stillShows({ repo, path, revision }: OpenConflict): boolean {
		const open = this.open;
		return (
			open?.repo === repo && open.path === path && open.revision === revision
		);
	}

	#keepPosition(): void {
		const open = this.open;
		const position = this.view.position();
		if (!open || !position) return;

		this.view.picks().rememberPosition(open, open.revision, position);
	}
}
