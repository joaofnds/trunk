import type { FetchReport } from "../command-replies.js";
import { TrunkError } from "../trunk-error.js";
import { remoteErrorMessage } from "./remote-error.js";

type RemoteReport = FetchReport["remotes"][number];

export interface AutofetchReport extends FetchReport {
	readonly job_error?: string;
}

export function autofetchSummary(report: AutofetchReport | undefined): string {
	const lines = report ? linesOf(report) : [];
	if (lines.length === 0) return "Pull";

	return `Pull\nAutomatic fetch\n${lines.join("\n")}`;
}

function linesOf(report: AutofetchReport): string[] {
	const lines = report.remotes.map(remoteLine);
	if (report.graph_error) {
		lines.push("The graph could not refresh; try refreshing the repository.");
	}
	if (report.job_error) lines.push(report.job_error);

	return lines;
}

function remoteLine(remote: RemoteReport): string {
	const parts = [
		troubleOf(remote),
		remote.last_success_ms === null
			? "not checked yet"
			: `last checked ${timeOf(remote.last_success_ms)}`,
		remote.retry_at_ms === null
			? ""
			: `retry after ${timeOf(remote.retry_at_ms)}`,
	];

	return `${remote.remote}: ${parts.filter((part) => part !== "").join("; ")}`;
}

function troubleOf({ outcome, error_code, error_message }: RemoteReport) {
	if (outcome === "timed_out") return "automatic fetch timed out";

	if (outcome === "cancelled") return "automatic fetch cancelled";

	if (error_code === null || error_message === null) return "";

	return remoteErrorMessage(
		new TrunkError({
			code: error_code,
			message: complaintIn(error_message),
		}),
		"fetch",
	);
}

const COMPLAINT = /^(fatal: |error: |! )/;
const UNREADABLE = "fatal: Could not read from remote repository.";

/** The line of git's answer that says what went wrong. Where git only knows that the
 *  connection ended, that is what ssh or the server said last. */
function complaintIn(answer: string): string {
	const lines = answer
		.split("\n")
		.map((line) => line.trim().replace(/\s+/g, " "))
		.filter((line) => line !== "");
	const complaint = lines.find((line) => COMPLAINT.test(line));
	if (complaint === undefined) return answer;

	const before = lines[lines.indexOf(complaint) - 1];
	if (complaint === UNREADABLE && before !== undefined) return before;

	return complaint.replace(COMPLAINT, "");
}

function timeOf(ms: number): string {
	return new Date(ms).toLocaleTimeString();
}
