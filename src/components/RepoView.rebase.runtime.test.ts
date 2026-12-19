import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { makeCommit, makeRef } from "../__tests__/helpers/factories.js";
import { insideInert } from "../__tests__/helpers/inert.js";
import {
	commitRow,
	detailFor,
	drainReplies,
	hunkless,
	loadedFile,
	RepoViewHost,
	selectChangedLine,
} from "../__tests__/helpers/repo-view-host.js";

let host: RepoViewHost;

beforeEach(() => {
	host = new RepoViewHost();
	host.install();
});

afterEach(() => host.dispose());

describe("interactive rebase preview", () => {
	async function openEditor() {
		const head = makeCommit({
			oid: "first",
			summary: "first change",
			is_head: true,
			in_head_chain: true,
			refs: [makeRef({ short_name: "main", is_head: true })],
		});
		const older = makeCommit({
			oid: "second",
			summary: "second change",
			in_head_chain: true,
		});
		host.seedResponse("get_rebase_todo", {
			source: { ref_name: "refs/heads/main", tip_oid: head.oid },
			base_oid: "parent",
			base_branch: null,
			items: [older, head],
		});
		host.seedCommit(head.oid);
		await host.openRepository({ commits: [head, older] });
		await fireEvent.contextMenu(commitRow(older.oid));
		await waitFor(() => {
			expect(host.contextMenu.items()).toContainEqual({
				label: "Interactive Rebase...",
				enabled: true,
			});
		});
		host.contextMenu.choose("Interactive Rebase...");
		return screen.findByRole("listbox", { name: "Commits to rebase" });
	}

	it("shows rebase files before totals and ignores a late count from the previous focus", async () => {
		const first = host.holdNextReply("commit_stat");
		const plan = await openEditor();
		await screen.findByText("first.txt");

		host.seedCommit("second");
		await fireEvent.click(within(plan).getByText("second change"));
		await screen.findByText("second.txt");
		await screen.findByText("+23");
		first.release({ files_changed: 1, insertions: 17, deletions: 2 });
		await drainReplies();

		expect(screen.getByText("+23")).toBeVisible();
		expect(screen.queryByText("+17")).toBeNull();
	});

	it.each(["resolves", "rejects"])(
		"keeps the newest rebase focus when the previous focus %s last",
		async (result) => {
			const detail = host.holdNextReply("get_commit_detail");
			const files = host.holdNextReply("list_commit_files");
			const plan = await openEditor();
			await Promise.all([detail.entered, files.entered]);
			host.seedCommit("second");
			await fireEvent.click(within(plan).getByText("second change"));
			await screen.findByText("second.txt");

			files.release([hunkless("first")]);
			if (result === "resolves") detail.release(detailFor("first"));
			else detail.reject({ code: "git_error", message: "stale focus failed" });
			await drainReplies();

			expect(screen.queryByText("first.txt")).toBeNull();
			const diff = host.holdNextReply("diff_commit_file");
			await fireEvent.click(screen.getByText("second.txt"));
			expect(await diff.entered).toMatchObject({
				oid: "second",
				filePath: "second.txt",
			});
			diff.release([loadedFile("second", "second diff")]);
			expect(await screen.findByText("second diff")).toBeVisible();
		},
	);

	async function pickFileWhileHeadLoads() {
		const plan = await openEditor();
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

		files.release([hunkless("second")]);

		expect(await diff.entered).toMatchObject({
			oid: "first",
			filePath: "second.txt",
		});
		diff.release([loadedFile("second", "updated diff")]);
		expect(await screen.findByText("updated diff")).toBeVisible();
		expect(screen.queryByText("second file content")).toBeNull();
	});

	it("closes a file picked while the new commit loads if that commit lacks it", async () => {
		const files = await pickFileWhileHeadLoads();

		files.release([hunkless("first")]);

		await screen.findByText("first.txt");
		expect(screen.queryByRole("button", { name: "Close diff" })).toBeNull();
	});

	it("closes a file picked while the newly focused commit fails to load", async () => {
		const files = await pickFileWhileHeadLoads();

		files.reject({ code: "git_error", message: "list failed" });
		await drainReplies();

		expect(screen.queryByRole("button", { name: "Close diff" })).toBeNull();
	});

	async function openRebaseDiff() {
		const plan = await openEditor();
		host.seedCommit("second");
		await fireEvent.click(within(plan).getByText("second change"));
		await fireEvent.click(await screen.findByText("second.txt"));
		await screen.findByText("second file content");
		return plan;
	}

	it("keeps the rebase diff visible when commit details close", async () => {
		await openRebaseDiff();

		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);

		expect(screen.getByText("Select a commit to view details")).toBeVisible();
		expect(screen.getByText("second file content")).toBeVisible();
	});

	it("reopens dismissed details by pressing the same rebase commit", async () => {
		const plan = await openRebaseDiff();
		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);
		await fireEvent.click(screen.getByRole("button", { name: "Close diff" }));

		await fireEvent.click(within(plan).getByText("second change"));

		expect(await screen.findByText("second.txt")).toBeVisible();
	});

	it("keeps the rebase diff open without reading it again on a second click", async () => {
		await openRebaseDiff();

		await fireEvent.click(screen.getByRole("option", { name: /second\.txt/ }));
		await drainReplies();

		expect(screen.getByText("second file content")).toBeVisible();
		expect(host.count("diff_commit_file")).toBe(1);
	});

	it("reopens a rebase file with one click without reading its diff again", async () => {
		await openRebaseDiff();
		await fireEvent.click(screen.getByRole("button", { name: "Close diff" }));
		expect(screen.queryByText("second file content")).toBeNull();

		await fireEvent.click(screen.getByText("second.txt"));

		expect(await screen.findByText("second file content")).toBeVisible();
		expect(host.count("diff_commit_file")).toBe(1);
	});

	it("closes a rebase file's diff on Escape and keeps the plan", async () => {
		const plan = await openRebaseDiff();

		await fireEvent.keyDown(window, { key: "Escape" });

		expect(screen.queryByText("second file content")).toBeNull();
		expect(plan).toBeVisible();
	});

	it("keeps the plan through an Escape with no rebase diff open", async () => {
		const plan = await openEditor();

		await fireEvent.keyDown(window, { key: "Escape" });

		expect(plan).toBeVisible();
	});

	it("lists a rebase file's history once, within the preview, and keeps the plan", async () => {
		const plan = await openRebaseDiff();
		host.seedResponse("file_history", { changes: [], more: false });
		const preview = screen.getByRole("region", { name: "Interactive rebase" });

		await fireEvent.click(
			within(preview).getByRole("button", { name: "File history" }),
		);

		expect(
			await screen.findAllByRole("region", { name: "File history" }),
		).toEqual([within(preview).getByRole("region", { name: "File history" })]);
		expect(plan).toBeInTheDocument();
	});

	it("puts the commit's details out of reach under the file's history", async () => {
		await openRebaseDiff();
		host.seedResponse("file_history", { changes: [], more: false });
		const preview = screen.getByRole("region", { name: "Interactive rebase" });

		await fireEvent.click(
			within(preview).getByRole("button", { name: "File history" }),
		);
		await within(preview).findByRole("region", { name: "File history" });

		expect(
			insideInert(screen.getByRole("button", { name: "Close commit detail" })),
		).toBe(true);
	});

	it("offers who last changed each line of a rebase file", async () => {
		await openRebaseDiff();

		const preview = screen.getByRole("region", { name: "Interactive rebase" });

		expect(
			within(preview).getByRole("button", {
				name: "Show who last changed each line",
			}),
		).toBeVisible();
	});

	it("offers the history of a rebase file's selected line", async () => {
		await openRebaseDiff();

		await selectChangedLine("second file content");

		const preview = screen.getByRole("region", { name: "Interactive rebase" });
		expect(
			within(preview).getByRole("button", { name: "Line history" }),
		).toBeVisible();
	});

	it("shows pending totals after reopening details for the same commit", async () => {
		const totals = host.holdNextReply("commit_stat");
		const plan = await openEditor();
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
