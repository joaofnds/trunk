import { screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	added,
	changedFile,
	hunkWith,
} from "../../__tests__/helpers/changed-file.js";
import { preferencesWith } from "../../__tests__/helpers/diff/diff-preferences.js";
import { showDiff } from "../../__tests__/helpers/diff/shown-diff.js";
import { FakePerfSink } from "../../__tests__/helpers/fake-perf-sink.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import { disablePerf, enablePerf, flushPerf } from "../../lib/perf.js";
import DiffPanel from "./DiffPanel.svelte";

describe(DiffPanel, () => {
	beforeEach(() => stubLayout({ width: 900, height: 400 }));
	afterEach(() => {
		disablePerf();
	});

	it.each(["inline", "split"] as const)(
		"builds the rows once when the file reloads in the %s layout",
		async (layoutMode) => {
			const holding = (text: string) =>
				changedFile([hunkWith("@@ -0,0 +1 @@", [added(text, 1)])]);
			const view = await showDiff({
				file: holding("before the edit"),
				diffPreferences: preferencesWith({ layoutMode }),
			});
			const sink = new FakePerfSink();
			enablePerf({ sink, scheduler: new FakeScheduler() });

			await view.rerender({ file: holding("after the edit") });
			await flushPerf();

			const builds = sink.names().filter((name) => name === "diff.buildRows");
			expect(screen.getByText("after the edit")).toBeVisible();
			expect(builds).toHaveLength(1);
		},
	);
});
