import {
	joinMessage,
	type MessageParts,
	splitMessage,
} from "../message-parts.js";
import type { PlannedCommit, RebasePlan } from "./rebase-plan.svelte.js";

interface RebaseMessageView {
	readonly plan: RebasePlan;
	/** Whether git is running the plan, which holds it as it is. */
	held(): boolean;
	/** The editor closed. */
	onclose(): void;
}

/** What the message editor opened on. */
interface Opened {
	readonly oid: string;
	/** The message it opened with, so an edit that changed nothing changes
	 *  nothing in the plan either. */
	readonly given: MessageParts;
}

/** The message being written for one commit of a rebase plan. */
export class RebaseMessage {
	summary = $state("");
	body = $state("");
	#opened = $state.raw<Opened | null>(null);

	constructor(private readonly view: RebaseMessageView) {}

	get open(): boolean {
		return this.#opened !== null;
	}

	/** Whether git would take it, which it does not without a summary. */
	get complete(): boolean {
		return this.summary.trim() !== "";
	}

	isOn(commit: PlannedCommit): boolean {
		return this.#opened?.oid === commit.oid;
	}

	edit(index: number): void {
		const plan = this.view.plan;
		if (this.view.held() || !plan.takesMessage(index)) return;

		plan.place(index);
		const given = splitMessage(plan.messageAt(index).text);
		this.summary = given.summary;
		this.body = given.body;
		this.#opened = { oid: plan.items[index].oid, given };
	}

	update(): void {
		const opened = this.#opened;
		if (opened === null || !this.complete) return;

		const message = joinMessage(this);
		if (message !== joinMessage(opened.given)) {
			this.view.plan.write({ oid: opened.oid, message });
		}
		this.close();
	}

	close(): void {
		if (this.#opened === null) return;

		this.#opened = null;
		this.view.onclose();
	}
}
