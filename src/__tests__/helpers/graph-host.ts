import { screen } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import type { GraphCommit } from "../../lib/command-replies.js";
import { graphOf, TWO_COMMITS } from "./graph-commits.js";
import { RepositoryReadHost } from "./repository-read-host.js";

// jsdom scrolls nothing, and has neither method.
Element.prototype.scrollTo ??= () => {};
Element.prototype.scrollIntoView ??= () => {};

/** The machine a commit graph runs on: a repository of two commits and no remote,
 *  until a test puts other commits in it. */
export class GraphHost extends RepositoryReadHost {
	static override untilTestEnds(): GraphHost {
		const host = new GraphHost();
		host.install();
		onTestFinished(() => host.dispose());
		host.seedResponse("list_remotes", []);
		host.seedCommits(TWO_COMMITS);

		return host;
	}

	/** Has the graph read `commits`, newest first, and read them again on a refresh. */
	seedCommits(commits: readonly GraphCommit[]): void {
		this.seedResponse("get_commit_graph", graphOf(commits));
		this.seedResponse(
			"refresh_commit_graph",
			graphOf(commits, { revision: 2 }),
		);
	}

	/** Right-clicks the `row`th commit once the graph lists it. */
	async openMenuOnRow(row: number): Promise<void> {
		const rows = await screen.findAllByTestId("commit-row");
		await this.openMenuOn(rows[row]);
	}

	/** Right-clicks the pill labelled `label`. */
	async openMenuOnPill(label: string): Promise<void> {
		await this.openMenuOn(await screen.findByRole("button", { name: label }));
	}

	get menuLabels(): string[] {
		return this.contextMenu.items().map(({ label }) => label);
	}
}
