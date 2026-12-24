import type { MergeRegion } from "../command-replies.js";
import { ask } from "../dialog.js";
import { MergeEditHistory, type OutputEdit } from "./merge-edit-history.js";
import {
	countUnresolved,
	getConflictIndices,
	isUnresolved,
	lineEndingOf,
	type OutputLayout,
	outputLayout,
	outputRegions,
	sideProgress,
	takeAll,
	takeBoth,
	toggleHunk,
	toggleLine,
} from "./merge-parser.js";
import type { MergePicks } from "./merge-picks.js";
import type { MergeSide } from "./merge-side-rows.js";

const UNMARKED: OutputLayout = { sources: null, seams: [] };

interface MergeResolutionView {
	/** The regions of the file on show. */
	regions(): readonly MergeRegion[];
	/** Whether the file is loading or being saved, which holds the output as
	 *  it is. */
	held(): boolean;
}

/** An edit the user typed, as the output's own field reports it. */
export interface TypedEdit extends Pick<OutputEdit, "value" | "range"> {
	readonly inputType: string;
}

/** What the user makes of a file's conflicts: the lines taken from each side,
 *  or the output typed over them. Construct during component
 *  initialisation. */
export class MergeResolution {
	#taken = $state.raw<ReadonlySet<string>>(new Set());
	#typed = $state<string | null>(null);
	/** The line a shift-press takes its run from. */
	#lastPressed: string | null = null;
	#edits = new MergeEditHistory();

	/** The index of each conflict among the file's regions. */
	readonly conflicts: readonly number[] = $derived.by(() =>
		getConflictIndices(this.view.regions()),
	);

	/** How many conflicts have nothing taken from either side. */
	readonly unresolved: number = $derived.by(() =>
		countUnresolved(this.view.regions(), this.#taken),
	);

	/** The text that will be saved. */
	readonly output: string = $derived.by(
		() =>
			this.#typed ??
			outputRegions(this.view.regions(), this.#taken).flat().join("\n"),
	);

	/** The side each line of the output came from. Typed output no longer
	 *  follows what is taken, so nothing in it is marked. */
	readonly layout: OutputLayout = $derived.by(() =>
		this.typed ? UNMARKED : outputLayout(this.view.regions(), this.#taken),
	);

	readonly #ending = $derived.by(() => lineEndingOf(this.view.regions()));

	constructor(private readonly view: MergeResolutionView) {}

	get taken(): ReadonlySet<string> {
		return this.#taken;
	}

	get typed(): boolean {
		return this.#typed !== null;
	}

	/** Whether the output can be saved. */
	get settled(): boolean {
		return this.typed || this.unresolved === 0;
	}

	/** Whether conflicts were left when the output was typed, which only the
	 *  user can say the typing settled. */
	get needsReview(): boolean {
		return this.typed && this.unresolved > 0;
	}

	/** What to keep of it while another file is open. */
	get picks(): MergePicks {
		return {
			taken: this.#taken,
			typed: this.#typed,
			selectedOutput:
				!this.typed && this.#taken.size > 0 ? this.output : undefined,
		};
	}

	isUnresolved(region: number): boolean {
		return isUnresolved(region, this.view.regions(), this.#taken);
	}

	progress(side: MergeSide, region: number): { taken: number; total: number } {
		return sideProgress(side, region, this.view.regions(), this.#taken);
	}

	/** Starts on a file from what was kept of it. */
	open(kept: Pick<MergePicks, "taken" | "typed"> | undefined): void {
		this.#taken = new Set(kept?.taken);
		this.#typed = kept?.typed ?? null;
		this.#lastPressed = null;
		this.#edits = new MergeEditHistory();
	}

	/** Goes on from text as if the user had typed it. */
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
		void this.#retake(() => takeAll(side, this.view.regions()));
	}

	takeBoth(region: number): void {
		void this.#retake(() => takeBoth(region, this.view.regions(), this.#taken));
	}

	/** Takes what is left of one side of a conflict, or puts back a side that
	 *  is all taken. */
	toggleSide(side: MergeSide, region: number): void {
		void this.#retake(() =>
			toggleHunk(side, region, this.view.regions(), this.#taken),
		);
	}

	/** Takes a line or puts it back, with the lines since the last one pressed
	 *  when the press extends. */
	toggleLine(key: string, extending: boolean): void {
		void this.#retake(() => {
			const from = extending ? this.#lastPressed : null;
			this.#lastPressed = key;
			return toggleLine(key, this.#taken, from ?? key);
		});
	}

	reset(): void {
		void this.#retake(() => {
			this.#lastPressed = null;
			return new Set();
		});
	}

	/** Changes what is taken, which writes the output anew, so the user first
	 *  agrees to lose what they typed into it. */
	async #retake(take: () => ReadonlySet<string>): Promise<void> {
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
