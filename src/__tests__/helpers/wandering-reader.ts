import { fireEvent, screen } from "@testing-library/svelte";
import { outsideInert } from "../../../tests/app/drivers/dom.js";
import { TYPING_PAUSE_MS } from "../../lib/graph/graph-search.svelte.js";
import { followScrolls } from "./graph-window.js";
import { repliesShown } from "./replies-shown.js";
import {
	clickCommit,
	commitRow,
	detailFor,
	fileDiff,
	hunkless,
} from "./repo-view-host.js";
import { RepoViewSelection } from "./repo-view-selection.js";

const MOUSE = { back: 3, forward: 4 } as const;

/** The commit each one's details link as its parent. */
const PARENT = new Map([
	["first", "second"],
	["second", "third"],
	["third", "fourth"],
]);

/** A reader who goes from commit to commit in one repository, by the links and
 *  the lists that lead there, and back. */
export class WanderingReader {
	private view:
		| Awaited<ReturnType<RepoViewSelection["openRepository"]>>
		| undefined;

	private constructor(readonly host: RepoViewSelection) {}

	static async start(): Promise<WanderingReader> {
		const host = RepoViewSelection.untilTestEnds();
		host.answers("get_commit_detail", ({ oid }) => {
			const parent = PARENT.get(String(oid));
			return {
				...detailFor(String(oid)),
				parent_oids: parent === undefined ? [] : [parent],
			};
		});
		host.answers("list_commit_files", ({ oid }) => [hunkless(String(oid))]);
		host.answers("diff_commit_file", ({ oid }) => [fileDiff(String(oid))]);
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

	/** The commit the graph shows selected and the pane describes. */
	get on() {
		return this.host.selection;
	}

	/** The part of the graph that scrolls. */
	get graph(): HTMLElement {
		const viewport = document.querySelector<HTMLElement>(
			".virtual-list-viewport",
		);
		if (!viewport) throw new Error("the graph has no rows to scroll");

		return viewport;
	}

	/** The part of the commit's details that scrolls. */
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
			await screen.findByTitle(new RegExp(`^Go to parent ${oid}`)),
		);
	}

	/** Presses the branch `topic`, which is on the commit `first`. */
	async pressBranch(): Promise<void> {
		await this.click(await screen.findByText("topic"));
	}

	async openFile(oid: string): Promise<void> {
		await this.click(await screen.findByText(`${oid}.txt`));
	}

	async compareWith(oid: string): Promise<void> {
		this.host.seedComparison([hunkless("compared")]);
		await fireEvent.click(commitRow(oid), { metaKey: true });
		await repliesShown();
	}

	/** Searches the graph for a word whose matches are `oids`. */
	async search(...oids: readonly string[]): Promise<void> {
		this.host.seedResponse(
			"search_commits",
			oids.map((oid) => ({ oid })),
		);
		await this.host.emit("search-toggle", null);
		await fireEvent.input(
			await screen.findByPlaceholderText("Search commits…"),
			{ target: { value: "change" } },
		);
		await this.host.passes(TYPING_PAUSE_MS);
		await repliesShown();
	}

	async toggleReview(open: boolean): Promise<void> {
		await this.view?.rerender({ reviewActive: open });
		await repliesShown();
	}

	async go(way: keyof typeof MOUSE): Promise<void> {
		await fireEvent.mouseUp(window, { button: MOUSE[way] });
		await repliesShown();
	}

	/** Whether the code of the file `oid` changes is on screen. */
	reads(oid: string): boolean {
		const code = screen.queryByText(`${oid} file content`);

		return code !== null && outsideInert(code);
	}

	private async open(): Promise<void> {
		const view = await this.host.openRepository();
		this.view = view;
		await view.rerender({
			onenterreview: () => void view.rerender({ reviewActive: true }),
			onleavereview: () => void view.rerender({ reviewActive: false }),
		});
		followScrolls(this.graph);
	}

	private async click(element: HTMLElement): Promise<void> {
		await fireEvent.click(element);
		await repliesShown();
	}
}
