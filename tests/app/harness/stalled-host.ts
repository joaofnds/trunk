import { execFile } from "node:child_process";
import { appendFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { descendantsOf } from "./processes.js";
import { removeStaleStallReports, stallReportPath } from "./stall-reports.js";

/**
 * A healthy round trip takes milliseconds and a default wait expires at 5 s, so
 * a host still silent at 4 s is sampled while it is stuck. A hook timeout never
 * reaches the wait's diagnostics, and this is the only record it leaves.
 */
const SAMPLE_STALLED_HOST_AFTER_MS = 4_000;

interface WatchedHost {
	readonly pid: number;
	/** Whether the host never started, has ended or was asked to, so its silence
	 *  says nothing. */
	readonly ended: boolean;
	describeOutstanding(): string;
}

/** Records what a host was doing while it left a request unanswered, once in
 *  the host's life. */
export class StalledHostSampler {
	private sampled = false;

	constructor(private readonly host: WatchedHost) {}

	/** Samples the host if it is still silent on `waitingOn` when the timer runs
	 *  out, which the caller clears once the host answers. */
	watch(waitingOn: string): NodeJS.Timeout {
		const timer = setTimeout(
			() => this.sample(waitingOn),
			SAMPLE_STALLED_HOST_AFTER_MS,
		);
		timer.unref();
		return timer;
	}

	/** A stall report says the host had not answered yet. This says when it did,
	 *  so a slow test's time divides into the host's part and the page's. */
	answered(request: string, startedAt: number): void {
		const took = Date.now() - startedAt;
		if (took < SAMPLE_STALLED_HOST_AFTER_MS) return;

		process.stderr.write(
			`app host ${this.host.pid} answered ${request} after ${took}ms\n`,
		);
	}

	private sample(waitingOn: string): void {
		if (this.sampled || this.host.ended) return;
		this.sampled = true;

		const { pid } = this.host;
		removeStaleStallReports(tmpdir(), Date.now());
		const path = stallReportPath(tmpdir(), pid);
		const table = ["-A", "-o", "pid=,ppid=,etime=,time=,command="];
		execFile("ps", table, (_, processes) => {
			const started = describeChildren(descendantsOf(processes ?? "", pid));
			// The log is all CI keeps of a run, so what the host is waiting on goes
			// there, and only the stacks stay in the file.
			process.stderr.write(
				`app host ${pid} has not answered ${waitingOn} in ${SAMPLE_STALLED_HOST_AFTER_MS}ms; ${started}\nsampling it into ${path}\n`,
			);
			execFile("sample", [String(pid), "1", "-file", path], () => {
				try {
					appendFileSync(
						path,
						`\n${started}\n${this.host.describeOutstanding()}\n`,
					);
				} catch {}
			});
		});
	}
}

function describeChildren(children: readonly string[]): string {
	return children.length > 0
		? `processes the host started, still running (pid ppid elapsed cpu command):\n${children.map((line) => `  ${line}`).join("\n")}`
		: "no process the host started is still running";
}
