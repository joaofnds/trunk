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
	#taken = $state.raw<ReadonlySet<string>>(new Set());
	#typed = $state<string | null>(null);
	#lastPressed: string | null = null;
	#edits = new MergeEditHistory();

	readonly conflicts: readonly number[] = $derived.by(() =>
		getConflictIndices(this.view.regions()),
	);

	readonly unresolved: number = $derived.by(() =>
		countUnresolved(this.view.regions(), this.#taken),
	);

	readonly output: string = $derived.by(
		() =>
			this.#typed ??
			outputRegions(this.view.regions(), this.#taken).flat().join("\n"),
	);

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

	get settled(): boolean {
		return this.typed || this.unresolved === 0;
	}

	get needsReview(): boolean {
		return this.typed && this.unresolved > 0;
	}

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

	open(kept: Pick<MergePicks, "taken" | "typed"> | undefined): void {
		this.#taken = new Set(kept?.taken);
		this.#typed = kept?.typed ?? null;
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
		void this.#retake(() => takeAll(side, this.view.regions()));
	}

	takeBoth(region: number): void {
		void this.#retake(() => takeBoth(region, this.view.regions(), this.#taken));
	}

	toggleSide(side: MergeSide, region: number): void {
		void this.#retake(() =>
			toggleHunk(side, region, this.view.regions(), this.#taken),
		);
	}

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
