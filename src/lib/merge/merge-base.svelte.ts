import { tick } from "svelte";
import type { MergeBaseView } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { gitPathArgument } from "../files/file-status.js";
import { safeInvoke } from "../invoke.js";
import type { MergeFile } from "./merge-file.svelte.js";

type BaseRead =
	| { readonly step: "reading" }
	| { readonly step: "read"; readonly content: MergeBaseView }
	| { readonly step: "failed"; readonly error: string };

export type ShownBase = BaseRead & {
	/** Counted from 1. */
	readonly conflict: number;
};

export class MergeBase {
	#shown = $state.raw<ShownBase | null>(null);
	#opener: HTMLElement | null = null;

	constructor(private readonly file: MergeFile) {}

	get shown(): ShownBase | null {
		return this.#shown;
	}

	async show(
		{
			regionIndex,
			conflictNumber,
		}: { regionIndex: number; conflictNumber: number },
		opener: HTMLElement,
	): Promise<void> {
		const { open, loading } = this.file;
		const region = open?.sides.regions[regionIndex];
		if (loading || !open?.sides.base_oid || region?.type !== "conflict") return;

		const asked: ShownBase = { conflict: conflictNumber, step: "reading" };
		this.#shown = asked;
		this.#opener = opener;
		try {
			const content = await safeInvoke("get_merge_base", {
				path: open.repo,
				filePath: gitPathArgument(open.path),
				baseOid: open.sides.base_oid,
				selection: {
					ordinal: conflictNumber - 1,
					ours: region.oursLines,
					theirs: region.theirsLines,
				},
			});
			if (this.#shown === asked) {
				this.#shown = { conflict: conflictNumber, step: "read", content };
			}
		} catch (error) {
			if (this.#shown === asked) {
				this.#shown = {
					conflict: conflictNumber,
					step: "failed",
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

	drop(): void {
		this.#shown = null;
		this.#opener = null;
	}
}
