import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { makeCommit, makeRef } from "./factories.js";
import { commitRow, type RepoViewHost } from "./repo-view-host.js";

/** The rebased branch's commits. `NEWEST` is its tip and `OLDEST` the commit the
 *  rebase starts from. */
export const NEWEST = makeCommit({
	oid: "first",
	summary: "first change",
	is_head: true,
	in_head_chain: true,
	refs: [makeRef({ short_name: "main", is_head: true })],
});
export const OLDEST = makeCommit({
	oid: "second",
	summary: "second change",
	in_head_chain: true,
});
export const SOURCE = { ref_name: "refs/heads/main", tip_oid: NEWEST.oid };

interface RebasePreviewOptions {
	readonly baseOid?: string | null;
	readonly baseBranch?: string | null;
}

/** An interactive rebase of `main`, opened from the graph as a user opens it. */
export class RebasePreview {
	readonly #host: RepoViewHost;

	constructor(
		host: RepoViewHost,
		{ baseOid = "parent", baseBranch = null }: RebasePreviewOptions = {},
	) {
		this.#host = host;
		host.seedResponse("get_rebase_todo", {
			source: SOURCE,
			base_oid: baseOid,
			base_branch: baseBranch,
			items: [OLDEST, NEWEST],
		});
		host.seedCommit(NEWEST.oid);
	}

	async openGraph(
		options: Parameters<RepoViewHost["openRepository"]>[0] = {},
	): ReturnType<RepoViewHost["openRepository"]> {
		return this.#host.openRepository({
			...options,
			commits: [NEWEST, OLDEST],
		});
	}

	/** Asks for the rebase from the oldest commit's menu. */
	async request(): Promise<void> {
		const menu = this.#host.contextMenu;
		await fireEvent.contextMenu(commitRow(OLDEST.oid));
		await waitFor(() => {
			if (!menu.offers("Interactive Rebase...")) {
				throw new Error("the menu offers no interactive rebase");
			}
		});
		menu.choose("Interactive Rebase...");
	}

	async open(): Promise<HTMLElement> {
		await this.openGraph();
		await this.request();

		return this.shown();
	}

	async shown(): Promise<HTMLElement> {
		return screen.findByRole("listbox", { name: "Commits to rebase" });
	}

	/** Moves the plan's focus to the oldest commit and opens the file it changes. */
	async openDiff(): Promise<HTMLElement> {
		const plan = await this.open();
		this.#host.seedCommit(OLDEST.oid);
		await fireEvent.click(within(plan).getByText(OLDEST.summary));
		await fireEvent.click(await screen.findByText(`${OLDEST.oid}.txt`));
		await screen.findByText(`${OLDEST.oid} file content`);

		return plan;
	}
}
