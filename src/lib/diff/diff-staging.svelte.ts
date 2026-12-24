import type {
	CommandArguments,
	DiffRequestOptions,
	ShownHunk,
} from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
import { ask } from "../dialog.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import { isTrunkError, safeInvoke } from "../invoke.js";
import {
	DISCARD,
	type MachineConnections,
	reportWriteFailure,
	STAGING,
	UNSTAGING,
} from "../machines/machine-connections.svelte.js";
import { plural } from "../plural.js";
import type {
	StagingAction,
	StagingActionCompletion,
	StagingSide,
} from "../staging/working-tree-file.js";
import { showToast } from "../toast.svelte.js";
import type { HunkContext } from "./hunk-context.svelte.js";
import type { LineSelection } from "./line-selection.svelte.js";

interface DiffStagingView {
	readonly connections: MachineConnections | undefined;
	readonly selection: LineSelection;
	repoPath(): string;
	kind(): PanelDiffKind;
	/** The files as they were loaded, without the context shown around them. */
	files(): readonly FileDiff[];
	/** The unchanged lines shown around the hunks of the file on show. */
	context(): HunkContext | undefined;
	/** The options the diff on show was read with. */
	options(): DiffRequestOptions;
	/** Hears that an action starts on a file, and gives back who to tell of its
	 *  end. */
	onaction(
		filePath: string,
		side: StagingSide,
	): StagingActionCompletion | undefined;
}

/** What a staging action takes: a whole file, one hunk of it, or the changes
 *  selected in one hunk. */
type StagingTarget = { readonly path: string } & (
	| { readonly unit: "file" }
	| { readonly unit: "hunk" | "lines"; readonly hunkIndex: number }
);

/** The write each staging action sends, as the band names it when its
 *  connection ends before it is answered. */
const WRITES = { stage: STAGING, unstage: UNSTAGING, discard: DISCARD };

const VERBS = { stage: "Stage", unstage: "Unstage", discard: "Discard" };

/** Stages, unstages and discards what a diff of the user's own changes shows,
 *  one action at a time. */
export class DiffStaging {
	#busy = $state(false);

	constructor(private readonly view: DiffStagingView) {}

	get busy(): boolean {
		return this.#busy;
	}

	async apply(action: StagingAction, target: StagingTarget): Promise<void> {
		const kind = this.view.kind();
		if (this.#busy || (kind !== "unstaged" && kind !== "staged")) return;

		this.#busy = true;
		try {
			await this.#send(action, target, kind);
		} finally {
			this.#busy = false;
		}
	}

	async #send(
		action: StagingAction,
		target: StagingTarget,
		side: StagingSide,
	): Promise<void> {
		const { selection } = this.view;
		const { path, unit } = target;
		const completion = this.view.onaction(path, side);
		const isCurrent = () => completion?.isCurrent() ?? true;
		const selected = selection.lines;
		const dropLines = () => {
			if (isCurrent() && selection.lines === selected) selection.clear();
		};

		try {
			const args = this.#argsFor(target);
			const count = "lineIndices" in args ? args.lineIndices.length : 0;
			if (action === "discard" && !(await this.#confirmDiscard(target, count)))
				return;

			const outcome = await safeInvoke(`${action}_${unit}`, args);
			if (action === "discard") showToast(discarded(target, count), "success");
			if (unit === "lines") dropLines();

			// A hunk can leave a whitespace or mode change that the diff hides.
			const emptied = unit === "file" || outcome?.file_still_changed === false;
			await completion?.complete(emptied ? action : undefined);
		} catch (error) {
			const code = isTrunkError(error) ? error.code : null;
			if (code === "stale_hunk") {
				dropLines();
				showToast(refusedAsStale(path, isCurrent()), "error");
			} else this.#reportFailure(action, unit, error);

			if (code === "stale_hunk" || code === "file_conflicted")
				await completion?.complete();
		}
	}

	#reportFailure(
		action: StagingAction,
		unit: StagingTarget["unit"],
		rejection: unknown,
	): void {
		reportWriteFailure(this.view.connections, {
			repoPath: this.view.repoPath(),
			write: WRITES[action],
			rejection,
			fallback: `${VERBS[action]} ${unit} failed`,
		});
	}

	/** What the command is told, taken as the action starts, because the diff
	 *  can reload before it runs. */
	#argsFor(
		target: StagingTarget,
	): CommandArguments[`${StagingAction}_${StagingTarget["unit"]}`] {
		const { selection } = this.view;
		const file = { path: this.view.repoPath(), filePath: target.path };
		if (target.unit === "file") return file;

		const context = this.view.context();
		const above =
			context?.file.path === target.path ? context.offset(target.hunkIndex) : 0;

		const hunk = {
			...file,
			hunk: this.#shownHunk(target.path, target.hunkIndex),
			options: this.view.options(),
		};
		if (target.unit === "hunk") return hunk;

		return {
			...hunk,
			lineIndices: selection.changes.map((i) => i - above),
		};
	}

	#shownHunk(path: string, hunkIndex: number): ShownHunk {
		const hunk = this.#fileAt(path)?.hunks[hunkIndex];
		if (!hunk?.fingerprint)
			throw new Error(`${path} shows no actionable hunk ${hunkIndex}`);

		return { old_start: hunk.old_start, fingerprint: hunk.fingerprint };
	}

	#confirmDiscard(target: StagingTarget, lines: number): Promise<boolean> {
		const { path, unit } = target;
		if (unit === "hunk")
			return ask("Discard this hunk? This cannot be undone.", {
				title: "Discard Hunk",
				kind: "warning",
				okLabel: "Discard Hunk",
			});

		if (unit === "lines")
			return ask(
				`Discard ${plural(lines, "selected line")}? This cannot be undone.`,
				{
					title: "Discard Lines",
					kind: "warning",
					okLabel: lines === 1 ? "Discard Line" : "Discard Lines",
				},
			);

		if (this.#fileAt(path)?.status === "Untracked")
			return ask(
				`Delete ${path}? This file is untracked and will be permanently removed. This cannot be undone.`,
				{ title: "Delete File", kind: "warning", okLabel: "Delete" },
			);

		return ask(`Discard changes to ${path}? This cannot be undone.`, {
			title: "Discard Changes",
			kind: "warning",
			okLabel: "Discard",
		});
	}

	#fileAt(path: string): FileDiff | undefined {
		return this.view.files().find((file) => file.path === path);
	}
}

function refusedAsStale(path: string, onShow: boolean): string {
	const refused = `${path} changed since its diff was shown, so nothing was done.`;
	return onShow ? `${refused} The diff now shows the file as it is.` : refused;
}

function discarded({ path, unit }: StagingTarget, lines: number): string {
	switch (unit) {
		case "file":
			return `Discarded ${path}`;
		case "hunk":
			return "Discarded hunk";
		case "lines":
			return `Discarded ${plural(lines, "line")}`;
	}
}
