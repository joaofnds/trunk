import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	type Attrs,
	disablePerf,
	enablePerf,
	flushPerf,
	type PerfSample,
	type PerfSink,
} from "../../lib/perf.js";

export async function measurementsOf(
	work: () => unknown,
): Promise<Map<string, Attrs | undefined>> {
	const samples: PerfSample[] = [];
	const sink: PerfSink = {
		async write(lines) {
			for (const line of lines) samples.push(JSON.parse(line));
		},
	};
	enablePerf({ sink, scheduler: new FakeScheduler() });

	try {
		await work();
		await flushPerf();
	} finally {
		disablePerf();
	}

	return new Map(samples.map(({ name, attrs }) => [name, attrs]));
}
