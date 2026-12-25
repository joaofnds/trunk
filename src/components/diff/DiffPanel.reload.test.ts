import { render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { changedFile } from "../../__tests__/helpers/changed-file.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { loadWith } from "../../__tests__/helpers/diff-load.js";
import { FakePerfSink } from "../../__tests__/helpers/fake-perf-sink.js";
import {
	restoreLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub.js";
import { commentingDiff } from "../../__tests__/helpers/review-props.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { pathKey } from "../../lib/files/file-status.js";
import { disablePerf, enablePerf, flushPerf } from "../../lib/perf.js";
import DiffPanel from "./DiffPanel.svelte";

describe("DiffPanel", () => {
	beforeEach(() => stubLayout({ width: 900, height: 400 }));
	afterEach(() => {
		disablePerf();
		restoreLayout();
	});

	it.each(["inline", "split"] as const)(
		"builds the rows once when the file reloads in the %s layout",
		async (layoutMode) => {
			const file = {
				...changedFile([], "data.bin"),
				is_binary: true,
				new_size: 5,
			};
			const view = render(DiffPanel, {
				props: {
					...commentingDiff,
					file,
					commitDetail: null,
					selectedPath: pathKey(file.path),
					diffKind: "commit",
					repoPath: "/repo",
					keysActive: true,
					contentMode: "hunk",
					load: loadWith({}),
					diffPreferences: new DiffPreferences({
						layoutMode,
						renderMode: "source",
						contextLines: 3,
						ignoreWhitespace: false,
						showInvisibles: false,
						wordWrap: false,
						lineCredit: true,
						blameDetections: {},
					}),
					oncontentmodechange: () => {},
					onclose: () => {},
				},
				context: clockContext(),
			});
			const sink = new FakePerfSink();
			enablePerf({ sink, scheduler: new FakeScheduler() });

			await view.rerender({ file: { ...file, new_size: 8 } });
			await flushPerf();

			const builds = sink.names().filter((name) => name === "diff.buildRows");
			expect(screen.getByText("Binary file, 8 bytes")).toBeVisible();
			expect(builds).toHaveLength(1);
		},
	);
});
