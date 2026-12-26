import { beforeEach, describe, expect, it } from "vitest";
import { aConflict, makeFile } from "../../__tests__/helpers/factories.js";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import { StagingHost } from "../../__tests__/helpers/staging/staging-host.js";
import {
	fileRow,
	pressOn,
} from "../../__tests__/helpers/staging/staging-panel.js";
import type { CommandError } from "../../lib/command-replies.js";
import type { CommandName } from "../../lib/invoke.js";
import {
	DISCARD,
	STAGING,
	UNSTAGING,
} from "../../lib/machines/unconfirmed-writes.svelte.js";
import StagingPanel from "./StagingPanel.svelte";

const ON_DELTA = "tailnet://delta/home/me/atlas";
const ENDED: CommandError = {
	code: "connection_ended",
	message: "The connection to delta ended before it answered.",
};

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
	host.holds({
		unstaged: [makeFile("README.md")],
		staged: [makeFile("src/a.ts")],
	});
});

describe(StagingPanel, () => {
	describe("when the connection that carried a change ended", () => {
		it("holds a file's stage as unconfirmed over its repository, with no toast", async () => {
			host.refuses("stage_file", ENDED);
			await host.open({ repoPath: ON_DELTA });

			await pressOn(fileRow("README.md"), "Stage file");

			expect(host.connections.unconfirmed.of(ON_DELTA)).toBe(STAGING);
			expect(toastsShown()).toEqual([]);
		});

		it("holds a file's unstage as unconfirmed under its own name", async () => {
			host.refuses("unstage_file", ENDED);
			await host.open({ repoPath: ON_DELTA });

			await pressOn(fileRow("src/a.ts"), "Unstage file");

			expect(host.connections.unconfirmed.of(ON_DELTA)).toBe(UNSTAGING);
			expect(toastsShown()).toEqual([]);
		});

		it.each<{ action: string; command: CommandName; write: unknown }>([
			{ action: "Stage all changes", command: "stage_all", write: STAGING },
			{ action: "Unstage all", command: "unstage_all", write: UNSTAGING },
			{ action: "Discard all changes", command: "discard_all", write: DISCARD },
		])(
			"holds what $action sends as unconfirmed under its own name",
			async ({ action, command, write }) => {
				host.dialog.confirms();
				host.refuses(command, ENDED);
				await host.open({ repoPath: ON_DELTA });

				await press(action);

				expect(host.connections.unconfirmed.of(ON_DELTA)).toBe(write);
				expect(toastsShown()).toEqual([]);
			},
		);
	});

	it("reports a resolution whose files could not be read first, since it sent nothing", async () => {
		host.holds({ conflicted: [aConflict("src/a.ts")] });
		host.refuses("prepare_mark_resolved", ENDED);
		await host.open({ repoPath: ON_DELTA });

		await press("Mark All Resolved");

		expect(errorsShown()).toEqual([ENDED.message]);
		expect(host.connections.unconfirmed.of(ON_DELTA)).toBeNull();
	});
});
