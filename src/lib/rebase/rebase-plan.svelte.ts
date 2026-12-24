import type { RebaseAction } from "../command-arguments.js";
import type { RebaseTodoItem } from "../command-replies.js";
import type { RebaseStep } from "./rebase-preview.svelte.js";

/** A commit the rebase replays, and what the plan makes of it. */
export interface PlannedCommit {
	readonly oid: string;
	readonly shortOid: string;
	readonly summary: string;
	readonly authorName: string;
	readonly authorTimestamp: number;
	readonly action: RebaseAction;
	/** The message written for it here, or null while it keeps git's. */
	readonly newMessage: string | null;
}

interface PlanProblem {
	readonly index: number;
	readonly message: string;
}

interface RebasePlanView {
	/** The commits to replay, oldest first, as git replays them. */
	commits(): readonly RebaseTodoItem[];
	/** Told the commit the cursor is on, when it moves or the user presses it
	 *  again. */
	onfocus(oid: string): void;
}

/** What an interactive rebase will do with each commit, newest first as the
 *  graph lists them, and the commit the cursor is on. Construct during
 *  component initialisation. */
export class RebasePlan {
	readonly #untouched: readonly PlannedCommit[] = $derived.by(() =>
		this.view.commits().map(picked).toReversed(),
	);
	#items = $derived.by(() => this.#untouched);
	#cursor = $state(0);
	readonly #focused = $derived.by(() => this.#items[this.#cursor]?.oid);
	/** Changes with the order of the commits, and with nothing else. */
	readonly order: string = $derived.by(() =>
		this.#items.map(({ oid }) => oid).join(),
	);
	/** Why git could not run it, or null when it can. */
	readonly problem: PlanProblem | null = $derived.by(() =>
		problemIn(this.#items),
	);
	/** Whether the user changed anything in it. */
	readonly changed: boolean = $derived.by(() =>
		this.#items.some((item, index) => item !== this.#untouched[index]),
	);

	constructor(private readonly view: RebasePlanView) {
		$effect(() => {
			if (this.#focused) this.view.onfocus(this.#focused);
		});
	}

	get items(): readonly PlannedCommit[] {
		return this.#items;
	}

	get cursor(): number {
		return this.#cursor;
	}

	/** The plan as git takes it, oldest first. */
	get steps(): readonly RebaseStep[] {
		return this.#items
			.map(({ oid, action, summary, newMessage }) => ({
				oid,
				action,
				summary,
				newMessage,
			}))
			.toReversed();
	}

	/** The commit a squash folds the one at `index` into. */
	olderThan(index: number): PlannedCommit | undefined {
		return this.#items[index + 1];
	}

	place(index: number): void {
		this.#cursor = index;
	}

	/** Moves the cursor to a commit the user pressed. */
	press(index: number): void {
		if (this.#cursor === index) this.view.onfocus(this.#items[index].oid);
		else this.#cursor = index;
	}

	step(direction: 1 | -1): void {
		const last = this.#items.length - 1;
		this.#cursor = Math.max(0, Math.min(last, this.#cursor + direction));
	}

	/** Moves a commit, and the cursor with it. */
	move(from: number, to: number): void {
		if (to < 0 || to >= this.#items.length) return;

		const items = Array.from(this.#items);
		const [moved] = items.splice(from, 1);
		this.#items = items.toSpliced(to, 0, moved);
		this.#cursor = to;
	}

	act(oid: string, action: RebaseAction): void {
		this.#change(oid, { action });
	}

	write(
		oid: string,
		{
			message,
			summary,
		}: { readonly message: string; readonly summary: string },
	): void {
		this.#change(oid, { newMessage: message, summary });
	}

	reset(): void {
		this.#items = this.#untouched;
		this.#cursor = 0;
	}

	#change(oid: string, change: Partial<PlannedCommit>): void {
		const untouched = this.#untouched.find((item) => item.oid === oid);
		this.#items = this.#items.map((item) => {
			if (item.oid !== oid) return item;

			const changed = { ...item, ...change };
			// Put back as git has it, a commit is one the user did not change.
			return untouched && isSame(changed, untouched) ? untouched : changed;
		});
	}
}

function picked(commit: RebaseTodoItem): PlannedCommit {
	return {
		oid: commit.oid,
		shortOid: commit.short_oid,
		summary: commit.summary,
		authorName: commit.author_name,
		authorTimestamp: commit.author_timestamp,
		action: "pick",
		newMessage: null,
	};
}

function isSame(a: PlannedCommit, b: PlannedCommit): boolean {
	return (
		a.action === b.action &&
		a.newMessage === b.newMessage &&
		a.summary === b.summary
	);
}

function problemIn(items: readonly PlannedCommit[]): PlanProblem | null {
	const oldestKept = items.findLastIndex(({ action }) => action !== "drop");
	if (oldestKept === -1) {
		return { index: items.length - 1, message: "Cannot drop all commits" };
	}
	if (items[oldestKept].action === "squash") {
		return { index: oldestKept, message: "Cannot squash the first commit" };
	}

	return null;
}
