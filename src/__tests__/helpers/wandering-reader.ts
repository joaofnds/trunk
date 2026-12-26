import { fireEvent, screen } from "@testing-library/svelte";
import { outsideInert } from "../../../tests/app/drivers/dom.js";
import { TYPING_PAUSE_MS } from "../../lib/graph/graph-search.svelte.js";
import { findByTooltip } from "./by-tooltip.js";
import { followScrolls } from "./graph-window.js";
import { LIST_VIEWPORT } from "./list-parts.js";
import { repliesShown } from "./replies-shown.js";
import {
	clickCommit,
	commitRow,
	detailFor,
	fileDiff,
	listed,
} from "./repo-view-host.js";
import { RepoViewSelection } from "./repo-view-selection.js";
import { matches } from "./searched-graph.js";

const MOUSE = { back: 3, forward: 4 } as const;

const PARENT = new Map([
	["first", "second"],
	["second", "third"],
	["third", "fourth"],
]);

export class WanderingReader {
	private view:
		| Awaited<ReturnType<RepoViewSelection["openRepository"]>>
		| undefined;

	private constructor(readonly host: RepoViewSelection) {}

	static async start(): Promise<WanderingReader> {
		const host = RepoViewSelection.untilTestEnds();
		host.answers("get_commit_detail", ({ oid }) => {
			const parent = PARENT.get(oid);

			return {
				...detailFor(oid),
				parent_oids: parent === undefined ? [] : [parent],
			};
		});
		host.answers("list_commit_files", ({ oid }) => [listed(oid)]);
		host.answers("diff_commit_file", ({ oid }) => fileDiff(oid));
		host.seedResponse("commit_stat", {
			files_changed: 1,
			insertions: 1,
			deletions: 0,
		});
		host.seedBranch();
		const reader = new WanderingReader(host);
		await reader.open();

		return reader;
	}

	get on() {
		return this.host.selection;
	}

	get graph(): HTMLElement {
		const viewport = document.querySelector<HTMLElement>(LIST_VIEWPORT);
		if (!viewport) throw new Error("the graph has no rows to scroll");

		return viewport;
	}

	get details(): HTMLElement {
		const scroller = screen
			.getByTestId("commit-detail")
			.querySelector<HTMLElement>(".overflow-y-auto");
		if (!scroller) throw new Error("the details have nothing to scroll");

		return scroller;
	}

	async select(oid: string): Promise<void> {
		await clickCommit(oid);
		await repliesShown();
	}

	async followParent(oid: string): Promise<void> {
		await this.click(
			await findByTooltip(document.body, new RegExp(`^Go to parent ${oid}`)),
		);
	}

	async pressBranch(): Promise<void> {
		await this.click(await screen.findByText("topic"));
	}

	async openFile(oid: string): Promise<void> {
		await this.click(await screen.findByText(`${oid}.txt`));
	}

	async compareWith(oid: string): Promise<void> {
		this.host.seedComparison([listed("compared")]);
		await fireEvent.click(commitRow(oid), { metaKey: true });
		await repliesShown();
	}

	async search(...oids: readonly string[]): Promise<void> {
		this.host.seedResponse("search_commits", matches(...oids));
		await this.host.emit("search-toggle", null);
		await fireEvent.input(
			await screen.findByPlaceholderText("Search commits…"),
			{ target: { value: "change" } },
		);
		await this.host.passes(TYPING_PAUSE_MS);
		await repliesShown();
	}

	async toggleReview(open: boolean): Promise<void> {
		await this.view?.reviewing(open);
		await repliesShown();
	}

	async go(way: keyof typeof MOUSE): Promise<void> {
		await fireEvent.mouseUp(window, { button: MOUSE[way] });
		await repliesShown();
	}

	reads(oid: string): boolean {
		const code = screen.queryByText(`${oid} file content`);

		return code !== null && outsideInert(code);
	}

	private async open(): Promise<void> {
		const view = await this.host.openRepository();
		this.view = view;
		followScrolls(this.graph);
	}

	private async click(element: HTMLElement): Promise<void> {
		await fireEvent.click(element);
		await repliesShown();
	}
}
