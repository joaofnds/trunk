import type { DiffStat, GraphResponse } from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import { PAGE } from "./graph-commits.js";

/** A commit graph the backend reads a page at a time. */
export class SeededGraph {
	constructor(private readonly graph: GraphResponse) {}

	/** What a read of the graph answers: the page it names, or null where the
	 *  window already shows this revision or no commit is the one it looks for. */
	page(args: Record<string, unknown>): GraphResponse | null {
		if (args.shownRevision === this.graph.revision) return null;
		this.refuseAnother(args.revision);

		const span = this.span(args);

		return (
			span && {
				...this.graph,
				commits: this.commits(span),
				has_more: span.offset + span.count < this.graph.commits.length,
			}
		);
	}

	/** The stats of `all` that belong to the page a read names. */
	statsPage(
		all: Readonly<Record<string, DiffStat>>,
		args: Record<string, unknown>,
	): Record<string, DiffStat> {
		const shown = this.commits({
			offset: Number(args.offset ?? 0),
			count: Math.min(PAGE, Number(args.count ?? PAGE)),
		});

		return Object.fromEntries(
			shown.filter(({ oid }) => oid in all).map(({ oid }) => [oid, all[oid]]),
		);
	}

	private refuseAnother(revision: unknown): void {
		if (typeof revision !== "number" || revision === this.graph.revision) {
			return;
		}

		throw {
			code: "graph_changed",
			message: "The graph revision changed",
		} satisfies TrunkError;
	}

	private span({ offset, loaded, through }: Record<string, unknown>) {
		const from = Number(offset ?? 0);
		if (typeof loaded === "number") {
			return { offset: 0, count: Math.max(loaded, PAGE) };
		}

		if (typeof through !== "string") return { offset: from, count: PAGE };

		const row = this.graph.commits.findIndex(({ oid }) => oid === through);
		if (row < 0) return null;

		return { offset: from, count: Math.max(PAGE, row + PAGE - from) };
	}

	private commits({ offset, count }: { offset: number; count: number }) {
		return this.graph.commits.slice(offset, offset + count);
	}
}
