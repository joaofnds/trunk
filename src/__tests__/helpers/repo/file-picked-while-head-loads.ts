import { fireEvent, screen, within } from "@testing-library/svelte";
import { expect } from "vitest";
import { detailFor, type RepoViewHost } from "../repo-view-host.js";
import { RebasePreview } from "./rebase-preview.js";

export async function pickFileWhileHeadLoads(host: RepoViewHost) {
	const plan = await new RebasePreview(host).open();
	await screen.findByText("first.txt");
	host.seedCommit("second");
	await fireEvent.click(within(plan).getByText("second change"));
	await screen.findByText("second.txt");

	const files = host.holdNextReply("list_commit_files");
	host.seedResponse("get_commit_detail", detailFor("first"));
	await fireEvent.click(within(plan).getByText("first change"));
	expect(await files.entered).toMatchObject({ oid: "first" });
	await fireEvent.click(screen.getByText("second.txt"));
	await screen.findByText("second file content");

	return files;
}
