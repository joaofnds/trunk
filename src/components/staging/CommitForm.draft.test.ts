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
	SUMMARY,
	showCommitForm,
	write,
} from "../../__tests__/helpers/staging/commit-form.js";
import { CommitFormSession } from "../../lib/staging/commit-form-session.svelte.js";
import CommitForm from "./CommitForm.svelte";

describe(CommitForm, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = commitFormHost();
	});

	it("shows the session's draft", async () => {
		await showCommitForm({ session: drafted("wip draft", "wip body") });

		expect(formShown()).toEqual({
			tab: "Commit",
			summary: "wip draft",
			description: "wip body",
		});
	});

	it("keeps what is typed as the session's draft", async () => {
		const session = new CommitFormSession();
		await showCommitForm({ session });

		await write(SUMMARY, "wip draft");
		await write(DESCRIPTION, "wip body");

		expect(session.draft).toEqual({ subject: "wip draft", body: "wip body" });
	});

	describe("once the commit lands", () => {
		it("clears the draft", async () => {
			const session = drafted("fix: one", "why one");
			await showCommitForm({ session });

			await press("Commit");

			expect(session.draft).toEqual({ subject: "", body: "" });
			expect(formShown()).toEqual({
				tab: "Commit",
				summary: "",
				description: "",
			});
		});

		it("clears it from a form reopened while the commit ran", async () => {
			const commit = host.holdNextReply("create_commit");
			const session = drafted("fix: one");
			const first = await showCommitForm({ session });
			await press("Commit");
			first.unmount();
			await showCommitForm({ session });

			commit.release();
			await repliesShown();

			expect(formShown()).toEqual({
				tab: "Commit",
				summary: "",
				description: "",
			});
		});

		it("keeps the summary typed while the commit ran", async () => {
			const commit = host.holdNextReply("create_commit");
			await showCommitForm({ session: drafted("fix: one", "why one") });
			await press("Commit");
			await write(SUMMARY, "fix: two");

			commit.release();
			await repliesShown();

			expect(formShown()).toEqual({
				tab: "Commit",
				summary: "fix: two",
				description: "",
			});
		});
	});

	describe("when git refuses the commit", () => {
		const hookOutput = "lint-staged failed:\n  src/a.ts: missing semicolon";

		beforeEach(() => {
			host.refuses("create_commit", {
				code: "commit_error",
				message: hookOutput,
			});
		});

		it("shows git's whole output", async () => {
			await showCommitForm({ session: drafted("wip draft") });

			await press("Commit");

			expect(errorsShown()).toEqual([`Could not commit:\n${hookOutput}`]);
		});

		it("keeps the draft", async () => {
			const session = drafted("wip draft", "wip body");
			await showCommitForm({ session });

			await press("Commit");

			expect(session.draft).toEqual({ subject: "wip draft", body: "wip body" });
			expect(formShown()).toEqual({
				tab: "Commit",
				summary: "wip draft",
				description: "wip body",
			});
		});

		it("clears the failure once a retry succeeds", async () => {
			await showCommitForm({ session: drafted("fix: one") });
			await press("Commit");
			host.accepts("create_commit");

			await press("Commit");

			expect(errorsShown()).toEqual([]);
		});
	});
});
