import { fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import {
	restoreLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub.js";
import { listedFile } from "../../__tests__/helpers/listed-file.js";
import { commentingDiff } from "../../__tests__/helpers/review-props.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import {
	disablePerf,
	enablePerf,
	flushPerf,
	type PerfSample,
} from "../../lib/perf.js";
import DiffPanel from "./DiffPanel.svelte";

describe("DiffPanel", () => {
	beforeEach(() => stubLayout({ width: 900, height: 400 }));
	afterEach(() => {
		disablePerf();
		restoreLayout();
	});

	it.each(["inline", "split"] as const)(
		"expands a collapsed file in a single row build on %s reload",
		async (layoutMode) => {
			const file = { ...listedFile("data.bin"), is_binary: true, new_size: 5 };
			const view = render(DiffPanel, {
				props: {
					...commentingDiff,
					fileDiffs: [file],
					commitDetail: null,
					contentMode: "hunk",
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
			const header = screen.getByRole("button", { name: file.path });
			await fireEvent.click(header);
			expect(header).toHaveAttribute("aria-expanded", "false");
			const samples: PerfSample[] = [];
			enablePerf({
				frames: false,
				now: () => 0,
				sink: {
					async write(lines) {
						samples.push(...lines.map((line) => JSON.parse(line)));
					},
				},
			});

			await view.rerender({ fileDiffs: [{ ...file, new_size: 8 }] });
			await flushPerf();

			const builds = samples.filter(({ name }) => name === "diff.buildRows");
			expect(screen.getByText("Binary file, 8 bytes")).toBeVisible();
			expect(builds).toHaveLength(1);
		},
	);
});
