import type { ErrorCode } from "../../../lib/command-replies.js";
import { TrunkError } from "../../../lib/trunk-error.js";

export function aRemoteError(
	code: ErrorCode,
	message = "raw git stderr",
): TrunkError {
	return new TrunkError({ code, message });
}
