import { fireEvent } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	commitFormHost,
	DESCRIPTION,
	drafted,
	formShown,
	headCommit,
	openTab,
	pressEnterIn,
	SUMMARY,
	showCommitForm,
	submitButton,
	write,
} from "../../__tests__/helpers/staging/commit-form.js";
import type { CommandError } from "../../lib/command-replies.js";
import { CommitFormSession } from "../../lib/staging/commit-form-session.svelte.js";
import CommitForm from "./CommitForm.svelte";

describe(CommitForm, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = commitFormHost();
		host.seedResponse(
			"get_head_commit_message",
			headCommit({ message: "Prev subject\n" }),
		);
	});

	function pullLands(subject = "Pulled subject", oid = "head-2") {
		host.seedResponse(
			"get_head_commit_message",
			headCommit({ oid, message: `${subject}\n` }),
		);
	}

	describe("amending", () => {
		it("keeps HEAD's own message when it was not edited", async () => {
			await showCommitForm();
			await openTab("Amend");

			await press("Amend");

			expect(host.sent("amend_commit")).toEqual([
				{ path: "/repo", message: null, expectedHeadOid: "head-1" },
			]);
		});

		it("keeps HEAD's own message when an edit was typed back out", async () => {
			await showCommitForm();
			await openTab("Amend");
			await write(SUMMARY, "Prev subject, reworded");
			await write(SUMMARY, "Prev subject");

			await press("Amend");

			expect(host.sent("amend_commit")).toEqual([
				{ path: "/repo", message: null, expectedHeadOid: "head-1" },
			]);
		});

		it("sends the description added under HEAD's subject", async () => {
			await showCommitForm();
			await openTab("Amend");
			await write(DESCRIPTION, "  Why it changed.  ");

			await press("Amend");

			expect(host.sent("amend_commit")).toEqual([
				{
					path: "/repo",
					message: { subject: "Prev subject", body: "Why it changed." },
					expectedHeadOid: "head-1",
				},
			]);
		});

		it("shows the lines right under HEAD's subject as its description", async () => {
			host.seedResponse(
				"get_head_commit_message",
				headCommit({ message: "Fix the parser\n- one\n- two\n" }),
			);
			await showCommitForm();

			await openTab("Amend");

			expect(formShown()).toEqual({
				tab: "Amend",
				summary: "Fix the parser",
				description: "- one\n- two",
			});
		});

		it("says why when HEAD's message cannot be read", async () => {
			host.refuses("get_head_commit_message", {
				code: "io_error",
				message: "disk not ready",
			});
			await showCommitForm();

			await openTab("Amend");

			expect(errorsShown()).toEqual(["disk not ready"]);
		});

		it("returns to the commit draft", async () => {
			const session = drafted("wip draft", "wip body");
			await showCommitForm({ session });
			await openTab("Amend");

			await press("Amend");

			expect(session.draft).toEqual({ subject: "wip draft", body: "wip body" });
			expect(formShown()).toEqual({
				tab: "Commit",
				summary: "wip draft",
				description: "wip body",
			});
		});

		it("shows git's whole output and keeps the edits when git refuses", async () => {
			const message = "lint-staged failed:\n  src/a.ts: missing semicolon";
			host.refuses("amend_commit", { code: "commit_error", message });
			await showCommitForm();
			await openTab("Amend");
			await write(SUMMARY, "fixed subject");

			await press("Amend");

			expect(errorsShown()).toEqual([message]);
			expect(formShown()).toEqual({
				tab: "Amend",
				summary: "fixed subject",
				description: "",
			});
		});
	});

	describe("when a pull lands before the amend", () => {
		it("aims at the commit whose message was shown", async () => {
			await showCommitForm();
			await openTab("Amend");
			pullLands();

			await press("Amend");

			expect(host.sent("amend_commit")).toEqual([
				{ path: "/repo", message: null, expectedHeadOid: "head-1" },
			]);
		});

		it("shows the pulled message on return to an unedited amend", async () => {
			await showCommitForm();
			await openTab("Amend");
			await openTab("Commit");
			pullLands();
			await openTab("Amend");
			const { summary } = formShown();

			await press("Amend");

			expect(summary).toBe("Pulled subject");
			expect(host.sent("amend_commit")).toEqual([
				{ path: "/repo", message: null, expectedHeadOid: "head-2" },
			]);
		});

		it("keeps edits aimed at the commit they were written for", async () => {
			await showCommitForm();
			await openTab("Amend");
			await write(SUMMARY, "fixed subject");
			await openTab("Commit");
			pullLands();
			await openTab("Amend");

			await press("Amend");

			expect(host.sent("amend_commit")).toEqual([
				{
					path: "/repo",
					message: { subject: "fixed subject", body: null },
					expectedHeadOid: "head-1",
				},
			]);
		});
	});

	describe("when the form closes and reopens", () => {
		it("shows the message HEAD has by then for an unedited amend", async () => {
			const session = new CommitFormSession();
			const first = await showCommitForm({ session });
			await openTab("Amend");
			first.unmount();
			pullLands();
			await showCommitForm({ session });
			const { summary } = formShown();

			await press("Amend");

			expect(summary).toBe("Pulled subject");
			expect(host.sent("amend_commit")).toEqual([
				{ path: "/repo", message: null, expectedHeadOid: "head-2" },
			]);
		});

		it("keeps edits aimed at the commit they were written for", async () => {
			const session = new CommitFormSession();
			const first = await showCommitForm({ session });
			await openTab("Amend");
			await write(SUMMARY, "fixed subject");
			first.unmount();
			pullLands();
			await showCommitForm({ session });

			await press("Amend");

			expect(host.sent("amend_commit")).toEqual([
				{
					path: "/repo",
					message: { subject: "fixed subject", body: null },
					expectedHeadOid: "head-1",
				},
			]);
		});

		it("shows the amend still running", async () => {
			host.holdNextReply("amend_commit");
			const session = new CommitFormSession();
			const first = await showCommitForm({ session });
			await openTab("Amend");
			await press("Amend");
			first.unmount();

			await showCommitForm({ session });

			expect(submitButton()).toHaveTextContent("Amend");
			expect(submitButton()).toHaveAttribute("aria-busy", "true");
			expect(submitButton()).toBeEnabled();
		});

		it("returns to Commit once the running amend lands", async () => {
			const amend = host.holdNextReply("amend_commit");
			const session = new CommitFormSession();
			const first = await showCommitForm({ session });
			await openTab("Amend");
			await press("Amend");
			first.unmount();
			await showCommitForm({ session });

			amend.release();
			await repliesShown();

			expect(submitButton()).toHaveTextContent("Commit");
			expect(submitButton()).not.toHaveAttribute("aria-busy");
		});
	});

	describe("when the amend is refused because HEAD moved", () => {
		const stale: CommandError = {
			code: "amend_stale",
			message:
				"HEAD is no longer the commit this amend was opened on, so nothing was amended",
		};

		beforeEach(async () => {
			host.refusesNext("amend_commit", stale);
			await showCommitForm();
			await openTab("Amend");
		});

		it("shows the new commit's message in an unedited amend", async () => {
			pullLands();

			await press("Amend");

			expect(formShown()).toEqual({
				tab: "Amend",
				summary: "Pulled subject",
				description: "",
			});
			expect(errorsShown()).toEqual([
				`${stale.message}. HEAD is now "Pulled subject". The form now shows its message.`,
			]);
		});

		it("names the commit an edited amend would now replace", async () => {
			await write(SUMMARY, "fixed subject");
			pullLands();

			await press("Amend");

			expect(formShown()).toEqual({
				tab: "Amend",
				summary: "fixed subject",
				description: "",
			});
			expect(errorsShown()).toEqual([
				`${stale.message}. HEAD is now "Pulled subject". Amend again to amend it with this message.`,
			]);
		});

		it("aims the next edited amend at the commit the error named", async () => {
			await write(SUMMARY, "fixed subject");
			pullLands();
			await press("Amend");
			pullLands("Pulled again", "head-3");

			await press("Amend");

			expect(host.sent("amend_commit").at(-1)).toEqual({
				path: "/repo",
				message: { subject: "fixed subject", body: null },
				expectedHeadOid: "head-2",
			});
		});

		it("leaves the new commit alone while Cmd+Enter stays held", async () => {
			pullLands();
			await pressEnterIn(SUMMARY, { metaKey: true });

			await pressEnterIn(SUMMARY, { metaKey: true, repeat: true });

			expect(host.count("amend_commit")).toBe(1);
		});

		it("leaves the new commit alone on the second click of a double click", async () => {
			pullLands();
			await press("Amend");

			await fireEvent.click(submitButton(), { detail: 2 });

			expect(host.count("amend_commit")).toBe(1);
		});
	});
});
