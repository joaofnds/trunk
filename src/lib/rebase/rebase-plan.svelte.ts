import type { RebaseAction, RebaseTodoAction } from "../command-arguments.js";
import type { RebaseTodoItem } from "../command-replies.js";
import { itemAt } from "../item-at.js";
import {
	gitNeeds,
	type PlannedMessage,
	plannedMessages,
	type WrittenMessages,
} from "./planned-messages.js";

export interface PlannedCommit {
	readonly oid: string;
	readonly shortOid: string;
	readonly summary: string;
	readonly message: string;
	readonly authorName: string;
	readonly authorTimestamp: number;
	readonly action: RebaseAction;
}

interface PlanProblem {
	readonly index: number;
	readonly message: string;
}

interface RebasePlanView {
	/** The commits to replay, oldest first, as git replays them. */
	commits(): readonly RebaseTodoItem[];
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
	#written = $state.raw<WrittenMessages>(new Map());
	readonly #messages: readonly PlannedMessage[] = $derived.by(() =>
		plannedMessages(this.#items.toReversed(), this.#written).toReversed(),
	);
	#cursor = $state(0);
	readonly #focused = $derived.by(() => this.#items[this.#cursor]?.oid);
	/** Changes with the order of the commits, and with nothing else. */
	readonly order: string = $derived.by(() =>
		this.#items.map(({ oid }) => oid).join(),
	);
	readonly problem: PlanProblem | null = $derived.by(() =>
		problemIn(this.#items),
	);
	readonly changed: boolean = $derived.by(() =>
		this.#items.some(
			({ oid, action }, index) =>
				action !== "pick" || oid !== this.#untouched[index]?.oid,
		),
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
	get steps(): readonly RebaseTodoAction[] {
		return this.#items
			.map(({ oid, action }, index) => {
				const message = this.messageAt(index);
				const asked = action === "reword" || action === "squash";
				return {
					oid,
					action,
					newMessage: asked && gitNeeds(message) ? message.text : null,
				};
			})
			.toReversed();
	}

	messageAt(index: number): PlannedMessage {
		return itemAt(this.#messages, index);
	}

	takesMessage(index: number): boolean {
		const { oid, action } = itemAt(this.#items, index);
		if (action === "squash") return this.messageAt(index).covers !== oid;

		return action !== "drop";
	}

	place(index: number): void {
		this.#cursor = index;
	}

	press(index: number): void {
		if (this.#cursor === index) {
			this.view.onfocus(itemAt(this.#items, index).oid);
		} else {
			this.#cursor = index;
		}
	}

	step(direction: 1 | -1): void {
		const last = this.#items.length - 1;
		this.#cursor = Math.max(0, Math.min(last, this.#cursor + direction));
	}

	holds(index: number): boolean {
		return index >= 0 && index < this.#items.length;
	}

	move(from: number, to: number): void {
		if (!this.holds(to)) return;

		const others = this.#items.toSpliced(from, 1);
		this.#items = others.toSpliced(to, 0, itemAt(this.#items, from));
		this.#cursor = to;
	}

	act(oid: string, action: RebaseAction): void {
		this.#items = this.#items.map((item) =>
			item.oid === oid ? { ...item, action } : item,
		);
	}

	write({
		oid,
		message,
	}: {
		readonly oid: string;
		readonly message: string;
	}): void {
		const index = this.#items.findIndex((item) => item.oid === oid);
		const covers = this.messageAt(index).covers;
		this.#written = new Map(this.#written).set(covers, message);
		if (itemAt(this.#items, index).action === "pick") this.act(oid, "reword");
	}

	reset(): void {
		this.#items = this.#untouched;
		this.#written = new Map();
		this.#cursor = 0;
	}
}

function picked(commit: RebaseTodoItem): PlannedCommit {
	return {
		oid: commit.oid,
		shortOid: commit.short_oid,
		summary: commit.summary,
		message: commit.message.trim(),
		authorName: commit.author_name,
		authorTimestamp: commit.author_timestamp,
		action: "pick",
	};
}

function problemIn(items: readonly PlannedCommit[]): PlanProblem | null {
	const oldestKept = items.findLastIndex(({ action }) => action !== "drop");
	if (oldestKept === -1) {
		return { index: items.length - 1, message: "Cannot drop all commits" };
	}

	if (itemAt(items, oldestKept).action === "squash") {
		return { index: oldestKept, message: "Cannot squash the first commit" };
	}

	return null;
}
