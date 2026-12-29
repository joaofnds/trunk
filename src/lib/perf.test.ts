import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { FakePerfSink } from "../__tests__/helpers/fake-perf-sink.js";
import {
	disablePerf,
	enablePerf,
	flushPerf,
	measure,
	record,
	recordFrameGap,
	span,
} from "./perf.js";

let clock: FakeScheduler;
beforeEach(() => {
	clock = new FakeScheduler();
});
afterEach(disablePerf);

describe("perf", () => {
	it("records nothing while instrumentation is off", async () => {
		const sink = new FakePerfSink();

		record("anything", 5);
		await flushPerf();

		expect(sink.batches.length).toBe(0);
	});

	it("still returns a span's value while instrumentation is off", async () => {
		expect(await span("anything", () => 42)).toBe(42);
	});

	it("writes a recorded duration through the sink on flush", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		record("open-diff", 12.5);
		await flushPerf();

		expect(sink.samples()).toEqual([
			{ name: "open-diff", ms: 12.5, kind: "span" },
		]);
	});

	it("times a span against the injected clock", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		await span("open-diff", () => clock.advanceBy(30));
		await flushPerf();

		expect(sink.samples()[0]).toEqual({
			name: "open-diff",
			ms: 30,
			kind: "span",
		});
	});

	it("records a span that threw, and rethrows", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		await expect(
			span("open-diff", () => {
				clock.advanceBy(7);
				throw new Error("boom");
			}),
		).rejects.toThrow("boom");
		await flushPerf();

		expect(sink.samples()[0]).toEqual({
			name: "open-diff",
			ms: 7,
			kind: "span",
		});
	});

	it("attributes a frame gap to the span that was open", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		await span("open-diff", () => recordFrameGap(150));
		await flushPerf();

		const gap = sink.samples().find((s) => s.kind === "frame-gap");
		expect(gap).toEqual({ name: "open-diff", ms: 150, kind: "frame-gap" });
	});

	it("attributes a frame gap to the span still open once an overlapping one ends", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });
		const { promise: read, resolve: answer } = Promise.withResolvers<void>();

		const refreshed = span("refresh", () => read);
		void span("open-diff", () => new Promise(() => {}));
		answer();
		await refreshed;
		recordFrameGap(150);
		await flushPerf();

		expect(sink.samples().at(-1)?.name).toBe("open-diff");
	});

	it("attributes a frame gap outside any span to idle", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		recordFrameGap(20);
		await flushPerf();

		expect(sink.samples()[0]).toEqual({
			name: "idle",
			ms: 20,
			kind: "frame-gap",
		});
	});

	it("writes each sample once across repeated flushes", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		record("open-diff", 1);
		await flushPerf();
		await flushPerf();

		expect(sink.samples().length).toBe(1);
	});

	it("times a synchronous measure against the injected clock", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		const value = measure("build-rows", () => {
			clock.advanceBy(14);
			return "rows";
		});
		await flushPerf();

		expect(value).toBe("rows");
		expect(sink.samples()[0]).toEqual({
			name: "build-rows",
			ms: 14,
			kind: "span",
		});
	});

	it("returns a measured value untouched while instrumentation is off", () => {
		expect(measure("build-rows", () => "rows")).toBe("rows");
	});

	it("attributes a frame gap to an open synchronous measure", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		measure("build-rows", () => recordFrameGap(90));
		await flushPerf();

		expect(sink.samples()[0]).toEqual({
			name: "build-rows",
			ms: 90,
			kind: "frame-gap",
		});
	});

	it("carries the attributes a span recorded against it", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		await span("diff.openCommitFile", (observation) => {
			observation.attribute("path", "src/huge.ts");
			observation.attribute("lines", 89_999);
		});
		await flushPerf();

		expect(sink.raw()[0].attributes).toEqual({
			path: "src/huge.ts",
			lines: 89_999,
		});
	});

	it("keeps the attributes of a span that threw", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		await expect(
			span("diff.openCommitFile", (observation) => {
				observation.attribute("path", "src/huge.ts");
				throw new Error("boom");
			}),
		).rejects.toThrow("boom");
		await flushPerf();

		expect(sink.raw()[0].attributes).toEqual({ path: "src/huge.ts" });
	});

	it("carries the attributes a synchronous measure recorded", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		measure("diff.buildRows", (observation) =>
			observation.attribute("rows", 12),
		);
		await flushPerf();

		expect(sink.raw()[0].attributes).toEqual({ rows: 12 });
	});

	it("leaves a sample with no attributes free of an empty bag", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		measure("diff.buildRows", () => "rows");
		await flushPerf();

		expect("attributes" in sink.raw()[0]).toBe(false);
	});

	it("takes attributes on a directly recorded duration", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		record("diff.render", 4, { rows: 25 });
		await flushPerf();

		expect(sink.raw()[0].attributes).toEqual({ rows: 25 });
	});

	it("accepts an attribute while instrumentation is off", () => {
		expect(
			measure("diff.buildRows", (observation) => {
				observation.attribute("rows", 12);
				return "rows";
			}),
		).toBe("rows");
	});

	it("stamps every sample with the wall clock", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		record("open-diff", 1);
		await flushPerf();

		expect(sink.raw()[0].at).toBe(clock.wallTimeMs());
	});

	it("stops recording once instrumentation is turned off", async () => {
		const sink = new FakePerfSink();
		enablePerf({ sink, scheduler: clock });

		disablePerf();
		record("open-diff", 1);
		await flushPerf();

		expect(sink.samples().length).toBe(0);
	});
});
