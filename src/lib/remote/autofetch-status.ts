import type { FetchReport } from "../command-replies.js";

type RemoteReport = FetchReport["remotes"][number];

/** A fetch report, or what stands for one when the fetch never started. */
export interface AutofetchReport extends FetchReport {
	readonly job_error?: string;
}

/** Freshness stays available on demand, without a recurring notification. */
export function autofetchSummary(report?: AutofetchReport): string {
	const lines = report ? linesOf(report) : [];
	if (lines.length === 0) return "Pull";

	return `Pull\nAutomatic fetch\n${lines.join("\n")}`;
}

function linesOf(report: AutofetchReport): string[] {
	const lines = report.remotes.map(remoteLine);
	if (report.graph_error)
		lines.push("The graph could not refresh; try refreshing the repository.");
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
		remote.metadata_error_code
			? (remote.metadata_error_message ??
				"fetch metadata could not be restored")
			: "",
	];

	return `${remote.remote}: ${parts.filter((part) => part !== "").join("; ")}`;
}

/** What kept the last fetch from finishing, or nothing where it did. */
function troubleOf({ outcome, error_code, error_message }: RemoteReport) {
	switch (outcome) {
		case "unsupported":
			return `${error_message ?? "automatic fetch unavailable for this configuration"}; use Fetch`;
		case "timed_out":
			return "automatic fetch timed out";
		case "cancelled":
			return "automatic fetch cancelled";
		default:
			return error_code || outcome === "failed"
				? (error_message ?? "automatic fetch failed")
				: "";
	}
}

function timeOf(ms: number): string {
	return new Date(ms).toLocaleTimeString();
}
