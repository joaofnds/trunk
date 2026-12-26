import { screen } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import type { GraphCommit } from "../../lib/command-replies.js";
import { graphOf, TWO_COMMITS } from "./graph-commits.js";
import { repliesShown } from "./replies-shown.js";
import { RepositoryReadHost } from "./repository-read-host.js";

// jsdom scrolls nothing, and has neither method.
Element.prototype.scrollTo ??= () => {};
Element.prototype.scrollIntoView ??= () => {};

export class GraphHost extends RepositoryReadHost {
	static override untilTestEnds(): GraphHost {
		const host = new GraphHost();
		host.install();
		onTestFinished(() => host.dispose());
		host.seedResponse("list_remotes", []);
		host.seedCommits(TWO_COMMITS);

		return host;
	}

	seedCommits(commits: readonly GraphCommit[]): void {
		this.seedResponse("get_commit_graph", graphOf(commits));
		this.seedResponse(
			"refresh_commit_graph",
			graphOf(commits, { revision: 2 }),
		);
	}

	async openMenuOnRow(row: number): Promise<void> {
		const rows = await screen.findAllByTestId("commit-row");
		await this.openMenuOn(rows[row]);
	}

	async chooseOnRow(row: number, label: string): Promise<void> {
		await this.openMenuOnRow(row);
		await this.contextMenu.choose(label);
		await repliesShown();
	}

	async openMenuOnPill(label: string): Promise<void> {
		await this.openMenuOn(await screen.findByRole("button", { name: label }));
	}

	get menuLabels(): string[] {
		return this.contextMenu.items().map(({ label }) => label);
	}
}
