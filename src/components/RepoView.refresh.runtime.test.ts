import { fireEvent, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { makeFile } from "../__tests__/helpers/factories.js";
import { repliesShown } from "../__tests__/helpers/replies-shown.js";
import { RepoViewFiles } from "../__tests__/helpers/repo-view-files.js";
import {
	loadedFile,
	selectChangedLine,
} from "../__tests__/helpers/repo-view-host.js";
import { REPO_CHANGE_DELAY_MS } from "../lib/coalesced-task.js";

let host: RepoViewFiles;

beforeEach(() => {
	host = new RepoViewFiles();
	host.install();
});

afterEach(() => host.dispose());

describe("RepoView repository refresh", () => {
	it("reads the review list, active review, snapshots, threads and commits together on mount and panel refresh", async () => {
		const { scheduler } = await host.openRepository({ reviewActive: true });
		await screen.findByRole("region", { name: "Review threads" });

		await repliesShown();
		scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
		await repliesShown();

		expect(host.count("list_reviews")).toBe(2);
		expect(host.count("get_active_review")).toBe(2);
		expect(host.count("get_review_snapshots")).toBe(2);
		expect(host.count("list_threads")).toBe(2);
		expect(host.count("list_session_commits")).toBe(2);
	});

	it("serializes a newer repository load behind the active dirty count read", async () => {
		const initial = host.holdNextReply("get_dirty_counts");
		const next = host.holdNextReply("get_dirty_counts");
		const { rerender, scheduler } = await host.openRepository();
		expect(await initial.entered).toMatchObject({ path: "/repo" });

		await rerender({ repoPath: "/other" });
		await repliesShown();
		expect(host.count("get_dirty_counts")).toBe(1);
		initial.release({ staged: 0, unstaged: 0, conflicted: 0 });
		await repliesShown();
		scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

		expect(await next.entered).toMatchObject({ path: "/other" });
		next.release({ staged: 1, unstaged: 0, conflicted: 0 });
		expect(await screen.findByText(/\/\/ WIP/)).toBeVisible();
	});

	const file = loadedFile("notes", "initial content");

	it("leaves the open diff alone when another file is written", async () => {
		const { scheduler } = await host.openUnstagedFile(file);
		const reads = host.count("diff_unstaged");
		const statusReads = host.count("get_status");

		await host.reportWrite("other.txt", scheduler);

		expect(host.count("get_status")).toBeGreaterThan(statusReads);
		expect(host.count("diff_unstaged")).toBe(reads);
		expect(screen.getByText("initial content")).toBeVisible();
	});

	it.each([file.path, ".git/index"])(
		"refreshes the open diff when %s is written",
		async (path) => {
			const { scheduler } = await host.openUnstagedFile(file);
			host.seedResponse("diff_unstaged", [
				loadedFile("notes", "updated content"),
			]);

			await host.reportWrite(path, scheduler);

			expect(screen.getByText("updated content")).toBeVisible();
		},
	);

	it("follows the open staged file when a terminal unstages it", async () => {
		host.seedStatus({ staged: [makeFile(file.path)] });
		host.seedResponse("diff_staged", [loadedFile("notes", "staged version")]);
		const { scheduler } = await host.openRepository();
		await fireEvent.click(await screen.findByText(file.path));
		await screen.findByText("staged version");
		host.seedStatus({ unstaged: [makeFile(file.path)] });
		host.seedResponse("diff_unstaged", [file]);

		await host.reportWrite(".git/index", scheduler);

		expect(await screen.findByText("initial content")).toBeVisible();
		expect(screen.getByRole("button", { name: "Stage File" })).toBeVisible();
		expect(screen.queryByRole("button", { name: "Unstage File" })).toBeNull();
	});

	describe("when the index changes under a line selection", () => {
		it("keeps the selection if the open diff is unchanged", async () => {
			const { scheduler } = await host.openUnstagedFile(file);
			await selectChangedLine("initial content");
			expect(
				screen.getByRole("button", { name: /^Stage Lines/ }),
			).toBeVisible();
			const reload = host.holdNextReply("diff_unstaged");

			await host.reportWrite(".git/index", scheduler);
			expect(await reload.entered).toMatchObject({ filePath: file.path });
			reload.release([loadedFile("notes", "initial content")]);
			await repliesShown();

			expect(
				screen.getByRole("button", { name: /^Stage Lines/ }),
			).toBeVisible();
		});

		it("keeps the selection if a file opened from the finder is unchanged", async () => {
			host.seedResponse("get_active_review", "r1");
			const { scheduler } = await host.openRepository({ reviewActive: true });
			await host.pickTrackedFile(file);
			await selectChangedLine("initial content");
			expect(
				screen.getByRole("button", { name: "Comment on 1 line" }),
			).toBeVisible();
			const reload = host.holdNextReply("open_current_file");

			await host.reportWrite(".git/index", scheduler);
			await reload.entered;
			reload.release([loadedFile("notes", "initial content")]);
			await repliesShown();

			expect(
				screen.getByRole("button", { name: "Comment on 1 line" }),
			).toBeVisible();
		});

		it("drops the selection when the open file's diff changes", async () => {
			const { scheduler } = await host.openUnstagedFile(file);
			await selectChangedLine("initial content");
			expect(
				screen.getByRole("button", { name: /^Stage Lines/ }),
			).toBeVisible();
			host.seedResponse("diff_unstaged", [
				loadedFile("notes", "updated content"),
			]);

			await host.reportWrite(".git/index", scheduler);

			expect(screen.getByText("updated content")).toBeVisible();
			expect(screen.queryByRole("button", { name: /^Stage Lines/ })).toBeNull();
		});
	});
});
