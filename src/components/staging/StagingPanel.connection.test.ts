import { beforeEach, describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import {
	aConflict,
	StagingHost,
} from "../../__tests__/helpers/staging-host.js";
import { fileRow, pressOn } from "../../__tests__/helpers/staging-panel.js";
import type { CommandName, TrunkError } from "../../lib/invoke.js";
import {
	DISCARD,
	STAGING,
	UNSTAGING,
} from "../../lib/machines/machine-connections.svelte.js";
import StagingPanel from "./StagingPanel.svelte";

const ON_DELTA = "tailnet://delta/home/me/atlas";
const ENDED: TrunkError = {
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

			expect(host.connections.unconfirmedWrite(ON_DELTA)).toBe(STAGING);
			expect(toastsShown()).toEqual([]);
		});

		it("holds a file's unstage as unconfirmed under its own name", async () => {
			host.refuses("unstage_file", ENDED);
			await host.open({ repoPath: ON_DELTA });

			await pressOn(fileRow("src/a.ts"), "Unstage file");

			expect(host.connections.unconfirmedWrite(ON_DELTA)).toBe(UNSTAGING);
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

				expect(host.connections.unconfirmedWrite(ON_DELTA)).toBe(write);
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
		expect(host.connections.unconfirmedWrite(ON_DELTA)).toBeNull();
	});
});
