import { tick } from "svelte";
import type { MergeBaseView } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import type { MergeFile } from "./merge-file.svelte.js";

export interface ShownBase {
	/** Which conflict it is of, counted from 1. */
	readonly conflict: number;
	/** What was read, or null while it is being read. */
	readonly content: MergeBaseView | null;
	/** Why it could not be read. */
	readonly error: string | null;
}

/** The text a conflict's two sides both started from, shown on request. */
export class MergeBase {
	#shown = $state.raw<ShownBase | null>(null);
	#opener: HTMLElement | null = null;

	constructor(private readonly file: MergeFile) {}

	get shown(): ShownBase | null {
		return this.#shown;
	}

	/** Reads the base of a conflict, for a control that takes the focus back
	 *  when it closes. */
	async show(
		{ regionIdx, conflictNum }: { regionIdx: number; conflictNum: number },
		opener: HTMLElement,
	): Promise<void> {
		const { open, loading } = this.file;
		const region = open?.sides.regions[regionIdx];
		if (loading || !open?.sides.base_oid || region?.type !== "conflict") return;

		const asked: ShownBase = {
			conflict: conflictNum,
			content: null,
			error: null,
		};
		this.#shown = asked;
		this.#opener = opener;
		try {
			const content = await safeInvoke("get_merge_base", {
				path: open.repo,
				filePath: open.path,
				baseOid: open.sides.base_oid,
				selection: {
					ordinal: conflictNum - 1,
					ours: region.oursLines,
					theirs: region.theirsLines,
				},
			});
			if (this.#shown === asked) this.#shown = { ...asked, content };
		} catch (error) {
			if (this.#shown === asked) {
				this.#shown = {
					...asked,
					error: errorMessage(error, "Could not read the merge base"),
				};
			}
		}
	}

	close(): void {
		const opener = this.#opener;
		this.drop();
		tick().then(() => {
			if (opener?.isConnected) opener.focus({ preventScroll: true });
		});
	}

	/** Closes it with its file, whose controls are going too. */
	drop(): void {
		this.#shown = null;
		this.#opener = null;
	}
}
