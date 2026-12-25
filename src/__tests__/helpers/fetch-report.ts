import type { FetchReport } from "../../lib/command-replies.js";

export const CHECKED_AT = 1_000_000;
export const RETRY_AT = 2_000_000;

/** What a fetch of `origin` that ended as `outcome` reports, with `error` as the
 *  reason git gave. */
export function aFetchReport(
	outcome: FetchReport["outcome"],
	error: string | null = null,
): FetchReport {
	return {
		outcome,
		graph_error: null,
		graph_rebuilds: 0,
		remotes: [
			{
				remote: "origin",
				outcome,
				last_attempt_ms: CHECKED_AT,
				last_success_ms: CHECKED_AT,
				retry_at_ms: error ? RETRY_AT : null,
				error_code: error ? "auth_failure" : null,
				error_message: error,
				metadata_error_code: null,
				metadata_error_message: null,
			},
		],
	};
}
