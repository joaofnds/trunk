import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	commitFormHost,
	formShown,
	openTab,
	SUMMARY,
	showCommitForm,
	submitButton,
	write,
} from "../../__tests__/helpers/staging/commit-form.js";
import CommitForm from "./CommitForm.svelte";

function counter() {
	const shown = screen.queryByTestId("subject-counter");
	return shown && { text: shown.textContent, over: shown.dataset.over };
}

describe(CommitForm, () => {
	beforeEach(() => {
		commitFormHost();
	});

	it("opens on an empty commit message", async () => {
		await showCommitForm();

		expect(formShown()).toEqual({
			tab: "Commit",
			summary: "",
			description: "",
		});
	});

	it("offers to commit, amend and stash", async () => {
		await showCommitForm();

		const tabs = screen
			.getAllByRole("tab")
			.map((tab) => tab.textContent?.trim());

		expect(tabs).toEqual(["Commit", "Amend", "Stash"]);
	});

	it("draws the submit as the large primary action across the form", async () => {
		await showCommitForm();

		expect(submitButton()).toHaveClass("bg-accent", "h-control-lg");
		expect(submitButton().parentElement).toHaveClass("grid");
	});

	it("leaves the staged count out unless asked for it", async () => {
		await showCommitForm();

		expect(screen.queryByText(/staged/i)).not.toBeInTheDocument();
	});

	describe("the summary's length", () => {
		it.each([
			{ length: 59, shown: null },
			{ length: 60, shown: { text: "60/72", over: "false" } },
			{ length: 72, shown: { text: "72/72", over: "false" } },
			{ length: 73, shown: { text: "73/72", over: "true" } },
		])("reads $shown.text at $length characters", async ({ length, shown }) => {
			await showCommitForm();

			await write(SUMMARY, "a".repeat(length));

			expect(counter()).toEqual(shown);
		});

		it("counts the amend's summary while amending", async () => {
			await showCommitForm();
			await openTab("Amend");

			await write(SUMMARY, "a".repeat(73));

			expect(counter()).toEqual({ text: "73/72", over: "true" });
		});
	});
});
