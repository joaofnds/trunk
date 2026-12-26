import type { MergeRegion } from "../command-replies.js";
import { ask } from "../dialog.js";
import { MergeEditHistory, type OutputEdit } from "./merge-edit-history.js";
import {
	lineEndingOf,
	mergedOutput,
	type OutputLayout,
	outputLayout,
} from "./merge-output.js";
import type { MergePicks, OutputDraft } from "./merge-picks.js";
import {
	getConflictIndices,
	type MergeSide,
	type SourceLine,
	TakenLines,
} from "./taken-lines.js";

const UNMARKED: OutputLayout = { sources: null, seams: [] };

interface MergeResolutionView {
	regions(): readonly MergeRegion[];
	held(): boolean;
}

export interface TypedEdit extends Pick<OutputEdit, "value" | "range"> {
	readonly inputType: string;
}

/** What the user makes of a file's conflicts: the lines taken from each side,
 *  or the output typed over them. Construct during component
 *  initialisation. */
export class MergeResolution {
	#taken = $state.raw(TakenLines.NONE);
	#typed = $state<string | null>(null);
	#lastPressed: SourceLine | null = null;
	#edits = new MergeEditHistory();

	readonly conflicts: readonly number[] = $derived.by(() =>
		getConflictIndices(this.view.regions()),
	);

	readonly unresolved: number = $derived.by(
		() => this.conflicts.filter((region) => this.isUnresolved(region)).length,
	);

	readonly output: string = $derived.by(
		() => this.#typed ?? mergedOutput(this.view.regions(), this.#taken),
	);

	readonly layout: OutputLayout = $derived.by(() =>
		this.typed ? UNMARKED : outputLayout(this.view.regions(), this.#taken),
	);

	readonly #ending = $derived.by(() => lineEndingOf(this.view.regions()));

	constructor(private readonly view: MergeResolutionView) {}

	get taken(): TakenLines {
		return this.#taken;
	}

	get typed(): boolean {
		return this.#typed !== null;
	}

	get settled(): boolean {
		return this.typed || this.unresolved === 0;
	}

	get needsReview(): boolean {
		return this.typed && this.unresolved > 0;
	}

	get picks(): MergePicks {
		return { taken: this.#taken, draft: this.#draft };
	}

	get #draft(): OutputDraft | null {
		if (!this.typed && this.#taken.none) return null;

		return { text: this.output, typed: this.typed };
	}

	isUnresolved(region: number): boolean {
		return !this.#taken.resolves(region, this.view.regions());
	}

	progress(side: MergeSide, region: number): { taken: number; total: number } {
		return this.#taken.progress(side, region, this.view.regions());
	}

	open(kept: Pick<MergePicks, "taken" | "draft"> | undefined): void {
		this.#taken = kept?.taken ?? TakenLines.NONE;
		this.#typed = kept?.draft?.typed ? kept.draft.text : null;
		this.#lastPressed = null;
		this.#edits = new MergeEditHistory();
	}

	keepAsTyped(text: string): void {
		this.#typed = text;
	}

	type({ value, range, inputType }: TypedEdit): void {
		if (this.view.held()) return;

		this.#typed = this.#edits.read(
			{ previous: this.output, value, ending: this.#ending, range },
			inputType,
		);
	}

	takeAll(side: MergeSide): void {
		void this.#retake(() => TakenLines.allOf(side, this.view.regions()));
	}

	takeBoth(region: number): void {
		void this.#retake(() => this.#taken.takeBoth(region, this.view.regions()));
	}

	toggleSide(side: MergeSide, region: number): void {
		void this.#retake(() =>
			this.#taken.toggleSide(side, region, this.view.regions()),
		);
	}

	toggleLine(line: SourceLine, extending: boolean): void {
		void this.#retake(() => {
			const from = extending ? this.#lastPressed : null;
			this.#lastPressed = line;
			return this.#taken.toggleLine(line, from ?? line);
		});
	}

	reset(): void {
		void this.#retake(() => {
			this.#lastPressed = null;
			return TakenLines.NONE;
		});
	}

	async #retake(take: () => TakenLines): Promise<void> {
		if (this.view.held()) return;

		if (this.typed) {
			const discarded = await this.#discardTyped();
			if (!discarded) return;
		}

		this.#taken = take();
	}

	async #discardTyped(): Promise<boolean> {
		const regions = this.view.regions();
		const typed = this.#typed;
		const agreed = await ask("Discard the text you typed into the output?", {
			title: "Discard Typed Output",
			kind: "warning",
			okLabel: "Discard",
		});
		const moved = regions !== this.view.regions() || typed !== this.#typed;
		if (!agreed || moved || this.view.held()) return false;

		this.#typed = null;
		return true;
	}
}
