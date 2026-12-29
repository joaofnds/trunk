import { screen } from "@testing-library/svelte";
import { clickCommit, type RepoViewHost } from "../repo-view-host.js";
import { NEWEST, RebasePreview } from "./rebase-preview.js";

export async function openRebaseOverSelection(host: RepoViewHost) {
	const preview = new RebasePreview(host);
	await preview.openGraph();

	await clickCommit(NEWEST.oid);
	await screen.findByText("first.txt");

	await preview.request();
	await preview.shown();
}
