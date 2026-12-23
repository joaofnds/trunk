import { fireEvent } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	commitFormHost,
	drafted,
	formShown,
	openTab,
	showCommitForm,
	summaryField,
} from "../../__tests__/helpers/commit-form.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import CommitForm from "./CommitForm.svelte";

describe(CommitForm, () => {
	const DRAFT = "fix: draft";
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = commitFormHost();
	});

	describe("focusing the draft's summary", () => {
		it("puts the caret after the draft", async () => {
			const { component } = await showCommitForm({ session: drafted(DRAFT) });
			summaryField().setSelectionRange(0, 0);

			await component.focusDraftSummary();

			expect(summaryField()).toHaveFocus();
			expect(summaryField().selectionStart).toBe(DRAFT.length);
			expect(summaryField().selectionEnd).toBe(DRAFT.length);
		});

		it.each(["Amend", "Stash"])("returns from %s to Commit", async (tab) => {
			const { component } = await showCommitForm({ session: drafted(DRAFT) });
			await openTab(tab);

			await component.focusDraftSummary();

			expect(formShown()).toEqual({
				tab: "Commit",
				summary: DRAFT,
				description: "",
			});
			expect(summaryField()).toHaveFocus();
		});

		it("stays on Amend while the amend runs", async () => {
			host.holdNextReply("amend_commit");
			const { component } = await showCommitForm({ session: drafted(DRAFT) });
			await openTab("Amend");
			await press("Amend");

			await component.focusDraftSummary();

			expect(formShown()).toMatchObject({ tab: "Amend" });
		});
	});

	describe("reporting whether the draft's summary has the focus", () => {
		let reported: boolean[];

		beforeEach(() => {
			reported = [];
		});

		function showReporting() {
			return showCommitForm({
				session: drafted(DRAFT),
				ondraftsummaryfocuschange: (focused) => reported.push(focused),
			});
		}

		it("says when the field takes and loses it", async () => {
			await showReporting();

			await fireEvent.focus(summaryField());
			await fireEvent.blur(summaryField());

			expect(reported).toEqual([true, false]);
		});

		it("says it is lost when the form goes away", async () => {
			const { unmount } = await showReporting();
			await fireEvent.focus(summaryField());

			unmount();

			expect(reported).toEqual([true, false]);
		});

		it("counts a stash's name, since typing there edits the draft", async () => {
			await showReporting();
			await openTab("Stash");

			await fireEvent.focus(summaryField());

			expect(reported).toEqual([true]);
		});

		it("says nothing while the field holds an amend's summary", async () => {
			await showReporting();
			await openTab("Amend");

			await fireEvent.focus(summaryField());

			expect(reported).toEqual([]);
		});

		it("says it has it once an amend returns the focused field to the draft", async () => {
			const amend = host.holdNextReply("amend_commit");
			await showReporting();
			await openTab("Amend");
			await fireEvent.focus(summaryField());
			await press("Amend");

			amend.release(null);
			await repliesShown();

			expect(reported).toEqual([true]);
		});
	});
});
