import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { press } from "../../__tests__/helpers/press-button.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	commitFormHost,
	drafted,
	formShown,
	openTab,
	SUMMARY,
	showCommitForm,
	write,
} from "../../__tests__/helpers/staging/commit-form.js";
import type { CommandError } from "../../lib/command-replies.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import { AMEND, COMMIT } from "../../lib/machines/unconfirmed-writes.svelte.js";
import { CommitFormSession } from "../../lib/staging/commit-form-session.svelte.js";
import CommitForm from "./CommitForm.svelte";

describe(CommitForm, () => {
	describe("when the connection to the repository's machine ends", () => {
		const ON_DELTA = "tailnet://delta/home/me/atlas";
		const ended: CommandError = {
			code: "connection_ended",
			message: "The connection to delta ended before it answered.",
		};
		let host: RepositoryReadHost;
		let connections: MachineConnections;

		beforeEach(() => {
			host = commitFormHost();
			host.refuses("create_commit", ended);
			host.refuses("amend_commit", ended);
			connections = new MachineConnections(
				new FakeScheduler(),
				() => new Promise(() => {}),
			);
		});

		function showOnDelta(session = new CommitFormSession()) {
			return showCommitForm(
				{ repoPath: ON_DELTA, session },
				new Map([[MACHINE_CONNECTIONS, connections]]),
			);
		}

		it("holds the commit as unconfirmed over its repository", async () => {
			await showOnDelta(drafted("wip draft"));

			await press("Commit");

			expect(connections.unconfirmed.of(ON_DELTA)).toBe(COMMIT);
			expect(errorsShown()).toEqual([]);
		});

		it("keeps the message of the unconfirmed commit", async () => {
			await showOnDelta(drafted("wip draft"));

			await press("Commit");

			expect(formShown()).toEqual({
				tab: "Commit",
				summary: "wip draft",
				description: "",
			});
		});

		it("holds an amend as unconfirmed under its own name", async () => {
			await showOnDelta();
			await openTab("Amend");

			await press("Amend");

			expect(connections.unconfirmed.of(ON_DELTA)).toBe(AMEND);
			expect(errorsShown()).toEqual([]);
		});

		it("reports an amend whose commit could not be read first, since it sent nothing", async () => {
			host.refuses("get_head_commit_message", ended);
			await showOnDelta();
			await openTab("Amend");
			await write(SUMMARY, "Reworded");

			await press("Amend");

			expect(errorsShown()).toEqual([ended.message]);
			expect(connections.unconfirmed.of(ON_DELTA)).toBeNull();
			expect(host.count("amend_commit")).toBe(0);
		});
	});
});
