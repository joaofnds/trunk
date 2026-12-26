import type { GraphSelection } from "../../lib/graph/graph-selection.js";

export class FakeGraphSelection implements GraphSelection {
	shownOid = $state<string | null>(null);
	requestedOid = $state<string | null>(null);
	compared = $state.raw<ReadonlySet<string>>(new Set());
	/** The commits the graph asked for, by a press on a row or by a key. */
	readonly asked: string[] = [];
	private choices = 0;

	static of(oid: string): FakeGraphSelection {
		const selection = new FakeGraphSelection();
		selection.show(oid);

		return selection;
	}

	static comparing(...oids: readonly string[]): FakeGraphSelection {
		const selection = new FakeGraphSelection();
		selection.compared = new Set(oids);

		return selection;
	}

	show(oid: string): void {
		this.shownOid = oid;
		this.requestedOid = oid;
		this.choices += 1;
	}

	click(oid: string): void {
		this.asked.push(oid);
		this.choices += 1;
	}

	select(oid: string): void {
		this.asked.push(oid);
		this.choices += 1;
	}

	compareCommits(): void {}

	intent(): () => boolean {
		const choice = this.choices;

		return () => this.choices === choice;
	}
}
