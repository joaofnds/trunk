import { itemAt } from "../item-at.js";
import {
	joinMessage,
	type MessageParts,
	splitMessage,
} from "../message-parts.js";
import type { PlannedCommit, RebasePlan } from "./rebase-plan.svelte.js";

interface RebaseMessageView {
	readonly plan: RebasePlan;
	held(): boolean;
	onclose(): void;
}

interface Opened {
	readonly oid: string;
	readonly given: MessageParts;
}

export class RebaseMessage {
	summary = $state("");
	body = $state("");
	#opened = $state.raw<Opened | null>(null);

	constructor(private readonly view: RebaseMessageView) {}

	get open(): boolean {
		return this.#opened !== null;
	}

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
		this.#opened = { oid: itemAt(plan.items, index).oid, given };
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
