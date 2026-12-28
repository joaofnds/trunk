import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { loseDelta } from "../../__tests__/helpers/lost-mac.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewSelection } from "../../__tests__/helpers/repo/repo-view-selection.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import type { CommandError } from "../../lib/command-replies.js";
import RepoView from "./RepoView.svelte";

const refusal: CommandError = {
	code: "git_error",
	message: "The object could not be read.",
};

let host: RepoViewSelection;

beforeEach(() => {
	host = RepoViewSelection.untilTestEnds();
});

describe(RepoView, () => {
	describe("a pressed commit that cannot be read", () => {
		it("returns the selection to the commit it was on and says why", async () => {
			await host.openOn("first");
			const second = await host.pressPending("second");

			await second.fails(refusal);

			expect(host.selection).toEqual({ row: "first", details: "first" });
			expect(errorsShown()).toEqual([
				`Could not load commit details: ${refusal.message}`,
			]);
		});

		it("selects no commit when none was selected before", async () => {
			await host.openRepository();
			const second = await host.pressPending("second");

			await second.fails(refusal);

			expect(host.selection).toEqual({ row: null, details: null });
		});

		it("says why when its files are what cannot be read", async () => {
			await host.openRepository();
			const files = host.holdNextReply("list_commit_files");
			await host.selectCommit("second");
			await files.entered;

			files.reject(refusal);
			await repliesShown();

			expect(host.selection).toEqual({ row: null, details: null });
			expect(errorsShown()).toEqual([
				`Could not load commit details: ${refusal.message}`,
			]);
		});

		it("is read again when it is pressed again", async () => {
			await host.openRepository();
			const second = await host.pressPending("second");
			await second.fails(refusal);

			await host.show("second");

			expect(host.selection).toEqual({ row: "second", details: "second" });
		});

		it("goes unsaid once another commit is on show", async () => {
			await host.openRepository();
			const first = await host.pressPending("first");
			await host.show("second");

			await first.fails(refusal);

			expect(host.selection).toEqual({ row: "second", details: "second" });
			expect(errorsShown()).toEqual([]);
		});

		it("leaves the open file to follow the next commit", async () => {
			await host.openRepository();
			await host.openFileOf("third");
			const second = await host.pressPending("second");
			await second.fails(refusal);

			await host.selectCommit("first");

			expect(await screen.findByText("first file content")).toBeVisible();
		});

		describe("because the connection to its machine ended", () => {
			const ended: CommandError = {
				code: "connection_ended",
				message: "The connection to delta ended before it answered.",
			};

			it("stays selected and opens once the machine answers", async () => {
				const { connections } = await host.openOn("first", {
					repoPath: "tailnet://delta/repo",
				});
				const second = await host.pressPending("second");
				loseDelta(connections, { reason: null });

				await second.fails(ended);

				expect(host.selection.row).toBe("second");
				expect(
					screen
						.getByText("Commit second opens once delta is connected.")
						.closest('[role="status"]'),
				).toBeVisible();
				expect(errorsShown()).toEqual([]);
			});

			it("is read again at once while the machine is still connected", async () => {
				await host.openOn("first", { repoPath: "tailnet://delta/repo" });
				const second = await host.pressPending("second");

				await second.fails(ended);

				expect(host.selection).toEqual({ row: "second", details: "second" });
				expect(errorsShown()).toEqual([]);
			});

			it("says why when the read made again ends too", async () => {
				await host.openOn("first", { repoPath: "tailnet://delta/repo" });
				const second = await host.pressPending("second");
				const again = await host.pending("second", () => second.fails(ended));

				await again.fails(ended);

				expect(host.selection.row).toBe("first");
				expect(errorsShown()).toEqual([ended.message]);
			});
		});
	});
});
