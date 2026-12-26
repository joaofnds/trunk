import { fireEvent, screen } from "@testing-library/svelte";
import type { FileStatus } from "../../../lib/command-replies.js";
import { listed, RepoViewHost } from "../repo-view-host.js";

export class RepoViewComparisons extends RepoViewHost {
	get comparedPairs() {
		return this.requests
			.filter(({ cmd }) => cmd === "list_compare_files")
			.map(({ args }) => args);
	}

	async openAnchor() {
		const view = await this.openRepository();
		await this.selectCommit("first");
		await screen.findByText("first.txt");

		return view;
	}

	async openComparison(files: readonly FileStatus[] = [listed("shared")]) {
		const view = await this.openAnchor();
		await this.compareCommit({ baseOid: "first", targetOid: "third" }, files);

		return view;
	}

	async openForwardDiff() {
		const view = await this.openComparison();
		await this.openComparisonFile("shared", "forward diff");

		return view;
	}

	async swap() {
		this.seedCommitDetails("first", "third");
		await fireEvent.click(screen.getByLabelText("Swap comparison direction"));
	}
}
