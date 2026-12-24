import { tick } from "svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import {
	commitFormHost,
	drafted,
	formShown,
	openTab,
	showCommitForm,
	submitButton,
} from "../../__tests__/helpers/commit-form.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { saveStash } from "../../lib/staging/stash-actions.js";
import CommitForm from "./CommitForm.svelte";

describe(CommitForm, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = commitFormHost();
	});

	it("stashes the staged changes under the draft's summary", async () => {
		await showCommitForm({ session: drafted("wip draft") });
		await openTab("Stash");

		await press("Stash");

		expect(host.sent("stash_save")).toEqual([
			{ path: "/repo", message: "wip draft" },
		]);
	});

	it("returns to Commit with only the description a stash leaves out", async () => {
		const session = drafted("wip draft", "wip body");
		await showCommitForm({ session });
		await openTab("Stash");

		await press("Stash");

		expect(session.draft).toEqual({ subject: "", body: "wip body" });
		expect(formShown()).toEqual({
			tab: "Commit",
			summary: "",
			description: "wip body",
		});
	});

	describe("while the repository is being stashed from elsewhere", () => {
		it("holds its own stash", async () => {
			const stash = host.holdNextReply("stash_save");
			await showCommitForm();
			await openTab("Stash");

			const elsewhere = saveStash("/repo", { message: "" });
			await tick();
			onTestFinished(async () => {
				stash.release(null);
				await elsewhere;
			});

			expect(submitButton()).toHaveAttribute("aria-busy", "true");
		});

		it("offers it again once that stash is saved", async () => {
			const stash = host.holdNextReply("stash_save");
			await showCommitForm();
			await openTab("Stash");
			void saveStash("/repo", { message: "" });

			stash.release(null);
			await repliesShown();

			expect(submitButton()).not.toHaveAttribute("aria-busy");
		});
	});
});
