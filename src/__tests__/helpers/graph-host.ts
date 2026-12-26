import { screen } from "@testing-library/svelte";
import type { GraphCommit } from "../../lib/command-replies.js";
import { graphOf, TWO_COMMITS } from "./graph-commits.js";
import { repliesShown } from "./replies-shown.js";
import { RepositoryReadHost } from "./repository-read-host.js";

export class GraphHost extends RepositoryReadHost {
	protected override install(): void {
		super.install();
		this.seedResponse("list_remotes", []);
		this.seedCommits(TWO_COMMITS);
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
