import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	commitFormHost,
	drafted,
	openTab,
	SUMMARY,
	showCommitForm,
} from "../../__tests__/helpers/staging/commit-form.js";
import CommitForm from "./CommitForm.svelte";

describe(CommitForm, () => {
	it("reads out that an empty summary is what stopped the commit", async () => {
		commitFormHost();
		await showCommitForm();

		await press("Commit");

		expect(screen.getByRole("alert")).toHaveTextContent("Summary is required");
		const summary = screen.getByRole("textbox", { name: SUMMARY });
		expect(summary).toBeInvalid();
		expect(summary).toHaveAccessibleDescription("Summary is required");
	});

	describe("with nothing staged", () => {
		let host: RepositoryReadHost;

		beforeEach(() => {
			host = commitFormHost();
		});

		it("says so in place of committing", async () => {
			await showCommitForm({ stagedCount: 0, session: drafted("a subject") });

			await press("Commit");

			expect(screen.getByRole("alert")).toHaveTextContent("No files staged");
			expect(screen.getByRole("textbox", { name: SUMMARY })).toBeValid();
			expect(host.count("create_commit")).toBe(0);
		});

		it("tells the reader to stage first in place of stashing", async () => {
			await showCommitForm({ stagedCount: 0 });
			await openTab("Stash");

			await press("Stash");

			expect(
				screen.getByText("Nothing to stash. Stage changes first."),
			).toBeInTheDocument();
			expect(host.count("stash_save")).toBe(0);
		});

		describe("after the warning", () => {
			const warning = "Nothing to stash. Stage changes first.";

			async function showWarning() {
				const form = await showCommitForm({ stagedCount: 0 });
				await openTab("Stash");
				await press("Stash");
				expect(screen.getByText(warning)).toBeInTheDocument();
				return form;
			}

			it("drops it once a file is staged", async () => {
				const { rerender } = await showWarning();

				await rerender({ stagedCount: 1 });

				expect(screen.queryByText(warning)).not.toBeInTheDocument();
			});

			it("drops it when the tab changes", async () => {
				await showWarning();

				await openTab("Commit");

				expect(screen.queryByText(warning)).not.toBeInTheDocument();
			});
		});
	});
});
