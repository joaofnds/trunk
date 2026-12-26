import { fireEvent } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	commitFormHost,
	drafted,
	formShown,
	openTab,
	showCommitForm,
	summaryField,
} from "../../__tests__/helpers/staging/commit-form.js";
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

	describe("holding the draft's summary focused", () => {
		it("lasts while the field has the focus", async () => {
			const session = drafted(DRAFT);
			await showCommitForm({ session });

			await fireEvent.focus(summaryField());
			const focused = session.draftSummaryFocused;
			await fireEvent.blur(summaryField());

			expect([focused, session.draftSummaryFocused]).toEqual([true, false]);
		});

		it("ends when the form goes away", async () => {
			const session = drafted(DRAFT);
			const { unmount } = await showCommitForm({ session });
			await fireEvent.focus(summaryField());

			unmount();

			expect(session.draftSummaryFocused).toBe(false);
		});

		it("counts a stash's name, since typing there edits the draft", async () => {
			const session = drafted(DRAFT);
			await showCommitForm({ session });
			await openTab("Stash");

			await fireEvent.focus(summaryField());

			expect(session.draftSummaryFocused).toBe(true);
		});

		it("does not count an amend's summary", async () => {
			const session = drafted(DRAFT);
			await showCommitForm({ session });
			await openTab("Amend");

			await fireEvent.focus(summaryField());

			expect(session.draftSummaryFocused).toBe(false);
		});

		it("starts once an amend returns the focused field to the draft", async () => {
			const amend = host.holdNextReply("amend_commit");
			const session = drafted(DRAFT);
			await showCommitForm({ session });
			await openTab("Amend");
			await fireEvent.focus(summaryField());
			await press("Amend");

			amend.release();
			await repliesShown();

			expect(session.draftSummaryFocused).toBe(true);
		});
	});
});
