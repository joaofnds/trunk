import type { CommandArguments } from "../../lib/command-arguments.js";
import type { DiffStat, GraphResponse } from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import { PAGE } from "./graph-commits.js";

type PageRead = CommandArguments["get_commit_graph"];

/** The rows a read asks for. */
interface Span {
	readonly offset: number;
	readonly count: number;
}

/** A commit graph the backend reads a page at a time. */
export class SeededGraph {
	constructor(private readonly graph: GraphResponse) {}

	/** The page a read names, or null where no commit is the one it looks for. */
	page(args: PageRead): GraphResponse | null {
		if (args.revision != null) this.refuseAnother(args.revision);

		const span = this.span(args);

		return span && this.rows(span);
	}

	/** The rows a window that holds `loaded` of them reads again. */
	prefix({ loaded }: CommandArguments["get_graph_prefix"]): GraphResponse {
		return this.rows({ offset: 0, count: Math.max(loaded, PAGE) });
	}

	/** The graph read again, or null where the window already shows this
	 *  revision. */
	refreshed(
		args: CommandArguments["refresh_commit_graph"],
	): GraphResponse | null {
		if (args.shownRevision === this.graph.revision) return null;

		return this.prefix(args);
	}

	/** The stats of `all` that belong to the page a read names. */
	statsPage(
		all: Readonly<Record<string, DiffStat>>,
		{ offset, count }: CommandArguments["get_commit_stats"],
	): Record<string, DiffStat> {
		const shown = this.commits({
			offset,
			count: Math.min(PAGE, count),
		});

		return Object.fromEntries(
			shown.filter(({ oid }) => oid in all).map(({ oid }) => [oid, all[oid]]),
		);
	}

	private refuseAnother(revision: number): void {
		if (revision === this.graph.revision) return;

		throw {
			code: "graph_changed",
			message: "The graph revision changed",
		} satisfies TrunkError;
	}

	private span({ offset, through }: PageRead): Span | null {
		if (through == null) return { offset, count: PAGE };

		const row = this.graph.commits.findIndex(({ oid }) => oid === through);
		if (row < 0) return null;

		return { offset, count: Math.max(PAGE, row + PAGE - offset) };
	}

	private rows(span: Span): GraphResponse {
		return {
			...this.graph,
			commits: this.commits(span),
			has_more: span.offset + span.count < this.graph.commits.length,
		};
	}

	private commits({ offset, count }: Span) {
		return this.graph.commits.slice(offset, offset + count);
	}
}
