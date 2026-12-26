import { fireEvent, screen } from "@testing-library/svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type { GraphCommit, SearchResult } from "../../lib/command-replies.js";
import { TYPING_PAUSE_MS } from "../../lib/graph/graph-search.svelte.js";
import { makeCommit } from "./factories.js";
import { FakeGraphSelection } from "./fake-graph-selection.svelte.js";
import { graphOf } from "./graph-commits.js";
import { openGraph } from "./open-graph.js";
import { repliesShown } from "./replies-shown.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

export function changeNamed(oid: string): GraphCommit {
	return makeCommit({ oid, summary: `${oid} change` });
}

export function changesAt(revision: number, ...oids: readonly string[]) {
	return graphOf(oids.map(changeNamed), { revision });
}

export function matches(...oids: readonly string[]): readonly SearchResult[] {
	return oids.map((oid) => ({ oid, match_types: ["Message"] }));
}

export class SearchedGraph {
	private readonly clock = new FakeScheduler();
	readonly selection = new FakeGraphSelection();

	private readonly graph = openGraph(
		{ selection: this.selection },
		{ scheduler: this.clock },
	);

	static async open(
		host: RepositoryReadHost,
		commits = ["earlier", "latest"].map(changeNamed),
	): Promise<SearchedGraph> {
		host.seedGraph(graphOf(commits));
		const searched = new SearchedGraph();
		await screen.findByText(commits[0].summary);
		searched.graph.component.openFind();
		await screen.findByPlaceholderText("Search commits…");

		return searched;
	}

	get selections(): readonly string[] {
		return this.selection.asked;
	}

	get component() {
		return this.graph.component;
	}

	get container(): HTMLElement {
		return this.graph.container;
	}

	get pages() {
		return this.graph.pages;
	}

	get changes() {
		return this.graph.changes;
	}

	get rerender() {
		return this.graph.rerender;
	}

	get unmount() {
		return this.graph.unmount;
	}

	get nextButton(): HTMLElement {
		return screen.getByRole("button", { name: "Next match" });
	}

	async type(text: string): Promise<void> {
		await fireEvent.input(this.field, { target: { value: text } });
	}

	async wait(ms = TYPING_PAUSE_MS): Promise<void> {
		this.clock.advanceBy(ms);
		await repliesShown();
	}

	async searchFor(query: string): Promise<void> {
		await this.type(query);
		await this.wait();
	}

	async pressEnter(): Promise<void> {
		await fireEvent.keyDown(this.field, { key: "Enter" });
	}

	async next(): Promise<void> {
		await fireEvent.click(this.nextButton);
	}

	async close(): Promise<void> {
		await fireEvent.click(screen.getByRole("button", { name: "Close search" }));
	}

	row(oid: string): HTMLElement {
		return screen.getByRole("option", { name: new RegExp(`${oid} change`) });
	}

	async clickCommit(oid: string): Promise<void> {
		await fireEvent.click(screen.getByText(`${oid} change`));
	}

	async pressOnList(key: string): Promise<void> {
		const list = screen.getByRole("listbox");
		list.focus();
		await fireEvent.keyDown(list, { key });
	}

	private get field(): HTMLElement {
		return screen.getByPlaceholderText("Search commits…");
	}
}
