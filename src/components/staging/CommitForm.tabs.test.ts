import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	commitFormHost,
	DESCRIPTION,
	drafted,
	formShown,
	headCommit,
	openTab,
	SUMMARY,
	showCommitForm,
	write,
} from "../../__tests__/helpers/staging/commit-form.js";
import CommitForm from "./CommitForm.svelte";

describe(CommitForm, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = commitFormHost();
	});

	describe("opening Amend", () => {
		it("shows HEAD's message in place of the draft", async () => {
			await showCommitForm({ session: drafted("wip draft", "wip body") });

			await openTab("Amend");

			expect(formShown()).toEqual({
				tab: "Amend",
				summary: "Prev subject",
				description: "Prev body",
			});
		});

		it("drops the error an empty summary left", async () => {
			await showCommitForm();
			await press("Commit");
			const before = screen.queryByText("Summary is required");

			await openTab("Amend");

			expect(before).not.toBeNull();
			expect(screen.queryByText("Summary is required")).toBeNull();
		});

		it("keeps a summary typed before HEAD's message arrives", async () => {
			const head = host.holdNextReply("get_head_commit_message");
			await showCommitForm();
			await openTab("Amend");
			await write(SUMMARY, "typed fast");

			head.release(headCommit());
			await repliesShown();

			expect(formShown()).toEqual({
				tab: "Amend",
				summary: "typed fast",
				description: "",
			});
		});

		it("keeps a description typed before HEAD's message arrives", async () => {
			const head = host.holdNextReply("get_head_commit_message");
			await showCommitForm();
			await openTab("Amend");
			await write(DESCRIPTION, "typed fast");

			head.release(headCommit());
			await repliesShown();

			expect(formShown()).toEqual({
				tab: "Amend",
				summary: "",
				description: "typed fast",
			});
		});
	});

	describe("leaving Amend", () => {
		it("shows no message when there was no draft", async () => {
			await showCommitForm();
			await openTab("Amend");

			await openTab("Commit");

			expect(formShown()).toEqual({
				tab: "Commit",
				summary: "",
				description: "",
			});
		});

		it("shows no message for a draft that was cleared", async () => {
			await showCommitForm();
			await write(SUMMARY, "wip draft");
			await write(SUMMARY, "");
			await openTab("Amend");

			await openTab("Commit");

			expect(formShown()).toEqual({
				tab: "Commit",
				summary: "",
				description: "",
			});
		});

		it("shows no stash name when there was no draft", async () => {
			await showCommitForm();
			await openTab("Amend");

			await openTab("Stash");

			expect(formShown()).toEqual({ tab: "Stash", summary: "" });
		});

		it("brings the draft back", async () => {
			await showCommitForm({ session: drafted("wip draft", "wip body") });
			await openTab("Amend");

			await openTab("Commit");

			expect(formShown()).toEqual({
				tab: "Commit",
				summary: "wip draft",
				description: "wip body",
			});
		});

		it.each([
			{ held: "a draft", subject: "wip draft", body: "wip body" },
			{ held: "an empty draft", subject: "", body: "" },
		])("keeps the amend's edits out of $held", async ({ subject, body }) => {
			const session = drafted(subject, body);
			await showCommitForm({ session });
			await openTab("Amend");
			await write(SUMMARY, "amend subject");
			await write(DESCRIPTION, "amend body");

			await openTab("Commit");

			expect(session.draft).toEqual({ subject, body });
			expect(formShown()).toEqual({
				tab: "Commit",
				summary: subject,
				description: body,
			});
		});

		it("brings the amend's edits back on return", async () => {
			await showCommitForm();
			await openTab("Amend");
			await write(SUMMARY, "edited subject");
			await openTab("Commit");

			await openTab("Amend");

			expect(formShown()).toEqual({
				tab: "Amend",
				summary: "edited subject",
				description: "Prev body",
			});
			expect(host.count("get_head_commit_message")).toBe(1);
		});
	});

	describe("opening Stash", () => {
		it("names the stash after the draft and offers no description", async () => {
			await showCommitForm({ session: drafted("wip draft", "wip body") });

			await openTab("Stash");

			expect(formShown()).toEqual({ tab: "Stash", summary: "wip draft" });
		});

		it("keeps the draft for the return to Commit", async () => {
			await showCommitForm({ session: drafted("wip draft", "wip body") });
			await openTab("Stash");

			await openTab("Commit");

			expect(formShown()).toEqual({
				tab: "Commit",
				summary: "wip draft",
				description: "wip body",
			});
		});
	});
});
