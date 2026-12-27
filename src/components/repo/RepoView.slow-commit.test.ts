import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	recordStatuses,
	statusesShown,
} from "../../__tests__/helpers/repo/recorded-statuses.js";
import {
	closeDetails,
	pressKey,
	RepoViewSelection,
} from "../../__tests__/helpers/repo/repo-view-selection.js";
import { listed } from "../../__tests__/helpers/repo-view-host.js";
import type { CommandError } from "../../lib/command-replies.js";
import { COMMIT_READ_MOMENT_MS } from "../../lib/repo/commit-selection.svelte.js";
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
	describe("a pressed commit that loads for longer than a moment", () => {
		it("is named as loading in place of the details on show", async () => {
			await host.openOn("first");
			await host.pressPending("second");

			await host.passes(COMMIT_READ_MOMENT_MS);

			expect(statusesShown()).toEqual(["Loading commit second…"]);
			expect(host.selection.details).toBeNull();
		});

		it("is the only thing said with no commit selected before", async () => {
			await host.openRepository();
			const said = recordStatuses();
			await host.pressPending("second");

			await host.passes(COMMIT_READ_MOMENT_MS);

			expect(statusesShown()).toEqual(["Loading commit second…"]);
			expect(said).toEqual(["Loading commit second…"]);
		});

		it("shows its details once they arrive, with nothing said between", async () => {
			await host.openOn("first");
			const second = await host.pressPending("second");
			await host.passes(COMMIT_READ_MOMENT_MS);
			const said = recordStatuses();

			await second.arrives();

			expect(host.selection.details).toBe("second");
			expect(statusesShown()).toEqual([]);
			expect(said).toEqual([]);
		});

		it("gives its place to the commit pressed next", async () => {
			await host.openRepository();
			await host.pressPending("second");
			await host.passes(COMMIT_READ_MOMENT_MS);

			await host.pressPending("third");

			expect(statusesShown()).toEqual(["Loading commit third…"]);
		});

		it("is where the next step starts", async () => {
			await host.openRepository();
			await host.pressPending("second");
			await host.passes(COMMIT_READ_MOMENT_MS);

			await host.stepPending("third", "j");

			expect(host.selection.row).toBe("third");
		});

		it("is the one whose place in the history is counted", async () => {
			await host.openOn("first");
			await host.pressPending("second");

			await host.passes(COMMIT_READ_MOMENT_MS);

			expect(screen.getByText(/^2 \/ \d+$/)).toBeVisible();
		});

		it("leaves no commit selected once closed", async () => {
			await host.openOn("first");
			await host.pressPending("second");
			await host.passes(COMMIT_READ_MOMENT_MS);

			await closeDetails();

			expect(statusesShown()).toEqual([]);
			expect(host.selection).toEqual({ row: null, details: null });
		});

		describe("over an open file of the commit on show", () => {
			beforeEach(async () => {
				await host.openRepository();
				await host.openFileOf("first");
			});

			it("says the diff is loading in place of the file", async () => {
				await host.stepPending("second");

				await host.passes(COMMIT_READ_MOMENT_MS);

				expect(screen.getByText("Loading diff…")).toBeVisible();
				expect(
					screen.queryByText("first file content"),
				).not.toBeInTheDocument();
			});

			it("says so in place of the sign that a commit changed nothing", async () => {
				host.seedCommit("second");
				host.seedResponse("list_commit_files", []);
				await pressKey("j");
				await screen.findByText("This commit has no changes");
				await host.stepPending("third");

				await host.passes(COMMIT_READ_MOMENT_MS);

				expect(screen.getByText("Loading diff…")).toBeVisible();
			});

			it("leaves the file of a comparison made since", async () => {
				await host.pressPending("third");
				await host.compareCommit({ baseOid: "third", targetOid: "fourth" }, [
					listed("comparison"),
				]);
				await host.openComparisonFile("comparison", "compared content");

				await host.passes(COMMIT_READ_MOMENT_MS);

				expect(screen.getByText("compared content")).toBeVisible();
			});

			it("shows the file again once the read is refused", async () => {
				const second = await host.stepPending("second");
				await host.passes(COMMIT_READ_MOMENT_MS);

				await second.fails(refusal);

				expect(screen.getByText("first file content")).toBeVisible();
				expect(screen.queryByText("Loading diff…")).not.toBeInTheDocument();
			});
		});

		describe("once its read is refused", () => {
			it("shows the details of the commit the selection returns to", async () => {
				await host.openOn("first");
				const second = await host.pressPending("second");
				await host.passes(COMMIT_READ_MOMENT_MS);

				await second.fails(refusal);

				expect(host.selection).toEqual({ row: "first", details: "first" });
				expect(statusesShown()).toEqual([]);
			});

			it("gives the next press its own moment", async () => {
				await host.openRepository();
				const second = await host.pressPending("second");
				await host.passes(COMMIT_READ_MOMENT_MS);
				await second.fails(refusal);
				await host.pressPending("second");

				await host.passes(COMMIT_READ_MOMENT_MS - 1);

				expect(statusesShown()).toEqual([]);
			});
		});
	});

	describe("a pressed commit that loads within a moment", () => {
		it("leaves the details on show meanwhile", async () => {
			await host.openOn("first");
			await host.pressPending("second");

			await host.passes(COMMIT_READ_MOMENT_MS - 1);

			expect(statusesShown()).toEqual([]);
			expect(host.selection.details).toBe("first");
		});

		it("leaves the file on show meanwhile", async () => {
			await host.openRepository();
			await host.openFileOf("first");
			await host.stepPending("second");

			await host.passes(COMMIT_READ_MOMENT_MS - 1);

			expect(screen.getByText("first file content")).toBeVisible();
		});

		it("gives the next press its own moment", async () => {
			await host.openRepository();
			const second = await host.pressPending("second");
			await host.passes(COMMIT_READ_MOMENT_MS / 2);
			await second.arrives();
			await host.pressPending("third");

			await host.passes(COMMIT_READ_MOMENT_MS - 1);

			expect(statusesShown()).toEqual([]);
		});
	});
});
