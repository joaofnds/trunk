import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import type { HeldReply } from "../../__tests__/helpers/next-replies.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RebasePreview } from "../../__tests__/helpers/repo/rebase-preview.js";
import {
	detailFor,
	listed,
	loadedFile,
	RepoViewHost,
	selectChangedLine,
} from "../../__tests__/helpers/repo-view-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";

let host: RepoViewHost;

beforeEach(() => {
	host = RepoViewHost.untilTestEnds();
});

describe("interactive rebase preview", () => {
	it("shows rebase files before totals and ignores a late count from the previous focus", async () => {
		const first = host.holdNextReply("commit_stat");
		const plan = await new RebasePreview(host).open();
		await screen.findByText("first.txt");

		host.seedCommit("second");
		await fireEvent.click(within(plan).getByText("second change"));
		await screen.findByText("second.txt");
		await screen.findByText("+23");
		first.release({ files_changed: 1, insertions: 17, deletions: 2 });
		await repliesShown();

		expect(screen.getByText("+23")).toBeVisible();
		expect(screen.queryByText("+17")).toBeNull();
	});

	it.each<[string, (detail: HeldReply<"get_commit_detail">) => void]>([
		["resolves", (detail) => detail.release(detailFor("first"))],
		[
			"rejects",
			(detail) =>
				detail.reject({ code: "git_error", message: "stale focus failed" }),
		],
	])(
		"keeps the newest rebase focus when the previous focus %s last",
		async (_ending, end) => {
			const detail = host.holdNextReply("get_commit_detail");
			const files = host.holdNextReply("list_commit_files");
			const plan = await new RebasePreview(host).open();
			await Promise.all([detail.entered, files.entered]);
			host.seedCommit("second");
			await fireEvent.click(within(plan).getByText("second change"));
			await screen.findByText("second.txt");

			files.release([listed("first")]);
			end(detail);
			await repliesShown();

			expect(screen.queryByText("first.txt")).toBeNull();
			const diff = host.holdNextReply("diff_commit_file");
			await fireEvent.click(screen.getByText("second.txt"));
			expect(await diff.entered).toMatchObject({
				oid: "second",
				filePath: "second.txt",
			});
			diff.release(loadedFile("second", "second diff"));
			expect(await screen.findByText("second diff")).toBeVisible();
		},
	);

	async function pickFileWhileHeadLoads() {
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

	it("shows the newly focused commit's diff of a file picked while its files load", async () => {
		const files = await pickFileWhileHeadLoads();
		const diff = host.holdNextReply("diff_commit_file");

		files.release([listed("second")]);

		expect(await diff.entered).toMatchObject({
			oid: "first",
			filePath: "second.txt",
		});
		diff.release(loadedFile("second", "updated diff"));
		expect(await screen.findByText("updated diff")).toBeVisible();
		expect(screen.queryByText("second file content")).toBeNull();
	});

	it("closes a file picked while the new commit loads if that commit lacks it", async () => {
		const files = await pickFileWhileHeadLoads();

		files.release([listed("first")]);

		await screen.findByText("first.txt");
		expect(screen.queryByRole("button", { name: "Close diff" })).toBeNull();
	});

	it("closes a file picked while the newly focused commit fails to load", async () => {
		const files = await pickFileWhileHeadLoads();

		files.reject({ code: "git_error", message: "list failed" });
		await repliesShown();

		expect(screen.queryByRole("button", { name: "Close diff" })).toBeNull();
	});

	it("says why the newly focused commit's details did not load", async () => {
		const plan = await new RebasePreview(host).open();
		await screen.findByText("first.txt");
		host.seedCommit("second");
		const files = host.holdNextReply("list_commit_files");

		await fireEvent.click(within(plan).getByText("second change"));
		files.reject({ code: "git_error", message: "list failed" });
		await repliesShown();

		expect(errorsShown()).toEqual(["list failed"]);
	});

	it("keeps the rebase diff visible when commit details close", async () => {
		await new RebasePreview(host).openDiff();

		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);

		expect(screen.getByText("Select a commit to view details")).toBeVisible();
		expect(screen.getByText("second file content")).toBeVisible();
	});

	it("reopens dismissed details by pressing the same rebase commit", async () => {
		const plan = await new RebasePreview(host).openDiff();
		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);
		await fireEvent.click(screen.getByRole("button", { name: "Close diff" }));

		await fireEvent.click(within(plan).getByText("second change"));

		expect(await screen.findByText("second.txt")).toBeVisible();
	});

	it("finds a commit's details scrolled where they were left before they were dismissed", async () => {
		const plan = await new RebasePreview(host).open();
		await fireEvent.scroll(await screen.findByTestId("commit-detail-content"), {
			target: { scrollTop: 90 },
		});
		await press("Close commit detail");

		await fireEvent.click(within(plan).getByText("first change"));

		const reopened = await screen.findByTestId("commit-detail-content");
		expect(reopened.scrollTop).toBe(90);
	});

	it("keeps the rebase diff open without reading it again on a second click", async () => {
		await new RebasePreview(host).openDiff();

		await fireEvent.click(screen.getByRole("option", { name: /second\.txt/ }));
		await repliesShown();

		expect(screen.getByText("second file content")).toBeVisible();
		expect(host.count("diff_commit_file")).toBe(1);
	});

	it("reopens a rebase file with one click without reading its diff again", async () => {
		await new RebasePreview(host).openDiff();
		await fireEvent.click(screen.getByRole("button", { name: "Close diff" }));
		expect(screen.queryByText("second file content")).toBeNull();

		await fireEvent.click(screen.getByText("second.txt"));

		expect(await screen.findByText("second file content")).toBeVisible();
		expect(host.count("diff_commit_file")).toBe(1);
	});

	it("closes a rebase file's diff on Escape and keeps the plan", async () => {
		const plan = await new RebasePreview(host).openDiff();

		await fireEvent.keyDown(window, { key: "Escape" });

		expect(screen.queryByText("second file content")).toBeNull();
		expect(plan).toBeVisible();
	});

	it("keeps the plan through an Escape with no rebase diff open", async () => {
		const plan = await new RebasePreview(host).open();

		await fireEvent.keyDown(window, { key: "Escape" });

		expect(plan).toBeVisible();
	});

	it.each(["File history", "Line history", "Show who last changed each line"])(
		"offers no %s for a rebase file's changed line",
		async (name) => {
			await new RebasePreview(host).openDiff();

			await selectChangedLine("second file content");

			const preview = screen.getByRole("region", {
				name: "Interactive rebase",
			});
			expect(
				within(preview).getByRole("button", { name: "Close diff" }),
			).toBeVisible();
			expect(within(preview).queryByRole("button", { name })).toBeNull();
		},
	);

	it("offers no file history in the menu of a commit's file", async () => {
		await new RebasePreview(host).open();

		await fireEvent.contextMenu(await screen.findByText("first.txt"));
		await repliesShown();

		expect(host.contextMenu.offers("Copy Relative Path")).toBe(true);
		expect(host.contextMenu.offers("Show file history")).toBe(false);
	});

	it("shows pending totals after reopening details for the same commit", async () => {
		const totals = host.holdNextReply("commit_stat");
		const plan = await new RebasePreview(host).open();
		await screen.findByText("first.txt");
		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);

		await fireEvent.click(within(plan).getByText("first change"));
		await screen.findByText("first.txt");
		totals.release({ files_changed: 1, insertions: 17, deletions: 2 });

		expect(await screen.findByText("+17")).toBeVisible();
		expect(host.count("commit_stat")).toBe(1);
	});
});
