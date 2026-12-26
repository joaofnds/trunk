import { fireEvent, screen } from "@testing-library/svelte";
import { makeCommit } from "../factories.js";
import { clickCommit, detailFor } from "../repo-view-host.js";
import type { RepoViewComparisons } from "./repo-view-comparisons.js";

export async function openMergeComparison(host: RepoViewComparisons) {
	await host.openRepository({
		commits: [
			makeCommit({
				oid: "merge",
				summary: "merge change",
				parent_oids: ["first", "second"],
			}),
			makeCommit({ oid: "second", summary: "second change" }),
			makeCommit({ oid: "first", summary: "first change" }),
		],
	});
	host.seedCommit("merge");
	host.seedResponse("get_commit_detail", {
		...detailFor("merge"),
		parent_oids: ["first", "second"],
	});
	await clickCommit("merge");
	host.seedComparison();
	host.seedCommitDetails("second", "merge");
	await fireEvent.click(
		await screen.findByRole("button", { name: "Compare with second" }),
	);
}
