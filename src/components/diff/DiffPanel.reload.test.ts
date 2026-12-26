import { screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { changedFile } from "../../__tests__/helpers/changed-file.js";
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
			const file = {
				...changedFile([], "data.bin"),
				is_binary: true,
				new_size: 5,
			};
			const view = await showDiff({
				file,
				diffPreferences: preferencesWith({ layoutMode }),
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
