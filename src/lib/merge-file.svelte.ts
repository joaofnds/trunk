import { onDestroy, untrack } from "svelte";
import type { MergeRegion, MergeSides } from "./command-replies.js";
import { ask } from "./dialog.js";
import { flattened } from "./display-text.js";
import { errorMessage, reportErrorToast } from "./error-report.js";
import { isTrunkError, safeInvoke } from "./invoke.js";
import type { MergePicksStore, MergePosition } from "./merge-picks.js";
import type { MergeResolution } from "./merge-resolution.svelte.js";

interface MergeFileView {
	readonly resolution: MergeResolution;
	picks(): MergePicksStore;
	repoPath(): string;
	filePath(): string;
	/** Whether the file left the conflicted files while a draft of it was
	 *  kept. */
	unlistedDraft(): boolean;
	/** Where the reader is in the file on show, or null when nothing shows. */
	position(): MergePosition | null;
	/** Hears that the file on show is about to give way. */
	onleave(): void;
	/** Goes to where the reader left the file that just opened. */
	onopen(position: MergePosition | undefined): void;
	/** Hears that there is nothing left to resolve in the file. */
	onclose(): void;
	onresolved(): void;
}

interface FilePlace {
	readonly repo: string;
	readonly path: string;
}

interface OpenConflict extends FilePlace {
	readonly kind: "ready";
	readonly sides: MergeSides;
	/** What the working file read as, which a save must still find. */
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
	readonly message: string;
	readonly retryable: boolean;
}

/** A side that is binary, deleted or a link is a fact about the file, so
 *  loading it again gets the same refusal. */
const UNRESOLVABLE_HERE: ReadonlySet<string> = new Set([
	"binary_conflict",
	"delete_conflict",
	"link_conflict",
]);

/** The conflicted file in the merge editor: opening it, keeping what the user
 *  makes of it, and saving that. The file on show stays until the next one is
 *  ready. Construct during component initialisation. */
export class MergeFile {
	#shown = $state.raw<OpenConflict | KeptDraft | FailedLoad | null>(null);
	#loading = $state(true);
	/** Counts the loads, so a reply for a file the editor moved off is
	 *  dropped. */
	#load = 0;

	// Derived, since a host's object can change without its path changing, and
	// loading again would drop the reader's place.
	readonly #repo = $derived.by(() => this.view.repoPath());
	readonly #path = $derived.by(() => this.view.filePath());
	readonly #unlisted = $derived.by(() => this.view.unlistedDraft());

	/** The file whose conflicts are on show, or null when none can be. */
	readonly open: OpenConflict | null = $derived.by(() =>
		this.#shown?.kind === "ready" ? this.#shown : null,
	);

	readonly regions: readonly MergeRegion[] = $derived.by(
		() => this.open?.sides.regions ?? [],
	);

	readonly saving: boolean = $derived.by(
		() =>
			this.open !== null &&
			this.view.picks().isSaving(this.open.repo, this.open.path),
	);

