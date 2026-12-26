import type { ErrorCode, FetchReport } from "../../lib/command-replies.js";
import { aRemoteName } from "./git-names.js";

export const CHECKED_AT = 1_000_000;
export const RETRY_AT = 2_000_000;

export interface FetchFailure {
	readonly code: ErrorCode;
	readonly message: string;
}

export function aFetchReport(
	outcome: FetchReport["outcome"],
	failure: FetchFailure | null = null,
): FetchReport {
	return {
		outcome,
		graph_error: null,
		graph_rebuilds: 0,
		remotes: [
			{
				remote: aRemoteName("origin"),
				outcome,
				last_attempt_ms: CHECKED_AT,
				last_success_ms: CHECKED_AT,
				retry_at_ms: failure ? RETRY_AT : null,
				error_code: failure ? failure.code : null,
				error_message: failure ? failure.message : null,
			},
		],
	};
}
