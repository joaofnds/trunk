import { ask } from "../dialog.js";
import { reportErrorToast } from "../error-report.js";
import { displayPath, type FileKey } from "../files/file-status.js";
import { isTrunkError, safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import { computeOutput, takeAll } from "./merge-parser.js";
import type { FilePlace, MergePicksStore } from "./merge-picks.js";
import type { MergeSide } from "./merge-side-rows.js";

const NAMES_SHOWN = 5;

interface Saved {
	readonly revision: string;
	readonly content: string;
}

/** Resolves a repository's conflicted files from outside the merge editor,
 *  without losing what the user has written in it. */
export class ConflictedFiles {
	constructor(
		private readonly repo: string,
		private readonly picks: MergePicksStore,
	) {}

	/** Stages the working files as their resolution, which passes over the
	 *  output drafted in the merge editor, so the user agrees to lose that
	 *  first and it is kept until git has taken the files. Answers whether they
	 *  were staged, and rejects when git refused them. */
	async markResolved(paths: readonly FileKey[], failure: string) {
		if (paths.some((path) => displayPath(path) !== path)) {
			showToast(
				"Resolve filenames containing non-UTF-8 bytes with Git in the terminal.",
				"error",
			);
			return false;
		}

		return this.#whileSaving(paths, async () => {
			const resolution = await this.#readResolution(paths, failure);
			if (resolution === null) return false;

			const { files, marked } = resolution;
			const discards = await this.#discardsDrafts(paths);
			if (!discards) return false;

			const accepts = await acceptsMarkers(marked);
			if (!accepts) return false;

			await safeInvoke("mark_conflicts_resolved", { path: this.repo, files });
			for (const path of paths) this.picks.forget(this.#placeOf(path));
			return true;
		});
	}

	async offersSides(path: FileKey): Promise<boolean> {
		if (displayPath(path) !== path) return false;

		try {
			return await safeInvoke("can_take_sides", {
				path: this.repo,
				filePath: path,
			});
		} catch (e) {
			reportErrorToast(e, "Reading the conflict failed");
			return false;
		}
	}

	/** Resolves a file as the editor's Take All of that side does. The
	 *  conflicting lines come from the side and the rest is the text git
	 *  merged. Answers whether the file was resolved. */
	takeSide(path: FileKey, side: MergeSide): Promise<boolean> {
		return this.#whileSaving([path], async () => {
			let saved: Saved | undefined;
			try {
				const { regions, revision } = await safeInvoke("get_merge_sides", {
					purpose: "resolution",
					path: this.repo,
					filePath: path,
				});
				const replaces = await this.#replacesDraft(path, side);
				if (!replaces) return false;

				saved = {
					revision,
					content: computeOutput(regions, takeAll(side, regions)),
				};
				await safeInvoke("save_merge_result", {
					expectedRevision: revision,
					path: this.repo,
					filePath: path,
					content: saved.content,
				});
				this.picks.forget(this.#placeOf(path));
				return true;
			} catch (e) {
				this.#reportUnsaved(path, saved, e);
				return false;
			}
		});
	}

	/** Holds the files against a second save while `work` runs, or answers false
	 *  when one is already under way. */
	async #whileSaving(
		paths: readonly FileKey[],
		work: () => Promise<boolean>,
	): Promise<boolean> {
		const places = paths.map((path) => this.#placeOf(path));
		if (places.some((place) => this.picks.isSaving(place))) return false;

		const finish = places.map((place) => this.picks.startSave(place));
		try {
			return await work();
		} finally {
			for (const done of finish) done?.();
		}
	}

	/** What marking the files resolved stages, and which of them still hold
	 *  conflict markers. Null when it cannot be read, which it reports itself,
	 *  because nothing was sent that may have been made. */
	async #readResolution(paths: readonly FileKey[], failure: string) {
		try {
			return await safeInvoke("prepare_mark_resolved", {
				path: this.repo,
				filePaths: paths,
			});
		} catch (e) {
			reportErrorToast(e, failure);
			return null;
		}
	}

	async #discardsDrafts(paths: readonly FileKey[]): Promise<boolean> {
		const drafts = paths.filter((path) => this.#hasDraft(path));
		if (drafts.length === 0) return true;

		const named = drafts.slice(0, NAMES_SHOWN).join(", ");
		const more = drafts.length > NAMES_SHOWN ? " and more" : "";
		return ask(
			`Stage the working files and discard edited Output for ${named}${more}?`,
			{
				title: "Discard Edited Output",
				kind: "warning",
				okLabel: "Stage Working Files",
			},
		);
	}

	async #replacesDraft(path: FileKey, side: MergeSide): Promise<boolean> {
		if (!this.#hasDraft(path)) return true;

		return ask(
			`Replace your edited Output for ${path} with the ${side === "ours" ? "Current" : "Incoming"} resolution and stage it?`,
			{
				title: "Replace Edited Output",
				kind: "warning",
				okLabel: "Replace and Stage",
			},
		);
	}

	#hasDraft(path: FileKey): boolean {
		return this.picks.draftText(this.#placeOf(path)) !== undefined;
	}

	#placeOf(path: FileKey): FilePlace {
		return { repo: this.repo, path };
	}

	#reportUnsaved(path: FileKey, saved: Saved | undefined, e: unknown): void {
		if (saved && isTrunkError(e) && e.code === "merge_recovery_volume") {
			this.#keepAsDraft(path, saved, e.message);
			showToast(
				`Open ${path} in the merge editor and choose Copy draft. The working file and Git directory are on different volumes.`,
				"error",
			);
		} else if (isTrunkError(e) && typeof e.working_revision === "string") {
			showToast(
				`${e.message} Your resolution is in ${path}. Use + on that file to stage it when ready.`,
				"error",
			);
		} else {
			reportErrorToast(e, "Resolution failed");
		}
	}

	#keepAsDraft(path: FileKey, { revision, content }: Saved, reason: string) {
		const place = this.#placeOf(path);
		this.picks.set(place, revision, { taken: new Set(), typed: content });
		this.picks.refused(place, { revision, text: content, reason });
	}
}

/** Whether to stage these files all the same, though each still holds conflict
 *  markers, which would be committed as content. */
async function acceptsMarkers(marked: readonly string[]): Promise<boolean> {
	if (marked.length === 0) return true;

	const rest = marked.length - NAMES_SHOWN;
	const one = marked.length === 1;
	return ask(
		[
			`${one ? "This file still holds" : "These files still hold"} conflict markers:`,
			"",
			...marked.slice(0, NAMES_SHOWN),
			...(rest > 0 ? [`and ${rest} more`] : []),
			"",
			`Mark ${one ? "it" : "them"} resolved anyway? The markers will be committed as content.`,
		],
		{
			title: "Conflict Markers Remain",
			kind: "warning",
			okLabel: "Mark Resolved",
		},
	);
}
