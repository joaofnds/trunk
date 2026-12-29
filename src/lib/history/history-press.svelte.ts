import type { OriginRefusal } from "../command-replies.js";
import { type CouldNot, errorMessage } from "../error-report.js";
import type { ShownFile, ShownLines } from "../files/shown-file.js";
import { itemAt } from "../item-at.js";
import { TrunkError } from "../trunk-error.js";
import type {
	FileHistories,
	FileStart,
	HistoryScope,
	PressStart,
	PressStep,
} from "./file-history.js";

export type PressTarget =
	| { readonly kind: "lines"; readonly shown: ShownLines }
	| { readonly kind: "file"; readonly shown: ShownFile };

type PressState =
	| { readonly status: "pressing" }
	| { readonly status: "failed"; readonly message: string }
	| { readonly status: "refused"; readonly reason: OriginRefusal }
	| {
			readonly status: "pressed";
			readonly steps: readonly PressStep[];
			readonly starts: readonly HistoryScope[];
	  };

export interface Press {
	readonly target: PressTarget;
	readonly state: PressState;
}

/** The change is null where the side pressed on shows no commit's. */
export interface AnsweredPress {
	readonly press: Press;
	readonly change: string | null;
}

const FAILURES: Record<PressTarget["kind"], CouldNot> = {
	lines: "Could not follow these lines",
	file: "Could not read where the file's history starts",
};

export class HistoryPress {
	readonly #histories: FileHistories;
	#current = $state.raw<Press | null>(null);

	constructor(histories: FileHistories) {
		this.#histories = histories;
	}

	get current(): Press | null {
		return this.#current;
	}

	get starts(): readonly HistoryScope[] {
		return this.#current === null ? [] : startsOf(this.#current);
	}

	get steps(): readonly PressStep[] {
		const state = this.#current?.state;
		return state?.status === "pressed" ? state.steps : [];
	}

	isOf(target: PressTarget): boolean {
		const press = this.#current;
		return press !== null && sameTarget(press.target, target);
	}

	/** Null where the reader moved on before the press was answered. */
	async make(target: PressTarget): Promise<AnsweredPress | null> {
		const pressing: Press = { target, state: { status: "pressing" } };
		this.#current = pressing;

		const answered = await this.#answer(target);
		if (this.#current !== pressing) return null;

		this.#current = answered.press;

		return answered;
	}

	/** Leaves the press on show as it is, for the caller to replace. Null where
	 *  the lines pressed are no longer there to follow. */
	async askAgain(target: PressTarget): Promise<AnsweredPress | null> {
		try {
			const answered = await this.#ask(target);
			return answered.press.state.status === "refused" ? null : answered;
		} catch (e) {
			if (e instanceof TrunkError && e.code === "version_changed") return null;

			throw e;
		}
	}

	restore(press: Press | null): void {
		this.#current = press;
	}

	drop(): void {
		this.#current = null;
	}

	async #answer(target: PressTarget): Promise<AnsweredPress> {
		try {
			return await this.#ask(target);
		} catch (e) {
			const message = errorMessage(e, FAILURES[target.kind]);
			return {
				press: { target, state: { status: "failed", message } },
				change: null,
			};
		}
	}

	async #ask(target: PressTarget): Promise<AnsweredPress> {
		const { state, change } =
			target.kind === "file"
				? await this.#reachFile(target.shown)
				: await this.#reachLines(target.shown);

		return { press: { target, state }, change };
	}

	async #reachFile(shown: ShownFile): Promise<Reached> {
		const starts = await this.#histories.fileStarts(shown);
		return {
			state: {
				status: "pressed",
				steps: [],
				starts: starts.map(({ commit, path }) => ({ commit, path })),
			},
			change: changeShown(starts),
		};
	}

	async #reachLines(shown: ShownLines): Promise<Reached> {
		const change = shown.side.type === "commit" ? shown.side.oid : null;
		const pressed = await this.#histories.press(shown);
		if (pressed.status === "refused") return { state: pressed, change };

		return {
			state: {
				status: "pressed",
				steps: pressed.steps,
				starts: pressed.starts.map(startScope),
			},
			change,
		};
	}
}

export function startsOf(press: Press): readonly HistoryScope[] {
	return press.state.status === "pressed" ? press.state.starts : [];
}

interface Reached {
	readonly state: PressState;
	readonly change: string | null;
}

function changeShown(starts: readonly FileStart[]): string | null {
	return starts.length === 1 ? itemAt(starts, 0).change : null;
}

function startScope(start: PressStart): HistoryScope {
	const file = { commit: start.commit, path: start.path };
	if (start.lines === null) return file;

	return { ...file, lines: start.lines };
}

function sameTarget(a: PressTarget, b: PressTarget): boolean {
	if (!sameHistory(a.shown, b.shown)) return false;

	if (a.kind === "file" || b.kind === "file") return a.kind === b.kind;

	return (
		a.shown.side.type === b.shown.side.type &&
		a.shown.lines.first === b.shown.lines.first &&
		a.shown.lines.last === b.shown.lines.last &&
		a.shown.shownId === b.shown.shownId &&
		a.shown.ignoreWhitespace === b.shown.ignoreWhitespace
	);
}

/** A file's staged and unstaged versions stand above one history. */
function sameHistory(a: ShownFile, b: ShownFile): boolean {
	const aOid = a.side.type === "commit" ? a.side.oid : null;
	const bOid = b.side.type === "commit" ? b.side.oid : null;

	return aOid === bOid && a.path === b.path;
}
