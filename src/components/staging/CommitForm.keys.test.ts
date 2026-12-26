import { beforeEach, describe, expect, it } from "vitest";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { runOnPlatform } from "../../__tests__/helpers/run-on-platform.js";
import {
	commitFormHost,
	DESCRIPTION,
	drafted,
	pressEnterIn,
	SUMMARY,
	showCommitForm,
} from "../../__tests__/helpers/staging/commit-form.js";
import CommitForm from "./CommitForm.svelte";

describe(CommitForm, () => {
	describe("Enter in the message", () => {
		let host: RepositoryReadHost;

		beforeEach(() => {
			host = commitFormHost();
		});

		it.each([SUMMARY, DESCRIPTION])(
			"commits with Cmd from %s",
			async (field) => {
				await showCommitForm({ session: drafted("ship it") });

				await pressEnterIn(field, { metaKey: true });

				expect(host.sent("create_commit")).toEqual([
					{ path: "/repo", subject: "ship it", body: null },
				]);
			},
		);

		it("commits with Ctrl off macOS", async () => {
			runOnPlatform("Win32");
			await showCommitForm({ session: drafted("ship it") });

			await pressEnterIn(SUMMARY, { ctrlKey: true });

			expect(host.count("create_commit")).toBe(1);
		});

		it("commits once when pressed again while the commit runs", async () => {
			host.holdNextReply("create_commit");
			await showCommitForm({ session: drafted("ship it") });
			await pressEnterIn(SUMMARY, { metaKey: true });

			await pressEnterIn(SUMMARY, { metaKey: true });

			expect(host.count("create_commit")).toBe(1);
		});

		it("types no new line while held with Cmd", async () => {
			await showCommitForm();

			const typed = await pressEnterIn(DESCRIPTION, {
				metaKey: true,
				repeat: true,
			});

			expect(typed).toBe(false);
		});

		it("types a new line on its own", async () => {
			await showCommitForm({ session: drafted("ship it") });

			const typed = await pressEnterIn(DESCRIPTION);

			expect(typed).toBe(true);
			expect(host.count("create_commit")).toBe(0);
		});
	});
});