	constructor(private readonly view: MergeFileView) {
		$effect(() => {
			const place = { repo: this.#repo, path: this.#path };
			const unlisted = this.#unlisted;
			untrack(() => this.#start(place, unlisted));
		});

		$effect(() => {
			const { open } = this;
			if (!open || this.#loading) return;

			const { resolution } = this.view;
			this.view
				.picks()
				.set(open.repo, open.path, open.revision, resolution.picks);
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

	/** Whether the output stays as it is for now. */
	get held(): boolean {
		return this.#loading || this.saving;
	}

	retry(): void {
		void this.#read({ repo: this.#repo, path: this.#path });
	}

	/** Drops a draft that no longer fits the file, and opens the file afresh
	 *  when it still has conflicts. */
	discardDraft(draft: KeptDraft): void {
		const gone = this.#unlisted;
		this.view.picks().forget(draft.repo, draft.path);
		if (gone) this.view.onclose();
		else void this.#read(draft);
	}

	/** Writes the output over the file and stages it. */
	async save(): Promise<void> {
		const { open } = this;
		const { resolution } = this.view;
		if (!open || this.held || !resolution.settled) return;

		const picks = this.view.picks();
		const finish = picks.startSave(open.repo, open.path);
		if (!finish) return;

		const load = this.#load;
		const { output } = resolution;
		try {
			const approved =
				!resolution.needsReview || (await this.#askToStageAsShown(open.path));
			if (!approved || load !== this.#load) return;

			await safeInvoke("save_merge_result", {
				path: open.repo,
				filePath: open.path,
				expectedRevision: open.revision,
				content: output,
			});
			picks.forget(open.repo, open.path);
			if (load === this.#load) this.view.onresolved();
		} catch (error) {
			this.#keepUnsaved(open, output, error);
			reportErrorToast(error, "Save failed");
		} finally {
			finish();
		}
	}

	#start(place: FilePlace, unlisted: boolean): void {
		const draft = unlisted
			? this.view.picks().draftText(place.repo, place.path)
			: undefined;
		if (draft === undefined) {
			void this.#read(place);
			return;
		}

		this.#load++;
		this.view.onleave();
		this.#offerDraft(place, {
			text: draft,
			reason: "This file is no longer conflicted.",
		});
	}

	async #read(place: FilePlace): Promise<void> {
		if (!this.#loading) this.#keepPosition();
		const load = ++this.#load;
		const stale = () =>
			load !== this.#load ||
			place.path !== this.#path ||
			place.repo !== this.#repo;

		this.view.onleave();
		this.#loading = true;
		if (this.#shown?.repo !== place.repo) this.#shown = null;

		try {
			const sides = await safeInvoke("get_merge_sides", {
				path: place.repo,
				filePath: place.path,
			});
			if (!stale()) this.#show(place, sides);
		} catch (error) {
			if (!stale()) this.#explain(place, error);
		}
	}

	#show(place: FilePlace, sides: MergeSides): void {
		const picks = this.view.picks();
		const kept = picks.get(place.repo, place.path);
		const text = picks.draftText(place.repo, place.path);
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
		const code = isTrunkError(error) ? error.code : null;
		const settled = code === "not_conflicted";
		const retryable = code === null || !UNRESOLVABLE_HERE.has(code);
		const text = this.view.picks().draftText(place.repo, place.path);
		if (text !== undefined) {
			this.#offerDraft(place, {
				text,
				reason: errorMessage(error, "The conflict can no longer be opened."),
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
			message: errorMessage(error, "Could not load this conflict"),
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

	#askToStageAsShown(path: string): Promise<boolean> {
		const { unresolved } = this.view.resolution;
		const blocks =
			unresolved === 1 ? "1 conflict had" : `${unresolved} conflicts had`;

		return ask(
			`${blocks} no lines selected before you edited Output. Stage ${flattened(path)} exactly as shown and mark it resolved?`,
			{
				title: "Review Manual Resolution",
				kind: "warning",
				okLabel: "Stage This Output",
			},
		);
	}

	/** Keeps output that could not be saved, as a draft of the file as the
	 *  failed save left it. */
	#keepUnsaved(saved: OpenConflict, output: string, error: unknown): void {
		if (!isTrunkError(error)) return;

		const picks = this.view.picks();
		const { repo, path } = saved;
		const written = error.working_revision;
		if (typeof written === "string") {
			picks.set(repo, path, written, { taken: new Set(), typed: output });
			if (!this.#stillShows(saved)) return;

			this.#shown = { ...saved, revision: written };
			this.view.resolution.keepAsTyped(output);
			return;
		}

		if (
			error.code !== "conflict_changed" &&
			error.code !== "merge_recovery_volume"
		)
			return;

		picks.refused(repo, path, saved.revision, output, error.message);
		if (!this.#loading && this.#stillShows(saved))
			this.#offerDraft(saved, { text: output, reason: error.message });
	}

	#stillShows({ repo, path, revision }: OpenConflict): boolean {
		const { open } = this;
		return (
			open?.repo === repo && open.path === path && open.revision === revision
		);
	}

	#keepPosition(): void {
		const { open } = this;
		const position = this.view.position();
		if (!open || !position) return;

		this.view
			.picks()
			.rememberPosition(open.repo, open.path, open.revision, position);
	}
}
