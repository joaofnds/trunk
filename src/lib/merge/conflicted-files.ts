import type { ShownPath } from "../command-replies.js";
import { ask } from "../dialog.js";
import { type CouldNot, reportErrorToast } from "../error-report.js";
import {
	displayPath,
	type FileKey,
	gitPathArgument,
} from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";
import { mergedOutput } from "./merge-output.js";
import type { FilePlace, MergePicksStore } from "./merge-picks.js";
import { reportUnsaved } from "./report-unsaved.js";
import { type MergeSide, TakenLines } from "./taken-lines.js";

const NAMES_SHOWN = 5;

export class ConflictedFiles {
	constructor(
		private readonly repo: string,
		private readonly picks: MergePicksStore,
	) {}

	/** Staging the working files passes over the output drafted in the merge
	 *  editor, so the user agrees to lose that first and it is kept until git has
	 *  taken the files. Answers whether they were staged, and rejects when git
	 *  refused them. */
	markResolved(paths: readonly FileKey[], failure: CouldNot): Promise<boolean> {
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
		try {
			return await safeInvoke("can_take_sides", {
				path: this.repo,
				filePath: gitPathArgument(path),
			});
		} catch (error) {
			reportErrorToast(error, "Could not read the conflict");
			return false;
		}
	}

	/** The conflicting lines come from the side and the rest is the text git
	 *  merged. Answers whether the file was resolved. */
	takeSide(path: FileKey, side: MergeSide): Promise<boolean> {
		return this.#whileSaving([path], async () => {
			const filePath = gitPathArgument(path);
			try {
				const { regions, revision } = await safeInvoke("get_merge_sides", {
					purpose: "resolution",
					path: this.repo,
					filePath,
				});
				const replaces = await this.#replacesDraft(path, side);
				if (!replaces) return false;

				await safeInvoke("save_merge_result", {
					expectedRevision: revision,
					path: this.repo,
					filePath,
					content: mergedOutput(regions, TakenLines.allOf(side, regions)),
				});
				this.picks.forget(this.#placeOf(path));
				return true;
			} catch (error) {
				reportUnsaved(path, error);
				return false;
			}
		});
	}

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

	/** Null when the resolution cannot be read, which is reported here, because
	 *  nothing was sent that may have been made. */
	async #readResolution(paths: readonly FileKey[], failure: CouldNot) {
		try {
			return await safeInvoke("prepare_mark_resolved", {
				path: this.repo,
				filePaths: paths.map(gitPathArgument),
			});
		} catch (error) {
			reportErrorToast(error, failure);
			return null;
		}
	}

	async #discardsDrafts(paths: readonly FileKey[]): Promise<boolean> {
		const drafts = paths.filter((path) => this.#hasDraft(path));
		if (drafts.length === 0) return true;

		const named = drafts.slice(0, NAMES_SHOWN).map(displayPath).join(", ");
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
			`Replace your edited Output for ${displayPath(path)} with the ${side === "ours" ? "Current" : "Incoming"} resolution and stage it?`,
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
}

async function acceptsMarkers(marked: readonly ShownPath[]): Promise<boolean> {
	if (marked.length === 0) return true;

	const rest = marked.length - NAMES_SHOWN;
	const one = marked.length === 1;

	return ask(
		[
			`${one ? "This file still holds" : "These files still hold"} conflict markers:`,
			"",
			...marked.slice(0, NAMES_SHOWN).map((shown) => shown.path),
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
