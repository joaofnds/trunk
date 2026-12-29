import { describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { changedFile } from "../../__tests__/helpers/changed-file.js";
import type { FileDiff } from "../command-replies.js";
import { displayPath, pathKey } from "../files/file-status.js";
import { LiveFileDiff } from "./live-file-diff.svelte.js";

const APP = { path: pathKey("app.ts") };

describe(LiveFileDiff, () => {
	it("stays loading while a change made during a read waits to be read", async () => {
		const first = Promise.withResolvers<FileDiff | null>();
		const diff = new LiveFileDiff<typeof APP>({
			scheduler: new FakeScheduler(),
			repository: () => "/repo",
			options: () => ({
				contextLines: 3,
				ignoreWhitespace: false,
				showFullFile: false,
			}),
			read: () => first.promise,
			reads: () => true,
			couldNotOpen: () => "Could not open it",
			keepsLinesOnFailure: true,
		});
		const opened = diff.open(APP);

		diff.readAfterChange()?.invalidate();
		first.resolve(changedFile([], displayPath(APP.path)));
		await opened;

		expect(diff.loading).toBe(true);
	});
});
