import { invoke } from "@tauri-apps/api/core";
import {
	enablePerf,
	flushPerf,
	type PerfSink,
	recordFrameGap,
} from "./perf.js";
import type { Scheduler } from "./scheduler.js";

const FLUSH_INTERVAL_MS = 2000;

// Deliberately the raw invoke rather than safeInvoke: safeInvoke is itself
// instrumented, so flushing through it would record a sample per flush and
// feed the buffer it is draining.
const tauriSink: PerfSink = {
	async write(lines) {
		await invoke("perf_append", { lines });
	},
};

/** Turns instrumentation on for a `VITE_PERF=1` dev session and announces
 *  where the samples land, so the path is never something to go looking for.
 *  Any other build leaves it off and pays one boolean per measurement. */
export async function startPerfSession(scheduler: Scheduler): Promise<void> {
	if (import.meta.env.VITE_PERF !== "1") return;

	const path = await invoke<string>("perf_reset");
	console.info(`perf samples: ${path}`);
	enablePerf({ sink: tauriSink, scheduler });

	sampleFrameGaps(scheduler);
	keepFlushing(scheduler);
	window.addEventListener("beforeunload", () => void flushPerf());
}

function sampleFrameGaps(scheduler: Scheduler): void {
	let lastMs = scheduler.currentTimeMs();
	const drawn = (timeMs: number) => {
		recordFrameGap(timeMs - lastMs);
		lastMs = timeMs;
		scheduler.requestFrame(drawn);
	};

	scheduler.requestFrame(drawn);
}

function keepFlushing(scheduler: Scheduler): void {
	scheduler.setTimeout(() => {
		void flushPerf();
		keepFlushing(scheduler);
	}, FLUSH_INTERVAL_MS);
}
